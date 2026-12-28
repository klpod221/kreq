// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RealtimeProtocol {
    WebSocket,
    Sse,
}

impl RealtimeProtocol {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::WebSocket => "ws",
            Self::Sse => "sse",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::WebSocket => "WebSocket",
            Self::Sse => "SSE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamDirection {
    Incoming,
    Outgoing,
    System,
}

impl StreamDirection {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Incoming => "IN",
            Self::Outgoing => "OUT",
            Self::System => "SYS",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamEvent {
    pub timestamp_ms: i64,
    pub direction: StreamDirection,
    pub event_type: Option<String>,
    pub payload: String,
}

impl StreamEvent {
    pub fn system(payload: impl Into<String>) -> Self {
        Self {
            timestamp_ms: Utc::now().timestamp_millis(),
            direction: StreamDirection::System,
            event_type: None,
            payload: payload.into(),
        }
    }

    pub fn outgoing(payload: impl Into<String>) -> Self {
        Self {
            timestamp_ms: Utc::now().timestamp_millis(),
            direction: StreamDirection::Outgoing,
            event_type: None,
            payload: payload.into(),
        }
    }

    pub fn incoming(event_type: Option<String>, payload: impl Into<String>) -> Self {
        Self {
            timestamp_ms: Utc::now().timestamp_millis(),
            direction: StreamDirection::Incoming,
            event_type,
            payload: payload.into(),
        }
    }
}

/// Parses SSE chunks incrementally into `(event_type, data)` tuples separated by blank lines.
#[derive(Default)]
pub struct SseParser {
    buffer: String,
    current_event: Option<String>,
    data_lines: Vec<String>,
}

impl SseParser {
    pub fn push_chunk(&mut self, chunk: &str) -> Vec<(Option<String>, String)> {
        self.buffer.push_str(chunk);
        let mut events = Vec::new();

        while let Some(pos) = self.buffer.find('\n') {
            let mut line = self.buffer.drain(..=pos).collect::<String>();
            if line.ends_with('\n') {
                line.pop();
            }
            if line.ends_with('\r') {
                line.pop();
            }
            self.process_line(&line, &mut events);
        }

        events
    }

    pub fn finish(&mut self) -> Vec<(Option<String>, String)> {
        let mut events = Vec::new();
        if !self.buffer.is_empty() {
            let tail = std::mem::take(&mut self.buffer);
            let line = tail.trim_end_matches('\r');
            self.process_line(line, &mut events);
        }
        self.flush_event(&mut events);
        events
    }

    fn process_line(&mut self, line: &str, out: &mut Vec<(Option<String>, String)>) {
        if line.is_empty() {
            self.flush_event(out);
            return;
        }
        if line.starts_with(':') {
            // Comment / heartbeat
            return;
        }
        if let Some(rest) = line.strip_prefix("event:") {
            let name = rest.trim();
            if !name.is_empty() {
                self.current_event = Some(name.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("data:") {
            let data = rest.strip_prefix(' ').unwrap_or(rest);
            self.data_lines.push(data.to_string());
        } else if self.data_lines.is_empty() && line.trim_start().starts_with('{') {
            // Support NDJSON streaming responses (e.g. Ollama /api/chat, /api/generate).
            out.push((Some("ndjson".to_string()), line.to_string()));
        }
    }

    fn flush_event(&mut self, out: &mut Vec<(Option<String>, String)>) {
        if !self.data_lines.is_empty() {
            let event = self.current_event.take();
            let payload = self.data_lines.join("\n");
            self.data_lines.clear();
            out.push((event, payload));
        } else {
            self.current_event = None;
        }
    }
}

/// Extracts streamed text token deltas from common AI streaming formats:
/// OpenAI Chat Completions, OpenAI Responses API, Anthropic Messages, Gemini `alt=sse`,
/// and Ollama NDJSON (`/api/chat` and `/api/generate`).
pub fn extract_ai_delta(payload: &str) -> Option<String> {
    let trimmed = payload.trim();
    if trimmed.is_empty() || trimmed == "[DONE]" {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;

    // OpenAI Chat Completions: choices[0].delta.content
    if let Some(s) = val
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("delta"))
        .and_then(|d| d.get("content"))
        .and_then(|s| s.as_str())
    {
        return (!s.is_empty()).then(|| s.to_string());
    }
    // OpenAI Responses API: delta (string)
    if let Some(s) = val.get("delta").and_then(|d| d.as_str()) {
        return (!s.is_empty()).then(|| s.to_string());
    }
    // Anthropic Messages: delta.text
    if let Some(s) = val
        .get("delta")
        .and_then(|d| d.get("text"))
        .and_then(|s| s.as_str())
    {
        return (!s.is_empty()).then(|| s.to_string());
    }
    // Gemini alt=sse: candidates[0].content.parts[0].text
    if let Some(s) = val
        .get("candidates")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.get(0))
        .and_then(|p| p.get("text"))
        .and_then(|s| s.as_str())
    {
        return (!s.is_empty()).then(|| s.to_string());
    }
    // Ollama /api/chat: message.content
    if let Some(s) = val
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|s| s.as_str())
    {
        return (!s.is_empty()).then(|| s.to_string());
    }
    // Ollama /api/generate: response
    if let Some(s) = val.get("response").and_then(|s| s.as_str()) {
        return (!s.is_empty()).then(|| s.to_string());
    }

    None
}

pub async fn connect_websocket(
    url: &str,
    headers: &[(String, String)],
    mut outbound_rx: mpsc::UnboundedReceiver<String>,
    inbound_tx: mpsc::UnboundedSender<StreamEvent>,
    cancel: CancellationToken,
) -> Result<(), String> {
    let mut request = url
        .into_client_request()
        .map_err(|e| format!("Invalid WebSocket URL: {e}"))?;

    for (k, v) in headers {
        let k_trim = k.trim();
        let v_trim = v.trim();
        if k_trim.is_empty() || v_trim.is_empty() {
            continue;
        }
        let name = HeaderName::from_str(k_trim)
            .map_err(|e| format!("Invalid header name '{k_trim}': {e}"))?;
        let value = HeaderValue::from_str(v_trim)
            .map_err(|e| format!("Invalid header value for '{k_trim}': {e}"))?;
        request.headers_mut().insert(name, value);
    }

    let (ws_stream, resp) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|e| format!("WebSocket connect failed: {e}"))?;

    let _ = inbound_tx.send(StreamEvent::system(format!(
        "Connected (HTTP {})",
        resp.status().as_u16()
    )));

    let (mut write, mut read) = ws_stream.split();

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = write.send(Message::Close(None)).await;
                let _ = inbound_tx.send(StreamEvent::system("Disconnected"));
                break;
            }
            out = outbound_rx.recv() => {
                match out {
                    Some(msg) => {
                        if let Err(e) = write.send(Message::Text(msg.clone().into())).await {
                            return Err(format!("WebSocket send failed: {e}"));
                        }
                        let _ = inbound_tx.send(StreamEvent::outgoing(msg));
                    }
                    None => {
                        let _ = write.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
            incoming = read.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let _ = inbound_tx.send(StreamEvent::incoming(None, text.to_string()));
                    }
                    Some(Ok(Message::Binary(bin))) => {
                        let _ = inbound_tx.send(StreamEvent::incoming(
                            Some("binary".to_string()),
                            format!("<{} bytes>", bin.len()),
                        ));
                    }
                    Some(Ok(Message::Ping(_))) => {
                        // Tungstenite responds automatically with Pong.
                    }
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(Message::Close(frame))) => {
                        let reason = frame
                            .map(|f| format!("Closed ({}: {})", f.code, f.reason))
                            .unwrap_or_else(|| "Closed by server".to_string());
                        let _ = inbound_tx.send(StreamEvent::system(reason));
                        break;
                    }
                    Some(Ok(Message::Frame(_))) => {}
                    Some(Err(e)) => {
                        return Err(format!("WebSocket read error: {e}"));
                    }
                    None => {
                        let _ = inbound_tx.send(StreamEvent::system("Stream ended"));
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}

pub async fn connect_sse(
    url: &str,
    method: &str,
    body: Option<&str>,
    headers: &[(String, String)],
    inbound_tx: mpsc::UnboundedSender<StreamEvent>,
    cancel: CancellationToken,
) -> Result<(), String> {
    let mut header_map = HeaderMap::new();
    header_map.insert(
        reqwest::header::ACCEPT,
        HeaderValue::from_static("text/event-stream, application/x-ndjson, */*"),
    );
    header_map.insert(
        reqwest::header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );

    let mut has_content_type = false;
    for (k, v) in headers {
        let k_trim = k.trim();
        let v_trim = v.trim();
        if k_trim.is_empty() || v_trim.is_empty() {
            continue;
        }
        if k_trim.eq_ignore_ascii_case("content-type") {
            has_content_type = true;
        }
        let name = HeaderName::from_str(k_trim)
            .map_err(|e| format!("Invalid header name '{k_trim}': {e}"))?;
        let value = HeaderValue::from_str(v_trim)
            .map_err(|e| format!("Invalid header value for '{k_trim}': {e}"))?;
        header_map.insert(name, value);
    }

    let req_method = if method.trim().is_empty() {
        reqwest::Method::GET
    } else {
        reqwest::Method::from_bytes(method.trim().to_ascii_uppercase().as_bytes())
            .map_err(|e| format!("Invalid HTTP method '{method}': {e}"))?
    };

    let client = reqwest::Client::builder()
        .default_headers(header_map)
        .build()
        .map_err(|e| format!("Failed to build SSE client: {e}"))?;

    let mut req_builder = client.request(req_method, url);
    if let Some(b) = body.map(str::trim).filter(|s| !s.is_empty()) {
        if !has_content_type {
            req_builder = req_builder.header(reqwest::header::CONTENT_TYPE, "application/json");
        }
        req_builder = req_builder.body(b.to_string());
    }

    let mut resp = req_builder
        .send()
        .await
        .map_err(|e| format!("SSE connect failed: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("SSE server returned HTTP {}", status.as_u16()));
    }

    let _ = inbound_tx.send(StreamEvent::system(format!(
        "SSE Connected (HTTP {})",
        status.as_u16()
    )));

    let mut parser = SseParser::default();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = inbound_tx.send(StreamEvent::system("Disconnected"));
                break;
            }
            chunk = resp.chunk() => {
                match chunk {
                    Ok(Some(bytes)) => {
                        let text = String::from_utf8_lossy(&bytes);
                        for (ev, data) in parser.push_chunk(&text) {
                            let _ = inbound_tx.send(StreamEvent::incoming(ev, data));
                        }
                    }
                    Ok(None) => {
                        for (ev, data) in parser.finish() {
                            let _ = inbound_tx.send(StreamEvent::incoming(ev, data));
                        }
                        let _ = inbound_tx.send(StreamEvent::system("SSE stream ended"));
                        break;
                    }
                    Err(e) => {
                        return Err(format!("SSE read error: {e}"));
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;

    #[test]
    fn sse_parser_handles_multiline_events() {
        let mut p = SseParser::default();
        let e1 = p.push_chunk(": heartbeat\nevent: update\ndata: line1\n");
        assert!(e1.is_empty());
        let e2 = p.push_chunk("data: line2\n\n");
        assert_eq!(e2.len(), 1);
        assert_eq!(e2[0].0.as_deref(), Some("update"));
        assert_eq!(e2[0].1, "line1\nline2");

        let e3 = p.push_chunk("data: tail");
        assert!(e3.is_empty());
        let e4 = p.finish();
        assert_eq!(e4.len(), 1);
        assert_eq!(e4[0].0, None);
        assert_eq!(e4[0].1, "tail");
    }

    #[tokio::test]
    async fn websocket_echo_round_trip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(sock).await.unwrap();
            if let Some(Ok(Message::Text(t))) = ws.next().await {
                let reply = format!("echo:{t}");
                ws.send(Message::Text(reply.into())).await.unwrap();
            }
            let _ = ws.close(None).await;
        });

        let (out_tx, out_rx) = mpsc::unbounded_channel();
        let (in_tx, mut in_rx) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();

        out_tx.send("hello".to_string()).unwrap();

        let url = format!("ws://{addr}/ws");
        let client_task = tokio::spawn(async move {
            connect_websocket(&url, &[], out_rx, in_tx, cancel).await
        });

        let mut saw_echo = false;
        while let Some(ev) = in_rx.recv().await {
            if ev.direction == StreamDirection::Incoming && ev.payload == "echo:hello" {
                saw_echo = true;
                break;
            }
        }
        assert!(saw_echo);
        drop(out_tx);
        let _ = client_task.await;
        server.abort();
    }

    #[tokio::test]
    async fn sse_stream_receives_events_from_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let resp = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\nevent: ping\ndata: one\n\ndata: two\n\n";
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        });

        let (in_tx, mut in_rx) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();
        let url = format!("http://{addr}/events");
        connect_sse(&url, "GET", None, &[], in_tx, cancel)
            .await
            .unwrap();

        let mut incoming = Vec::new();
        while let Ok(ev) = in_rx.try_recv() {
            if ev.direction == StreamDirection::Incoming {
                incoming.push((ev.event_type, ev.payload));
            }
        }
        assert_eq!(
            incoming,
            vec![
                (Some("ping".to_string()), "one".to_string()),
                (None, "two".to_string()),
            ]
        );
        server.await.unwrap();
    }

    #[test]
    fn extracts_ai_streaming_deltas_across_providers() {
        assert_eq!(extract_ai_delta("[DONE]"), None);
        assert_eq!(extract_ai_delta("plain text"), None);
        assert_eq!(
            extract_ai_delta(r#"{"choices":[{"delta":{"content":"Hel"}}]}"#),
            Some("Hel".to_string())
        );
        assert_eq!(
            extract_ai_delta(r#"{"type":"response.output_text.delta","delta":"lo"}"#),
            Some("lo".to_string())
        );
        assert_eq!(
            extract_ai_delta(r#"{"type":"content_block_delta","delta":{"text":" wor"}}"#),
            Some(" wor".to_string())
        );
        assert_eq!(
            extract_ai_delta(r#"{"candidates":[{"content":{"parts":[{"text":"ld"}]}}]}"#),
            Some("ld".to_string())
        );
        assert_eq!(
            extract_ai_delta(r#"{"message":{"role":"assistant","content":"!"}}"#),
            Some("!".to_string())
        );
        assert_eq!(
            extract_ai_delta(r#"{"response":"?"}"#),
            Some("?".to_string())
        );
    }

    #[tokio::test]
    async fn sse_post_with_json_body_and_ndjson_fallback() {
        use tokio::io::AsyncReadExt;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(req.starts_with("POST /api/chat "));
            assert!(req.to_ascii_lowercase().contains("content-type: application/json"));
            assert!(req.contains("\"stream\":true"));

            let resp = "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n{\"message\":{\"content\":\"Xin \"}}\n{\"message\":{\"content\":\"chao\"}}\n";
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        });

        let (in_tx, mut in_rx) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();
        let url = format!("http://{addr}/api/chat");
        connect_sse(
            &url,
            "POST",
            Some(r#"{"model":"llama3","stream":true}"#),
            &[],
            in_tx,
            cancel,
        )
        .await
        .unwrap();

        let mut assembled = String::new();
        while let Ok(ev) = in_rx.try_recv() {
            if ev.direction == StreamDirection::Incoming {
                if let Some(tok) = extract_ai_delta(&ev.payload) {
                    assembled.push_str(&tok);
                }
            }
        }
        assert_eq!(assembled, "Xin chao");
        server.await.unwrap();
    }
}
