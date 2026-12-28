// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::importers::{ImportError, ImportedBundle};
use crate::models::{ApiKeyLocation, AuthConfig, BodyConfig, HttpMethod, KeyValueRow, RequestData};
use crate::variables::parse_query_params;
use serde_json::Value;

fn walk_items(items: &[Value], prefix: &str, out: &mut Vec<(String, RequestData)>) {
    for item in items {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Request")
            .to_string();
        let full_name = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix} / {name}")
        };

        if let Some(children) = item.get("item").and_then(Value::as_array) {
            walk_items(children, &full_name, out);
            continue;
        }

        let Some(req) = item.get("request").and_then(Value::as_object) else {
            continue;
        };

        let method = req
            .get("method")
            .and_then(Value::as_str)
            .map(HttpMethod::from_str_lossy)
            .unwrap_or(HttpMethod::Get);

        let url = match req.get("url") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Object(obj)) => obj
                .get("raw")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            _ => String::new(),
        };

        let mut params = parse_query_params(&url);
        if params.is_empty() {
            if let Some(q_arr) = req
                .get("url")
                .and_then(|u| u.get("query"))
                .and_then(Value::as_array)
            {
                for q in q_arr {
                    let k = q.get("key").and_then(Value::as_str).unwrap_or("");
                    let v = q.get("value").and_then(Value::as_str).unwrap_or("");
                    let disabled = q.get("disabled").and_then(Value::as_bool).unwrap_or(false);
                    if !k.is_empty() {
                        params.push(KeyValueRow {
                            enabled: !disabled,
                            key: k.to_string(),
                            value: v.to_string(),
                            description: q
                                .get("description")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        });
                    }
                }
            }
        }

        let mut headers = Vec::new();
        if let Some(h_arr) = req.get("header").and_then(Value::as_array) {
            for h in h_arr {
                let k = h.get("key").and_then(Value::as_str).unwrap_or("");
                let v = h.get("value").and_then(Value::as_str).unwrap_or("");
                let disabled = h.get("disabled").and_then(Value::as_bool).unwrap_or(false);
                if !k.is_empty() {
                    headers.push(KeyValueRow {
                        enabled: !disabled,
                        key: k.to_string(),
                        value: v.to_string(),
                        description: h
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
        }

        let auth = parse_postman_auth(req.get("auth"));
        let body = parse_postman_body(req.get("body"));

        out.push((
            full_name,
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
}

fn kv_from_postman_array(arr: &[Value], key_name: &str) -> Option<String> {
    arr.iter()
        .find(|e| e.get("key").and_then(Value::as_str) == Some(key_name))
        .and_then(|e| e.get("value"))
        .and_then(Value::as_str)
        .map(String::from)
}

fn parse_postman_auth(auth_val: Option<&Value>) -> AuthConfig {
    let Some(obj) = auth_val.and_then(Value::as_object) else {
        return AuthConfig::None;
    };
    match obj.get("type").and_then(Value::as_str) {
        Some("bearer") => {
            let token = obj
                .get("bearer")
                .and_then(Value::as_array)
                .and_then(|a| kv_from_postman_array(a, "token"))
                .unwrap_or_default();
            AuthConfig::Bearer { token }
        }
        Some("basic") => {
            let arr = obj.get("basic").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            AuthConfig::Basic {
                username: kv_from_postman_array(arr, "username").unwrap_or_default(),
                password: kv_from_postman_array(arr, "password").unwrap_or_default(),
            }
        }
        Some("apikey") => {
            let arr = obj.get("apikey").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            let loc = match kv_from_postman_array(arr, "in").as_deref() {
                Some("query") => ApiKeyLocation::Query,
                _ => ApiKeyLocation::Header,
            };
            AuthConfig::ApiKey {
                key: kv_from_postman_array(arr, "key").unwrap_or_default(),
                value: kv_from_postman_array(arr, "value").unwrap_or_default(),
                location: loc,
            }
        }
        _ => AuthConfig::None,
    }
}

fn parse_postman_body(body_val: Option<&Value>) -> BodyConfig {
    let Some(obj) = body_val.and_then(Value::as_object) else {
        return BodyConfig::None;
    };
    match obj.get("mode").and_then(Value::as_str) {
        Some("raw") => {
            let raw = obj.get("raw").and_then(Value::as_str).unwrap_or("").to_string();
            let lang = obj
                .get("options")
                .and_then(|o| o.get("raw"))
                .and_then(|r| r.get("language"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if lang == "json" || raw.trim_start().starts_with('{') || raw.trim_start().starts_with('[') {
                BodyConfig::Json { content: raw }
            } else {
                BodyConfig::Raw {
                    content: raw,
                    content_type: "text/plain".to_string(),
                }
            }
        }
        Some("urlencoded") => {
            let fields = obj
                .get("urlencoded")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|f| KeyValueRow {
                            enabled: !f.get("disabled").and_then(Value::as_bool).unwrap_or(false),
                            key: f.get("key").and_then(Value::as_str).unwrap_or("").to_string(),
                            value: f.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
                            description: f
                                .get("description")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            BodyConfig::FormUrlEncoded { fields }
        }
        _ => BodyConfig::None,
    }
}

pub fn import_postman_value(val: &Value) -> Result<ImportedBundle, ImportError> {
    let info = val.get("info").and_then(Value::as_object);
    let name = info
        .and_then(|i| i.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("Postman Collection")
        .to_string();
    let description = info
        .and_then(|i| i.get("description"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let mut requests = Vec::new();
    if let Some(items) = val.get("item").and_then(Value::as_array) {
        walk_items(items, "", &mut requests);
    }

    Ok(ImportedBundle {
        collection_name: name,
        description,
        requests,
        suggested_env: None,
    })
}
