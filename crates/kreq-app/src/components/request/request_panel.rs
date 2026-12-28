// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{workspace_store, McpResultTab, RequestSubTab};
use crate::theme::Theme;
use crate::ui::{
    checkbox, divider, empty_state, form_field, select_field_sized, toggle_switch, Badge, Button,
    Card, ControlSize, ListRow, SectionHeader, SelectOption, SettingRow, TabItem, Tabs,
};
use gpui::{
    div, px, App, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
};
use kreq_core::models::{ApiKeyLocation, AuthConfig, BodyConfig, BodyKind, RequestProtocol};

pub fn render_request_panel(cx: &App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let ws_ent = workspace_store(cx);
    let ws = ws_ent.read(cx);

    let Some(tab) = ws.active_tab() else {
        return div().flex_1().child(empty_state(
            "globe",
            "No active request",
            "Open a new tab to start sending HTTP requests.",
            None,
        ));
    };

    let protocol = tab.request.protocol;
    let ws_connected = tab.ws_connected;
    let mcp_discovery = tab.mcp_discovery.clone();
    let mcp_selected_tool = tab.mcp_selected_tool;
    let mcp_calling = tab.mcp_calling;
    let mcp_result_tab = tab.mcp_result_tab;
    let ws_message_input = ws.ws_message_input.clone();
    let mcp_tool_args_editor = ws.mcp_tool_args_editor.clone();

    let active_sub = tab.active_req_tab;
    let params_count = tab
        .request
        .params
        .iter()
        .filter(|r| r.enabled && !r.key.is_empty())
        .count();
    let headers_count = tab
        .request
        .headers
        .iter()
        .filter(|r| r.enabled && !r.key.is_empty())
        .count();
    let auth_kind = match &tab.request.auth {
        AuthConfig::None => "none",
        AuthConfig::Inherit => "inherit",
        AuthConfig::Bearer { .. } => "bearer",
        AuthConfig::Basic { .. } => "basic",
        AuthConfig::ApiKey {
            location: ApiKeyLocation::Header,
            ..
        } => "api_key_header",
        AuthConfig::ApiKey {
            location: ApiKeyLocation::Query,
            ..
        } => "api_key_query",
    };
    let body_kind = tab.request.body.kind();
    let req_settings = tab.request.settings.clone();

    let params_table = ws.params_table.clone();
    let headers_table = ws.headers_table.clone();
    let body_form_table = ws.body_form_table.clone();
    let body_editor = ws.body_editor.clone();
    let graphql_vars_editor = ws.graphql_vars_editor.clone();
    let raw_ct_input = ws.raw_ct_input.clone();
    let binary_path_input = ws.binary_path_input.clone();
    let req_timeout_input = ws.req_timeout_input.clone();
    let req_proxy_input = ws.req_proxy_input.clone();
    let bearer_input = ws.bearer_input.clone();
    let basic_user_input = ws.basic_user_input.clone();
    let basic_pass_input = ws.basic_pass_input.clone();
    let api_key_name_input = ws.api_key_name_input.clone();
    let api_key_value_input = ws.api_key_value_input.clone();
    let extract_path_input = ws.extract_path_input.clone();
    let extract_var_input = ws.extract_var_input.clone();
    let extract_count = tab.request.extract_rules.iter().filter(|r| r.enabled).count();

    let ws_p = ws_ent.clone();
    let ws_h = ws_ent.clone();
    let ws_a = ws_ent.clone();
    let ws_b = ws_ent.clone();
    let ws_e = ws_ent.clone();
    let ws_s = ws_ent.clone();

    let mut params_tab = TabItem::new("req-sub-params", "Params")
        .active(active_sub == RequestSubTab::Params)
        .on_click(move |_, cx| {
            ws_p.update(cx, |w, cx| w.set_req_subtab(RequestSubTab::Params, cx));
        });
    if params_count > 0 {
        params_tab = params_tab.badge(params_count.to_string());
    }

    let mut headers_tab = TabItem::new("req-sub-headers", "Headers")
        .active(active_sub == RequestSubTab::Headers)
        .on_click(move |_, cx| {
            ws_h.update(cx, |w, cx| w.set_req_subtab(RequestSubTab::Headers, cx));
        });
    if headers_count > 0 {
        headers_tab = headers_tab.badge(headers_count.to_string());
    }

    let auth_tab = TabItem::new("req-sub-auth", "Auth")
        .active(active_sub == RequestSubTab::Auth)
        .on_click(move |_, cx| {
            ws_a.update(cx, |w, cx| w.set_req_subtab(RequestSubTab::Auth, cx));
        });

    let body_tab = TabItem::new("req-sub-body", "Body")
        .active(active_sub == RequestSubTab::Body)
        .on_click(move |_, cx| {
            ws_b.update(cx, |w, cx| w.set_req_subtab(RequestSubTab::Body, cx));
        });

    let mut extract_tab = TabItem::new("req-sub-extract", "Extract")
        .active(active_sub == RequestSubTab::Extract)
        .on_click(move |_, cx| {
            ws_e.update(cx, |w, cx| w.set_req_subtab(RequestSubTab::Extract, cx));
        });
    if extract_count > 0 {
        extract_tab = extract_tab.badge(extract_count.to_string());
    }

    let settings_tab = TabItem::new("req-sub-settings", "Settings")
        .active(active_sub == RequestSubTab::Settings)
        .on_click(move |_, cx| {
            ws_s.update(cx, |w, cx| w.set_req_subtab(RequestSubTab::Settings, cx));
        });

    let body_content = match active_sub {
        RequestSubTab::Params => div()
            .id("req-params-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3()
            .child(params_table),
        RequestSubTab::Headers => div()
            .id("req-headers-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3()
            .child(headers_table.clone()),
        RequestSubTab::Auth => {
            let ws_auth = ws_ent.clone();
            let auth_options = vec![
                SelectOption::new("inherit", "Inherit from Collection"),
                SelectOption::new("none", "No Auth"),
                SelectOption::new("bearer", "Bearer Token"),
                SelectOption::new("basic", "Basic Auth"),
                SelectOption::new("api_key_header", "API Key (Header)"),
                SelectOption::new("api_key_query", "API Key (Query Param)"),
            ];

            let mut panel = div()
                .id("req-auth-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_3()
                .flex()
                .flex_col()
                .gap_3()
                .child(form_field(
                    "Auth Type",
                    select_field_sized(
                        "auth-type-select",
                        auth_options,
                        Some(auth_kind.to_string()),
                        "No Auth",
                        Some("lock"),
                        ControlSize::Md,
                        move |val, _, cx| {
                            ws_auth.update(cx, |w, cx| w.set_auth_kind(&val, cx));
                        },
                    ),
                ));

            panel = match auth_kind {
                "bearer" => panel.child(form_field("Token", bearer_input)),
                "basic" => panel
                    .child(form_field("Username", basic_user_input))
                    .child(form_field("Password", basic_pass_input)),
                "api_key_header" | "api_key_query" => panel
                    .child(form_field("Key Name", api_key_name_input))
                    .child(form_field("Value", api_key_value_input)),
                "inherit" => panel.child(empty_state(
                    "layers",
                    "Inheriting from Collection",
                    "Uses the parent collection's Default Auth when sending this request.",
                    None,
                )),
                _ => panel.child(empty_state(
                    "lock",
                    "No authentication",
                    "Select an auth method above to attach credentials to this request.",
                    None,
                )),
            };
            panel
        }
        RequestSubTab::Body => {
            let ws_kind = ws_ent.clone();
            let ws_fmt = ws_ent.clone();
            let kind_options = vec![
                SelectOption::new(BodyKind::None.as_str(), "None"),
                SelectOption::new(BodyKind::Json.as_str(), "JSON"),
                SelectOption::new(BodyKind::Raw.as_str(), "Raw"),
                SelectOption::new(BodyKind::FormUrlEncoded.as_str(), "Form URL-Encoded"),
                SelectOption::new(BodyKind::Multipart.as_str(), "Multipart Form-Data"),
                SelectOption::new(BodyKind::Binary.as_str(), "Binary File"),
                SelectOption::new(BodyKind::GraphQl.as_str(), "GraphQL"),
            ];

            let mut toolbar = div()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(c.border_subtle)
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div().w(px(200.0)).child(select_field_sized(
                        "body-kind-select",
                        kind_options,
                        Some(body_kind.as_str().to_string()),
                        "None",
                        Some("code"),
                        ControlSize::Sm,
                        move |val, _, cx| {
                            let kind = BodyKind::from_str_lossy(&val);
                            ws_kind.update(cx, |w, cx| w.set_body_kind(kind, cx));
                        },
                    )),
                );

            if matches!(tab.request.body, BodyConfig::Json { .. }) {
                toolbar = toolbar.child(
                    Button::new("body-format-json", "Format JSON")
                        .sm()
                        .icon("code")
                        .on_click(move |_, cx| {
                            ws_fmt.update(cx, |w, cx| w.format_json_body(cx));
                        }),
                );
            } else if matches!(tab.request.body, BodyConfig::Raw { .. }) {
                toolbar = toolbar.child(div().w(px(180.0)).child(raw_ct_input));
            } else if matches!(tab.request.body, BodyConfig::Multipart { .. }) {
                let ws_add_txt = ws_ent.clone();
                let ws_add_file = ws_ent.clone();
                toolbar = toolbar.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            Button::new("mp-add-text", "Add Field")
                                .xs()
                                .icon("plus")
                                .on_click(move |_, cx| {
                                    ws_add_txt.update(cx, |w, cx| {
                                        w.add_multipart_field(
                                            false,
                                            "field".to_string(),
                                            "value".to_string(),
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .child(
                            Button::new("mp-add-file", "Add File")
                                .xs()
                                .icon("upload")
                                .on_click(move |_, cx| {
                                    if let Some(path) = rfd::FileDialog::new().pick_file() {
                                        let key = "file".to_string();
                                        let path_str = path.to_string_lossy().to_string();
                                        ws_add_file.update(cx, |w, cx| {
                                            w.add_multipart_field(true, key, path_str, cx);
                                        });
                                    }
                                }),
                        ),
                );
            }

            let inner = match &tab.request.body {
                BodyConfig::None => div()
                    .flex_1()
                    .child(empty_state(
                        "file-text",
                        "No request body",
                        "Choose JSON, Raw, Form, Multipart, Binary, or GraphQL above.",
                        None,
                    ))
                    .into_any_element(),
                BodyConfig::Json { .. } | BodyConfig::Raw { .. } => div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body_editor)
                    .into_any_element(),
                BodyConfig::FormUrlEncoded { .. } => div()
                    .id("req-form-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .child(body_form_table)
                    .into_any_element(),
                BodyConfig::Multipart { fields } => {
                    let fields = fields.clone();
                    if fields.is_empty() {
                        div()
                            .flex_1()
                            .child(empty_state(
                                "upload",
                                "No multipart fields",
                                "Click Add Field or Add File above to build a multipart/form-data payload.",
                                None,
                            ))
                            .into_any_element()
                    } else {
                        let ws_mp = ws_ent.clone();
                        div()
                            .id("req-mp-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_3()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(fields.into_iter().enumerate().map(|(idx, f)| {
                                let ws_t = ws_mp.clone();
                                let ws_pick = ws_mp.clone();
                                let ws_rm = ws_mp.clone();
                                div()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(c.border_subtle)
                                    .bg(c.bg_secondary)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(checkbox(
                                        SharedString::from(format!("mp-chk-{idx}")),
                                        "",
                                        f.enabled,
                                        move |_, cx| {
                                            ws_t.update(cx, |w, cx| {
                                                w.toggle_multipart_field(idx, cx);
                                            });
                                        },
                                    ))
                                    .child(
                                        div()
                                            .w(px(120.0))
                                            .truncate()
                                            .text_xs()
                                            .text_color(c.accent)
                                            .child(f.key),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .text_color(c.text_secondary)
                                            .child(f.value),
                                    )
                                    .child(if f.is_file {
                                        Button::new(
                                            SharedString::from(format!("mp-pick-{idx}")),
                                            "Change File",
                                        )
                                        .xs()
                                        .icon("folder-open")
                                        .on_click(move |_, cx| {
                                            if let Some(p) = rfd::FileDialog::new().pick_file() {
                                                let s = p.to_string_lossy().to_string();
                                                ws_pick.update(cx, |w, cx| {
                                                    w.set_multipart_file_path(idx, s, cx);
                                                });
                                            }
                                        })
                                        .into_any_element()
                                    } else {
                                        div().text_xs().text_color(c.text_dim).child("text").into_any_element()
                                    })
                                    .child(
                                        Button::icon_only(
                                            SharedString::from(format!("mp-rm-{idx}")),
                                            "trash-2",
                                        )
                                        .xs()
                                        .danger()
                                        .on_click(move |_, cx| {
                                            ws_rm.update(cx, |w, cx| {
                                                w.remove_multipart_field(idx, cx);
                                            });
                                        }),
                                    )
                            }))
                            .into_any_element()
                    }
                }
                BodyConfig::Binary { .. } => {
                    let ws_bin = ws_ent.clone();
                    div()
                        .id("req-bin-scroll")
                        .flex_1()
                        .min_h_0()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(form_field(
                            "Binary File Path",
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().child(binary_path_input))
                                .child(
                                    Button::new("bin-pick-file", "Browse...")
                                        .md()
                                        .icon("folder-open")
                                        .on_click(move |_, cx| {
                                            if let Some(p) = rfd::FileDialog::new().pick_file() {
                                                let s = p.to_string_lossy().to_string();
                                                ws_bin.update(cx, |w, cx| {
                                                    w.set_binary_path(s, cx);
                                                });
                                            }
                                        }),
                                ),
                        ))
                        .child(
                            div().text_xs().text_color(c.text_dim).child(
                                "Sends raw file bytes with Content-Type: application/octet-stream unless overridden in Headers.",
                            ),
                        )
                        .into_any_element()
                }
                BodyConfig::GraphQl { .. } => div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .border_b_1()
                                    .border_color(c.border_subtle)
                                    .child("Query"),
                            )
                            .child(body_editor),
                    )
                    .child(
                        div()
                            .h(px(140.0))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .border_t_1()
                            .border_color(c.border_subtle)
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .border_b_1()
                                    .border_color(c.border_subtle)
                                    .child("Variables (JSON)"),
                            )
                            .child(graphql_vars_editor),
                    )
                    .into_any_element(),
            };

            div()
                .id("req-body-container")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(toolbar)
                .child(inner)
        }
        RequestSubTab::Extract => {
            let ws_add = ws_ent.clone();
            let rules = tab.request.extract_rules.clone();
            let mut panel = div()
                .id("req-extract-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_3()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .child(form_field("JSONPath (e.g. $.data.token)", extract_path_input)),
                        )
                        .child(
                            div()
                                .w(px(170.0))
                                .child(form_field("Target Env Var", extract_var_input)),
                        )
                        .child(
                            Button::new("ext-add-btn", "Add Rule")
                                .primary()
                                .sm()
                                .icon("plus")
                                .on_click(move |_, cx| {
                                    ws_add.update(cx, |w, cx| w.add_extract_rule(cx));
                                }),
                        ),
                );
            if rules.is_empty() {
                panel = panel.child(empty_state(
                    "zap",
                    "No variable extraction rules",
                    "Automatically extract values from JSON responses into your active Environment (response chaining).",
                    None,
                ));
            } else {
                let ws_r = ws_ent.clone();
                panel = panel.children(rules.into_iter().enumerate().map(|(idx, r)| {
                    let ws_t = ws_r.clone();
                    let ws_rm = ws_r.clone();
                    div()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .border_1()
                        .border_color(c.border_subtle)
                        .bg(c.bg_secondary)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(checkbox(
                            SharedString::from(format!("ext-chk-{idx}")),
                            "",
                            r.enabled,
                            move |_, cx| {
                                ws_t.update(cx, |w, cx| w.toggle_extract_rule(idx, cx));
                            },
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(c.text_secondary)
                                .child(r.json_path),
                        )
                        .child(div().text_xs().text_color(c.text_dim).child("→"))
                        .child(
                            div()
                                .w(px(140.0))
                                .truncate()
                                .text_xs()
                                .text_color(c.accent)
                                .child(format!("{{{{{}}}}}", r.target_var)),
                        )
                        .child(
                            Button::icon_only(
                                SharedString::from(format!("ext-rm-{idx}")),
                                "trash-2",
                            )
                            .xs()
                            .danger()
                            .on_click(move |_, cx| {
                                ws_rm.update(cx, |w, cx| w.remove_extract_rule(idx, cx));
                            }),
                        )
                }));
            }
            panel
        }
        RequestSubTab::Settings => {
            let ws_redir = ws_ent.clone();
            let ws_ssl = ws_ent.clone();
            let ws_ck = ws_ent.clone();
            div()
                .id("req-settings-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    SectionHeader::new("Request Options")
                        .icon("settings")
                        .description("Per-request overrides for timeout, proxy, TLS, and cookies."),
                )
                .child(
                    Card::new()
                        .child(
                            SettingRow::new("Timeout (ms)")
                                .description("Minimum 1000ms.")
                                .control(div().w(px(120.0)).child(req_timeout_input)),
                        )
                        .child(divider(cx))
                        .child(
                            SettingRow::new("Proxy URL Override")
                                .description("Overrides the global proxy from Settings.")
                                .control(div().w(px(260.0)).child(req_proxy_input)),
                        )
                        .child(divider(cx))
                        .child(
                            SettingRow::new("Follow Redirects")
                                .description("Follow up to 10 HTTP redirects.")
                                .control(toggle_switch(
                                    "req-opt-redirects",
                                    req_settings.follow_redirects,
                                    move |_, cx| {
                                        ws_redir.update(cx, |w, cx| w.toggle_req_redirects(cx));
                                    },
                                )),
                        )
                        .child(divider(cx))
                        .child(
                            SettingRow::new("Verify SSL Certificates")
                                .description("Disable only for local self-signed dev servers.")
                                .control(toggle_switch(
                                    "req-opt-ssl",
                                    req_settings.verify_ssl,
                                    move |_, cx| {
                                        ws_ssl.update(cx, |w, cx| w.toggle_req_verify_ssl(cx));
                                    },
                                )),
                        )
                        .child(divider(cx))
                        .child(
                            SettingRow::new("Use Session Cookie Jar")
                                .description("Send and store cookies across requests.")
                                .control(toggle_switch(
                                    "req-opt-cookies",
                                    req_settings.use_cookie_jar,
                                    move |_, cx| {
                                        ws_ck.update(cx, |w, cx| w.toggle_req_cookie_jar(cx));
                                    },
                                )),
                        ),
                )
        }
    };

    if protocol == RequestProtocol::WebSocket {
        let ws_send_msg = ws_ent.clone();
        let ws_msg_tab = ws_ent.clone();
        let ws_hdr_tab = ws_ent.clone();
        let ws_auth_tab = ws_ent.clone();
        let sub = if matches!(
            active_sub,
            RequestSubTab::Headers | RequestSubTab::Auth | RequestSubTab::Body
        ) {
            active_sub
        } else {
            RequestSubTab::Body
        };
        let content = match sub {
            RequestSubTab::Headers => div()
                .id("ws-headers-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_3()
                .child(headers_table)
                .into_any_element(),
            RequestSubTab::Auth => body_content.into_any_element(),
            _ => div()
                .flex_1()
                .min_h_0()
                .p_3()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.text_muted)
                                .child("Send WebSocket Message"),
                        )
                        .child(if ws_connected {
                            Badge::new("Connected").xs().success()
                        } else {
                            Badge::new("Disconnected").xs()
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(ws_message_input))
                        .child(
                            Button::new("ws-panel-send", "Send")
                                .sm()
                                .primary()
                                .icon("zap")
                                .on_click(move |_, cx| {
                                    ws_send_msg.update(cx, |w, cx| w.send_ws_message(cx));
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c.text_dim)
                        .child("Click Connect in the URL bar first, then send messages here (or press Enter). Headers and Auth tabs support {{var}} from your active Environment."),
                )
                .into_any_element(),
        };

        return div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .child(
                div()
                    .px_3()
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .child(
                        Tabs::underline()
                            .size(ControlSize::Sm)
                            .item(
                                TabItem::new("ws-sub-msg", "Message")
                                    .active(sub == RequestSubTab::Body)
                                    .on_click(move |_, cx| {
                                        ws_msg_tab.update(cx, |w, cx| {
                                            w.set_req_subtab(RequestSubTab::Body, cx)
                                        });
                                    }),
                            )
                            .item(
                                TabItem::new("ws-sub-hdr", "Headers")
                                    .active(sub == RequestSubTab::Headers)
                                    .on_click(move |_, cx| {
                                        ws_hdr_tab.update(cx, |w, cx| {
                                            w.set_req_subtab(RequestSubTab::Headers, cx)
                                        });
                                    }),
                            )
                            .item(
                                TabItem::new("ws-sub-auth", "Auth")
                                    .active(sub == RequestSubTab::Auth)
                                    .on_click(move |_, cx| {
                                        ws_auth_tab.update(cx, |w, cx| {
                                            w.set_req_subtab(RequestSubTab::Auth, cx)
                                        });
                                    }),
                            ),
                    ),
            )
            .child(content);
    }

    if protocol == RequestProtocol::Mcp {
        let ws_disc_tab = ws_ent.clone();
        let ws_auth_tab = ws_ent.clone();
        let sub = if active_sub == RequestSubTab::Auth {
            RequestSubTab::Auth
        } else {
            RequestSubTab::Body
        };

        let content = if sub == RequestSubTab::Auth {
            body_content.into_any_element()
        } else if let Some(disc) = mcp_discovery {
            let ws_t = ws_ent.clone();
            let ws_r = ws_ent.clone();
            let ws_p = ws_ent.clone();
            let ws_call = ws_ent.clone();
            let tools = disc.tools;
            let resources = disc.resources;
            let prompts = disc.prompts;

            let inner = match mcp_result_tab {
                McpResultTab::Tools => {
                    if tools.is_empty() {
                        div()
                            .flex_1()
                            .child(empty_state(
                                "wrench",
                                "No tools reported",
                                "This MCP server did not expose any tools.",
                                None,
                            ))
                            .into_any_element()
                    } else {
                        let active_tool = mcp_selected_tool.and_then(|i| tools.get(i)).cloned();
                        let list = div()
                            .id("mcp-panel-tools-scroll")
                            .w(px(230.0))
                            .flex_shrink_0()
                            .h_full()
                            .overflow_y_scroll()
                            .border_r_1()
                            .border_color(c.border_subtle)
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .children(tools.into_iter().enumerate().map(|(idx, t)| {
                                let is_sel = mcp_selected_tool == Some(idx);
                                let ws_sel = ws_ent.clone();
                                ListRow::new(SharedString::from(format!("mcp-t-{idx}")))
                                    .selected(is_sel)
                                    .compact()
                                    .leading(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(c.text_primary)
                                                    .truncate()
                                                    .child(t.name),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(c.text_dim)
                                                    .truncate()
                                                    .child(t.description),
                                            ),
                                    )
                                    .on_click(move |_, cx| {
                                        ws_sel.update(cx, |w, cx| w.select_mcp_tool(idx, cx));
                                    })
                            }));

                        let detail = div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p_3()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(c.text_primary)
                                                    .child(
                                                        active_tool
                                                            .as_ref()
                                                            .map(|t| t.name.clone())
                                                            .unwrap_or_else(|| "Select a tool".to_string()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(c.text_dim)
                                                    .truncate()
                                                    .child(
                                                        active_tool
                                                            .as_ref()
                                                            .map(|t| t.description.clone())
                                                            .unwrap_or_default(),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        Button::new(
                                            "mcp-panel-call",
                                            if mcp_calling { "Calling..." } else { "Call Tool" },
                                        )
                                        .sm()
                                        .primary()
                                        .icon("play")
                                        .on_click(move |_, cx| {
                                            ws_call
                                                .update(cx, |w, cx| w.call_active_mcp_tool(cx));
                                        }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(c.border_subtle)
                                    .overflow_hidden()
                                    .child(mcp_tool_args_editor),
                            );

                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_row()
                            .child(list)
                            .child(detail)
                            .into_any_element()
                    }
                }
                McpResultTab::Resources => div()
                    .id("mcp-panel-res-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(resources.into_iter().map(|r| {
                        Card::new()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .child(r.name),
                            )
                            .child(div().text_xs().text_color(c.text_dim).child(r.uri))
                    }))
                    .into_any_element(),
                McpResultTab::Prompts => div()
                    .id("mcp-panel-prompts-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(prompts.into_iter().map(|p| {
                        Card::new()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .child(p.name),
                            )
                            .child(div().text_xs().text_color(c.text_dim).child(p.description))
                    }))
                    .into_any_element(),
            };

            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(c.border_subtle)
                        .child(
                            Tabs::new()
                                .item(
                                    TabItem::new("mcp-rt-tools", "Tools")
                                        .active(mcp_result_tab == McpResultTab::Tools)
                                        .on_click(move |_, cx| {
                                            ws_t.update(cx, |w, cx| {
                                                w.set_mcp_result_tab(McpResultTab::Tools, cx)
                                            });
                                        }),
                                )
                                .item(
                                    TabItem::new("mcp-rt-res", "Resources")
                                        .active(mcp_result_tab == McpResultTab::Resources)
                                        .on_click(move |_, cx| {
                                            ws_r.update(cx, |w, cx| {
                                                w.set_mcp_result_tab(McpResultTab::Resources, cx)
                                            });
                                        }),
                                )
                                .item(
                                    TabItem::new("mcp-rt-prompts", "Prompts")
                                        .active(mcp_result_tab == McpResultTab::Prompts)
                                        .on_click(move |_, cx| {
                                            ws_p.update(cx, |w, cx| {
                                                w.set_mcp_result_tab(McpResultTab::Prompts, cx)
                                            });
                                        }),
                                ),
                        ),
                )
                .child(inner)
                .into_any_element()
        } else {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "plug",
                    "Not connected to MCP server",
                    "Enter an HTTP MCP URL or Stdio command above and click Discover. Auth tab supports {{var}} Bearer tokens.",
                    None,
                ))
                .into_any_element()
        };

        return div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .child(
                div()
                    .px_3()
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .child(
                        Tabs::underline()
                            .size(ControlSize::Sm)
                            .item(
                                TabItem::new("mcp-sub-disc", "Discover & Call")
                                    .active(sub == RequestSubTab::Body)
                                    .on_click(move |_, cx| {
                                        ws_disc_tab.update(cx, |w, cx| {
                                            w.set_req_subtab(RequestSubTab::Body, cx)
                                        });
                                    }),
                            )
                            .item(
                                TabItem::new("mcp-sub-auth", "Auth")
                                    .active(sub == RequestSubTab::Auth)
                                    .on_click(move |_, cx| {
                                        ws_auth_tab.update(cx, |w, cx| {
                                            w.set_req_subtab(RequestSubTab::Auth, cx)
                                        });
                                    }),
                            ),
                    ),
            )
            .child(content);
    }

    div()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(c.bg_primary)
        .child(
            div()
                .px_3()
                .border_b_1()
                .border_color(c.border_subtle)
                .child(
                    Tabs::underline()
                        .size(ControlSize::Sm)
                        .item(params_tab)
                        .item(headers_tab)
                        .item(auth_tab)
                        .item(body_tab)
                        .item(extract_tab)
                        .item(settings_tab),
                ),
        )
        .child(body_content)
}
