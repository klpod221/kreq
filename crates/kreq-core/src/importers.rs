// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod codegen;
pub mod curl;
pub mod insomnia;
pub mod native;
pub mod openapi;
pub mod postman;

pub use codegen::{generate_snippet, CodeGenLang};
pub use curl::{generate_curl, parse_curl};
pub use native::export_kreq_json;

use crate::models::{KeyValueRow, RequestData};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("Input is empty")]
    EmptyInput,
    #[error("Unsupported API format: {0}")]
    UnsupportedFormat(String),
    #[error("Failed to parse input: {0}")]
    ParseError(String),
    #[error("Failed to fetch URL: {0}")]
    NetworkError(String),
}

#[derive(Debug, Clone)]
pub struct ImportedBundle {
    pub collection_name: String,
    pub description: String,
    pub requests: Vec<(String, RequestData)>,
    pub suggested_env: Option<(String, Vec<KeyValueRow>)>,
}

#[derive(Debug, Clone)]
pub enum ImportOutput {
    SingleRequest { name: String, request: RequestData },
    Collection(ImportedBundle),
}

/// Automatically detects and imports cURL, OpenAPI 3.x (JSON/YAML), Swagger 2.0 (JSON/YAML),
/// Postman Collection v2.1, Insomnia v4 export, or KReq native JSON.
pub fn import_auto(input: &str) -> Result<ImportOutput, ImportError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ImportError::EmptyInput);
    }

    if trimmed
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("curl ") || p.eq_ignore_ascii_case("curl\t") || p.eq_ignore_ascii_case("curl\n"))
    {
        let req = curl::parse_curl(trimmed)?;
        let name = derive_request_name(&req.url);
        return Ok(ImportOutput::SingleRequest { name, request: req });
    }

    let val: Value = if trimmed.starts_with('{') || trimmed.starts_with('[') {
        serde_json::from_str(trimmed).map_err(|e| ImportError::ParseError(e.to_string()))?
    } else {
        serde_yaml_ng::from_str(trimmed).map_err(|e| ImportError::ParseError(e.to_string()))?
    };

    if val.get("openapi").is_some() || val.get("swagger").is_some() {
        return Ok(ImportOutput::Collection(openapi::import_openapi_value(&val)?));
    }

    if val
        .get("info")
        .and_then(|i| i.get("schema"))
        .and_then(Value::as_str)
        .is_some_and(|s| s.contains("getpostman.com") || s.contains("postman.com"))
        || (val.get("info").is_some() && val.get("item").and_then(Value::as_array).is_some())
    {
        return Ok(ImportOutput::Collection(postman::import_postman_value(&val)?));
    }

    if val.get("_type").and_then(Value::as_str) == Some("export")
        && val.get("resources").and_then(Value::as_array).is_some()
    {
        return Ok(ImportOutput::Collection(insomnia::import_insomnia_value(&val)?));
    }

    if val.get("kreq_version").is_some()
        || (val.get("collection").is_some() && val.get("requests").is_some())
    {
        return Ok(ImportOutput::Collection(native::import_kreq_value(&val)?));
    }

    Err(ImportError::UnsupportedFormat(
        "Expected cURL, OpenAPI 3.x (JSON/YAML), Swagger 2.0, Postman v2.1, Insomnia v4, or KReq JSON".to_string(),
    ))
}

/// Downloads an API specification from `url` and runs [`import_auto`] on its body.
pub async fn fetch_and_import_url(url: &str) -> Result<ImportOutput, ImportError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(ImportError::EmptyInput);
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| ImportError::NetworkError(e.to_string()))?;
    let resp = client
        .get(trimmed)
        .send()
        .await
        .map_err(|e| ImportError::NetworkError(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(ImportError::NetworkError(format!(
            "HTTP {} while fetching {trimmed}",
            resp.status()
        )));
    }
    let text = resp
        .text()
        .await
        .map_err(|e| ImportError::NetworkError(e.to_string()))?;
    import_auto(&text)
}

fn derive_request_name(url: &str) -> String {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or(trimmed);
    let short = without_scheme.split('?').next().unwrap_or(without_scheme);
    if short.is_empty() {
        "Imported Request".to_string()
    } else if short.chars().count() > 36 {
        let s: String = short.chars().take(35).collect();
        format!("{s}…")
    } else {
        short.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BodyConfig, HttpMethod};
    use std::collections::HashMap;

    #[test]
    fn imports_curl_command() {
        let cmd = r#"curl -X POST 'https://api.example.com/v1/users?role=admin' \
  -H 'Content-Type: application/json' \
  -H 'Authorization: Bearer tok123' \
  -d '{"name":"Alice"}'"#;
        let out = import_auto(cmd).unwrap();
        let ImportOutput::SingleRequest { request, .. } = out else {
            panic!("expected SingleRequest");
        };
        assert_eq!(request.method, HttpMethod::Post);
        assert_eq!(request.params.len(), 1);
        assert_eq!(request.params[0].key, "role");
        assert!(matches!(request.body, BodyConfig::Json { .. }));

        let regenerated = generate_curl(&request, &HashMap::new());
        assert!(regenerated.contains("POST"));
        assert!(regenerated.contains("Alice"));
    }

    #[test]
    fn imports_openapi3_json_and_yaml() {
        let json = r##"{
            "openapi": "3.0.3",
            "info": { "title": "Pet API", "version": "1.0" },
            "servers": [{ "url": "https://pets.example.com/v1" }],
            "components": {
                "schemas": {
                    "Pet": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "example": "Milo" },
                            "age": { "type": "integer" }
                        }
                    }
                }
            },
            "paths": {
                "/pets": {
                    "post": {
                        "summary": "Create pet",
                        "requestBody": {
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/Pet" }
                                }
                            }
                        }
                    }
                }
            }
        }"##;
        let ImportOutput::Collection(bundle) = import_auto(json).unwrap() else {
            panic!("expected Collection");
        };
        assert_eq!(bundle.collection_name, "Pet API");
        assert_eq!(bundle.requests.len(), 1);
        assert_eq!(bundle.requests[0].0, "Create pet");
        assert_eq!(bundle.requests[0].1.url, "{{base_url}}/pets");
        assert!(bundle.suggested_env.is_some());
        if let BodyConfig::Json { content } = &bundle.requests[0].1.body {
            assert!(content.contains("Milo"));
        } else {
            panic!("expected JSON body");
        }

        let yaml = r#"
openapi: "3.0.1"
info:
  title: YAML API
paths:
  /ping:
    get:
      summary: Ping
"#;
        let ImportOutput::Collection(yaml_bundle) = import_auto(yaml).unwrap() else {
            panic!("expected Collection");
        };
        assert_eq!(yaml_bundle.collection_name, "YAML API");
        assert_eq!(yaml_bundle.requests.len(), 1);
    }

    #[test]
    fn imports_swagger2_postman_insomnia_and_native() {
        let swagger = r#"{
            "swagger": "2.0",
            "info": { "title": "Legacy" },
            "host": "api.legacy.dev",
            "basePath": "/v2",
            "schemes": ["https"],
            "paths": { "/health": { "get": { "operationId": "healthCheck" } } }
        }"#;
        assert!(matches!(import_auto(swagger).unwrap(), ImportOutput::Collection(_)));

        let postman = r#"{
            "info": {
                "name": "Demo PM",
                "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
            },
            "item": [{
                "name": "Users",
                "item": [{
                    "name": "List",
                    "request": { "method": "GET", "url": "https://example.com/users" }
                }]
            }]
        }"#;
        let ImportOutput::Collection(pm) = import_auto(postman).unwrap() else {
            panic!("expected Collection");
        };
        assert_eq!(pm.requests[0].0, "Users / List");

        let insomnia = r#"{
            "_type": "export",
            "resources": [
                { "_id": "wrk_1", "_type": "workspace", "name": "Insomnia WS" },
                { "_id": "req_1", "_type": "request", "name": "Get Me", "method": "GET", "url": "https://example.com/me" }
            ]
        }"#;
        let ImportOutput::Collection(ins) = import_auto(insomnia).unwrap() else {
            panic!("expected Collection");
        };
        assert_eq!(ins.collection_name, "Insomnia WS");
        assert_eq!(ins.requests.len(), 1);

        let req = RequestData::default();
        for lang in CodeGenLang::ALL {
            let code = generate_snippet(*lang, &req, &HashMap::new());
            assert!(!code.is_empty());
        }
    }
}
