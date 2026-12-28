// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal};
use crate::ui::{CodeEditor, ControlSize, KeyValueEntry, KeyValueTable, TextInput, TextInputAction, ToastKind};
use chrono::Utc;
use gpui::{App, AppContext, Context, Entity, Global};
use kreq_core::extract::run_extract_rules;
use kreq_core::http::send_request_with_options;
use kreq_core::models::{
    resolve_effective_request, AuthConfig, BodyConfig, BodyKind, ExtractRule, HistoryEntry,
    HttpMethod, HttpResponse, KeyValueRow, MultipartField, RequestData, SavedRequest,
};
use kreq_core::variables::{apply_query_params, parse_query_params};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestSubTab {
    Params,
    Headers,
    Auth,
    Body,
    Extract,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseSubTab {
    Body,
    Headers,
    Cookies,
}

#[derive(Clone)]
pub struct WorkspaceStoreHandle(pub Entity<WorkspaceStore>);
impl Global for WorkspaceStoreHandle {}

pub fn workspace_store(cx: &App) -> Entity<WorkspaceStore> {
    cx.global::<WorkspaceStoreHandle>().0.clone()
}

fn to_kv_entries(rows: &[KeyValueRow]) -> Vec<KeyValueEntry> {
    rows.iter()
        .map(|r| KeyValueEntry {
            enabled: r.enabled,
            key: r.key.clone(),
            value: r.value.clone(),
            description: r.description.clone(),
        })
        .collect()
}

fn from_kv_entries(entries: Vec<KeyValueEntry>) -> Vec<KeyValueRow> {
    entries
        .into_iter()
        .map(|e| KeyValueRow {
            enabled: e.enabled,
            key: e.key,
            value: e.value,
            description: e.description,
        })
        .collect()
}

fn derive_tab_name(url: &str, fallback: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let short = without_scheme.split('?').next().unwrap_or(without_scheme);
    if short.chars().count() > 26 {
        let truncated: String = short.chars().take(25).collect();
        format!("{truncated}…")
    } else {
        short.to_string()
    }
}

pub struct RequestTabState {
    pub id: String,
    pub saved_request_id: Option<String>,
    pub name: String,
    pub dirty: bool,
    pub request: RequestData,
    pub loading: bool,
    pub cancel_token: Option<CancellationToken>,
    pub response: Option<HttpResponse>,
    pub error: Option<String>,
    pub active_req_tab: RequestSubTab,
    pub active_res_tab: ResponseSubTab,
    pub pretty_response: bool,
}

pub struct WorkspaceStore {
    pub tabs: Vec<RequestTabState>,
    pub active_tab_id: String,
    // Persistent editor entities bound to the currently active tab
    pub url_input: Entity<TextInput>,
    pub params_table: Entity<KeyValueTable>,
    pub headers_table: Entity<KeyValueTable>,
    pub body_form_table: Entity<KeyValueTable>,
    pub body_editor: Entity<CodeEditor>,
    pub graphql_vars_editor: Entity<CodeEditor>,
    pub response_editor: Entity<CodeEditor>,
    pub bearer_input: Entity<TextInput>,
    pub basic_user_input: Entity<TextInput>,
    pub basic_pass_input: Entity<TextInput>,
    pub api_key_name_input: Entity<TextInput>,
    pub api_key_value_input: Entity<TextInput>,
    pub raw_ct_input: Entity<TextInput>,
    pub binary_path_input: Entity<TextInput>,
    pub req_timeout_input: Entity<TextInput>,
    pub req_proxy_input: Entity<TextInput>,
    pub extract_path_input: Entity<TextInput>,
    pub extract_var_input: Entity<TextInput>,
    pub resp_search_input: Entity<TextInput>,
    pub resp_search_open: bool,
    syncing: bool,
}

impl WorkspaceStore {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let initial_req = RequestData {
            method: HttpMethod::Get,
            url: "https://httpbin.org/get".to_string(),
            ..Default::default()
        };
        let tab_id = Uuid::new_v4().to_string();
        let initial_tab = RequestTabState {
            id: tab_id.clone(),
            saved_request_id: None,
            name: "Untitled Request".to_string(),
            dirty: false,
            request: initial_req.clone(),
            loading: false,
            cancel_token: None,
            response: None,
            error: None,
            active_req_tab: RequestSubTab::Params,
            active_res_tab: ResponseSubTab::Body,
            pretty_response: true,
        };

        let ws_url = cx.entity().clone();
        let url_input = cx.new(|cx| {
            let mut input = TextInput::new("https://api.example.com/v1/resource", cx)
                .with_on_event(move |action, _window, cx| match action {
                    TextInputAction::Changed => {
                        ws_url.update(cx, |this, cx| this.on_url_changed(cx));
                    }
                    TextInputAction::Submit(_) => {
                        ws_url.update(cx, |this, cx| this.send_active_request(cx));
                    }
                    _ => {}
                });
            input.set_value(initial_req.url.clone(), cx);
            input
        });

        let ws_params = cx.entity().clone();
        let params_table = cx.new(|cx| {
            KeyValueTable::new(to_kv_entries(&initial_req.params), cx)
                .with_placeholders("Param", "Value", "Description")
                .with_on_change(move |_window, cx| {
                    ws_params.update(cx, |this, cx| this.on_params_changed(cx));
                })
        });

        let ws_headers = cx.entity().clone();
        let headers_table = cx.new(|cx| {
            KeyValueTable::new(to_kv_entries(&initial_req.headers), cx)
                .with_placeholders("Header", "Value", "Description")
                .with_on_change(move |_window, cx| {
                    ws_headers.update(cx, |this, cx| this.on_headers_changed(cx));
                })
        });

        let ws_form = cx.entity().clone();
        let body_form_table = cx.new(|cx| {
            KeyValueTable::new(Vec::new(), cx)
                .with_placeholders("Field", "Value", "Description")
                .with_on_change(move |_window, cx| {
                    ws_form.update(cx, |this, cx| this.on_body_form_changed(cx));
                })
        });

        let body_editor = cx.new(|cx| CodeEditor::new("", "body.json", cx));
        let graphql_vars_editor = cx.new(|cx| CodeEditor::new("{}", "vars.json", cx));
        let response_editor = cx.new(|cx| CodeEditor::new("", "response.json", cx).read_only(true));

        let ws_b = cx.entity().clone();
        let bearer_input = cx.new(|cx| {
            TextInput::new("Bearer token (supports {{var}})", cx)
                .password(true)
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Changed) {
                        ws_b.update(cx, |this, cx| this.on_auth_fields_changed(cx));
                    }
                })
        });

        let ws_u = cx.entity().clone();
        let basic_user_input = cx.new(|cx| {
            TextInput::new("Username", cx).with_on_event(move |action, _, cx| {
                if matches!(action, TextInputAction::Changed) {
                    ws_u.update(cx, |this, cx| this.on_auth_fields_changed(cx));
                }
            })
        });

        let ws_p = cx.entity().clone();
        let basic_pass_input = cx.new(|cx| {
            TextInput::new("Password", cx)
                .password(true)
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Changed) {
                        ws_p.update(cx, |this, cx| this.on_auth_fields_changed(cx));
                    }
                })
        });

        let ws_ak = cx.entity().clone();
        let api_key_name_input = cx.new(|cx| {
            TextInput::new("X-API-Key", cx).with_on_event(move |action, _, cx| {
                if matches!(action, TextInputAction::Changed) {
                    ws_ak.update(cx, |this, cx| this.on_auth_fields_changed(cx));
                }
            })
        });

        let ws_av = cx.entity().clone();
        let api_key_value_input = cx.new(|cx| {
            TextInput::new("API key value", cx)
                .password(true)
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Changed) {
                        ws_av.update(cx, |this, cx| this.on_auth_fields_changed(cx));
                    }
                })
        });

        let raw_ct_input = cx.new(|cx| {
            let mut input = TextInput::new("text/plain", cx);
            input.set_value("text/plain", cx);
            input
        });

        let ws_bp = cx.entity().clone();
        let binary_path_input = cx.new(|cx| {
            TextInput::new("/path/to/file.bin", cx).with_on_event(move |action, _, cx| {
                if matches!(action, TextInputAction::Changed) {
                    ws_bp.update(cx, |this, cx| this.on_binary_path_changed(cx));
                }
            })
        });

        let ws_to = cx.entity().clone();
        let req_timeout_input = cx.new(|cx| {
            let mut input = TextInput::new("30000", cx).with_on_event(move |action, _, cx| {
                if matches!(action, TextInputAction::Changed) {
                    ws_to.update(cx, |this, cx| this.on_req_settings_inputs_changed(cx));
                }
            });
            input.set_value("30000", cx);
            input
        });

        let ws_px = cx.entity().clone();
        let req_proxy_input = cx.new(|cx| {
            TextInput::new("Optional override (e.g. http://127.0.0.1:8080)", cx).with_on_event(
                move |action, _, cx| {
                    if matches!(action, TextInputAction::Changed) {
                        ws_px.update(cx, |this, cx| this.on_req_settings_inputs_changed(cx));
                    }
                },
            )
        });

        let extract_path_input = cx.new(|cx| TextInput::new("$.data.token", cx).size(ControlSize::Sm));
        let extract_var_input = cx.new(|cx| TextInput::new("token", cx).size(ControlSize::Sm));

        let ws_rs = cx.entity().clone();
        let resp_search_input = cx.new(|cx| {
            TextInput::new("Search response...", cx).with_on_event(move |action, _, cx| {
                if matches!(action, TextInputAction::Changed) {
                    ws_rs.update(cx, |_, cx| cx.notify());
                } else if matches!(action, TextInputAction::Escape) {
                    ws_rs.update(cx, |this, cx| {
                        this.resp_search_open = false;
                        cx.notify();
                    });
                }
            })
        });

        Self {
            tabs: vec![initial_tab],
            active_tab_id: tab_id,
            url_input,
            params_table,
            headers_table,
            body_form_table,
            body_editor,
            graphql_vars_editor,
            response_editor,
            bearer_input,
            basic_user_input,
            basic_pass_input,
            api_key_name_input,
            api_key_value_input,
            raw_ct_input,
            binary_path_input,
            req_timeout_input,
            req_proxy_input,
            extract_path_input,
            extract_var_input,
            resp_search_input,
            resp_search_open: false,
            syncing: false,
        }
    }

    pub fn active_tab(&self) -> Option<&RequestTabState> {
        self.tabs.iter().find(|t| t.id == self.active_tab_id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut RequestTabState> {
        let id = self.active_tab_id.clone();
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// Flushes the persistent editor entities back into the active tab's `RequestData`.
    pub fn flush_active_editors(&mut self, cx: &App) {
        let url = self.url_input.read(cx).value().to_string();
        let params = from_kv_entries(self.params_table.read(cx).entries(cx));
        let headers = from_kv_entries(self.headers_table.read(cx).entries(cx));
        let body_text = self.body_editor.read(cx).content();
        let gql_vars = self.graphql_vars_editor.read(cx).content();
        let form_fields = from_kv_entries(self.body_form_table.read(cx).entries(cx));
        let raw_ct = self.raw_ct_input.read(cx).value().to_string();
        let binary_path = self.binary_path_input.read(cx).value().to_string();
        let timeout_str = self.req_timeout_input.read(cx).value().to_string();
        let proxy_str = self.req_proxy_input.read(cx).value().trim().to_string();
        let bearer = self.bearer_input.read(cx).value().to_string();
        let basic_u = self.basic_user_input.read(cx).value().to_string();
        let basic_p = self.basic_pass_input.read(cx).value().to_string();
        let ak_k = self.api_key_name_input.read(cx).value().to_string();
        let ak_v = self.api_key_value_input.read(cx).value().to_string();

        if let Some(tab) = self.active_tab_mut() {
            tab.request.url = url;
            tab.request.params = params;
            tab.request.headers = headers;
            if let Ok(ms) = timeout_str.trim().parse::<u64>() {
                tab.request.settings.timeout_ms = ms.max(1000);
            }
            tab.request.settings.proxy_url = if proxy_str.is_empty() {
                None
            } else {
                Some(proxy_str)
            };
            match &mut tab.request.body {
                BodyConfig::None => {}
                BodyConfig::Json { content } => *content = body_text,
                BodyConfig::Raw {
                    content,
                    content_type,
                } => {
                    *content = body_text;
                    *content_type = raw_ct;
                }
                BodyConfig::FormUrlEncoded { fields } => *fields = form_fields,
                BodyConfig::Multipart { .. } => {}
                BodyConfig::Binary { path } => *path = binary_path,
                BodyConfig::GraphQl { query, variables } => {
                    *query = body_text;
                    *variables = gql_vars;
                }
            }
            match &mut tab.request.auth {
                AuthConfig::Inherit | AuthConfig::None => {}
                AuthConfig::Bearer { token } => *token = bearer,
                AuthConfig::Basic { username, password } => {
                    *username = basic_u;
                    *password = basic_p;
                }
                AuthConfig::ApiKey { key, value, .. } => {
                    *key = ak_k;
                    *value = ak_v;
                }
            }
        }
    }

    /// Loads the active tab's `RequestData` and `HttpResponse` into the persistent editor entities.
    fn load_active_editors(&mut self, cx: &mut Context<Self>) {
        self.syncing = true;
        let Some(tab) = self.active_tab() else {
            self.syncing = false;
            return;
        };
        let req = tab.request.clone();
        let resp = tab.response.clone();
        let pretty = tab.pretty_response;

        self.url_input.update(cx, |i, cx| i.set_value(req.url.clone(), cx));
        self.params_table
            .update(cx, |t, cx| t.set_entries(to_kv_entries(&req.params), cx));
        self.headers_table
            .update(cx, |t, cx| t.set_entries(to_kv_entries(&req.headers), cx));

        match &req.body {
            BodyConfig::None => {
                self.body_editor.update(cx, |e, cx| {
                    e.set_language("body.txt", cx);
                    e.reset_content("", cx);
                });
            }
            BodyConfig::Json { content } => {
                let c = content.clone();
                self.body_editor.update(cx, |e, cx| {
                    e.set_language("body.json", cx);
                    e.reset_content(&c, cx);
                });
            }
            BodyConfig::Raw {
                content,
                content_type,
            } => {
                let c = content.clone();
                let ct = content_type.clone();
                self.raw_ct_input.update(cx, |i, cx| i.set_value(ct, cx));
                self.body_editor.update(cx, |e, cx| {
                    e.set_language("body.txt", cx);
                    e.reset_content(&c, cx);
                });
            }
            BodyConfig::FormUrlEncoded { fields } => {
                self.body_form_table
                    .update(cx, |t, cx| t.set_entries(to_kv_entries(fields), cx));
            }
            BodyConfig::Multipart { .. } => {}
            BodyConfig::Binary { path } => {
                let p = path.clone();
                self.binary_path_input.update(cx, |i, cx| i.set_value(p, cx));
            }
            BodyConfig::GraphQl { query, variables } => {
                let q = query.clone();
                let v = variables.clone();
                self.body_editor.update(cx, |e, cx| {
                    e.set_language("query.graphql", cx);
                    e.reset_content(&q, cx);
                });
                self.graphql_vars_editor.update(cx, |e, cx| {
                    e.set_language("vars.json", cx);
                    e.reset_content(&v, cx);
                });
            }
        }

        let to_str = req.settings.timeout_ms.to_string();
        let px_str = req.settings.proxy_url.clone().unwrap_or_default();
        self.req_timeout_input.update(cx, |i, cx| i.set_value(to_str, cx));
        self.req_proxy_input.update(cx, |i, cx| i.set_value(px_str, cx));

        match &req.auth {
            AuthConfig::Inherit | AuthConfig::None => {}
            AuthConfig::Bearer { token } => {
                let t = token.clone();
                self.bearer_input.update(cx, |i, cx| i.set_value(t, cx));
            }
            AuthConfig::Basic { username, password } => {
                let u = username.clone();
                let p = password.clone();
                self.basic_user_input.update(cx, |i, cx| i.set_value(u, cx));
                self.basic_pass_input.update(cx, |i, cx| i.set_value(p, cx));
            }
            AuthConfig::ApiKey { key, value, .. } => {
                let k = key.clone();
                let v = value.clone();
                self.api_key_name_input.update(cx, |i, cx| i.set_value(k, cx));
                self.api_key_value_input.update(cx, |i, cx| i.set_value(v, cx));
            }
        }

        self.sync_response_editor_internal(resp.as_ref(), pretty, cx);
        self.syncing = false;
    }

    fn sync_response_editor_internal(
        &self,
        resp: Option<&HttpResponse>,
        pretty: bool,
        cx: &mut Context<Self>,
    ) {
        let (text, filename) = if let Some(r) = resp {
            let body = if pretty {
                r.pretty_body()
            } else {
                r.body_text_lossy()
            };
            (body, r.detected_filename())
        } else {
            (String::new(), "response.txt")
        };
        self.response_editor.update(cx, |e, cx| {
            e.set_language(filename, cx);
            e.reset_content(&text, cx);
        });
    }

    fn on_url_changed(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        let url = self.url_input.read(cx).value().to_string();
        let parsed = parse_query_params(&url);
        self.params_table
            .update(cx, |t, cx| t.set_entries(to_kv_entries(&parsed), cx));
        if let Some(tab) = self.active_tab_mut() {
            tab.request.url = url.clone();
            tab.request.params = parsed;
            tab.dirty = true;
            if tab.saved_request_id.is_none() {
                tab.name = derive_tab_name(&url, "Untitled Request");
            }
        }
        self.syncing = false;
        cx.notify();
    }

    fn on_params_changed(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        let params = from_kv_entries(self.params_table.read(cx).entries(cx));
        let current_url = self.url_input.read(cx).value().to_string();
        let new_url = apply_query_params(&current_url, &params);
        self.url_input
            .update(cx, |i, cx| i.set_value(new_url.clone(), cx));
        if let Some(tab) = self.active_tab_mut() {
            tab.request.url = new_url;
            tab.request.params = params;
            tab.dirty = true;
        }
        self.syncing = false;
        cx.notify();
    }

    fn on_headers_changed(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        let headers = from_kv_entries(self.headers_table.read(cx).entries(cx));
        if let Some(tab) = self.active_tab_mut() {
            tab.request.headers = headers;
            tab.dirty = true;
        }
        cx.notify();
    }

    fn on_body_form_changed(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        let fields = from_kv_entries(self.body_form_table.read(cx).entries(cx));
        if let Some(tab) = self.active_tab_mut() {
            if let BodyConfig::FormUrlEncoded { fields: f } = &mut tab.request.body {
                *f = fields;
            }
            tab.dirty = true;
        }
        cx.notify();
    }

    fn on_auth_fields_changed(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        self.flush_active_editors(cx);
        if let Some(tab) = self.active_tab_mut() {
            tab.dirty = true;
        }
        cx.notify();
    }

    pub fn set_method(&mut self, method: HttpMethod, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.request.method = method;
            tab.dirty = true;
        }
        cx.notify();
    }

    pub fn set_req_subtab(&mut self, subtab: RequestSubTab, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        if let Some(tab) = self.active_tab_mut() {
            tab.active_req_tab = subtab;
        }
        cx.notify();
    }

    pub fn set_res_subtab(&mut self, subtab: ResponseSubTab, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.active_res_tab = subtab;
        }
        cx.notify();
    }

    pub fn toggle_pretty_response(&mut self, cx: &mut Context<Self>) {
        let (resp, pretty) = if let Some(tab) = self.active_tab_mut() {
            tab.pretty_response = !tab.pretty_response;
            (tab.response.clone(), tab.pretty_response)
        } else {
            return;
        };
        self.sync_response_editor_internal(resp.as_ref(), pretty, cx);
        cx.notify();
    }

    pub fn set_body_kind(&mut self, kind: BodyKind, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let prev_content = self.body_editor.read(cx).content();
        let raw_ct = self.raw_ct_input.read(cx).value().to_string();
        let form_fields = from_kv_entries(self.body_form_table.read(cx).entries(cx));
        let binary_path = self.binary_path_input.read(cx).value().to_string();

        if let Some(tab) = self.active_tab_mut() {
            tab.request.body = match kind {
                BodyKind::None => BodyConfig::None,
                BodyKind::Json => BodyConfig::Json {
                    content: if prev_content.is_empty() {
                        "{\n  \n}".to_string()
                    } else {
                        prev_content.clone()
                    },
                },
                BodyKind::Raw => BodyConfig::Raw {
                    content: prev_content,
                    content_type: if raw_ct.is_empty() {
                        "text/plain".to_string()
                    } else {
                        raw_ct
                    },
                },
                BodyKind::FormUrlEncoded => BodyConfig::FormUrlEncoded {
                    fields: form_fields,
                },
                BodyKind::Multipart => BodyConfig::Multipart { fields: Vec::new() },
                BodyKind::Binary => BodyConfig::Binary {
                    path: binary_path,
                },
                BodyKind::GraphQl => BodyConfig::GraphQl {
                    query: "query {\n  \n}".to_string(),
                    variables: "{}".to_string(),
                },
            };
            tab.dirty = true;
        }
        self.load_active_editors(cx);
        cx.notify();
    }

    fn on_binary_path_changed(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        let path = self.binary_path_input.read(cx).value().to_string();
        if let Some(tab) = self.active_tab_mut() {
            if let BodyConfig::Binary { path: p } = &mut tab.request.body {
                *p = path;
                tab.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn set_binary_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.binary_path_input
            .update(cx, |i, cx| i.set_value(path.clone(), cx));
        if let Some(tab) = self.active_tab_mut() {
            if let BodyConfig::Binary { path: p } = &mut tab.request.body {
                *p = path;
                tab.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn add_multipart_field(&mut self, is_file: bool, key: String, value: String, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            if let BodyConfig::Multipart { fields } = &mut tab.request.body {
                let field = if is_file {
                    MultipartField::file(key, value)
                } else {
                    MultipartField::text(key, value)
                };
                fields.push(field);
                tab.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn remove_multipart_field(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            if let BodyConfig::Multipart { fields } = &mut tab.request.body {
                if idx < fields.len() {
                    fields.remove(idx);
                    tab.dirty = true;
                }
            }
        }
        cx.notify();
    }

    pub fn toggle_multipart_field(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            if let BodyConfig::Multipart { fields } = &mut tab.request.body {
                if let Some(f) = fields.get_mut(idx) {
                    f.enabled = !f.enabled;
                    tab.dirty = true;
                }
            }
        }
        cx.notify();
    }

    pub fn set_multipart_file_path(&mut self, idx: usize, path: String, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            if let BodyConfig::Multipart { fields } = &mut tab.request.body {
                if let Some(f) = fields.get_mut(idx) {
                    f.value = path;
                    f.is_file = true;
                    tab.dirty = true;
                }
            }
        }
        cx.notify();
    }

    fn on_req_settings_inputs_changed(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        self.flush_active_editors(cx);
        if let Some(tab) = self.active_tab_mut() {
            tab.dirty = true;
        }
        cx.notify();
    }

    pub fn toggle_req_redirects(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.request.settings.follow_redirects = !tab.request.settings.follow_redirects;
            tab.dirty = true;
        }
        cx.notify();
    }

    pub fn toggle_req_verify_ssl(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.request.settings.verify_ssl = !tab.request.settings.verify_ssl;
            tab.dirty = true;
        }
        cx.notify();
    }

    pub fn toggle_req_cookie_jar(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.request.settings.use_cookie_jar = !tab.request.settings.use_cookie_jar;
            tab.dirty = true;
        }
        cx.notify();
    }

    pub fn toggle_resp_search(&mut self, cx: &mut Context<Self>) {
        self.resp_search_open = !self.resp_search_open;
        cx.notify();
    }

    pub fn add_extract_rule(&mut self, cx: &mut Context<Self>) {
        let json_path = self.extract_path_input.read(cx).value().trim().to_string();
        let target_var = self.extract_var_input.read(cx).value().trim().to_string();
        if json_path.is_empty() || target_var.is_empty() {
            return;
        }
        if let Some(tab) = self.active_tab_mut() {
            tab.request
                .extract_rules
                .push(ExtractRule::new(json_path, target_var));
            tab.dirty = true;
        }
        self.extract_path_input.update(cx, |i, cx| i.set_value("", cx));
        self.extract_var_input.update(cx, |i, cx| i.set_value("", cx));
        cx.notify();
    }

    pub fn toggle_extract_rule(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            if let Some(r) = tab.request.extract_rules.get_mut(idx) {
                r.enabled = !r.enabled;
                tab.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn remove_extract_rule(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            if idx < tab.request.extract_rules.len() {
                tab.request.extract_rules.remove(idx);
                tab.dirty = true;
            }
        }
        cx.notify();
    }

    pub fn format_json_body(&mut self, cx: &mut Context<Self>) {
        let raw = self.body_editor.read(cx).content();
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw.trim()) {
            if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                self.body_editor.update(cx, |e, cx| {
                    e.set_language("body.json", cx);
                    e.reset_content(&pretty, cx);
                });
                if let Some(tab) = self.active_tab_mut() {
                    if let BodyConfig::Json { content } = &mut tab.request.body {
                        *content = pretty;
                    }
                    tab.dirty = true;
                }
                cx.notify();
                return;
            }
        }
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Warning, "Body is not valid JSON", cx);
        });
    }

    pub fn set_auth_kind(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let bearer = self.bearer_input.read(cx).value().to_string();
        let u = self.basic_user_input.read(cx).value().to_string();
        let p = self.basic_pass_input.read(cx).value().to_string();
        let k = self.api_key_name_input.read(cx).value().to_string();
        let v = self.api_key_value_input.read(cx).value().to_string();

        if let Some(tab) = self.active_tab_mut() {
            tab.request.auth = match kind {
                "inherit" => AuthConfig::Inherit,
                "bearer" => AuthConfig::Bearer { token: bearer },
                "basic" => AuthConfig::Basic {
                    username: u,
                    password: p,
                },
                "api_key_header" => AuthConfig::ApiKey {
                    key: k,
                    value: v,
                    location: kreq_core::models::ApiKeyLocation::Header,
                },
                "api_key_query" => AuthConfig::ApiKey {
                    key: k,
                    value: v,
                    location: kreq_core::models::ApiKeyLocation::Query,
                },
                _ => AuthConfig::None,
            };
            tab.dirty = true;
        }
        cx.notify();
    }

    pub fn new_tab(&mut self, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let id = Uuid::new_v4().to_string();
        self.tabs.push(RequestTabState {
            id: id.clone(),
            saved_request_id: None,
            name: "Untitled Request".to_string(),
            dirty: false,
            request: RequestData::default(),
            loading: false,
            cancel_token: None,
            response: None,
            error: None,
            active_req_tab: RequestSubTab::Params,
            active_res_tab: ResponseSubTab::Body,
            pretty_response: true,
        });
        self.active_tab_id = id;
        self.load_active_editors(cx);
        cx.notify();
    }

    pub fn select_tab(&mut self, id: String, cx: &mut Context<Self>) {
        if self.active_tab_id == id {
            return;
        }
        self.flush_active_editors(cx);
        self.active_tab_id = id;
        self.load_active_editors(cx);
        cx.notify();
    }

    pub fn close_tab(&mut self, id: String, cx: &mut Context<Self>) {
        let is_dirty = self.tabs.iter().any(|t| t.id == id && t.dirty);
        if is_dirty {
            app_store(cx).update(cx, |s, cx| {
                s.open_modal(ActiveModal::ConfirmCloseTab(id), cx);
            });
            return;
        }
        self.force_close_tab(id, cx);
    }

    pub fn force_close_tab(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter().find(|t| t.id == id) {
            if let Some(tok) = &tab.cancel_token {
                tok.cancel();
            }
        }
        if self.tabs.len() <= 1 {
            self.new_tab(cx);
        }
        let was_active = self.active_tab_id == id;
        self.tabs.retain(|t| t.id != id);
        if was_active {
            if let Some(last) = self.tabs.last() {
                self.active_tab_id = last.id.clone();
            }
            self.load_active_editors(cx);
        }
        cx.notify();
    }

    pub fn open_saved_request(&mut self, saved: SavedRequest, cx: &mut Context<Self>) {
        if let Some(existing) = self
            .tabs
            .iter()
            .find(|t| t.saved_request_id.as_deref() == Some(saved.id.as_str()))
        {
            let id = existing.id.clone();
            self.select_tab(id, cx);
            return;
        }
        self.flush_active_editors(cx);
        let id = Uuid::new_v4().to_string();
        self.tabs.push(RequestTabState {
            id: id.clone(),
            saved_request_id: Some(saved.id),
            name: saved.name,
            dirty: false,
            request: saved.request,
            loading: false,
            cancel_token: None,
            response: None,
            error: None,
            active_req_tab: RequestSubTab::Params,
            active_res_tab: ResponseSubTab::Body,
            pretty_response: true,
        });
        self.active_tab_id = id;
        self.load_active_editors(cx);
        cx.notify();
    }

    pub fn open_history_entry(&mut self, entry: HistoryEntry, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let id = Uuid::new_v4().to_string();
        let name = derive_tab_name(&entry.url, "History Request");
        self.tabs.push(RequestTabState {
            id: id.clone(),
            saved_request_id: None,
            name,
            dirty: false,
            request: entry.request,
            loading: false,
            cancel_token: None,
            response: None,
            error: None,
            active_req_tab: RequestSubTab::Params,
            active_res_tab: ResponseSubTab::Body,
            pretty_response: true,
        });
        self.active_tab_id = id;
        self.load_active_editors(cx);
        cx.notify();
    }

    pub fn open_imported_request(
        &mut self,
        name: String,
        request: RequestData,
        cx: &mut Context<Self>,
    ) {
        self.flush_active_editors(cx);
        let id = Uuid::new_v4().to_string();
        self.tabs.push(RequestTabState {
            id: id.clone(),
            saved_request_id: None,
            name,
            dirty: true,
            request,
            loading: false,
            cancel_token: None,
            response: None,
            error: None,
            active_req_tab: RequestSubTab::Params,
            active_res_tab: ResponseSubTab::Body,
            pretty_response: true,
        });
        self.active_tab_id = id;
        self.load_active_editors(cx);
        cx.notify();
    }

    pub fn active_request_snapshot(&mut self, cx: &App) -> Option<RequestData> {
        self.flush_active_editors(cx);
        self.active_tab().map(|t| t.request.clone())
    }

    pub fn send_active_request(&mut self, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let store = app_store(cx);
        let (rt, vars, cookie_jar, global_proxy) = {
            let s = store.read(cx);
            let jar = if s.settings.use_cookie_jar {
                Some(s.cookie_jar.clone())
            } else {
                None
            };
            let proxy = if s.settings.proxy_url.trim().is_empty() {
                None
            } else {
                Some(s.settings.proxy_url.clone())
            };
            (s.rt.clone(), s.active_vars(), jar, proxy)
        };
        let tab_id = self.active_tab_id.clone();
        let cancel = CancellationToken::new();
        let req_raw = {
            let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) else {
                return;
            };
            if tab.loading {
                return;
            }
            tab.loading = true;
            tab.error = None;
            tab.cancel_token = Some(cancel.clone());
            tab.request.clone()
        };
        let req = {
            let s = store.read(cx);
            let saved_id = self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.saved_request_id.as_deref());
            let parent_col = saved_id
                .and_then(|sid| s.saved_requests.iter().find(|r| r.id == sid))
                .and_then(|sr| s.collections.iter().find(|c| c.id == sr.collection_id));
            resolve_effective_request(&req_raw, parent_col)
        };
        let extract_rules = req_raw.extract_rules.clone();
        cx.notify();

        let req_for_hist = req_raw.clone();
        rt.spawn_to_gpui(
            cx,
            async move {
                send_request_with_options(&req, &vars, cancel, cookie_jar, global_proxy.as_deref())
                    .await
            },
            move |this, result, cx| {
                let is_active = this.active_tab_id == tab_id;
                let mut record = None;
                let mut sync_resp = None;
                let mut pretty = true;

                if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.loading = false;
                    tab.cancel_token = None;
                    pretty = tab.pretty_response;
                    match result {
                        Ok(resp) => {
                            record = Some(HistoryEntry {
                                id: Uuid::new_v4().to_string(),
                                method: req_for_hist.method,
                                url: req_for_hist.url.clone(),
                                status: Some(resp.status),
                                elapsed_ms: Some(resp.elapsed_ms),
                                request: req_for_hist.clone(),
                                created_at: Utc::now().timestamp(),
                            });
                            tab.response = Some(resp.clone());
                            tab.error = None;
                            sync_resp = Some(resp);
                        }
                        Err(e) => {
                            record = Some(HistoryEntry {
                                id: Uuid::new_v4().to_string(),
                                method: req_for_hist.method,
                                url: req_for_hist.url.clone(),
                                status: None,
                                elapsed_ms: None,
                                request: req_for_hist.clone(),
                                created_at: Utc::now().timestamp(),
                            });
                            tab.error = Some(e.to_string());
                        }
                    }
                }

                if is_active {
                    this.sync_response_editor_internal(sync_resp.as_ref(), pretty, cx);
                }

                if let Some(entry) = record {
                    app_store(cx).update(cx, |s, cx| s.record_history(entry, cx));
                }
                if let Some(resp) = &sync_resp {
                    let extracted = run_extract_rules(&resp.body_bytes, &extract_rules);
                    if !extracted.is_empty() {
                        app_store(cx).update(cx, |s, cx| s.apply_extracted_vars(extracted, cx));
                    }
                }
                cx.notify();
            },
        );
    }

    pub fn cancel_active_request(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            if let Some(tok) = tab.cancel_token.take() {
                tok.cancel();
            }
            tab.loading = false;
        }
        cx.notify();
    }

    pub fn save_active_request(&mut self, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id.clone();
        let saved_id = tab.saved_request_id.clone();
        let name = if tab.name.trim().is_empty() {
            derive_tab_name(&tab.request.url, "Untitled Request")
        } else {
            tab.name.clone()
        };
        let req = tab.request.clone();
        let ws = Arc::new(cx.entity().clone());

        app_store(cx).update(cx, |s, cx| {
            s.save_request(
                saved_id,
                name,
                req,
                move |new_saved_id, cx| {
                    ws.update(cx, |w, cx| {
                        if let Some(t) = w.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.saved_request_id = Some(new_saved_id);
                            t.dirty = false;
                        }
                        cx.notify();
                    });
                },
                cx,
            );
        });
    }
}
