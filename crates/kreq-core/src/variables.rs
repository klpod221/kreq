// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::KeyValueRow;
use chrono::Utc;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, CONTROLS};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;
use uuid::Uuid;

const QUERY_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'$')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b',')
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

fn template_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{\{\s*([^{}]+?)\s*\}\}").expect("valid template regex"))
}

/// Replaces `{{var}}` placeholders and dynamic variables (`{{$uuid}}`, `{{$timestamp}}`,
/// `{{$randomInt}}`). Unknown variables are left untouched.
pub fn resolve_template(input: &str, vars: &HashMap<String, String>) -> String {
    if !input.contains("{{") {
        return input.to_string();
    }
    template_regex()
        .replace_all(input, |caps: &regex::Captures<'_>| {
            let name = caps[1].trim();
            match name {
                "$uuid" => Uuid::new_v4().to_string(),
                "$timestamp" => Utc::now().timestamp().to_string(),
                "$randomInt" => {
                    let nanos = Utc::now().timestamp_subsec_nanos();
                    (nanos % 100_000).to_string()
                }
                other => vars
                    .get(other)
                    .cloned()
                    .unwrap_or_else(|| caps[0].to_string()),
            }
        })
        .into_owned()
}

/// Parses query parameters from the `?query` portion of a URL (ignoring any `#fragment`).
pub fn parse_query_params(url: &str) -> Vec<KeyValueRow> {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let Some((_, query)) = without_fragment.split_once('?') else {
        return Vec::new();
    };
    if query.is_empty() {
        return Vec::new();
    }
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let key = percent_decode_str(&k.replace('+', " "))
                .decode_utf8_lossy()
                .into_owned();
            let value = percent_decode_str(&v.replace('+', " "))
                .decode_utf8_lossy()
                .into_owned();
            KeyValueRow::new(key, value)
        })
        .collect()
}

/// Rebuilds the URL's query string from enabled `params` while preserving any `#fragment`.
pub fn apply_query_params(url: &str, params: &[KeyValueRow]) -> String {
    let (before_frag, fragment) = match url.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (url, None),
    };
    let base = before_frag.split('?').next().unwrap_or(before_frag);

    let encoded_pairs: Vec<String> = params
        .iter()
        .filter(|p| p.enabled && !p.key.trim().is_empty())
        .map(|p| {
            let k = utf8_percent_encode(p.key.trim(), QUERY_ENCODE_SET);
            let v = utf8_percent_encode(&p.value, QUERY_ENCODE_SET);
            format!("{k}={v}")
        })
        .collect();

    let mut out = if encoded_pairs.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", encoded_pairs.join("&"))
    };

    if let Some(frag) = fragment {
        out.push('#');
        out.push_str(frag);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_static_and_dynamic_variables() {
        let mut vars = HashMap::new();
        vars.insert("base".to_string(), "https://api.example.com".to_string());
        vars.insert("id".to_string(), "42".to_string());

        let out = resolve_template("{{base}}/users/{{ id }}/{{unknown}}", &vars);
        assert_eq!(out, "https://api.example.com/users/42/{{unknown}}");

        let uuid = resolve_template("{{$uuid}}", &vars);
        assert_eq!(uuid.len(), 36);
        let ts = resolve_template("{{$timestamp}}", &vars);
        assert!(ts.parse::<i64>().is_ok());
    }

    #[test]
    fn syncs_query_params_both_ways() {
        let url = "https://httpbin.org/get?foo=bar&hello=world%201#top";
        let params = parse_query_params(url);
        assert_eq!(params.len(), 2);
        assert_eq!(params[0].key, "foo");
        assert_eq!(params[0].value, "bar");
        assert_eq!(params[1].key, "hello");
        assert_eq!(params[1].value, "world 1");

        let mut updated = params;
        updated.push(KeyValueRow {
            enabled: false,
            key: "skip".to_string(),
            value: "1".to_string(),
            description: String::new(),
        });
        updated.push(KeyValueRow::new("page", "2"));

        let rebuilt = apply_query_params(url, &updated);
        assert_eq!(
            rebuilt,
            "https://httpbin.org/get?foo=bar&hello=world%201&page=2#top"
        );
    }
}
