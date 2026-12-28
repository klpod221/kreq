// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::importers::{ImportError, ImportedBundle};
use crate::models::{BodyConfig, HttpMethod, KeyValueRow, RequestData};
use serde_json::{Map, Value};

const METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

fn resolve_ref<'a>(root: &'a Value, reference: &str) -> Option<&'a Value> {
    let pointer = reference.strip_prefix('#')?;
    root.pointer(pointer)
}

fn synth_schema_value(root: &Value, schema: &Value, depth: u8) -> Value {
    if depth > 4 {
        return Value::Object(Map::new());
    }
    if let Some(ref_str) = schema.get("$ref").and_then(Value::as_str) {
        if let Some(target) = resolve_ref(root, ref_str) {
            return synth_schema_value(root, target, depth + 1);
        }
    }
    if let Some(example) = schema.get("example") {
        return example.clone();
    }
    if let Some(default) = schema.get("default") {
        return default.clone();
    }
    if let Some(enum_arr) = schema.get("enum").and_then(Value::as_array) {
        if let Some(first) = enum_arr.first() {
            return first.clone();
        }
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("object") => {
            let mut map = Map::new();
            if let Some(props) = schema.get("properties").and_then(Value::as_object) {
                for (k, v) in props {
                    map.insert(k.clone(), synth_schema_value(root, v, depth + 1));
                }
            }
            Value::Object(map)
        }
        Some("array") => {
            if let Some(items) = schema.get("items") {
                Value::Array(vec![synth_schema_value(root, items, depth + 1)])
            } else {
                Value::Array(Vec::new())
            }
        }
        Some("integer") | Some("number") => Value::Number(0.into()),
        Some("boolean") => Value::Bool(false),
        Some("string") => Value::String(String::new()),
        _ => {
            if let Some(props) = schema.get("properties").and_then(Value::as_object) {
                let mut map = Map::new();
                for (k, v) in props {
                    map.insert(k.clone(), synth_schema_value(root, v, depth + 1));
                }
                Value::Object(map)
            } else {
                Value::String(String::new())
            }
        }
    }
}

pub fn import_openapi_value(root: &Value) -> Result<ImportedBundle, ImportError> {
    let info = root.get("info").and_then(Value::as_object);
    let title = info
        .and_then(|i| i.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Imported OpenAPI")
        .to_string();
    let description = info
        .and_then(|i| i.get("description"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    // Extract base URL (OpenAPI 3.x servers[0] or Swagger 2.0 schemes/host/basePath)
    let base_url: Option<String> = if let Some(servers) = root.get("servers").and_then(Value::as_array) {
        servers
            .first()
            .and_then(|s| s.get("url"))
            .and_then(Value::as_str)
            .map(|s| s.trim_end_matches('/').to_string())
    } else if let Some(host) = root.get("host").and_then(Value::as_str) {
        let scheme = root
            .get("schemes")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .unwrap_or("https");
        let base_path = root
            .get("basePath")
            .and_then(Value::as_str)
            .unwrap_or("");
        Some(format!("{scheme}://{host}{}", base_path.trim_end_matches('/')))
    } else {
        None
    };

    let suggested_env = base_url.as_ref().map(|bu| {
        (
            format!("{title} Env"),
            vec![KeyValueRow::new("base_url", bu.clone())],
        )
    });

    let mut requests = Vec::new();
    let Some(paths) = root.get("paths").and_then(Value::as_object) else {
        return Ok(ImportedBundle {
            collection_name: title,
            description,
            requests,
            suggested_env,
        });
    };

    for (path, path_item) in paths {
        let Some(path_obj) = path_item.as_object() else {
            continue;
        };
        let path_params = path_obj
            .get("parameters")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        for method_key in METHODS {
            let Some(op) = path_obj.get(*method_key).and_then(Value::as_object) else {
                continue;
            };
            let method = HttpMethod::from_str_lossy(method_key);
            let name = op
                .get("summary")
                .or_else(|| op.get("operationId"))
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("{} {}", method.as_str(), path));

            let full_url = if base_url.is_some() {
                format!("{{{{base_url}}}}{path}")
            } else {
                path.clone()
            };

            let mut params = Vec::new();
            let mut headers = Vec::new();
            let mut combined_params = path_params.clone();
            if let Some(op_params) = op.get("parameters").and_then(Value::as_array) {
                combined_params.extend(op_params.iter().cloned());
            }

            let mut body = BodyConfig::None;
            for p in &combined_params {
                let p_resolved = p
                    .get("$ref")
                    .and_then(Value::as_str)
                    .and_then(|r| resolve_ref(root, r))
                    .unwrap_or(p);
                let pname = p_resolved.get("name").and_then(Value::as_str).unwrap_or("");
                let pin = p_resolved.get("in").and_then(Value::as_str).unwrap_or("");
                let pdesc = p_resolved
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let required = p_resolved.get("required").and_then(Value::as_bool).unwrap_or(false);
                match pin {
                    "query" if !pname.is_empty() => {
                        params.push(KeyValueRow {
                            enabled: required,
                            key: pname.to_string(),
                            value: String::new(),
                            description: pdesc.to_string(),
                        });
                    }
                    "header" if !pname.is_empty() => {
                        headers.push(KeyValueRow {
                            enabled: required,
                            key: pname.to_string(),
                            value: String::new(),
                            description: pdesc.to_string(),
                        });
                    }
                    "body" => {
                        if let Some(schema) = p_resolved.get("schema") {
                            let sample = synth_schema_value(root, schema, 0);
                            if let Ok(pretty) = serde_json::to_string_pretty(&sample) {
                                body = BodyConfig::Json { content: pretty };
                            }
                        }
                    }
                    _ => {}
                }
            }

            // OpenAPI 3.x requestBody
            if let Some(json_media) = op
                .get("requestBody")
                .and_then(|rb| rb.get("content"))
                .and_then(|c| c.get("application/json"))
            {
                let sample = if let Some(ex) = json_media.get("example") {
                    ex.clone()
                } else if let Some(schema) = json_media.get("schema") {
                    synth_schema_value(root, schema, 0)
                } else {
                    Value::Object(Map::new())
                };
                if let Ok(pretty) = serde_json::to_string_pretty(&sample) {
                    body = BodyConfig::Json { content: pretty };
                }
                if !headers
                    .iter()
                    .any(|h| h.key.eq_ignore_ascii_case("content-type"))
                {
                    headers.push(KeyValueRow::new("Content-Type", "application/json"));
                }
            }

            requests.push((
                name,
                RequestData {
                    method,
                    url: full_url,
                    params,
                    headers,
                    auth: Default::default(),
                    body,
                    settings: Default::default(),
                    extract_rules: Vec::new(),
                    ..Default::default()
                },
            ));
        }
    }

    Ok(ImportedBundle {
        collection_name: title,
        description,
        requests,
        suggested_env,
    })
}
