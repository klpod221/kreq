// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::{AuthConfig, KeyValueRow, RequestData};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub default_auth: AuthConfig,
    #[serde(default)]
    pub default_headers: Vec<KeyValueRow>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRequest {
    pub id: String,
    pub collection_id: String,
    #[serde(default)]
    pub folder_path: String,
    pub name: String,
    pub request: RequestData,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Resolves a request's effective auth and headers by applying its parent collection's
/// `default_auth` (when `req.auth == AuthConfig::Inherit`) and merging `default_headers`
/// (request headers override collection headers with the same case-insensitive key).
pub fn resolve_effective_request(
    req: &RequestData,
    parent_collection: Option<&Collection>,
) -> RequestData {
    let mut effective = req.clone();
    let Some(col) = parent_collection else {
        if matches!(effective.auth, AuthConfig::Inherit) {
            effective.auth = AuthConfig::None;
        }
        return effective;
    };

    if matches!(effective.auth, AuthConfig::Inherit) {
        effective.auth = match &col.default_auth {
            AuthConfig::Inherit => AuthConfig::None,
            other => other.clone(),
        };
    }

    if !col.default_headers.is_empty() {
        let mut merged: Vec<KeyValueRow> = col
            .default_headers
            .iter()
            .filter(|h| h.enabled && !h.key.trim().is_empty())
            .cloned()
            .collect();
        for req_h in &req.headers {
            let key_lower = req_h.key.trim().to_ascii_lowercase();
            if let Some(existing) = merged
                .iter_mut()
                .find(|h| h.key.trim().to_ascii_lowercase() == key_lower)
            {
                *existing = req_h.clone();
            } else {
                merged.push(req_h.clone());
            }
        }
        effective.headers = merged;
    }

    effective
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_inherited_auth_and_merges_headers() {
        let col = Collection {
            id: "c1".into(),
            name: "API".into(),
            description: String::new(),
            default_auth: AuthConfig::Bearer {
                token: "col-tok".into(),
            },
            default_headers: vec![
                KeyValueRow::new("X-App", "kreq"),
                KeyValueRow::new("X-Env", "col"),
            ],
            created_at: 0,
            updated_at: 0,
        };
        let req = RequestData {
            auth: AuthConfig::Inherit,
            headers: vec![KeyValueRow::new("x-env", "override")],
            ..Default::default()
        };
        let eff = resolve_effective_request(&req, Some(&col));
        assert_eq!(
            eff.auth,
            AuthConfig::Bearer {
                token: "col-tok".into()
            }
        );
        assert_eq!(eff.headers.len(), 2);
        assert_eq!(eff.headers[0].key, "X-App");
        assert_eq!(eff.headers[1].value, "override");
    }
}
