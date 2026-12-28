// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lightweight MCP (Model Context Protocol) JSON-RPC 2.0 client supporting both
//! **Streamable HTTP** and **Stdio** transports for testing MCP servers directly in KReq.

use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpTransport {
    StreamableHttp {
        url: String,
        bearer_token: String,
    },
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpServerInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpTool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "inputSchema")]
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpResource {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "mimeType")]
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpPrompt {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Default)]
pub struct McpDiscovery {
    pub server_info: McpServerInfo,
    pub session_id: Option<String>,
    pub tools: Vec<McpTool>,
    pub resources: Vec<McpResource>,
    pub prompts: Vec<McpPrompt>,
}

fn parse_sse_or_json(body: &str) -> Result<Value, String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err("Empty response from MCP server".to_string());
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return serde_json::from_str(trimmed)
            .map_err(|e| format!("Invalid JSON response from MCP server: {e}"));
    }
    // Streamable HTTP may reply as text/event-stream with `data: {...}` lines.
    for line in trimmed.lines().rev() {
        if let Some(data) = line.strip_prefix("data:") {
            let d = data.trim();
            if d.starts_with('{') {
                return serde_json::from_str(d)
                    .map_err(|e| format!("Invalid SSE JSON payload: {e}"));
            }
        }
    }
    Err(format!(
        "Could not parse MCP response (expected JSON or SSE): {}",
        trimmed.chars().take(200).collect::<String>()
    ))
}

async fn http_rpc(
    client: &reqwest::Client,
    url: &str,
    bearer_token: &str,
    session_id: Option<&str>,
    payload: &Value,
) -> Result<(Option<Value>, Option<String>), String> {
    let mut req = client
        .post(url)
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "application/json, text/event-stream");
    if !bearer_token.trim().is_empty() {
        req = req.header(AUTHORIZATION, format!("Bearer {}", bearer_token.trim()));
    }
    if let Some(sid) = session_id {
        req = req.header("Mcp-Session-Id", sid);
    }
    let resp = req
        .json(payload)
        .send()
        .await
        .map_err(|e| format!("MCP HTTP request failed: {e}"))?;

    let status = resp.status();
    let new_sid = resp
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let text = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading MCP HTTP body: {e}"))?;

    if !status.is_success() {
        return Err(format!("MCP server returned HTTP {status}: {text}"));
    }
    if status.as_u16() == 202 || text.trim().is_empty() {
        return Ok((None, new_sid));
    }
    let json = parse_sse_or_json(&text)?;
    if let Some(err) = json.get("error") {
        return Err(format!("MCP error: {err}"));
    }
    Ok((json.get("result").cloned(), new_sid))
}

async fn stdio_session_call(
    command: &str,
    args: &[String],
    env: &[(String, String)],
    messages: &[Value],
) -> Result<Vec<Value>, String> {
    let mut cmd = Command::new(command);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn MCP stdio command '{command}': {e}"))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Failed to open MCP child stdin".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to open MCP child stdout".to_string())?;
    let mut reader = BufReader::new(stdout).lines();

    let mut responses = Vec::new();
    let work = async {
        for msg in messages {
            let line = format!("{}\n", msg);
            stdin
                .write_all(line.as_bytes())
                .await
                .map_err(|e| format!("Failed writing to MCP stdin: {e}"))?;
            stdin
                .flush()
                .await
                .map_err(|e| format!("Failed flushing MCP stdin: {e}"))?;

            // Notifications have no "id" and expect no response.
            if msg.get("id").is_none() {
                continue;
            }
            let target_id = msg.get("id").cloned();
            loop {
                let maybe_line = reader
                    .next_line()
                    .await
                    .map_err(|e| format!("Failed reading MCP stdout: {e}"))?;
                let Some(resp_line) = maybe_line else {
                    return Err("MCP stdio server exited before responding".to_string());
                };
                let trimmed = resp_line.trim();
                if !trimmed.starts_with('{') {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                    if val.get("id") == target_id.as_ref() {
                        if let Some(err) = val.get("error") {
                            return Err(format!("MCP error: {err}"));
                        }
                        responses.push(val.get("result").cloned().unwrap_or(Value::Null));
                        break;
                    }
                }
            }
        }
        Ok(responses)
    };

    let result = tokio::time::timeout(REQUEST_TIMEOUT, work)
        .await
        .map_err(|_| "MCP stdio request timed out".to_string())?;
    let _ = child.kill().await;
    result
}

fn initialize_msg(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "initialize",
        "params": {
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "kreq",
                "version": env!("CARGO_PKG_VERSION")
            }
        }
    })
}

fn initialized_notification() -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    })
}

/// Connects to an MCP server, performs the `initialize` handshake, and discovers
/// its tools, resources, and prompts.
pub async fn mcp_discover(transport: &McpTransport) -> Result<McpDiscovery, String> {
    match transport {
        McpTransport::StreamableHttp { url, bearer_token } => {
            let url = url.trim();
            if url.is_empty() {
                return Err("MCP server URL is empty".to_string());
            }
            let client = reqwest::Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .build()
                .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

            let (init_res, sid) =
                http_rpc(&client, url, bearer_token, None, &initialize_msg(1)).await?;
            let server_info = parse_server_info(init_res.as_ref());

            let _ = http_rpc(
                &client,
                url,
                bearer_token,
                sid.as_deref(),
                &initialized_notification(),
            )
            .await;

            let tools = http_rpc(
                &client,
                url,
                bearer_token,
                sid.as_deref(),
                &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
            )
            .await
            .ok()
            .and_then(|(v, _)| v)
            .map(parse_tools)
            .unwrap_or_default();

            let resources = http_rpc(
                &client,
                url,
                bearer_token,
                sid.as_deref(),
                &json!({"jsonrpc": "2.0", "id": 3, "method": "resources/list", "params": {}}),
            )
            .await
            .ok()
            .and_then(|(v, _)| v)
            .map(parse_resources)
            .unwrap_or_default();

            let prompts = http_rpc(
                &client,
                url,
                bearer_token,
                sid.as_deref(),
                &json!({"jsonrpc": "2.0", "id": 4, "method": "prompts/list", "params": {}}),
            )
            .await
            .ok()
            .and_then(|(v, _)| v)
            .map(parse_prompts)
            .unwrap_or_default();

            Ok(McpDiscovery {
                server_info,
                session_id: sid,
                tools,
                resources,
                prompts,
            })
        }
        McpTransport::Stdio { command, args, env } => {
            if command.trim().is_empty() {
                return Err("MCP stdio command is empty".to_string());
            }
            let msgs = vec![
                initialize_msg(1),
                initialized_notification(),
                json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
            ];
            let mut res = stdio_session_call(command.trim(), args, env, &msgs).await?;
            let server_info = res.first().map(|v| parse_server_info(Some(v))).unwrap_or_default();
            let tools = if res.len() >= 2 {
                parse_tools(res.remove(1))
            } else {
                Vec::new()
            };
            Ok(McpDiscovery {
                server_info,
                session_id: None,
                tools,
                resources: Vec::new(),
                prompts: Vec::new(),
            })
        }
    }
}

/// Calls a named tool on an MCP server with JSON `arguments`.
pub async fn mcp_call_tool(
    transport: &McpTransport,
    session_id: Option<&str>,
    tool_name: &str,
    arguments: Value,
) -> Result<Value, String> {
    let call_msg = json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": {
            "name": tool_name,
            "arguments": arguments
        }
    });

    match transport {
        McpTransport::StreamableHttp { url, bearer_token } => {
            let client = reqwest::Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .build()
                .map_err(|e| format!("Failed to build HTTP client: {e}"))?;
            let (res, _) = http_rpc(&client, url.trim(), bearer_token, session_id, &call_msg).await?;
            Ok(res.unwrap_or(Value::Null))
        }
        McpTransport::Stdio { command, args, env } => {
            let msgs = vec![initialize_msg(1), initialized_notification(), call_msg];
            let mut res = stdio_session_call(command.trim(), args, env, &msgs).await?;
            Ok(res.pop().unwrap_or(Value::Null))
        }
    }
}

fn parse_server_info(val: Option<&Value>) -> McpServerInfo {
    let Some(info) = val.and_then(|v| v.get("serverInfo")) else {
        return McpServerInfo::default();
    };
    McpServerInfo {
        name: info
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("MCP Server")
            .to_string(),
        version: info
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    }
}

fn parse_tools(val: Value) -> Vec<McpTool> {
    val.get("tools")
        .and_then(|t| serde_json::from_value::<Vec<McpTool>>(t.clone()).ok())
        .unwrap_or_default()
}

fn parse_resources(val: Value) -> Vec<McpResource> {
    val.get("resources")
        .and_then(|t| serde_json::from_value::<Vec<McpResource>>(t.clone()).ok())
        .unwrap_or_default()
}

fn parse_prompts(val: Value) -> Vec<McpPrompt> {
    val.get("prompts")
        .and_then(|t| serde_json::from_value::<Vec<McpPrompt>>(t.clone()).ok())
        .unwrap_or_default()
}

/// Unwraps MCP `content[].text` items for readable display. If there is a single text item
/// containing valid JSON, it is pretty-printed as `result.json`.
pub fn format_mcp_tool_result(val: &Value) -> (String, &'static str) {
    let texts: Vec<&str> = val
        .get("content")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("text").and_then(Value::as_str))
                .collect()
        })
        .unwrap_or_default();

    if texts.len() == 1 {
        let single = texts[0];
        if let Ok(inner) = serde_json::from_str::<Value>(single) {
            let pretty =
                serde_json::to_string_pretty(&inner).unwrap_or_else(|_| single.to_string());
            return (pretty, "result.json");
        }
        return (single.to_string(), "result.txt");
    }
    if !texts.is_empty() {
        return (texts.join("\n\n"), "result.txt");
    }
    let pretty = serde_json::to_string_pretty(val).unwrap_or_else(|_| val.to_string());
    (pretty, "result.json")
}

/// Generates a skeleton JSON arguments object from an MCP tool's JSON Schema `inputSchema`.
pub fn sample_args_from_schema(schema: &Value) -> String {
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return "{}".to_string();
    };
    if props.is_empty() {
        return "{}".to_string();
    }
    let mut map = serde_json::Map::new();
    for (k, prop) in props {
        let val = if let Some(def) = prop.get("default") {
            def.clone()
        } else if let Some(first_enum) = prop
            .get("enum")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
        {
            first_enum.clone()
        } else {
            match prop.get("type").and_then(Value::as_str) {
                Some("integer") | Some("number") => json!(0),
                Some("boolean") => json!(false),
                Some("array") => json!([]),
                Some("object") => json!({}),
                _ => json!(""),
            }
        };
        map.insert(k.clone(), val);
    }
    serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn parses_plain_json_and_sse_payloads() {
        let j = parse_sse_or_json(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#).unwrap();
        assert_eq!(j["result"]["ok"], true);

        let sse = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"ok\":42}}\n\n";
        let s = parse_sse_or_json(sse).unwrap();
        assert_eq!(s["result"]["ok"], 42);
    }

    #[tokio::test]
    async fn discovers_and_calls_tool_on_mock_http_mcp_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            loop {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();

                let body = if req.contains("\"method\":\"initialize\"") {
                    r#"{"jsonrpc":"2.0","id":1,"result":{"serverInfo":{"name":"mock-mcp","version":"1.0.0"}}}"#
                } else if req.contains("\"method\":\"notifications/initialized\"") {
                    let resp = "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    sock.write_all(resp.as_bytes()).await.unwrap();
                    continue;
                } else if req.contains("\"method\":\"tools/list\"") {
                    r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"echo","description":"Echoes text","inputSchema":{"type":"object"}}]}}"#
                } else if req.contains("\"method\":\"tools/call\"") {
                    r#"{"jsonrpc":"2.0","id":10,"result":{"content":[{"type":"text","text":"pong"}]}}"#
                } else {
                    r#"{"jsonrpc":"2.0","id":3,"result":{}}"#
                };

                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nMcp-Session-Id: sess-1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let transport = McpTransport::StreamableHttp {
            url: format!("http://{addr}/mcp"),
            bearer_token: String::new(),
        };
        let disc = mcp_discover(&transport).await.unwrap();
        assert_eq!(disc.server_info.name, "mock-mcp");
        assert_eq!(disc.session_id.as_deref(), Some("sess-1"));
        assert_eq!(disc.tools.len(), 1);
        assert_eq!(disc.tools[0].name, "echo");

        let out = mcp_call_tool(
            &transport,
            disc.session_id.as_deref(),
            "echo",
            json!({"text": "ping"}),
        )
        .await
        .unwrap();
        assert_eq!(out["content"][0]["text"], "pong");

        server.abort();
    }

    #[test]
    fn formats_mcp_tool_result_unwrapping_embedded_json() {
        let wrapped = json!({
            "content": [
                { "type": "text", "text": "{\"terminals\":[{\"id\":\"t1\"}]}" }
            ],
            "isError": false
        });
        let (text, lang) = format_mcp_tool_result(&wrapped);
        assert_eq!(lang, "result.json");
        assert!(text.contains("\"terminals\""));
        assert!(text.contains('\n'));
        assert!(!text.contains("\\\""));

        let plain = json!({
            "content": [
                { "type": "text", "text": "hello world" }
            ]
        });
        let (ptext, plang) = format_mcp_tool_result(&plain);
        assert_eq!(plang, "result.txt");
        assert_eq!(ptext, "hello world");
    }

    #[test]
    fn generates_sample_args_from_input_schema() {
        let schema = json!({
            "type": "object",
            "properties": {
                "terminalId": { "type": "string" },
                "cols": { "type": "integer", "default": 120 },
                "force": { "type": "boolean" },
                "mode": { "type": "string", "enum": ["fast", "safe"] },
                "tags": { "type": "array" },
                "meta": { "type": "object" }
            }
        });
        let sample = sample_args_from_schema(&schema);
        let parsed: Value = serde_json::from_str(&sample).unwrap();
        assert_eq!(parsed["terminalId"], "");
        assert_eq!(parsed["cols"], 120);
        assert_eq!(parsed["force"], false);
        assert_eq!(parsed["mode"], "fast");
        assert_eq!(parsed["tags"], json!([]));
        assert_eq!(parsed["meta"], json!({}));
    }
}
