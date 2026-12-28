// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::importers::{ImportError, ImportedBundle};
use crate::models::{AuthConfig, BodyConfig, HttpMethod, KeyValueRow, RequestData};
use serde_json::Value;

pub fn import_insomnia_value(val: &Value) -> Result<ImportedBundle, ImportError> {
    let resources = val
        .get("resources")
        .and_then(Value::as_array)
        .ok_or_else(|| ImportError::ParseError("Missing Insomnia resources array".to_string()))?;

    let mut collection_name = "Insomnia Import".to_string();
    let mut requests = Vec::new();

    for res in resources {
        match res.get("_type").and_then(Value::as_str) {
            Some("workspace") => {
                if let Some(n) = res.get("name").and_then(Value::as_str) {
                    collection_name = n.to_string();
                }
            }
            Some("request") => {
                let name = res
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Request")
                    .to_string();
                let method = res
                    .get("method")
                    .and_then(Value::as_str)
                    .map(HttpMethod::from_str_lossy)
                    .unwrap_or(HttpMethod::Get);
                let url = res
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();

                let headers = res
                    .get("headers")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .map(|h| KeyValueRow {
                                enabled: !h.get("disabled").and_then(Value::as_bool).unwrap_or(false),
                                key: h.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                                value: h.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
                                description: String::new(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                let params = res
                    .get("parameters")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .map(|p| KeyValueRow {
                                enabled: !p.get("disabled").and_then(Value::as_bool).unwrap_or(false),
                                key: p.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                                value: p.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
                                description: String::new(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                let auth = match res
                    .get("authentication")
                    .and_then(|a| a.get("type"))
                    .and_then(Value::as_str)
                {
                    Some("bearer") => AuthConfig::Bearer {
                        token: res["authentication"]["token"]
                            .as_str()
                            .unwrap_or("")
                            .to_string(),
                    },
                    Some("basic") => AuthConfig::Basic {
                        username: res["authentication"]["username"]
                            .as_str()
                            .unwrap_or("")
                            .to_string(),
                        password: res["authentication"]["password"]
                            .as_str()
                            .unwrap_or("")
                            .to_string(),
                    },
                    _ => AuthConfig::None,
                };

                let body = if let Some(body_obj) = res.get("body").and_then(Value::as_object) {
                    let mime = body_obj.get("mimeType").and_then(Value::as_str).unwrap_or("");
                    if mime.contains("json") {
                        BodyConfig::Json {
                            content: body_obj
                                .get("text")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        }
                    } else if let Some(text) = body_obj.get("text").and_then(Value::as_str) {
                        if text.is_empty() {
                            BodyConfig::None
                        } else {
                            BodyConfig::Raw {
                                content: text.to_string(),
                                content_type: mime.to_string(),
                            }
                        }
                    } else {
                        BodyConfig::None
                    }
                } else {
                    BodyConfig::None
                };

                requests.push((
                    name,
                    RequestData {
                        method,
                        url,
                        params,
                        headers,
                        auth,
                        body,
                        settings: Default::default(),
                        extract_rules: Vec::new(),
                        ..Default::default()
                    },
                ));
            }
            _ => {}
        }
    }

    Ok(ImportedBundle {
        collection_name,
        description: String::new(),
        requests,
        suggested_env: None,
    })
}
