// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::importers::{ImportError, ImportedBundle};
use crate::models::{Collection, RequestData, SavedRequest};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize)]
struct KReqExportFormat {
    kreq_version: String,
    collection: ExportCollection,
    requests: Vec<ExportRequest>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ExportCollection {
    name: String,
    #[serde(default)]
    description: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ExportRequest {
    name: String,
    request: RequestData,
}

pub fn export_kreq_json(col: &Collection, reqs: &[SavedRequest]) -> String {
    let payload = KReqExportFormat {
        kreq_version: "1".to_string(),
        collection: ExportCollection {
            name: col.name.clone(),
            description: col.description.clone(),
        },
        requests: reqs
            .iter()
            .map(|r| ExportRequest {
                name: r.name.clone(),
                request: r.request.clone(),
            })
            .collect(),
    };
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

pub fn import_kreq_value(val: &Value) -> Result<ImportedBundle, ImportError> {
    let parsed: KReqExportFormat = serde_json::from_value(val.clone())
        .map_err(|e| ImportError::ParseError(format!("Invalid KReq export JSON: {e}")))?;
    Ok(ImportedBundle {
        collection_name: parsed.collection.name,
        description: parsed.collection.description,
        requests: parsed
            .requests
            .into_iter()
            .map(|r| (r.name, r.request))
            .collect(),
        suggested_env: None,
    })
}
