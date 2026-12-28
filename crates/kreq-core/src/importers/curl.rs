// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::importers::ImportError;
use crate::models::{AuthConfig, BodyConfig, HttpMethod, KeyValueRow, RequestData};
use crate::variables::{parse_query_params, resolve_template};
use std::collections::HashMap;

fn tokenize_shell(input: &str) -> Vec<String> {
    let cleaned = input.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = cleaned.chars().peekable();

    while let Some(c) = chars.next() {
        if in_single {
            if c == '\'' {
                in_single = false;
            } else {
                cur.push(c);
            }
        } else if in_double {
            match c {
                '"' => in_double = false,
                '\\' => {
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                }
                _ => cur.push(c),
            }
        } else {
            match c {
                '\'' => in_single = true,
                '"' => in_double = true,
                '\\' => {
                    if let Some(&next) = chars.peek() {
                        if next.is_whitespace() {
                            // Flattened multiline cURL pasted into a single-line input:
                            // `\\\n  ` becomes `\\  ` once newlines are stripped.
                            chars.next();
                            if !cur.is_empty() {
                                tokens.push(std::mem::take(&mut cur));
                            }
                        } else if let Some(ch) = chars.next() {
                            cur.push(ch);
                        }
                    }
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        tokens.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(c),
            }
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

pub fn parse_curl(input: &str) -> Result<RequestData, ImportError> {
    let tokens = tokenize_shell(input);
    if tokens.is_empty() || !tokens[0].eq_ignore_ascii_case("curl") {
        return Err(ImportError::ParseError("Command must start with 'curl'".to_string()));
    }

    let mut method: Option<HttpMethod> = None;
    let mut url = String::new();
    let mut headers: Vec<KeyValueRow> = Vec::new();
    let mut body_parts: Vec<String> = Vec::new();
    let mut auth = AuthConfig::None;

    let mut i = 1;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.as_str() {
            "-X" | "--request" => {
                if let Some(m) = tokens.get(i + 1) {
                    method = Some(HttpMethod::from_str_lossy(m));
                    i += 1;
                }
            }
            "-H" | "--header" => {
                if let Some(h) = tokens.get(i + 1) {
                    if let Some((k, v)) = h.split_once(':') {
                        headers.push(KeyValueRow::new(k.trim(), v.trim()));
                    }
                    i += 1;
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-urlencode" => {
                if let Some(d) = tokens.get(i + 1) {
                    body_parts.push(d.clone());
                    i += 1;
                }
            }
            "-u" | "--user" => {
                if let Some(u) = tokens.get(i + 1) {
                    let (user, pass) = u.split_once(':').unwrap_or((u, ""));
                    auth = AuthConfig::Basic {
                        username: user.to_string(),
                        password: pass.to_string(),
                    };
                    i += 1;
                }
            }
            "-A" | "--user-agent" => {
                if let Some(ua) = tokens.get(i + 1) {
                    headers.push(KeyValueRow::new("User-Agent", ua.clone()));
                    i += 1;
                }
            }
            "--url" => {
                if let Some(u) = tokens.get(i + 1) {
                    url = u.clone();
                    i += 1;
                }
            }
            t if t.starts_with('-') => {}
            t => {
                if url.is_empty() {
                    url = t.to_string();
                }
            }
        }
        i += 1;
    }

    if url.is_empty() {
        return Err(ImportError::ParseError("No URL found in cURL command".to_string()));
    }

    let params = parse_query_params(&url);
    let body = if body_parts.is_empty() {
        BodyConfig::None
    } else {
        let joined = body_parts.join("&");
        let is_json = joined.trim_start().starts_with('{')
            || joined.trim_start().starts_with('[')
            || headers.iter().any(|h| {
                h.key.eq_ignore_ascii_case("content-type")
                    && h.value.to_ascii_lowercase().contains("json")
            });
        if is_json {
            BodyConfig::Json { content: joined }
        } else {
            BodyConfig::Raw {
                content: joined,
                content_type: "text/plain".to_string(),
            }
        }
    };

    let final_method = method.unwrap_or(if matches!(body, BodyConfig::None) {
        HttpMethod::Get
    } else {
        HttpMethod::Post
    });

    Ok(RequestData {
        method: final_method,
        url,
        params,
        headers,
        auth,
        body,
        settings: Default::default(),
        extract_rules: Vec::new(),
        ..Default::default()
    })
}

fn shell_escape_single(s: &str) -> String {
    s.replace('\'', "'\\''")
}

pub fn generate_curl(req: &RequestData, vars: &HashMap<String, String>) -> String {
    let url = resolve_template(&req.url, vars);
    let mut parts = vec![format!("curl -X {}", req.method.as_str())];
    parts.push(format!("'{}'", shell_escape_single(&url)));

    for h in &req.headers {
        if h.enabled && !h.key.trim().is_empty() {
            let k = resolve_template(h.key.trim(), vars);
            let v = resolve_template(&h.value, vars);
            parts.push(format!("-H '{}: {}'", shell_escape_single(&k), shell_escape_single(&v)));
        }
    }

    match &req.auth {
        AuthConfig::None | AuthConfig::Inherit => {}
        AuthConfig::Bearer { token } => {
            let t = resolve_template(token.trim(), vars);
            if !t.is_empty() {
                parts.push(format!("-H 'Authorization: Bearer {}'", shell_escape_single(&t)));
            }
        }
        AuthConfig::Basic { username, password } => {
            let u = resolve_template(username, vars);
            let p = resolve_template(password, vars);
            parts.push(format!("-u '{}:{}'", shell_escape_single(&u), shell_escape_single(&p)));
        }
        AuthConfig::ApiKey {
            key,
            value,
            location: crate::models::ApiKeyLocation::Header,
        } => {
            let k = resolve_template(key.trim(), vars);
            let v = resolve_template(value, vars);
            if !k.is_empty() {
                parts.push(format!("-H '{}: {}'", shell_escape_single(&k), shell_escape_single(&v)));
            }
        }
        AuthConfig::ApiKey { .. } => {}
    }

    match &req.body {
        BodyConfig::None => {}
        BodyConfig::Json { content } => {
            let body = resolve_template(content, vars);
            parts.push("-H 'Content-Type: application/json'".to_string());
            parts.push(format!("-d '{}'", shell_escape_single(&body)));
        }
        BodyConfig::Raw {
            content,
            content_type,
        } => {
            let body = resolve_template(content, vars);
            let ct = resolve_template(content_type, vars);
            if !ct.is_empty() {
                parts.push(format!("-H 'Content-Type: {}'", shell_escape_single(&ct)));
            }
            parts.push(format!("-d '{}'", shell_escape_single(&body)));
        }
        BodyConfig::FormUrlEncoded { fields } => {
            for r in fields.iter().filter(|r| r.enabled && !r.key.trim().is_empty()) {
                let k = resolve_template(r.key.trim(), vars);
                let v = resolve_template(&r.value, vars);
                parts.push(format!(
                    "--data-urlencode '{}={}'",
                    shell_escape_single(&k),
                    shell_escape_single(&v)
                ));
            }
        }
        BodyConfig::Multipart { fields } => {
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                let k = resolve_template(f.key.trim(), vars);
                let v = resolve_template(&f.value, vars);
                let arg = if f.is_file {
                    format!("{k}=@{v}")
                } else {
                    format!("{k}={v}")
                };
                parts.push(format!("-F '{}'", shell_escape_single(&arg)));
            }
        }
        BodyConfig::Binary { path } => {
            let p = resolve_template(path.trim(), vars);
            if !p.is_empty() {
                parts.push(format!("--data-binary '@{}'", shell_escape_single(&p)));
            }
        }
        BodyConfig::GraphQl { query, variables } => {
            let q = resolve_template(query, vars);
            let v_str = resolve_template(variables.trim(), vars);
            let vars_val = if v_str.is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str(&v_str).unwrap_or_else(|_| serde_json::json!({}))
            };
            let payload = serde_json::json!({ "query": q, "variables": vars_val }).to_string();
            parts.push("-H 'Content-Type: application/json'".to_string());
            parts.push(format!("-d '{}'", shell_escape_single(&payload)));
        }
    }

    parts.join(" \\\n  ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flattened_multiline_curl_from_url_bar() {
        let flattened = r#"curl https://api.example.com/v1/chat \  -H "Authorization: Bearer tok123" \  -H "Content-Type: application/json" \  -d '{"stream":true}'"#;
        let req = parse_curl(flattened).unwrap();
        assert_eq!(req.method, HttpMethod::Post);
        assert_eq!(req.url, "https://api.example.com/v1/chat");
        assert!(req
            .headers
            .iter()
            .any(|h| h.key.eq_ignore_ascii_case("authorization") && h.value == "Bearer tok123"));
        assert!(matches!(
            req.body,
            BodyConfig::Json { ref content } if content.contains("\"stream\":true")
        ));
    }
}
