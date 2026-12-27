// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store, ActiveModal};
use crate::theme::Theme;
use crate::ui::{select_field_sized, Button, ControlSize, SelectOption};
use gpui::{div, px, App, IntoElement, ParentElement, Styled};
use kreq_core::models::HttpMethod;

pub fn render_url_bar(cx: &App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let ws_ent = workspace_store(cx);
    let ws = ws_ent.read(cx);
    let (method, loading, url_input) = match ws.active_tab() {
        Some(tab) => (tab.request.method, tab.loading, ws.url_input.clone()),
        None => (HttpMethod::Get, false, ws.url_input.clone()),
    };

    let options: Vec<SelectOption> = HttpMethod::ALL
        .iter()
        .map(|m| SelectOption::new(m.as_str(), m.as_str()))
        .collect();

    let ws_method = ws_ent.clone();
    let ws_send = ws_ent.clone();
    let ws_save = ws_ent.clone();

    div()
        .w_full()
        .flex_shrink_0()
        .px_3()
        .py_2()
        .bg(c.bg_primary)
        .border_b_1()
        .border_color(c.border_subtle)
        .flex()
        .items_center()
        .gap_2()
        .child(
            div().w(px(110.0)).flex_shrink_0().child(select_field_sized(
                "url-bar-method",
                options,
                Some(method.as_str().to_string()),
                "GET",
                None,
                ControlSize::Md,
                move |val, _, cx| {
                    let m = HttpMethod::from_str_lossy(&val);
                    ws_method.update(cx, |w, cx| w.set_method(m, cx));
                },
            )),
        )
        .child(div().flex_1().min_w_0().child(url_input))
        .child(if loading {
            Button::new("url-bar-cancel", "Cancel")
                .danger()
                .icon("square")
                .size(ControlSize::Md)
                .on_click(move |_, cx| {
                    ws_send.update(cx, |w, cx| w.cancel_active_request(cx));
                })
        } else {
            Button::new("url-bar-send", "Send")
                .primary()
                .icon("play")
                .size(ControlSize::Md)
                .on_click(move |_, cx| {
                    ws_send.update(cx, |w, cx| w.send_active_request(cx));
                })
        })
        .child(
            Button::new("url-bar-save", "Save")
                .icon("save")
                .size(ControlSize::Md)
                .on_click(move |_, cx| {
                    ws_save.update(cx, |w, cx| w.save_active_request(cx));
                }),
        )
        .child(
            Button::icon_only("url-bar-code", "code")
                .size(ControlSize::Md)
                .on_click(move |_, cx| {
                    app_store(cx).update(cx, |s, cx| s.open_modal(ActiveModal::CodeGen, cx));
                }),
        )
}
