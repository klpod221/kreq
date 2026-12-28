// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store, ActiveModal};
use crate::theme::Theme;
use crate::ui::{icon, select_field_sized, Badge, Button, ControlSize, SelectOption};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};
use kreq_core::models::{HttpMethod, RequestProtocol};

pub fn render_url_bar(cx: &App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let ws_ent = workspace_store(cx);
    let ws = ws_ent.read(cx);
    let (
        protocol,
        method,
        loading,
        ws_connected,
        mcp_stdio,
        dirty,
        saved_req_id,
        url_input,
        mcp_args_input,
        request_name_input,
    ) = match ws.active_tab() {
        Some(tab) => (
            tab.request.protocol,
            tab.request.method,
            tab.loading,
            tab.ws_connected,
            tab.request.mcp_stdio,
            tab.dirty,
            tab.saved_request_id.clone(),
            ws.url_input.clone(),
            ws.mcp_args_input.clone(),
            ws.request_name_input.clone(),
        ),
        None => (
            RequestProtocol::Http,
            HttpMethod::Get,
            false,
            false,
            false,
            false,
            None,
            ws.url_input.clone(),
            ws.mcp_args_input.clone(),
            ws.request_name_input.clone(),
        ),
    };

    let (collection_info, folder_path) = {
        let store = app_store(cx).read(cx);
        let saved = saved_req_id
            .as_deref()
            .and_then(|sid| store.saved_requests.iter().find(|r| r.id == sid));
        let col = saved.and_then(|sr| {
            store
                .collections
                .iter()
                .find(|col| col.id == sr.collection_id)
                .map(|col| (col.id.clone(), col.name.clone()))
        });
        let folder = saved
            .map(|sr| sr.folder_path.trim().trim_matches('/').to_string())
            .filter(|f| !f.is_empty());
        (col, folder)
    };

    let auto_save = app_store(cx).read(cx).settings.auto_save;

    let breadcrumb_row = div()
        .w_full()
        .px_3()
        .py_1()
        .border_b_1()
        .border_color(c.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .min_w_0()
                .child(match collection_info {
                    Some((col_id, col_name)) => div()
                        .id("url-bar-breadcrumb-col")
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(c.surface_hover))
                        .on_click(move |_, _, cx| {
                            let cid = col_id.clone();
                            app_store(cx).update(cx, |s, cx| {
                                s.open_modal(ActiveModal::CollectionSettings(cid), cx);
                            });
                        })
                        .child(icon("folder", 12.0, c.accent))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.text_secondary)
                                .child(col_name),
                        )
                        .into_any_element(),
                    None => div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_1()
                        .child(icon("folder", 12.0, c.text_dim))
                        .child(div().text_xs().text_color(c.text_dim).child("Unsaved"))
                        .into_any_element(),
                })
                .when_some(folder_path, |el, folder| {
                    el.child(div().text_xs().text_color(c.text_dim).child("/"))
                        .child(div().text_xs().text_color(c.text_muted).child(folder))
                })
                .child(div().text_xs().text_color(c.text_dim).child("/"))
                .child(div().w(px(280.0)).min_w(px(140.0)).child(request_name_input))
                .when(dirty, |el| el.child(Badge::new("Modified").xs())),
        )
        .child(
            Button::new(
                "url-bar-autosave",
                if auto_save { "Auto Save: ON" } else { "Auto Save" },
            )
            .xs()
            .active(auto_save)
            .on_click(move |_, cx| {
                let mut now_on = false;
                app_store(cx).update(cx, |s, cx| {
                    s.toggle_auto_save(cx);
                    now_on = s.settings.auto_save;
                });
                if now_on {
                    workspace_store(cx).update(cx, |w, cx| w.schedule_auto_save(cx));
                }
            }),
        );

    let proto_options = vec![
        SelectOption::new("http", "HTTP"),
        SelectOption::new("ws", "WS"),
        SelectOption::new("mcp", "MCP"),
    ];

    let method_options: Vec<SelectOption> = HttpMethod::ALL
        .iter()
        .map(|m| SelectOption::new(m.as_str(), m.as_str()))
        .collect();

    let ws_proto = ws_ent.clone();
    let ws_method = ws_ent.clone();
    let ws_send = ws_ent.clone();
    let ws_save = ws_ent.clone();
    let ws_mcp_http = ws_ent.clone();
    let ws_mcp_stdio = ws_ent.clone();

    let mut bar = div()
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
            div().w(px(82.0)).flex_shrink_0().child(select_field_sized(
                "url-bar-protocol",
                proto_options,
                Some(protocol.as_str().to_string()),
                "HTTP",
                None,
                ControlSize::Md,
                move |val, _, cx| {
                    let p = match val.as_str() {
                        "ws" => RequestProtocol::WebSocket,
                        "mcp" => RequestProtocol::Mcp,
                        _ => RequestProtocol::Http,
                    };
                    ws_proto.update(cx, |w, cx| w.set_protocol(p, cx));
                },
            )),
        );

    match protocol {
        RequestProtocol::Http => {
            bar = bar
                .child(
                    div().w(px(108.0)).flex_shrink_0().child(select_field_sized(
                        "url-bar-method",
                        method_options,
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
                    Button::new("url-bar-cancel", "Stop")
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
                );
        }
        RequestProtocol::WebSocket => {
            let active = loading || ws_connected;
            bar = bar
                .child(div().flex_1().min_w_0().child(url_input))
                .child(if active {
                    Button::new("url-bar-ws-disconnect", "Disconnect")
                        .danger()
                        .icon("square")
                        .size(ControlSize::Md)
                        .on_click(move |_, cx| {
                            ws_send.update(cx, |w, cx| w.cancel_active_request(cx));
                        })
                } else {
                    Button::new("url-bar-ws-connect", "Connect")
                        .primary()
                        .icon("plug")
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
                );
        }
        RequestProtocol::Mcp => {
            bar = bar
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .flex_shrink_0()
                        .child(
                            Button::new("url-bar-mcp-http", "HTTP")
                                .sm()
                                .active(!mcp_stdio)
                                .on_click(move |_, cx| {
                                    ws_mcp_http.update(cx, |w, cx| w.set_mcp_stdio(false, cx));
                                }),
                        )
                        .child(
                            Button::new("url-bar-mcp-stdio", "Stdio")
                                .sm()
                                .active(mcp_stdio)
                                .on_click(move |_, cx| {
                                    ws_mcp_stdio.update(cx, |w, cx| w.set_mcp_stdio(true, cx));
                                }),
                        ),
                )
                .child(div().flex_1().min_w_0().child(url_input));
            if mcp_stdio {
                bar = bar.child(div().w(px(180.0)).flex_shrink_0().child(mcp_args_input));
            }
            bar = bar
                .child(if loading {
                    Button::new("url-bar-cancel", "Cancel")
                        .danger()
                        .icon("square")
                        .size(ControlSize::Md)
                        .on_click(move |_, cx| {
                            ws_send.update(cx, |w, cx| w.cancel_active_request(cx));
                        })
                } else {
                    Button::new("url-bar-mcp-discover", "Discover")
                        .primary()
                        .icon("plug")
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
                );
        }
    }

    div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(c.bg_primary)
        .child(breadcrumb_row)
        .child(bar)
}
