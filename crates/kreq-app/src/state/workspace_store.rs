// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal};
use crate::ui::{CodeEditor, ControlSize, KeyValueEntry, KeyValueTable, TextInput, TextInputAction, ToastKind};
use chrono::Utc;
use gpui::{App, AppContext, Context, Entity, Global};
use kreq_core::extract::run_extract_rules;
use kreq_core::http::{resolve_request_headers, send_request_streaming, HttpStreamUpdate};
use kreq_core::importers::parse_curl;
use kreq_core::mcp::{
    format_mcp_tool_result, mcp_call_tool, mcp_discover, sample_args_from_schema, McpDiscovery,
    McpTransport,
};
use kreq_core::models::{
    resolve_effective_request, AuthConfig, BodyConfig, BodyKind, ExtractRule, HistoryEntry,
    HttpMethod, HttpResponse, KeyValueRow, MultipartField, RequestData, RequestProtocol,
    SavedRequest,
};
use kreq_core::realtime::{connect_websocket, extract_ai_delta, StreamDirection, StreamEvent};
use kreq_core::variables::{apply_query_params, parse_query_params, resolve_template};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpResultTab {
    Tools,
    Resources,
    Prompts,
}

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
    Stream,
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
    pub custom_name: bool,
    pub dirty: bool,
    pub request: RequestData,
    pub loading: bool,
    pub cancel_token: Option<CancellationToken>,
    pub response: Option<HttpResponse>,
    pub error: Option<String>,
    pub active_req_tab: RequestSubTab,
    pub active_res_tab: ResponseSubTab,
    pub pretty_response: bool,
    // Live streaming (HTTP SSE/NDJSON) and WebSocket state
    pub is_streaming: bool,
    pub stream_events: Vec<StreamEvent>,
    pub ai_stream_text: String,
    pub ws_connected: bool,
    pub ws_outbound_tx: Option<mpsc::UnboundedSender<String>>,
    // MCP discovery & tool call state
    pub mcp_discovery: Option<McpDiscovery>,
    pub mcp_selected_tool: Option<usize>,
    pub mcp_calling: bool,
    pub mcp_result_tab: McpResultTab,
    pub mcp_last_output: Option<String>,
    pub mcp_last_raw: Option<serde_json::Value>,
    pub mcp_formatted: bool,
}

fn mcp_display_output(tab: &RequestTabState) -> Option<(String, &'static str)> {
    let raw = tab.mcp_last_raw.as_ref()?;
    if tab.mcp_formatted {
        Some(format_mcp_tool_result(raw))
    } else {
        let pretty = serde_json::to_string_pretty(raw).unwrap_or_else(|_| raw.to_string());
        Some((pretty, "result.json"))
    }
}

impl RequestTabState {
    fn new(
        id: String,
        saved_request_id: Option<String>,
        name: String,
        dirty: bool,
        request: RequestData,
    ) -> Self {
        let active_req_tab = match request.protocol {
            RequestProtocol::WebSocket => RequestSubTab::Body,
            RequestProtocol::Mcp => RequestSubTab::Body,
            RequestProtocol::Http => RequestSubTab::Params,
        };
        let custom_name = saved_request_id.is_some();
        Self {
            id,
            saved_request_id,
            name,
            custom_name,
            dirty,
            request,
            loading: false,
            cancel_token: None,
            response: None,
            error: None,
            active_req_tab,
            active_res_tab: ResponseSubTab::Body,
            pretty_response: true,
            is_streaming: false,
            stream_events: Vec::new(),
            ai_stream_text: String::new(),
            ws_connected: false,
            ws_outbound_tx: None,
            mcp_discovery: None,
            mcp_selected_tool: None,
            mcp_calling: false,
            mcp_result_tab: McpResultTab::Tools,
            mcp_last_output: None,
            mcp_last_raw: None,
            mcp_formatted: true,
        }
    }
}

pub struct WorkspaceStore {
    pub tabs: Vec<RequestTabState>,
    pub active_tab_id: String,
    // Persistent editor entities bound to the currently active tab
    pub request_name_input: Entity<TextInput>,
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
    pub ws_message_input: Entity<TextInput>,
    pub mcp_args_input: Entity<TextInput>,
    pub mcp_tool_args_editor: Entity<CodeEditor>,
    pub resp_search_open: bool,
    auto_save_seq: u64,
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
        let initial_tab = RequestTabState::new(
            tab_id.clone(),
            None,
            "Untitled Request".to_string(),
            false,
            initial_req.clone(),
        );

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

        let ws_msg = cx.entity().clone();
        let ws_message_input = cx.new(|cx| {
            TextInput::new("Message to send (Enter to send)...", cx)
                .size(ControlSize::Sm)
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(_) = action {
                        ws_msg.update(cx, |this, cx| this.send_ws_message(cx));
                    }
                })
        });
        let ws_mcp_args = cx.entity().clone();
        let mcp_args_input = cx.new(|cx| {
            TextInput::new("--stdio", cx)
                .size(ControlSize::Sm)
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Changed) {
                        ws_mcp_args.update(cx, |this, cx| {
                            let val = this.mcp_args_input.read(cx).value().to_string();
                            if let Some(tab) = this.active_tab_mut() {
                                tab.request.mcp_args = val;
                                tab.dirty = true;
                            }
                            this.schedule_auto_save(cx);
                        });
                    }
                })
        });
        let ws_name = cx.entity().clone();
        let request_name_input = cx.new(|cx| {
            let mut i = TextInput::new("Request name...", cx).size(ControlSize::Xs);
            i.set_value("Untitled Request", cx);
            i.with_on_event(move |action, _, cx| match action {
                TextInputAction::Changed => {
                    ws_name.update(cx, |this, cx| {
                        if this.syncing {
                            return;
                        }
                        let val = this.request_name_input.read(cx).value().to_string();
                        if let Some(tab) = this.active_tab_mut() {
                            tab.name = val.clone();
                            tab.custom_name = !val.trim().is_empty();
                            tab.dirty = true;
                        }
                        this.schedule_auto_save(cx);
                        cx.notify();
                    });
                }
                TextInputAction::Submit(_) => {
                    ws_name.update(cx, |this, cx| this.save_active_request(cx));
                }
                _ => {}
            })
        });

        let mcp_tool_args_editor = cx.new(|cx| CodeEditor::new("{}", "args.json", cx));

        Self {
            tabs: vec![initial_tab],
            active_tab_id: tab_id,
            request_name_input,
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
            ws_message_input,
            mcp_args_input,
            mcp_tool_args_editor,
            resp_search_open: false,
            auto_save_seq: 0,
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
        let req_name = self.request_name_input.read(cx).value().to_string();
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
        let mcp_args = self.mcp_args_input.read(cx).value().to_string();

        if let Some(tab) = self.active_tab_mut() {
            if !req_name.trim().is_empty() {
                tab.name = req_name;
            }
            tab.request.url = url;
            tab.request.params = params;
            tab.request.headers = headers;
            tab.request.mcp_args = mcp_args;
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
        let tab_name = tab.name.clone();
        let req = tab.request.clone();
        let resp = tab.response.clone();
        let pretty = tab.pretty_response;

        self.request_name_input
            .update(cx, |i, cx| i.set_value(tab_name, cx));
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

        let mcp_args_val = req.mcp_args.clone();
        self.mcp_args_input
            .update(cx, |i, cx| i.set_value(mcp_args_val, cx));

        if req.protocol == RequestProtocol::Mcp {
            let (out, lang) = self
                .active_tab()
                .and_then(mcp_display_output)
                .unwrap_or_else(|| (String::new(), "result.json"));
            self.response_editor.update(cx, |e, cx| {
                e.set_language(lang, cx);
                e.reset_content(&out, cx);
            });
        } else {
            self.sync_response_editor_internal(resp.as_ref(), pretty, cx);
        }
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
        let url = self.url_input.read(cx).value().to_string();
        let trimmed = url.trim();
        if trimmed.len() > 5 && trimmed[..5].eq_ignore_ascii_case("curl ") {
            if let Ok(parsed_req) = parse_curl(trimmed) {
                if let Some(tab) = self.active_tab_mut() {
                    tab.request = parsed_req;
                    tab.dirty = true;
                    if tab.saved_request_id.is_none() && !tab.custom_name {
                        tab.name = derive_tab_name(&tab.request.url, "Untitled Request");
                    }
                }
                self.load_active_editors(cx);
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Success, "Parsed cURL command", cx);
                });
                cx.notify();
                return;
            }
        }
        self.syncing = true;
        let parsed = parse_query_params(&url);
        self.params_table
            .update(cx, |t, cx| t.set_entries(to_kv_entries(&parsed), cx));
        let mut derived_name = None;
        if let Some(tab) = self.active_tab_mut() {
            tab.request.url = url.clone();
            tab.request.params = parsed;
            tab.dirty = true;
            if tab.saved_request_id.is_none() && !tab.custom_name {
                let name = derive_tab_name(&url, "Untitled Request");
                tab.name = name.clone();
                derived_name = Some(name);
            }
        }
        if let Some(name) = derived_name {
            self.request_name_input
                .update(cx, |i, cx| i.set_value(name, cx));
        }
        self.syncing = false;
        self.schedule_auto_save(cx);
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
        self.schedule_auto_save(cx);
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
        self.schedule_auto_save(cx);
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
        self.schedule_auto_save(cx);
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
        self.schedule_auto_save(cx);
        cx.notify();
    }

    pub fn set_method(&mut self, method: HttpMethod, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.request.method = method;
            tab.dirty = true;
        }
        self.schedule_auto_save(cx);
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
        self.new_tab_with_protocol(RequestProtocol::Http, cx);
    }

    pub fn new_tab_with_protocol(&mut self, protocol: RequestProtocol, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let id = Uuid::new_v4().to_string();
        let (name, request) = match protocol {
            RequestProtocol::Http => ("Untitled Request".to_string(), RequestData::default()),
            RequestProtocol::WebSocket => (
                "WebSocket".to_string(),
                RequestData {
                    protocol: RequestProtocol::WebSocket,
                    url: "wss://echo.websocket.events".to_string(),
                    ..Default::default()
                },
            ),
            RequestProtocol::Mcp => (
                "MCP Server".to_string(),
                RequestData {
                    protocol: RequestProtocol::Mcp,
                    url: "http://127.0.0.1:8080/mcp".to_string(),
                    mcp_args: "--stdio".to_string(),
                    ..Default::default()
                },
            ),
        };
        self.tabs
            .push(RequestTabState::new(id.clone(), None, name, false, request));
        self.active_tab_id = id;
        self.load_active_editors(cx);
        cx.notify();
    }

    pub fn set_protocol(&mut self, protocol: RequestProtocol, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let Some(tab) = self.active_tab_mut() else {
            return;
        };
        if tab.request.protocol == protocol {
            return;
        }
        if let Some(tok) = tab.cancel_token.take() {
            tok.cancel();
        }
        tab.loading = false;
        tab.is_streaming = false;
        tab.ws_connected = false;
        tab.ws_outbound_tx = None;
        tab.error = None;
        tab.request.protocol = protocol;
        tab.dirty = true;
        let url_trimmed = tab.request.url.trim().to_string();
        if url_trimmed.is_empty()
            || url_trimmed == "https://httpbin.org/get"
            || url_trimmed == "wss://echo.websocket.events"
            || url_trimmed == "http://127.0.0.1:8080/mcp"
        {
            tab.request.url = match protocol {
                RequestProtocol::Http => "https://httpbin.org/get".to_string(),
                RequestProtocol::WebSocket => "wss://echo.websocket.events".to_string(),
                RequestProtocol::Mcp => "http://127.0.0.1:8080/mcp".to_string(),
            };
        }
        if protocol == RequestProtocol::Mcp && tab.request.mcp_args.is_empty() {
            tab.request.mcp_args = "--stdio".to_string();
        }
        tab.active_req_tab = match protocol {
            RequestProtocol::Http => RequestSubTab::Params,
            RequestProtocol::WebSocket | RequestProtocol::Mcp => RequestSubTab::Body,
        };
        self.load_active_editors(cx);
        self.schedule_auto_save(cx);
        cx.notify();
    }

    pub fn set_mcp_stdio(&mut self, is_stdio: bool, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.request.mcp_stdio = is_stdio;
            tab.dirty = true;
            if is_stdio && tab.request.url.starts_with("http") {
                tab.request.url = "kerminal-mcp".to_string();
            } else if !is_stdio && !tab.request.url.starts_with("http") {
                tab.request.url = "http://127.0.0.1:8080/mcp".to_string();
            }
        }
        self.load_active_editors(cx);
        self.schedule_auto_save(cx);
        cx.notify();
    }

    pub fn set_mcp_result_tab(&mut self, res_tab: McpResultTab, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.mcp_result_tab = res_tab;
        }
        cx.notify();
    }

    pub fn select_mcp_tool(&mut self, idx: usize, cx: &mut Context<Self>) {
        let sample = if let Some(tab) = self.active_tab_mut() {
            tab.mcp_selected_tool = Some(idx);
            tab.mcp_discovery
                .as_ref()
                .and_then(|d| d.tools.get(idx))
                .map(|t| sample_args_from_schema(&t.input_schema))
        } else {
            None
        };
        if let Some(json) = sample {
            self.mcp_tool_args_editor.update(cx, |e, cx| {
                e.set_language("args.json", cx);
                e.reset_content(&json, cx);
            });
        }
        cx.notify();
    }

    pub fn toggle_mcp_formatted(&mut self, cx: &mut Context<Self>) {
        let display = if let Some(tab) = self.active_tab_mut() {
            tab.mcp_formatted = !tab.mcp_formatted;
            let disp = mcp_display_output(tab);
            tab.mcp_last_output = disp.as_ref().map(|(s, _)| s.clone());
            disp
        } else {
            None
        };
        if let Some((text, lang)) = display {
            self.response_editor.update(cx, |e, cx| {
                e.set_language(lang, cx);
                e.reset_content(&text, cx);
            });
        }
        cx.notify();
    }

    pub fn clear_stream_events(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.stream_events.clear();
            tab.ai_stream_text.clear();
        }
        cx.notify();
    }

    pub fn select_tab(&mut self, id: String, cx: &mut Context<Self>) {
        if self.active_tab_id == id {
            return;
        }
        let auto_save = app_store(cx).read(cx).settings.auto_save;
        if auto_save
            && self
                .active_tab()
                .is_some_and(|t| t.saved_request_id.is_some() && t.dirty)
        {
            self.save_active_request_internal(true, cx);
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
        self.tabs.push(RequestTabState::new(
            id.clone(),
            Some(saved.id),
            saved.name,
            false,
            saved.request,
        ));
        self.active_tab_id = id;
        self.load_active_editors(cx);
        cx.notify();
    }

    pub fn open_history_entry(&mut self, entry: HistoryEntry, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let id = Uuid::new_v4().to_string();
        let name = derive_tab_name(&entry.url, "History Request");
        self.tabs
            .push(RequestTabState::new(id.clone(), None, name, false, entry.request));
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
        self.tabs
            .push(RequestTabState::new(id.clone(), None, name, true, request));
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
            if tab.loading || tab.ws_connected {
                return;
            }
            tab.loading = true;
            tab.is_streaming = false;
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

        match req.protocol {
            RequestProtocol::WebSocket => {
                let url = resolve_template(req.url.trim(), &vars);
                if url.is_empty() {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.loading = false;
                        tab.cancel_token = None;
                        tab.error = Some("WebSocket URL is empty".to_string());
                    }
                    cx.notify();
                    return;
                }
                let headers = resolve_request_headers(&req, &vars);
                let (out_tx, out_rx) = mpsc::unbounded_channel::<String>();
                let (in_tx, mut in_rx) = mpsc::unbounded_channel::<StreamEvent>();
                let (ui_tx, ui_rx) = async_channel::unbounded::<StreamEvent>();
                let (done_tx, done_rx) = async_channel::bounded::<Result<(), String>>(1);

                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.ws_outbound_tx = Some(out_tx);
                    tab.stream_events
                        .push(StreamEvent::system(format!("Connecting to {url}...")));
                }
                cx.notify();

                let tid_ev = tab_id.clone();
                let tid_done = tab_id.clone();
                rt.spawn(async move {
                    let fwd = tokio::spawn(async move {
                        while let Some(ev) = in_rx.recv().await {
                            if ui_tx.send(ev).await.is_err() {
                                break;
                            }
                        }
                    });
                    let res = connect_websocket(&url, &headers, out_rx, in_tx, cancel).await;
                    let _ = fwd.await;
                    let _ = done_tx.send(res).await;
                });

                cx.spawn(async move |this, cx| {
                    while let Ok(ev) = ui_rx.recv().await {
                        if this
                            .update(cx, |w, cx| {
                                if let Some(tab) = w.tabs.iter_mut().find(|t| t.id == tid_ev) {
                                    if ev.direction == StreamDirection::System
                                        && ev.payload.contains("Connected")
                                    {
                                        tab.loading = false;
                                        tab.ws_connected = true;
                                    }
                                    tab.stream_events.push(ev);
                                    if tab.stream_events.len() > 500 {
                                        let drain = tab.stream_events.len() - 500;
                                        tab.stream_events.drain(0..drain);
                                    }
                                    cx.notify();
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();

                cx.spawn(async move |this, cx| {
                    if let Ok(res) = done_rx.recv().await {
                        let _ = this.update(cx, |w, cx| {
                            if let Some(tab) = w.tabs.iter_mut().find(|t| t.id == tid_done) {
                                tab.loading = false;
                                tab.ws_connected = false;
                                tab.ws_outbound_tx = None;
                                tab.cancel_token = None;
                                if let Err(err) = res {
                                    tab.error = Some(err.clone());
                                    tab.stream_events
                                        .push(StreamEvent::system(format!("Error: {err}")));
                                }
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
                return;
            }
            RequestProtocol::Mcp => {
                let transport = self.build_mcp_transport(&req, &vars);
                cx.notify();
                rt.spawn_to_gpui(
                    cx,
                    async move { mcp_discover(&transport).await },
                    move |this, res, cx| {
                        let is_active = this.active_tab_id == tab_id;
                        let mut sample = None;
                        if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                            tab.loading = false;
                            tab.cancel_token = None;
                            match res {
                                Ok(disc) => {
                                    tab.mcp_selected_tool =
                                        (!disc.tools.is_empty()).then_some(0);
                                    sample = disc
                                        .tools
                                        .first()
                                        .map(|t| sample_args_from_schema(&t.input_schema));
                                    tab.mcp_discovery = Some(disc);
                                    tab.error = None;
                                }
                                Err(e) => {
                                    tab.error = Some(e);
                                }
                            }
                        }
                        if is_active {
                            if let Some(json) = sample {
                                this.mcp_tool_args_editor.update(cx, |e, cx| {
                                    e.set_language("args.json", cx);
                                    e.reset_content(&json, cx);
                                });
                            }
                        }
                        cx.notify();
                    },
                );
                return;
            }
            RequestProtocol::Http => {}
        }

        // HTTP (with automatic SSE / NDJSON / AI streaming)
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.stream_events.clear();
            tab.ai_stream_text.clear();
        }
        let extract_rules = req_raw.extract_rules.clone();
        let req_for_hist = req_raw.clone();
        cx.notify();

        let (st_tx, mut st_rx) = mpsc::unbounded_channel::<HttpStreamUpdate>();
        let (ui_tx, ui_rx) = async_channel::unbounded::<HttpStreamUpdate>();
        let (done_tx, done_rx) =
            async_channel::bounded::<Result<HttpResponse, kreq_core::HttpError>>(1);

        rt.spawn(async move {
            let fwd = tokio::spawn(async move {
                while let Some(u) = st_rx.recv().await {
                    if ui_tx.send(u).await.is_err() {
                        break;
                    }
                }
            });
            let res = send_request_streaming(
                &req,
                &vars,
                cancel,
                cookie_jar,
                global_proxy.as_deref(),
                Some(st_tx),
            )
            .await;
            let _ = fwd.await;
            let _ = done_tx.send(res).await;
        });

        let tid_stream = tab_id.clone();
        cx.spawn(async move |this, cx| {
            while let Ok(upd) = ui_rx.recv().await {
                if this
                    .update(cx, |w, cx| {
                        if let Some(tab) = w.tabs.iter_mut().find(|t| t.id == tid_stream) {
                            match upd {
                                HttpStreamUpdate::Started {
                                    status,
                                    status_text,
                                    headers,
                                    cookies,
                                    content_type,
                                } => {
                                    tab.is_streaming = true;
                                    tab.active_res_tab = ResponseSubTab::Stream;
                                    tab.response = Some(HttpResponse {
                                        status,
                                        status_text,
                                        headers,
                                        cookies,
                                        body_bytes: Vec::new(),
                                        content_type,
                                        elapsed_ms: 0,
                                        size_bytes: 0,
                                    });
                                }
                                HttpStreamUpdate::Event(ev) => {
                                    if let Some(tok) = extract_ai_delta(&ev.payload) {
                                        tab.ai_stream_text.push_str(&tok);
                                    }
                                    tab.stream_events.push(ev);
                                    if tab.stream_events.len() > 500 {
                                        let drain = tab.stream_events.len() - 500;
                                        tab.stream_events.drain(0..drain);
                                    }
                                }
                            }
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            if let Ok(result) = done_rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    let is_active = this.active_tab_id == tab_id;
                    let mut record = None;
                    let mut sync_resp = None;
                    let mut pretty = true;

                    if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.loading = false;
                        tab.is_streaming = false;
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
                            app_store(cx)
                                .update(cx, |s, cx| s.apply_extracted_vars(extracted, cx));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn send_ws_message(&mut self, cx: &mut Context<Self>) {
        let msg = self.ws_message_input.read(cx).value().to_string();
        if msg.is_empty() {
            return;
        }
        let Some(tx) = self.active_tab().and_then(|t| t.ws_outbound_tx.as_ref()) else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Connect WebSocket first", cx);
            });
            return;
        };
        if tx.send(msg).is_ok() {
            self.ws_message_input
                .update(cx, |i, cx| i.set_value("", cx));
        }
        cx.notify();
    }

    fn build_mcp_transport(
        &self,
        req: &RequestData,
        vars: &std::collections::HashMap<String, String>,
    ) -> McpTransport {
        if req.mcp_stdio {
            let cmd = resolve_template(req.url.trim(), vars);
            let args = resolve_template(req.mcp_args.trim(), vars)
                .split_whitespace()
                .map(String::from)
                .collect();
            McpTransport::Stdio {
                command: cmd,
                args,
                env: Vec::new(),
            }
        } else {
            let url = resolve_template(req.url.trim(), vars);
            let bearer_token = match &req.auth {
                AuthConfig::Bearer { token } => resolve_template(token.trim(), vars),
                _ => String::new(),
            };
            McpTransport::StreamableHttp { url, bearer_token }
        }
    }

    pub fn call_active_mcp_tool(&mut self, cx: &mut Context<Self>) {
        self.flush_active_editors(cx);
        let store = app_store(cx);
        let (rt, vars) = {
            let s = store.read(cx);
            (s.rt.clone(), s.active_vars())
        };
        let tab_id = self.active_tab_id.clone();
        let args_str = self.mcp_tool_args_editor.read(cx).content();
        let args_json: serde_json::Value = if args_str.trim().is_empty() {
            serde_json::json!({})
        } else {
            match serde_json::from_str(&args_str) {
                Ok(v) => v,
                Err(e) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.error = Some(format!("Invalid JSON arguments: {e}"));
                    }
                    cx.notify();
                    return;
                }
            }
        };

        let (req_raw, session_id, tool_name) = {
            let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) else {
                return;
            };
            let Some(disc) = &tab.mcp_discovery else {
                return;
            };
            let Some(idx) = tab.mcp_selected_tool else {
                return;
            };
            let Some(tool) = disc.tools.get(idx) else {
                return;
            };
            tab.mcp_calling = true;
            tab.error = None;
            (
                tab.request.clone(),
                disc.session_id.clone(),
                tool.name.clone(),
            )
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
        let transport = self.build_mcp_transport(&req, &vars);
        cx.notify();

        rt.spawn_to_gpui(
            cx,
            async move {
                mcp_call_tool(&transport, session_id.as_deref(), &tool_name, args_json).await
            },
            move |this, res, cx| {
                let is_active = this.active_tab_id == tab_id;
                let mut out_display = None;
                if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.mcp_calling = false;
                    match res {
                        Ok(val) => {
                            tab.mcp_last_raw = Some(val);
                            let disp = mcp_display_output(tab);
                            tab.mcp_last_output = disp.as_ref().map(|(s, _)| s.clone());
                            out_display = disp;
                        }
                        Err(e) => {
                            tab.error = Some(e);
                        }
                    }
                }
                if is_active {
                    if let Some((text, lang)) = out_display {
                        this.response_editor.update(cx, |e, cx| {
                            e.set_language(lang, cx);
                            e.reset_content(&text, cx);
                        });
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
            tab.is_streaming = false;
            tab.ws_connected = false;
            tab.ws_outbound_tx = None;
        }
        cx.notify();
    }

    pub fn schedule_auto_save(&mut self, cx: &mut Context<Self>) {
        if !app_store(cx).read(cx).settings.auto_save {
            return;
        }
        let should_save = self
            .active_tab()
            .is_some_and(|t| t.saved_request_id.is_some() && t.dirty);
        if !should_save {
            return;
        }
        self.auto_save_seq = self.auto_save_seq.wrapping_add(1);
        let seq = self.auto_save_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(800))
                .await;
            let _ = this.update(cx, |w, cx| {
                if w.auto_save_seq != seq {
                    return;
                }
                if !app_store(cx).read(cx).settings.auto_save {
                    return;
                }
                if w.active_tab()
                    .is_some_and(|t| t.saved_request_id.is_some() && t.dirty)
                {
                    w.save_active_request_internal(true, cx);
                }
            });
        })
        .detach();
    }

    pub fn save_active_request(&mut self, cx: &mut Context<Self>) {
        self.save_active_request_internal(false, cx);
    }

    fn save_active_request_internal(&mut self, silent: bool, cx: &mut Context<Self>) {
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
            s.save_request_with_options(
                saved_id,
                name,
                req,
                silent,
                move |new_saved_id, cx| {
                    ws.update(cx, |w, cx| {
                        if let Some(t) = w.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.saved_request_id = Some(new_saved_id);
                            t.custom_name = true;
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
