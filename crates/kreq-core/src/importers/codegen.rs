// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::importers::curl::generate_curl;
use crate::models::{ApiKeyLocation, AuthConfig, BodyConfig, RequestData};
use crate::variables::resolve_template;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeGenLang {
    Curl,
    FetchJs,
    RustReqwest,
    PythonRequests,
}

impl CodeGenLang {
    pub const ALL: &'static [CodeGenLang] = &[
        Self::Curl,
        Self::FetchJs,
        Self::RustReqwest,
        Self::PythonRequests,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Curl => "cURL",
            Self::FetchJs => "Fetch (JS)",
            Self::RustReqwest => "Rust (reqwest)",
            Self::PythonRequests => "Python (requests)",
        }
    }

    pub fn filename(&self) -> &'static str {
        match self {
            Self::Curl => "snippet.sh",
            Self::FetchJs => "snippet.js",
            Self::RustReqwest => "snippet.rs",
            Self::PythonRequests => "snippet.py",
        }
    }
}

pub fn generate_snippet(
    lang: CodeGenLang,
    req: &RequestData,
    vars: &HashMap<String, String>,
) -> String {
    match lang {
        CodeGenLang::Curl => generate_curl(req, vars),
        CodeGenLang::FetchJs => gen_fetch_js(req, vars),
        CodeGenLang::RustReqwest => gen_rust_reqwest(req, vars),
        CodeGenLang::PythonRequests => gen_python_requests(req, vars),
    }
}

fn collect_headers(req: &RequestData, vars: &HashMap<String, String>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for h in &req.headers {
        if h.enabled && !h.key.trim().is_empty() {
            out.push((
                resolve_template(h.key.trim(), vars),
                resolve_template(&h.value, vars),
            ));
        }
    }
    match &req.auth {
        AuthConfig::Bearer { token } => {
            let t = resolve_template(token.trim(), vars);
            if !t.is_empty() {
                out.push(("Authorization".to_string(), format!("Bearer {t}")));
            }
        }
        AuthConfig::ApiKey {
            key,
            value,
            location: ApiKeyLocation::Header,
        } => {
            let k = resolve_template(key.trim(), vars);
            if !k.is_empty() {
                out.push((k, resolve_template(value, vars)));
            }
        }
        _ => {}
    }
    out
}

fn gen_fetch_js(req: &RequestData, vars: &HashMap<String, String>) -> String {
    let url = resolve_template(&req.url, vars);
    let headers = collect_headers(req, vars);
    let mut s = format!("const response = await fetch({url:?}, {{\n  method: {:?},\n", req.method.as_str());
    if !headers.is_empty() {
        s.push_str("  headers: {\n");
        for (k, v) in headers {
            s.push_str(&format!("    {k:?}: {v:?},\n"));
        }
        s.push_str("  },\n");
    }
    match &req.body {
        BodyConfig::Json { content } => {
            let b = resolve_template(content, vars);
            s.push_str(&format!("  body: JSON.stringify({b}),\n"));
        }
        BodyConfig::Raw { content, .. } => {
            let b = resolve_template(content, vars);
            s.push_str(&format!("  body: {b:?},\n"));
        }
        BodyConfig::FormUrlEncoded { fields } => {
            s.push_str("  body: new URLSearchParams({\n");
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                s.push_str(&format!(
                    "    {:?}: {:?},\n",
                    resolve_template(f.key.trim(), vars),
                    resolve_template(&f.value, vars)
                ));
            }
            s.push_str("  }),\n");
        }
        BodyConfig::Multipart { fields } => {
            s.push_str("  // FormData:\n");
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                let k = resolve_template(f.key.trim(), vars);
                let v = resolve_template(&f.value, vars);
                let tag = if f.is_file { "file" } else { "text" };
                s.push_str(&format!("  //   [{tag}] {k} = {v}\n"));
            }
        }
        BodyConfig::Binary { path } => {
            let p = resolve_template(path.trim(), vars);
            s.push_str(&format!("  // binary body from file: {p}\n"));
        }
        BodyConfig::GraphQl { query, variables } => {
            let q = resolve_template(query, vars);
            let v_raw = resolve_template(variables.trim(), vars);
            let v_val = if v_raw.is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str(&v_raw).unwrap_or_else(|_| serde_json::json!({}))
            };
            let payload = serde_json::json!({ "query": q, "variables": v_val }).to_string();
            s.push_str(&format!("  body: JSON.stringify({payload}),\n"));
        }
        BodyConfig::None => {}
    }
    s.push_str("});\n\nconst data = await response.text();\nconsole.log(response.status, data);");
    s
}

fn gen_rust_reqwest(req: &RequestData, vars: &HashMap<String, String>) -> String {
    let url = resolve_template(&req.url, vars);
    let method = req.method.as_str().to_lowercase();
    let mut s = format!(
        "let client = reqwest::Client::new();\nlet response = client\n    .{method}({url:?})\n"
    );
    for (k, v) in collect_headers(req, vars) {
        s.push_str(&format!("    .header({k:?}, {v:?})\n"));
    }
    match &req.body {
        BodyConfig::Json { content } => {
            let b = resolve_template(content, vars);
            s.push_str(&format!("    .header(\"Content-Type\", \"application/json\")\n    .body({b:?})\n"));
        }
        BodyConfig::Raw {
            content,
            content_type,
        } => {
            let b = resolve_template(content, vars);
            let ct = resolve_template(content_type, vars);
            if !ct.is_empty() {
                s.push_str(&format!("    .header(\"Content-Type\", {ct:?})\n"));
            }
            s.push_str(&format!("    .body({b:?})\n"));
        }
        BodyConfig::FormUrlEncoded { fields } => {
            s.push_str("    .form(&[\n");
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                s.push_str(&format!(
                    "        ({:?}, {:?}),\n",
                    resolve_template(f.key.trim(), vars),
                    resolve_template(&f.value, vars)
                ));
            }
            s.push_str("    ])\n");
        }
        BodyConfig::Multipart { fields } => {
            s.push_str("    .multipart(\n        reqwest::multipart::Form::new()\n");
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                let k = resolve_template(f.key.trim(), vars);
                let v = resolve_template(&f.value, vars);
                if f.is_file {
                    s.push_str(&format!("            .file({k:?}, {v:?}).await?\n"));
                } else {
                    s.push_str(&format!("            .text({k:?}, {v:?})\n"));
                }
            }
            s.push_str("    )\n");
        }
        BodyConfig::Binary { path } => {
            let p = resolve_template(path.trim(), vars);
            s.push_str(&format!("    .body(tokio::fs::read({p:?}).await?)\n"));
        }
        BodyConfig::GraphQl { query, variables } => {
            let q = resolve_template(query, vars);
            let v_raw = resolve_template(variables.trim(), vars);
            let v_val = if v_raw.is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str(&v_raw).unwrap_or_else(|_| serde_json::json!({}))
            };
            let payload = serde_json::json!({ "query": q, "variables": v_val }).to_string();
            s.push_str(&format!("    .header(\"Content-Type\", \"application/json\")\n    .body({payload:?})\n"));
        }
        BodyConfig::None => {}
    }
    s.push_str("    .send()\n    .await?;\n\nprintln!(\"{}\", response.text().await?);");
    s
}

fn gen_python_requests(req: &RequestData, vars: &HashMap<String, String>) -> String {
    let url = resolve_template(&req.url, vars);
    let method = req.method.as_str().to_lowercase();
    let mut s = "import requests\n\n".to_string();
    let headers = collect_headers(req, vars);
    s.push_str(&format!("response = requests.{method}(\n    {url:?},\n"));
    if !headers.is_empty() {
        s.push_str("    headers={\n");
        for (k, v) in headers {
            s.push_str(&format!("        {k:?}: {v:?},\n"));
        }
        s.push_str("    },\n");
    }
    match &req.body {
        BodyConfig::Json { content } => {
            let b = resolve_template(content, vars);
            s.push_str(&format!("    data={b:?},\n"));
        }
        BodyConfig::Raw { content, .. } => {
            let b = resolve_template(content, vars);
            s.push_str(&format!("    data={b:?},\n"));
        }
        BodyConfig::FormUrlEncoded { fields } => {
            s.push_str("    data={\n");
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                s.push_str(&format!(
                    "        {:?}: {:?},\n",
                    resolve_template(f.key.trim(), vars),
                    resolve_template(&f.value, vars)
                ));
            }
            s.push_str("    },\n");
        }
        BodyConfig::Multipart { fields } => {
            s.push_str("    # multipart fields:\n");
            for f in fields.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                let k = resolve_template(f.key.trim(), vars);
                let v = resolve_template(&f.value, vars);
                let tag = if f.is_file { "file" } else { "text" };
                s.push_str(&format!("    #   [{tag}] {k} = {v}\n"));
            }
        }
        BodyConfig::Binary { path } => {
            let p = resolve_template(path.trim(), vars);
            s.push_str(&format!("    data=open({p:?}, \"rb\"),\n"));
        }
        BodyConfig::GraphQl { query, variables } => {
            let q = resolve_template(query, vars);
            let v_raw = resolve_template(variables.trim(), vars);
            let v_val = if v_raw.is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str(&v_raw).unwrap_or_else(|_| serde_json::json!({}))
            };
            let payload = serde_json::json!({ "query": q, "variables": v_val }).to_string();
            s.push_str(&format!("    headers={{\"Content-Type\": \"application/json\"}},\n    data={payload:?},\n"));
        }
        BodyConfig::None => {}
    }
    s.push_str(")\n\nprint(response.status_code, response.text)");
    s
}
