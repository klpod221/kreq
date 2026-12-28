// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RequestProtocol {
    #[default]
    Http,
    WebSocket,
    Mcp,
}

impl RequestProtocol {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::WebSocket => "ws",
            Self::Mcp => "mcp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    #[default]
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl HttpMethod {
    pub const ALL: &'static [HttpMethod] = &[
        Self::Get,
        Self::Post,
        Self::Put,
        Self::Patch,
        Self::Delete,
        Self::Head,
        Self::Options,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "POST" => Self::Post,
            "PUT" => Self::Put,
            "PATCH" => Self::Patch,
            "DELETE" => Self::Delete,
            "HEAD" => Self::Head,
            "OPTIONS" => Self::Options,
            _ => Self::Get,
        }
    }

    pub fn badge_color_hex(&self, is_light: bool) -> u32 {
        if is_light {
            match self {
                Self::Get => 0x15803d,
                Self::Post => 0x0891b2,
                Self::Put => 0xb45309,
                Self::Patch => 0x7e22ce,
                Self::Delete => 0xbe123c,
                Self::Head => 0x0284c7,
                Self::Options => 0x475569,
            }
        } else {
            match self {
                Self::Get => 0x4ade80,
                Self::Post => 0x22d3ee,
                Self::Put => 0xfbbf24,
                Self::Patch => 0xc084fc,
                Self::Delete => 0xfb7185,
                Self::Head => 0x38bdf8,
                Self::Options => 0x94a3b8,
            }
        }
    }
}

impl fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValueRow {
    pub enabled: bool,
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub description: String,
}

impl Default for KeyValueRow {
    fn default() -> Self {
        Self {
            enabled: true,
            key: String::new(),
            value: String::new(),
            description: String::new(),
        }
    }
}

impl KeyValueRow {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            value: value.into(),
            description: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ApiKeyLocation {
    #[default]
    Header,
    Query,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuthConfig {
    #[default]
    None,
    Inherit,
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
    ApiKey {
        key: String,
        value: String,
        location: ApiKeyLocation,
    },
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultipartField {
    pub enabled: bool,
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub is_file: bool,
}

impl MultipartField {
    pub fn text(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            value: value.into(),
            is_file: false,
        }
    }

    pub fn file(key: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            value: path.into(),
            is_file: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BodyKind {
    #[default]
    None,
    Json,
    Raw,
    FormUrlEncoded,
    Multipart,
    Binary,
    GraphQl,
}

impl BodyKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Json => "json",
            Self::Raw => "raw",
            Self::FormUrlEncoded => "form_urlencoded",
            Self::Multipart => "multipart",
            Self::Binary => "binary",
            Self::GraphQl => "graphql",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "json" => Self::Json,
            "raw" => Self::Raw,
            "form_urlencoded" => Self::FormUrlEncoded,
            "multipart" => Self::Multipart,
            "binary" => Self::Binary,
            "graphql" => Self::GraphQl,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BodyConfig {
    #[default]
    None,
    Json {
        content: String,
    },
    Raw {
        content: String,
        content_type: String,
    },
    FormUrlEncoded {
        fields: Vec<KeyValueRow>,
    },
    Multipart {
        fields: Vec<MultipartField>,
    },
    Binary {
        path: String,
    },
    GraphQl {
        query: String,
        #[serde(default)]
        variables: String,
    },
}

impl BodyConfig {
    pub fn kind(&self) -> BodyKind {
        match self {
            Self::None => BodyKind::None,
            Self::Json { .. } => BodyKind::Json,
            Self::Raw { .. } => BodyKind::Raw,
            Self::FormUrlEncoded { .. } => BodyKind::FormUrlEncoded,
            Self::Multipart { .. } => BodyKind::Multipart,
            Self::Binary { .. } => BodyKind::Binary,
            Self::GraphQl { .. } => BodyKind::GraphQl,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestSettings {
    pub timeout_ms: u64,
    pub follow_redirects: bool,
    pub verify_ssl: bool,
    #[serde(default = "default_true")]
    pub use_cookie_jar: bool,
    #[serde(default)]
    pub proxy_url: Option<String>,
}

impl Default for RequestSettings {
    fn default() -> Self {
        Self {
            timeout_ms: 30_000,
            follow_redirects: true,
            verify_ssl: true,
            use_cookie_jar: true,
            proxy_url: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractRule {
    pub enabled: bool,
    pub json_path: String,
    pub target_var: String,
}

impl ExtractRule {
    pub fn new(json_path: impl Into<String>, target_var: impl Into<String>) -> Self {
        Self {
            enabled: true,
            json_path: json_path.into(),
            target_var: target_var.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestData {
    #[serde(default)]
    pub protocol: RequestProtocol,
    pub method: HttpMethod,
    pub url: String,
    #[serde(default)]
    pub params: Vec<KeyValueRow>,
    #[serde(default)]
    pub headers: Vec<KeyValueRow>,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub body: BodyConfig,
    #[serde(default)]
    pub settings: RequestSettings,
    #[serde(default)]
    pub extract_rules: Vec<ExtractRule>,
    #[serde(default)]
    pub mcp_stdio: bool,
    #[serde(default)]
    pub mcp_args: String,
}

impl RequestData {
    pub fn badge_label(&self) -> &'static str {
        match self.protocol {
            RequestProtocol::WebSocket => "WS",
            RequestProtocol::Mcp => "MCP",
            RequestProtocol::Http => self.method.as_str(),
        }
    }

    pub fn badge_color_hex(&self, is_light: bool) -> u32 {
        match self.protocol {
            RequestProtocol::WebSocket => {
                if is_light {
                    0x7c3aed
                } else {
                    0xa78bfa
                }
            }
            RequestProtocol::Mcp => {
                if is_light {
                    0x0d9488
                } else {
                    0x2dd4bf
                }
            }
            RequestProtocol::Http => self.method.badge_color_hex(is_light),
        }
    }
}

impl Default for RequestData {
    fn default() -> Self {
        Self {
            protocol: RequestProtocol::Http,
            method: HttpMethod::Get,
            url: String::new(),
            params: Vec::new(),
            headers: vec![KeyValueRow {
                enabled: true,
                key: "Accept".to_string(),
                value: "*/*".to_string(),
                description: String::new(),
            }],
            auth: AuthConfig::None,
            body: BodyConfig::None,
            settings: RequestSettings::default(),
            extract_rules: Vec::new(),
            mcp_stdio: false,
            mcp_args: String::new(),
        }
    }
}
