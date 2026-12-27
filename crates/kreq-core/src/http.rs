// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::{ApiKeyLocation, AuthConfig, BodyConfig, HttpMethod, HttpResponse, RequestData};
use crate::variables::resolve_template;
use base64::Engine;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Client, Method, Url};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Error)]
pub enum HttpError {
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),
    #[error("Request cancelled")]
    Cancelled,
    #[error("Request timed out")]
    Timeout,
    #[error("Network error: {0}")]
    Network(String),
    #[error("Failed to build request: {0}")]
    BuildError(String),
}

fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.contains("://") {
        return trimmed.to_string();
    }
    if trimmed.starts_with("localhost")
        || trimmed.starts_with("127.0.0.1")
        || trimmed.starts_with("[::1]")
    {
        format!("http://{trimmed}")
    } else {
        format!("https://{trimmed}")
    }
}

fn map_method(method: HttpMethod) -> Method {
    match method {
        HttpMethod::Get => Method::GET,
        HttpMethod::Post => Method::POST,
        HttpMethod::Put => Method::PUT,
        HttpMethod::Patch => Method::PATCH,
        HttpMethod::Delete => Method::DELETE,
        HttpMethod::Head => Method::HEAD,
        HttpMethod::Options => Method::OPTIONS,
    }
}

/// Executes an HTTP request with `{{var}}` resolution, auth, body, timing, and cancellation.
pub async fn send_request(
    req: &RequestData,
    vars: &HashMap<String, String>,
    cancel: CancellationToken,
) -> Result<HttpResponse, HttpError> {
    let resolved_url = normalize_url(&resolve_template(&req.url, vars));
    if resolved_url.is_empty() {
        return Err(HttpError::InvalidUrl("URL is empty".to_string()));
    }

    let mut url = Url::parse(&resolved_url)
        .map_err(|e| HttpError::InvalidUrl(format!("{resolved_url}: {e}")))?;

    // Apply API key in query if configured
    if let AuthConfig::ApiKey {
        key,
        value,
        location: ApiKeyLocation::Query,
    } = &req.auth
    {
        let k = resolve_template(key.trim(), vars);
        let v = resolve_template(value, vars);
        if !k.is_empty() {
            url.query_pairs_mut().append_pair(&k, &v);
        }
    }

    // Build headers
    let mut header_map = HeaderMap::new();
    for row in &req.headers {
        if !row.enabled {
            continue;
        }
        let k = resolve_template(row.key.trim(), vars);
        if k.is_empty() {
            continue;
        }
        let v = resolve_template(&row.value, vars);
        let name = HeaderName::from_bytes(k.as_bytes())
            .map_err(|e| HttpError::BuildError(format!("Invalid header name '{k}': {e}")))?;
        let val = HeaderValue::from_str(&v)
            .map_err(|e| HttpError::BuildError(format!("Invalid header value for '{k}': {e}")))?;
        header_map.insert(name, val);
    }

    // Apply auth headers
    match &req.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } => {
            let t = resolve_template(token.trim(), vars);
            if !t.is_empty() {
                let val = HeaderValue::from_str(&format!("Bearer {t}"))
                    .map_err(|e| HttpError::BuildError(format!("Invalid bearer token: {e}")))?;
                header_map.insert(AUTHORIZATION, val);
            }
        }
        AuthConfig::Basic { username, password } => {
            let u = resolve_template(username, vars);
            let p = resolve_template(password, vars);
            let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{p}"));
            let val = HeaderValue::from_str(&format!("Basic {encoded}"))
                .map_err(|e| HttpError::BuildError(format!("Invalid basic auth header: {e}")))?;
            header_map.insert(AUTHORIZATION, val);
        }
        AuthConfig::ApiKey {
            key,
            value,
            location: ApiKeyLocation::Header,
        } => {
            let k = resolve_template(key.trim(), vars);
            let v = resolve_template(value, vars);
            if !k.is_empty() {
                let name = HeaderName::from_bytes(k.as_bytes())
                    .map_err(|e| HttpError::BuildError(format!("Invalid API key header '{k}': {e}")))?;
                let val = HeaderValue::from_str(&v)
                    .map_err(|e| HttpError::BuildError(format!("Invalid API key value: {e}")))?;
                header_map.insert(name, val);
            }
        }
        AuthConfig::ApiKey {
            location: ApiKeyLocation::Query,
            ..
        } => {}
    }

    // Build client
    let redirect_policy = if req.settings.follow_redirects {
        reqwest::redirect::Policy::limited(10)
    } else {
        reqwest::redirect::Policy::none()
    };

    let client = Client::builder()
        .timeout(Duration::from_millis(req.settings.timeout_ms.max(1000)))
        .redirect(redirect_policy)
        .danger_accept_invalid_certs(!req.settings.verify_ssl)
        .build()
        .map_err(|e| HttpError::BuildError(e.to_string()))?;

    let mut builder = client.request(map_method(req.method), url);

    // Apply body
    match &req.body {
        BodyConfig::None => {}
        BodyConfig::Json { content } => {
            let body = resolve_template(content, vars);
            if !header_map.contains_key(CONTENT_TYPE) {
                header_map.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                );
            }
            builder = builder.body(body);
        }
        BodyConfig::Raw {
            content,
            content_type,
        } => {
            let body = resolve_template(content, vars);
            let ct = resolve_template(content_type.trim(), vars);
            if !ct.is_empty() && !header_map.contains_key(CONTENT_TYPE) {
                if let Ok(val) = HeaderValue::from_str(&ct) {
                    header_map.insert(CONTENT_TYPE, val);
                }
            }
            builder = builder.body(body);
        }
        BodyConfig::FormUrlEncoded { fields } => {
            let pairs: Vec<(String, String)> = fields
                .iter()
                .filter(|r| r.enabled && !r.key.trim().is_empty())
                .map(|r| {
                    (
                        resolve_template(r.key.trim(), vars),
                        resolve_template(&r.value, vars),
                    )
                })
                .collect();
            builder = builder.form(&pairs);
        }
    }

    builder = builder.headers(header_map);

    let start = Instant::now();
    let response = tokio::select! {
        _ = cancel.cancelled() => return Err(HttpError::Cancelled),
        res = builder.send() => res.map_err(|e| {
            if e.is_timeout() {
                HttpError::Timeout
            } else {
                HttpError::Network(e.to_string())
            }
        })?,
    };

    let status = response.status();
    let status_code = status.as_u16();
    let status_text = status.canonical_reason().unwrap_or("").to_string();

    let mut resp_headers = Vec::new();
    let mut content_type = None;
    for (name, value) in response.headers() {
        let k = name.to_string();
        let v = value.to_str().unwrap_or("<binary>").to_string();
        if k.eq_ignore_ascii_case("content-type") && content_type.is_none() {
            content_type = Some(v.clone());
        }
        resp_headers.push((k, v));
    }

    let body_bytes = tokio::select! {
        _ = cancel.cancelled() => return Err(HttpError::Cancelled),
        res = response.bytes() => res.map_err(|e| HttpError::Network(e.to_string()))?.to_vec(),
    };
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let size_bytes = body_bytes.len();

    Ok(HttpResponse {
        status: status_code,
        status_text,
        headers: resp_headers,
        body_bytes,
        content_type,
        elapsed_ms,
        size_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::KeyValueRow;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn sends_post_json_with_bearer_auth_to_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap();
            let req_text = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(req_text.starts_with("POST /items HTTP/1.1"));
            assert!(req_text.to_ascii_lowercase().contains("authorization: bearer secret-token"));
            assert!(req_text.contains(r#"{"name":"kreq"}"#));

            let body = r#"{"ok":true}"#;
            let resp = format!(
                "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket.write_all(resp.as_bytes()).await.unwrap();
        });

        let mut vars = HashMap::new();
        vars.insert("tok".to_string(), "secret-token".to_string());

        let req = RequestData {
            method: HttpMethod::Post,
            url: format!("http://{addr}/items"),
            params: vec![],
            headers: vec![KeyValueRow::new("X-Test", "1")],
            auth: AuthConfig::Bearer {
                token: "{{tok}}".to_string(),
            },
            body: BodyConfig::Json {
                content: r#"{"name":"kreq"}"#.to_string(),
            },
            settings: Default::default(),
        };

        let resp = send_request(&req, &vars, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(resp.status, 201);
        assert_eq!(resp.detected_filename(), "response.json");
        assert!(resp.pretty_body().contains("\"ok\": true"));

        server.await.unwrap();
    }
}
