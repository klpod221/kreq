// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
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
