// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseCookie {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
    pub path: Option<String>,
    pub http_only: bool,
    pub secure: bool,
}

/// Parses an HTTP `Set-Cookie` header value into a structured `ResponseCookie`.
pub fn parse_set_cookie_header(raw: &str) -> Option<ResponseCookie> {
    let mut parts = raw.split(';');
    let name_val = parts.next()?.trim();
    let (name, value) = name_val.split_once('=')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }

    let mut cookie = ResponseCookie {
        name: name.to_string(),
        value: value.trim().to_string(),
        domain: None,
        path: None,
        http_only: false,
        secure: false,
    };

    for attr in parts {
        let attr = attr.trim();
        if attr.eq_ignore_ascii_case("httponly") {
            cookie.http_only = true;
        } else if attr.eq_ignore_ascii_case("secure") {
            cookie.secure = true;
        } else if let Some((k, v)) = attr.split_once('=') {
            let k_lower = k.trim().to_ascii_lowercase();
            let v_trim = v.trim();
            if k_lower == "domain" && !v_trim.is_empty() {
                cookie.domain = Some(v_trim.to_string());
            } else if k_lower == "path" && !v_trim.is_empty() {
                cookie.path = Some(v_trim.to_string());
            }
        }
    }

    Some(cookie)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub cookies: Vec<ResponseCookie>,
    pub body_bytes: Vec<u8>,
    pub content_type: Option<String>,
    pub elapsed_ms: u64,
    pub size_bytes: usize,
}

impl HttpResponse {
    pub fn body_text_lossy(&self) -> String {
        String::from_utf8_lossy(&self.body_bytes).into_owned()
    }

    pub fn pretty_body(&self) -> String {
        let raw = self.body_text_lossy();
        let trimmed = raw.trim();
        if (trimmed.starts_with('{') || trimmed.starts_with('['))
            || self
                .content_type
                .as_deref()
                .is_some_and(|ct| ct.to_ascii_lowercase().contains("json"))
        {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
                if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                    return pretty;
                }
            }
        }
        raw
    }

    pub fn detected_filename(&self) -> &'static str {
        if let Some(ct) = self.content_type.as_deref() {
            let lower = ct.to_ascii_lowercase();
            if lower.contains("json") {
                return "response.json";
            }
            if lower.contains("xml") || lower.contains("svg") {
                return "response.xml";
            }
            if lower.contains("html") {
                return "response.html";
            }
            if lower.contains("css") {
                return "response.css";
            }
            if lower.contains("javascript") {
                return "response.js";
            }
            if lower.contains("yaml") {
                return "response.yaml";
            }
            if lower.contains("png") {
                return "response.png";
            }
            if lower.contains("jpeg") || lower.contains("jpg") {
                return "response.jpg";
            }
            if lower.contains("pdf") {
                return "response.pdf";
            }
        }

        let text = self.body_text_lossy();
        let trimmed = text.trim_start();
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            "response.json"
        } else if trimmed.starts_with("<?xml") {
            "response.xml"
        } else if trimmed.starts_with("<!DOCTYPE html")
            || trimmed.starts_with("<!doctype html")
            || trimmed.starts_with("<html")
        {
            "response.html"
        } else {
            "response.txt"
        }
    }

    pub fn format_size(&self) -> String {
        let b = self.size_bytes;
        if b < 1024 {
            format!("{b} B")
        } else if b < 1024 * 1024 {
            format!("{:.1} KB", b as f64 / 1024.0)
        } else {
            format!("{:.2} MB", b as f64 / (1024.0 * 1024.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_set_cookie_with_attributes() {
        let c = parse_set_cookie_header(
            "session_id=abc123; Domain=.example.com; Path=/; HttpOnly; Secure; SameSite=Lax",
        )
        .unwrap();
        assert_eq!(c.name, "session_id");
        assert_eq!(c.value, "abc123");
        assert_eq!(c.domain.as_deref(), Some(".example.com"));
        assert_eq!(c.path.as_deref(), Some("/"));
        assert!(c.http_only);
        assert!(c.secure);
    }

    #[test]
    fn rejects_invalid_set_cookie() {
        assert!(parse_set_cookie_header("").is_none());
        assert!(parse_set_cookie_header("=noname").is_none());
        assert!(parse_set_cookie_header("noequals").is_none());
    }
}
