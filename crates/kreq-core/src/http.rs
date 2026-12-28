// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::{
    parse_set_cookie_header, ApiKeyLocation, AuthConfig, BodyConfig, HttpMethod, HttpResponse,
    RequestData, ResponseCookie,
};
use crate::realtime::{SseParser, StreamEvent};
use crate::variables::resolve_template;
use base64::Engine;
use reqwest::cookie::Jar;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{multipart, Client, Method, Proxy, Url};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Incremental updates emitted by [`send_request_streaming`] when a server responds with
/// `text/event-stream` or `application/x-ndjson` / `application/ndjson`.
#[derive(Debug, Clone)]
pub enum HttpStreamUpdate {
    Started {
        status: u16,
        status_text: String,
        headers: Vec<(String, String)>,
        cookies: Vec<ResponseCookie>,
        content_type: Option<String>,
    },
    Event(StreamEvent),
}

/// Resolves enabled headers and AuthConfig (`Bearer`, `Basic`, header `ApiKey`) with `{{var}}`
/// substitution. Shared across HTTP, WebSocket, and MCP requests.
pub fn resolve_request_headers(
    req: &RequestData,
    vars: &HashMap<String, String>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for row in &req.headers {
        if !row.enabled {
            continue;
        }
        let k = resolve_template(row.key.trim(), vars);
        if k.is_empty() {
            continue;
        }
        out.push((k, resolve_template(&row.value, vars)));
    }
    match &req.auth {
        AuthConfig::None | AuthConfig::Inherit => {}
        AuthConfig::Bearer { token } => {
            let t = resolve_template(token.trim(), vars);
            if !t.is_empty() {
                out.push(("Authorization".to_string(), format!("Bearer {t}")));
            }
        }
        AuthConfig::Basic { username, password } => {
            let u = resolve_template(username, vars);
            let p = resolve_template(password, vars);
            let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{p}"));
            out.push(("Authorization".to_string(), format!("Basic {encoded}")));
        }
        AuthConfig::ApiKey {
            key,
            value,
            location: ApiKeyLocation::Header,
        } => {
            let k = resolve_template(key.trim(), vars);
            let v = resolve_template(value, vars);
            if !k.is_empty() {
                out.push((k, v));
            }
        }
        AuthConfig::ApiKey {
            location: ApiKeyLocation::Query,
            ..
        } => {}
    }
    out
}

/// Shared session cookie jar backed by `reqwest::cookie::Jar`.
pub type CookieJar = Arc<Jar>;

/// Creates a new empty session cookie jar.
pub fn new_cookie_jar() -> CookieJar {
    Arc::new(Jar::default())
}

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

/// Executes an HTTP request with default options (no shared cookie jar, no global proxy).
pub async fn send_request(
    req: &RequestData,
    vars: &HashMap<String, String>,
    cancel: CancellationToken,
) -> Result<HttpResponse, HttpError> {
    send_request_with_options(req, vars, cancel, None, None).await
}

/// Executes an HTTP request with `{{var}}` resolution, auth, body, optional session cookie jar,
/// optional proxy, timing, and cancellation.
pub async fn send_request_with_options(
    req: &RequestData,
    vars: &HashMap<String, String>,
    cancel: CancellationToken,
    cookie_jar: Option<CookieJar>,
    global_proxy: Option<&str>,
) -> Result<HttpResponse, HttpError> {
    send_request_streaming(req, vars, cancel, cookie_jar, global_proxy, None).await
}

/// Same as [`send_request_with_options`], but when the response `Content-Type` is
/// `text/event-stream` or `application/(x-)ndjson`, streams parsed SSE/NDJSON events to
/// `stream_tx` in real time.
pub async fn send_request_streaming(
    req: &RequestData,
    vars: &HashMap<String, String>,
    cancel: CancellationToken,
    cookie_jar: Option<CookieJar>,
    global_proxy: Option<&str>,
    stream_tx: Option<mpsc::UnboundedSender<HttpStreamUpdate>>,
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
        AuthConfig::None | AuthConfig::Inherit => {}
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
                let name = HeaderName::from_bytes(k.as_bytes()).map_err(|e| {
                    HttpError::BuildError(format!("Invalid API key header '{k}': {e}"))
                })?;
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

    let mut client_builder = Client::builder()
        .timeout(Duration::from_millis(req.settings.timeout_ms.max(1000)))
        .redirect(redirect_policy)
        .danger_accept_invalid_certs(!req.settings.verify_ssl);

    if req.settings.use_cookie_jar {
        if let Some(jar) = cookie_jar {
            client_builder = client_builder.cookie_provider(jar);
        }
    }

    let effective_proxy = req
        .settings
        .proxy_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| global_proxy.map(str::trim).filter(|s| !s.is_empty()));
    if let Some(proxy_raw) = effective_proxy {
        let proxy_url = resolve_template(proxy_raw, vars);
        let proxy = Proxy::all(&proxy_url)
            .map_err(|e| HttpError::BuildError(format!("Invalid proxy '{proxy_url}': {e}")))?;
        client_builder = client_builder.proxy(proxy);
    }

    let client = client_builder
        .build()
        .map_err(|e| HttpError::BuildError(e.to_string()))?;

    let mut builder = client.request(map_method(req.method), url);

    // Apply body
    match &req.body {
        BodyConfig::None => {}
        BodyConfig::Json { content } => {
            let body = resolve_template(content, vars);
            if !header_map.contains_key(CONTENT_TYPE) {
                header_map.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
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
        BodyConfig::Multipart { fields } => {
            let mut form = multipart::Form::new();
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                let key = resolve_template(f.key.trim(), vars);
                let value = resolve_template(&f.value, vars);
                if f.is_file {
                    let path = Path::new(&value);
                    let bytes = tokio::fs::read(path).await.map_err(|e| {
                        HttpError::BuildError(format!("Failed to read file '{value}': {e}"))
                    })?;
                    let filename = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("upload.bin")
                        .to_string();
                    let part = multipart::Part::bytes(bytes).file_name(filename);
                    form = form.part(key, part);
                } else {
                    form = form.text(key, value);
                }
            }
            // Let reqwest set Content-Type with multipart boundary.
            header_map.remove(CONTENT_TYPE);
            builder = builder.multipart(form);
        }
        BodyConfig::Binary { path } => {
            let resolved_path = resolve_template(path.trim(), vars);
            if resolved_path.is_empty() {
                return Err(HttpError::BuildError(
                    "Binary body file path is empty".to_string(),
                ));
            }
            let bytes = tokio::fs::read(&resolved_path).await.map_err(|e| {
                HttpError::BuildError(format!("Failed to read file '{resolved_path}': {e}"))
            })?;
            if !header_map.contains_key(CONTENT_TYPE) {
                header_map.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static("application/octet-stream"),
                );
            }
            builder = builder.body(bytes);
        }
        BodyConfig::GraphQl { query, variables } => {
            let q = resolve_template(query, vars);
            let v_raw = resolve_template(variables.trim(), vars);
            let vars_val = if v_raw.is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str::<serde_json::Value>(&v_raw).map_err(|e| {
                    HttpError::BuildError(format!("Invalid GraphQL variables JSON: {e}"))
                })?
            };
            let payload = serde_json::json!({
                "query": q,
                "variables": vars_val,
            })
            .to_string();
            if !header_map.contains_key(CONTENT_TYPE) {
                header_map.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
            }
            builder = builder.body(payload);
        }
    }

    builder = builder.headers(header_map);

    let start = Instant::now();
    let mut response = tokio::select! {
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
    let mut cookies = Vec::new();
    let mut content_type = None;
    for (name, value) in response.headers() {
        let k = name.to_string();
        let v = value.to_str().unwrap_or("<binary>").to_string();
        if k.eq_ignore_ascii_case("content-type") && content_type.is_none() {
            content_type = Some(v.clone());
        }
        if k.eq_ignore_ascii_case("set-cookie") {
            if let Some(cookie) = parse_set_cookie_header(&v) {
                cookies.push(cookie);
            }
        }
        resp_headers.push((k, v));
    }

    let is_stream = content_type
        .as_deref()
        .map(|ct| {
            let l = ct.to_ascii_lowercase();
            l.contains("text/event-stream")
                || l.contains("application/x-ndjson")
                || l.contains("application/ndjson")
        })
        .unwrap_or(false);

    let body_bytes = if is_stream {
        if let Some(tx) = &stream_tx {
            let _ = tx.send(HttpStreamUpdate::Started {
                status: status_code,
                status_text: status_text.clone(),
                headers: resp_headers.clone(),
                cookies: cookies.clone(),
                content_type: content_type.clone(),
            });
        }
        let mut parser = SseParser::default();
        let mut acc = Vec::new();
        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    for (ev, data) in parser.finish() {
                        if let Some(tx) = &stream_tx {
                            let _ = tx.send(HttpStreamUpdate::Event(StreamEvent::incoming(ev, data)));
                        }
                    }
                    break;
                }
                chunk = response.chunk() => match chunk {
                    Ok(Some(bytes)) => {
                        acc.extend_from_slice(&bytes);
                        let text = String::from_utf8_lossy(&bytes);
                        for (ev, data) in parser.push_chunk(&text) {
                            if let Some(tx) = &stream_tx {
                                let _ = tx.send(HttpStreamUpdate::Event(StreamEvent::incoming(ev, data)));
                            }
                        }
                    }
                    Ok(None) => {
                        for (ev, data) in parser.finish() {
                            if let Some(tx) = &stream_tx {
                                let _ = tx.send(HttpStreamUpdate::Event(StreamEvent::incoming(ev, data)));
                            }
                        }
                        break;
                    }
                    Err(e) => {
                        if acc.is_empty() {
                            return Err(HttpError::Network(e.to_string()));
                        }
                        break;
                    }
                }
            }
        }
        acc
    } else {
        tokio::select! {
            _ = cancel.cancelled() => return Err(HttpError::Cancelled),
            res = response.bytes() => res.map_err(|e| HttpError::Network(e.to_string()))?.to_vec(),
        }
    };
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let size_bytes = body_bytes.len();

    Ok(HttpResponse {
        status: status_code,
        status_text,
        headers: resp_headers,
        cookies,
        body_bytes,
        content_type,
        elapsed_ms,
        size_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{KeyValueRow, MultipartField};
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
            assert!(req_text
                .to_ascii_lowercase()
                .contains("authorization: bearer secret-token"));
            assert!(req_text.contains(r#"{"name":"kreq"}"#));

            let body = r#"{"ok":true}"#;
            let resp = format!(
                "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nSet-Cookie: sid=xyz; HttpOnly\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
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
            extract_rules: Vec::new(),
            ..Default::default()
        };

        let resp = send_request(&req, &vars, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(resp.status, 201);
        assert_eq!(resp.cookies.len(), 1);
        assert_eq!(resp.cookies[0].name, "sid");
        assert!(resp.cookies[0].http_only);
        assert_eq!(resp.detected_filename(), "response.json");
        assert!(resp.pretty_body().contains("\"ok\": true"));

        server.await.unwrap();
    }

    #[tokio::test]
    async fn sends_multipart_and_graphql_requests() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            // Request 1: multipart
            let (mut s1, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = s1.read(&mut buf).await.unwrap();
            let r1 = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(r1.to_ascii_lowercase().contains("multipart/form-data"));
            assert!(r1.contains("hello-mp"));
            let resp = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
            s1.write_all(resp.as_bytes()).await.unwrap();

            // Request 2: GraphQL
            let (mut s2, _) = listener.accept().await.unwrap();
            let n2 = s2.read(&mut buf).await.unwrap();
            let r2 = String::from_utf8_lossy(&buf[..n2]).to_string();
            assert!(r2.contains("\"query\":\"query { ping }\""));
            assert!(r2.contains("\"variables\":{\"id\":7}"));
            s2.write_all(resp.as_bytes()).await.unwrap();
        });

        let mp_req = RequestData {
            method: HttpMethod::Post,
            url: format!("http://{addr}/upload"),
            params: vec![],
            headers: vec![],
            auth: AuthConfig::None,
            body: BodyConfig::Multipart {
                fields: vec![MultipartField::text("note", "hello-mp")],
            },
            settings: Default::default(),
            extract_rules: Vec::new(),
            ..Default::default()
        };
        let r1 = send_request(&mp_req, &HashMap::new(), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(r1.status, 200);

        let gql_req = RequestData {
            method: HttpMethod::Post,
            url: format!("http://{addr}/graphql"),
            params: vec![],
            headers: vec![],
            auth: AuthConfig::None,
            body: BodyConfig::GraphQl {
                query: "query { ping }".to_string(),
                variables: r#"{"id":7}"#.to_string(),
            },
            settings: Default::default(),
            extract_rules: Vec::new(),
            ..Default::default()
        };
        let r2 = send_request(&gql_req, &HashMap::new(), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(r2.status, 200);

        server.await.unwrap();
    }

    #[tokio::test]
    async fn streams_sse_and_ndjson_responses_incrementally() {
        use crate::realtime::extract_ai_delta;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            // 1) OpenAI-style SSE
            let (mut s1, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = s1.read(&mut buf).await.unwrap();
            let r1 = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\ndata: [DONE]\n\n";
            s1.write_all(r1.as_bytes()).await.unwrap();
            s1.shutdown().await.unwrap();

            // 2) Ollama-style NDJSON
            let (mut s2, _) = listener.accept().await.unwrap();
            let _ = s2.read(&mut buf).await.unwrap();
            let r2 = "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n{\"message\":{\"content\":\"Xin \"}}\n{\"message\":{\"content\":\"chao\"}}\n";
            s2.write_all(r2.as_bytes()).await.unwrap();
            s2.shutdown().await.unwrap();
        });

        let (tx1, mut rx1) = mpsc::unbounded_channel();
        let req1 = RequestData {
            method: HttpMethod::Post,
            url: format!("http://{addr}/v1/chat/completions"),
            body: BodyConfig::Json {
                content: r#"{"stream":true}"#.to_string(),
            },
            ..Default::default()
        };
        let resp1 = send_request_streaming(
            &req1,
            &HashMap::new(),
            CancellationToken::new(),
            None,
            None,
            Some(tx1),
        )
        .await
        .unwrap();
        assert_eq!(resp1.status, 200);
        let mut saw_started = false;
        let mut out1 = String::new();
        while let Ok(upd) = rx1.try_recv() {
            match upd {
                HttpStreamUpdate::Started { status, .. } => {
                    assert_eq!(status, 200);
                    saw_started = true;
                }
                HttpStreamUpdate::Event(ev) => {
                    if let Some(d) = extract_ai_delta(&ev.payload) {
                        out1.push_str(&d);
                    }
                }
            }
        }
        assert!(saw_started);
        assert_eq!(out1, "Hello");

        let (tx2, mut rx2) = mpsc::unbounded_channel();
        let req2 = RequestData {
            method: HttpMethod::Post,
            url: format!("http://{addr}/api/chat"),
            ..Default::default()
        };
        send_request_streaming(
            &req2,
            &HashMap::new(),
            CancellationToken::new(),
            None,
            None,
            Some(tx2),
        )
        .await
        .unwrap();
        let mut out2 = String::new();
        while let Ok(upd) = rx2.try_recv() {
            if let HttpStreamUpdate::Event(ev) = upd {
                if let Some(d) = extract_ai_delta(&ev.payload) {
                    out2.push_str(&d);
                }
            }
        }
        assert_eq!(out2, "Xin chao");
        server.await.unwrap();
    }
}
