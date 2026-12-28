// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store, ResponseSubTab};
use crate::theme::Theme;
use crate::ui::{
    alert_box, context_menu_store, empty_state, AlertKind, Badge, Button, ContextMenuItem,
    ControlSize, ProgressBar, TabItem, Tabs, ToastKind,
};
use chrono::{DateTime, Local};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, ClipboardItem, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};
use kreq_core::models::RequestProtocol;
use kreq_core::realtime::{StreamDirection, StreamEvent};

fn format_ts(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&Local).format("%H:%M:%S%.3f").to_string())
        .unwrap_or_default()
}

fn render_stream_log(
    events: &[StreamEvent],
    ai_preview: &str,
    c: klpod221_ui::theme::ThemeColors,
    ws_clear: gpui::Entity<crate::state::WorkspaceStore>,
) -> gpui::AnyElement {
    let preview_box = if !ai_preview.is_empty() {
        let preview_text = ai_preview.to_string();
        let copy_text = preview_text.clone();
        Some(
            div()
                .w_full()
                .max_h(px(180.0))
                .flex_shrink_0()
                .rounded_md()
                .border_1()
                .border_color(c.accent_border)
                .bg(c.bg_secondary)
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .px_2p5()
                        .py_1()
                        .border_b_1()
                        .border_color(c.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(Badge::new("AI Stream Preview").xs().accent())
                        .child(
                            Button::new("resp-ai-copy", "Copy")
                                .xs()
                                .icon("copy")
                                .on_click(move |_, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_text.clone(),
                                    ));
                                    app_store(cx).update(cx, |s, cx| {
                                        s.push_toast(
                                            ToastKind::Success,
                                            "Stream output copied",
                                            cx,
                                        );
                                    });
                                }),
                        ),
                )
                .child(
                    div()
                        .id("resp-ai-preview-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p_2p5()
                        .text_xs()
                        .text_color(c.text_primary)
                        .child(preview_text),
                ),
        )
    } else {
        None
    };

    let list = if events.is_empty() {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(empty_state(
                "radio",
                "No stream events yet",
                "Events will appear here in real time as they arrive.",
                None,
            ))
            .into_any_element()
    } else {
        div()
            .id("resp-stream-events-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .children(events.iter().rev().enumerate().map(|(idx, ev)| {
                let badge = match ev.direction {
                    StreamDirection::Incoming => Badge::new("IN").xs().success(),
                    StreamDirection::Outgoing => Badge::new("OUT").xs().accent(),
                    StreamDirection::System => Badge::new("SYS").xs(),
                };
                div()
                    .id(SharedString::from(format!("resp-ev-{idx}")))
                    .w_full()
                    .px_2p5()
                    .py_1p5()
                    .rounded_md()
                    .bg(c.bg_secondary)
                    .border_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .child(format_ts(ev.timestamp_ms)),
                    )
                    .child(div().flex_shrink_0().child(badge))
                    .when_some(ev.event_type.clone(), |el, t| {
                        el.child(div().flex_shrink_0().child(Badge::new(t).xs()))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(c.text_primary)
                            .child(ev.payload.clone()),
                    )
            }))
            .into_any_element()
    };

    div()
        .flex_1()
        .min_h_0()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .when_some(preview_box, |el, b| el.child(b))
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
                        .child(format!("{} event(s)", events.len())),
                )
                .child(
                    Button::new("resp-stream-clear", "Clear")
                        .xs()
                        .icon("trash-2")
                        .on_click(move |_, cx| {
                            ws_clear.update(cx, |w, cx| w.clear_stream_events(cx));
                        }),
                ),
        )
        .child(list)
        .into_any_element()
}

pub fn render_response_panel(cx: &App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let ws_ent = workspace_store(cx);
    let ws = ws_ent.read(cx);

    let Some(tab) = ws.active_tab() else {
        return div().flex_1().bg(c.bg_primary);
    };

    if tab.request.protocol == RequestProtocol::WebSocket {
        let status_badge = if tab.ws_connected {
            Badge::new("Connected").sm().success()
        } else if tab.loading {
            Badge::new("Connecting...").sm().accent()
        } else {
            Badge::new("Disconnected").sm()
        };
        let events = tab.stream_events.clone();
        let err = tab.error.clone();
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
                    .py_2()
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(status_badge)
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("WebSocket Event Log"),
                    ),
            )
            .when_some(err, |el, e| {
                el.child(div().p_3().child(alert_box(AlertKind::Error, e)))
            })
            .child(render_stream_log(&events, "", c, ws_ent.clone()));
    }

    if tab.request.protocol == RequestProtocol::Mcp {
        let server_badge = tab.mcp_discovery.as_ref().map(|d| {
            let label = if d.server_info.version.is_empty() {
                d.server_info.name.clone()
            } else {
                format!("{} v{}", d.server_info.name, d.server_info.version)
            };
            Badge::new(label).sm().success()
        });
        let last_out = tab.mcp_last_output.clone();
        let mcp_formatted = tab.mcp_formatted;
        let err = tab.error.clone();
        let response_editor = ws.response_editor.clone();
        let ws_fmt = ws_ent.clone();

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
                    .py_2()
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        server_badge
                            .unwrap_or_else(|| Badge::new("MCP Disconnected").sm()),
                    )
                    .when_some(last_out.clone(), |el, out| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new(
                                        "mcp-fmt-toggle",
                                        if mcp_formatted { "Formatted" } else { "Raw" },
                                    )
                                    .xs()
                                    .active(mcp_formatted)
                                    .on_click(move |_, cx| {
                                        ws_fmt.update(cx, |w, cx| w.toggle_mcp_formatted(cx));
                                    }),
                                )
                                .child(
                                    Button::new("mcp-resp-copy", "Copy")
                                        .xs()
                                        .icon("copy")
                                        .on_click(move |_, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                out.clone(),
                                            ));
                                            app_store(cx).update(cx, |s, cx| {
                                                s.push_toast(
                                                    ToastKind::Success,
                                                    "Result copied",
                                                    cx,
                                                );
                                            });
                                        }),
                                ),
                        )
                    }),
            )
            .when_some(err, |el, e| {
                el.child(div().p_3().child(alert_box(AlertKind::Error, e)))
            })
            .child(if last_out.is_some() {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .p_2()
                    .child(response_editor)
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(empty_state(
                        "terminal",
                        "No tool output yet",
                        "Discover tools and click Call Tool to inspect the JSON result here.",
                        None,
                    ))
                    .into_any_element()
            });
    }

    if tab.loading && !tab.is_streaming {
        let ws_cancel = ws_ent.clone();
        return div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(c.bg_primary)
            .p_6()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .w(px(260.0))
                    .child(ProgressBar::new(0.65).size(ControlSize::Sm)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(c.text_muted)
                    .child("Sending request..."),
            )
            .child(
                Button::new("resp-cancel-btn", "Cancel")
                    .danger()
                    .sm()
                    .icon("square")
                    .on_click(move |_, cx| {
                        ws_cancel.update(cx, |w, cx| w.cancel_active_request(cx));
                    }),
            );
    }

    if let Some(err) = &tab.error {
        return div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(c.bg_primary)
            .p_4()
            .child(alert_box(AlertKind::Error, err.clone()));
    }

    let Some(resp) = &tab.response else {
        return div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(c.bg_primary)
            .flex()
            .items_center()
            .justify_center()
            .child(empty_state(
                "zap",
                "Ready to send",
                "Enter a URL above and click Send (or press Ctrl+Enter).",
                None,
            ));
    };

    let status_label = if resp.status_text.is_empty() {
        resp.status.to_string()
    } else {
        format!("{} {}", resp.status, resp.status_text)
    };
    let status_badge = {
        let b = Badge::new(status_label).sm();
        if (200..300).contains(&resp.status) {
            b.success()
        } else if resp.status >= 400 {
            b.danger()
        } else {
            b.accent()
        }
    };

    let time_text = format!("{} ms", resp.elapsed_ms);
    let size_text = resp.format_size();
    let header_count = resp.headers.len();
    let cookie_count = resp.cookies.len();
    let active_sub = tab.active_res_tab;
    let pretty = tab.pretty_response;
    let headers = resp.headers.clone();
    let cookies = resp.cookies.clone();
    let copy_text = if pretty {
        resp.pretty_body()
    } else {
        resp.body_text_lossy()
    };
    let copy_text_btn = copy_text.clone();
    let save_bytes = resp.body_bytes.clone();
    let save_filename = resp.detected_filename();
    let is_html = resp.headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("content-type") && v.to_ascii_lowercase().contains("html")
    }) || {
        let t = resp.body_text_lossy();
        let tl = t.trim_start().to_ascii_lowercase();
        tl.starts_with("<!doctype html") || tl.starts_with("<html")
    };
    let preview_bytes = resp.body_bytes.clone();

    let search_open = ws.resp_search_open;
    let search_input = ws.resp_search_input.clone();
    let search_query = search_input.read(cx).value().trim().to_string();
    let match_count = if search_open && !search_query.is_empty() {
        let q_lower = search_query.to_ascii_lowercase();
        copy_text
            .to_ascii_lowercase()
            .matches(&q_lower)
            .count()
    } else {
        0
    };

    let response_editor = ws.response_editor.clone();
    let is_streaming = tab.is_streaming;
    let stream_events = tab.stream_events.clone();
    let ai_stream_text = tab.ai_stream_text.clone();
    let has_stream = is_streaming || !stream_events.is_empty();
    let ws_body = ws_ent.clone();
    let ws_stream = ws_ent.clone();
    let ws_hdrs = ws_ent.clone();
    let ws_ck = ws_ent.clone();
    let ws_pretty = ws_ent.clone();
    let ws_search = ws_ent.clone();
    let ws_search_close = ws_ent.clone();
    let ws_stop = ws_ent.clone();
    let ws_clear = ws_ent.clone();

    let summary_bar = div()
        .px_3()
        .py_2()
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
                .gap_3()
                .child(status_badge)
                .when(is_streaming, |el| {
                    el.child(Badge::new("Streaming...").xs().accent())
                })
                .child(div().text_xs().text_color(c.text_muted).child(time_text))
                .child(div().text_xs().text_color(c.text_muted).child(size_text)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .when(is_streaming, |el| {
                    el.child(
                        Button::new("resp-stream-stop", "Stop")
                            .xs()
                            .danger()
                            .icon("square")
                            .on_click(move |_, cx| {
                                ws_stop.update(cx, |w, cx| w.cancel_active_request(cx));
                            }),
                    )
                })
                .when(is_html, |el| {
                    el.child(
                        Button::new("resp-open-browser", "Open in Browser")
                            .xs()
                            .icon("external-link")
                            .on_click(move |_, cx| {
                                let path = std::env::temp_dir().join("kreq-preview.html");
                                let res = std::fs::write(&path, &preview_bytes)
                                    .and_then(|()| open::that(&path));
                                if let Err(e) = res {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.push_toast(
                                            ToastKind::Error,
                                            format!("Preview failed: {e}"),
                                            cx,
                                        );
                                    });
                                }
                            }),
                    )
                })
                .child(
                    Button::new("resp-pretty-toggle", if pretty { "Pretty" } else { "Raw" })
                        .xs()
                        .active(pretty)
                        .on_click(move |_, cx| {
                            ws_pretty.update(cx, |w, cx| w.toggle_pretty_response(cx));
                        }),
                )
                .child(
                    Button::icon_only("resp-search-btn", "search")
                        .xs()
                        .active(search_open)
                        .on_click(move |_, cx| {
                            ws_search.update(cx, |w, cx| w.toggle_resp_search(cx));
                        }),
                )
                .child(
                    Button::new("resp-save-btn", "Save")
                        .xs()
                        .icon("save")
                        .on_click(move |_, cx| {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name(save_filename)
                                .save_file()
                            {
                                match std::fs::write(&path, &save_bytes) {
                                    Ok(()) => {
                                        app_store(cx).update(cx, |s, cx| {
                                            s.push_toast(
                                                ToastKind::Success,
                                                format!("Saved to {}", path.display()),
                                                cx,
                                            );
                                        });
                                    }
                                    Err(e) => {
                                        app_store(cx).update(cx, |s, cx| {
                                            s.push_toast(
                                                ToastKind::Error,
                                                format!("Save failed: {e}"),
                                                cx,
                                            );
                                        });
                                    }
                                }
                            }
                        }),
                )
                .child(
                    Button::new("resp-copy-btn", "Copy")
                        .xs()
                        .icon("copy")
                        .on_click(move |_, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_text_btn.clone()));
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Success, "Response copied", cx);
                            });
                        }),
                ),
        );

    let mut cookies_tab = TabItem::new("res-sub-cookies", "Cookies")
        .active(active_sub == ResponseSubTab::Cookies)
        .on_click(move |_, cx| {
            ws_ck.update(cx, |w, cx| w.set_res_subtab(ResponseSubTab::Cookies, cx));
        });
    if cookie_count > 0 {
        cookies_tab = cookies_tab.badge(cookie_count.to_string());
    }

    let mut tabs = Tabs::underline()
        .size(ControlSize::Sm)
        .item(
            TabItem::new("res-sub-body", "Body")
                .active(active_sub == ResponseSubTab::Body)
                .on_click(move |_, cx| {
                    ws_body.update(cx, |w, cx| w.set_res_subtab(ResponseSubTab::Body, cx));
                }),
        );
    if has_stream {
        tabs = tabs.item(
            TabItem::new("res-sub-stream", "Stream")
                .badge(stream_events.len().to_string())
                .active(active_sub == ResponseSubTab::Stream)
                .on_click(move |_, cx| {
                    ws_stream.update(cx, |w, cx| w.set_res_subtab(ResponseSubTab::Stream, cx));
                }),
        );
    }
    tabs = tabs
        .item(
            TabItem::new("res-sub-headers", "Headers")
                .badge(header_count.to_string())
                .active(active_sub == ResponseSubTab::Headers)
                .on_click(move |_, cx| {
                    ws_hdrs.update(cx, |w, cx| w.set_res_subtab(ResponseSubTab::Headers, cx));
                }),
        )
        .item(cookies_tab);

    let sub_tabs = div()
        .px_3()
        .border_b_1()
        .border_color(c.border_subtle)
        .child(tabs);

    let content = match active_sub {
        ResponseSubTab::Stream => {
            render_stream_log(&stream_events, &ai_stream_text, c, ws_clear)
        }
        ResponseSubTab::Body => {
            let mut body_wrap = div().flex_1().min_h_0().flex().flex_col();
            if search_open {
                let q_lower = search_query.to_ascii_lowercase();
                body_wrap = body_wrap.child(
                    div()
                        .px_3()
                        .py_1p5()
                        .bg(c.bg_secondary)
                        .border_b_1()
                        .border_color(c.border_subtle)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(search_input))
                        .child(div().text_xs().text_color(c.text_muted).child(if search_query.is_empty() {
                            String::new()
                        } else {
                            format!("{match_count} match(es)")
                        }))
                        .child(
                            Button::icon_only("resp-search-close", "x")
                                .xs()
                                .on_click(move |_, cx| {
                                    ws_search_close
                                        .update(cx, |w, cx| w.toggle_resp_search(cx));
                                }),
                        ),
                );
                if !search_query.is_empty() {
                    let matching_lines: Vec<String> = copy_text
                        .lines()
                        .filter(|l| l.to_ascii_lowercase().contains(&q_lower))
                        .take(50)
                        .map(str::to_string)
                        .collect();
                    if !matching_lines.is_empty() {
                        body_wrap = body_wrap.child(
                            div()
                                .id("resp-search-hits")
                                .max_h(px(140.0))
                                .overflow_y_scroll()
                                .px_3()
                                .py_1p5()
                                .bg(c.bg_tertiary)
                                .border_b_1()
                                .border_color(c.border_subtle)
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .children(matching_lines.into_iter().enumerate().map(|(hit_idx, line)| {
                                    let line_copy = line.clone();
                                    div()
                                        .id(SharedString::from(format!("resp-hit-{hit_idx}")))
                                        .px_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(c.surface_hover))
                                        .text_xs()
                                        .text_color(c.text_secondary)
                                        .truncate()
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                line_copy.clone(),
                                            ));
                                            app_store(cx).update(cx, |s, cx| {
                                                s.push_toast(
                                                    ToastKind::Success,
                                                    "Copied matched line",
                                                    cx,
                                                );
                                            });
                                        })
                                        .child(line)
                                })),
                        );
                    }
                }
            }
            body_wrap.child(response_editor).into_any_element()
        }
        ResponseSubTab::Headers => div()
            .id("resp-headers-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .child(
                div()
                    .border_1()
                    .border_color(c.border_subtle)
                    .rounded_md()
                    .overflow_hidden()
                    .children(headers.into_iter().enumerate().map(|(idx, (k, v))| {
                        let val_copy = v.clone();
                        let pair_copy = format!("{k}: {v}");
                        div()
                            .id(SharedString::from(format!("resp-hdr-{idx}")))
                            .px_3()
                            .py_1p5()
                            .flex()
                            .items_center()
                            .gap_3()
                            .bg(if idx % 2 == 0 {
                                c.bg_secondary
                            } else {
                                c.bg_tertiary
                            })
                            .border_b_1()
                            .border_color(c.border_subtle)
                            .on_mouse_down(MouseButton::Right, move |ev, _, cx| {
                                let vc = val_copy.clone();
                                let pc = pair_copy.clone();
                                let items = vec![
                                    ContextMenuItem::new(
                                        "hdr-copy-val",
                                        "Copy Value",
                                        move |_, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                vc.clone(),
                                            ));
                                        },
                                    )
                                    .icon("copy"),
                                    ContextMenuItem::new(
                                        "hdr-copy-pair",
                                        "Copy Header Line",
                                        move |_, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                pc.clone(),
                                            ));
                                        },
                                    )
                                    .icon("copy"),
                                ];
                                let pos = ev.position;
                                context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .w(px(180.0))
                                    .flex_shrink_0()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.accent)
                                    .child(k),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(c.text_secondary)
                                    .child(v),
                            )
                    })),
            )
            .into_any_element(),
        ResponseSubTab::Cookies => {
            if cookies.is_empty() {
                div()
                    .flex_1()
                    .child(empty_state(
                        "cookie",
                        "No cookies returned",
                        "The server did not include any Set-Cookie headers in this response.",
                        None,
                    ))
                    .into_any_element()
            } else {
                div()
                    .id("resp-cookies-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .border_1()
                            .border_color(c.border_subtle)
                            .rounded_md()
                            .overflow_hidden()
                            .children(cookies.into_iter().enumerate().map(|(idx, ck)| {
                                let flags = format!(
                                    "{}{}",
                                    if ck.http_only { "HttpOnly " } else { "" },
                                    if ck.secure { "Secure" } else { "" }
                                );
                                let meta = format!(
                                    "{} {} {}",
                                    ck.domain.unwrap_or_default(),
                                    ck.path.unwrap_or_default(),
                                    flags
                                )
                                .trim()
                                .to_string();
                                let ck_val_copy = ck.value.clone();
                                let ck_pair_copy = format!("{}={}", ck.name, ck.value);
                                div()
                                    .id(SharedString::from(format!("resp-ck-{idx}")))
                                    .px_3()
                                    .py_1p5()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .bg(if idx % 2 == 0 {
                                        c.bg_secondary
                                    } else {
                                        c.bg_tertiary
                                    })
                                    .border_b_1()
                                    .border_color(c.border_subtle)
                                    .on_mouse_down(MouseButton::Right, move |ev, _, cx| {
                                        let vc = ck_val_copy.clone();
                                        let pc = ck_pair_copy.clone();
                                        let items = vec![
                                            ContextMenuItem::new(
                                                "ck-copy-val",
                                                "Copy Value",
                                                move |_, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(vc.clone()),
                                                    );
                                                },
                                            )
                                            .icon("copy"),
                                            ContextMenuItem::new(
                                                "ck-copy-pair",
                                                "Copy name=value",
                                                move |_, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(pc.clone()),
                                                    );
                                                },
                                            )
                                            .icon("copy"),
                                        ];
                                        let pos = ev.position;
                                        context_menu_store(cx)
                                            .update(cx, |m, cx| m.show(pos, items, cx));
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        div()
                                            .w(px(140.0))
                                            .flex_shrink_0()
                                            .truncate()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(c.accent)
                                            .child(ck.name),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .text_color(c.text_secondary)
                                            .child(ck.value),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(c.text_dim)
                                            .child(meta),
                                    )
                            })),
                    )
                    .into_any_element()
            }
        }
    };

    div()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(c.bg_primary)
        .child(summary_bar)
        .child(sub_tabs)
        .child(content)
}
