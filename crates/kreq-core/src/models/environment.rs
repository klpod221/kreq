// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::KeyValueRow;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    pub id: String,
    pub name: String,
    pub variables: Vec<KeyValueRow>,
    pub is_active: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Environment {
    pub fn to_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for row in &self.variables {
            if row.enabled {
                let k = row.key.trim();
                if !k.is_empty() {
                    map.insert(k.to_string(), row.value.clone());
                }
            }
        }
        map
    }
}
