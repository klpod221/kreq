// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{workspace_store, RequestSubTab};
use crate::theme::Theme;
use crate::ui::{
    empty_state, form_field, select_field_sized, Button, ControlSize, SelectOption, TabItem, Tabs,
};
use gpui::{
    div, App, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
};
use kreq_core::models::{ApiKeyLocation, AuthConfig, BodyConfig, BodyKind};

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

    let active_sub = tab.active_req_tab;
    let params_count = tab.request.params.iter().filter(|r| r.enabled && !r.key.is_empty()).count();
    let headers_count = tab.request.headers.iter().filter(|r| r.enabled && !r.key.is_empty()).count();
    let auth_kind = match &tab.request.auth {
        AuthConfig::None => "none",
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

    let params_table = ws.params_table.clone();
    let headers_table = ws.headers_table.clone();
    let body_form_table = ws.body_form_table.clone();
    let body_editor = ws.body_editor.clone();
    let raw_ct_input = ws.raw_ct_input.clone();
    let bearer_input = ws.bearer_input.clone();
    let basic_user_input = ws.basic_user_input.clone();
    let basic_pass_input = ws.basic_pass_input.clone();
    let api_key_name_input = ws.api_key_name_input.clone();
    let api_key_value_input = ws.api_key_value_input.clone();

    let ws_p = ws_ent.clone();
    let ws_h = ws_ent.clone();
    let ws_a = ws_ent.clone();
    let ws_b = ws_ent.clone();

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
            .child(headers_table),
        RequestSubTab::Auth => {
            let ws_auth = ws_ent.clone();
            let auth_options = vec![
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
                    div().w(px_val(180.0)).child(select_field_sized(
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
                toolbar = toolbar.child(div().w(px_val(180.0)).child(raw_ct_input));
            }

            let inner = match body_kind {
                BodyKind::None => div()
                    .flex_1()
                    .child(empty_state(
                        "file-text",
                        "No request body",
                        "Choose JSON, Raw, or Form URL-Encoded above to send a payload.",
                        None,
                    ))
                    .into_any_element(),
                BodyKind::Json | BodyKind::Raw => div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body_editor)
                    .into_any_element(),
                BodyKind::FormUrlEncoded => div()
                    .id("req-form-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .child(body_form_table)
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
    };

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
                        .item(body_tab),
                ),
        )
        .child(body_content)
}

fn px_val(v: f32) -> gpui::Pixels {
    gpui::px(v)
}
