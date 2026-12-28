// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::ExtractRule;
use serde_json::Value;

/// Extracts a scalar/JSON value from `root` using a lightweight JSONPath expression.
///
/// Supported syntax:
/// - Optional leading `$.` or `$`
/// - Dot-separated keys: `data.user.token`
/// - Bracket or dot array indices: `items[0].id`, `items.0.id`, `$[0].name`
pub fn extract_json_path(root: &Value, path: &str) -> Option<String> {
    let mut expr = path.trim();
    if expr.is_empty() {
        return None;
    }
    if let Some(rest) = expr.strip_prefix("$.") {
        expr = rest;
    } else if let Some(rest) = expr.strip_prefix('$') {
        expr = rest;
    }

    let mut current = root;
    let mut segment = String::new();
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '.' => {
                if !segment.is_empty() {
                    current = step(current, &segment)?;
                    segment.clear();
                }
                i += 1;
            }
            '[' => {
                if !segment.is_empty() {
                    current = step(current, &segment)?;
                    segment.clear();
                }
                i += 1;
                let mut idx_buf = String::new();
                while i < chars.len() && chars[i] != ']' {
                    idx_buf.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return None;
                }
                i += 1; // skip ']'
                let key = idx_buf.trim().trim_matches('"').trim_matches('\'');
                if key.is_empty() {
                    return None;
                }
                current = step(current, key)?;
            }
            ch => {
                segment.push(ch);
                i += 1;
            }
        }
    }

    if !segment.is_empty() {
        current = step(current, &segment)?;
    }

    Some(match current {
        Value::String(s) => s.clone(),
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    })
}

fn step<'a>(current: &'a Value, token: &str) -> Option<&'a Value> {
    match current {
        Value::Object(map) => map.get(token),
        Value::Array(arr) => token.parse::<usize>().ok().and_then(|idx| arr.get(idx)),
        _ => None,
    }
}

/// Evaluates all enabled `ExtractRule`s against a JSON response body,
/// returning `(target_var, extracted_value)` pairs.
pub fn run_extract_rules(body_bytes: &[u8], rules: &[ExtractRule]) -> Vec<(String, String)> {
    if rules.is_empty() {
        return Vec::new();
    }
    let Ok(json) = serde_json::from_slice::<Value>(body_bytes) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let var = rule.target_var.trim().trim_matches(|c| c == '{' || c == '}');
        if var.is_empty() || rule.json_path.trim().is_empty() {
            continue;
        }
        if let Some(val) = extract_json_path(&json, &rule.json_path) {
            out.push((var.to_string(), val));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_nested_object_and_array_paths() {
        let doc = json!({
            "data": {
                "token": "jwt-123",
                "user": { "id": 42, "active": true },
                "items": [{ "name": "alpha" }, { "name": "beta" }]
            }
        });
        assert_eq!(
            extract_json_path(&doc, "$.data.token").as_deref(),
            Some("jwt-123")
        );
        assert_eq!(
            extract_json_path(&doc, "data.user.id").as_deref(),
            Some("42")
        );
        assert_eq!(
            extract_json_path(&doc, "$.data.user.active").as_deref(),
            Some("true")
        );
        assert_eq!(
            extract_json_path(&doc, "$.data.items[1].name").as_deref(),
            Some("beta")
        );
        assert_eq!(
            extract_json_path(&doc, "$.data.items.0.name").as_deref(),
            Some("alpha")
        );
        assert!(extract_json_path(&doc, "$.data.missing").is_none());
        assert!(extract_json_path(&doc, "$.data.items[9].name").is_none());
    }

    #[test]
    fn runs_enabled_extract_rules_only() {
        let body = br#"{"data":{"access_token":"tok_abc","expires":3600}}"#;
        let rules = vec![
            ExtractRule::new("$.data.access_token", "token"),
            ExtractRule {
                enabled: false,
                json_path: "$.data.expires".to_string(),
                target_var: "expires".to_string(),
            },
            ExtractRule::new("$.data.nope", "missing"),
        ];
        let got = run_extract_rules(body, &rules);
        assert_eq!(got, vec![("token".to_string(), "tok_abc".to_string())]);
    }
}
