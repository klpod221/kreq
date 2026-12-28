// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store, ResponseSubTab};
use crate::theme::Theme;
use crate::ui::{
    alert_box, empty_state, AlertKind, Badge, Button, ControlSize, ProgressBar, TabItem, Tabs,
    ToastKind,
};
use gpui::{
    div, px, App, ClipboardItem, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};

pub fn render_response_panel(cx: &App) -> impl IntoElement {
    let c = Theme::active(cx).colors;
    let ws_ent = workspace_store(cx);
    let ws = ws_ent.read(cx);

    let Some(tab) = ws.active_tab() else {
        return div().flex_1().bg(c.bg_primary);
    };

    if tab.loading {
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
    let ws_body = ws_ent.clone();
    let ws_hdrs = ws_ent.clone();
    let ws_ck = ws_ent.clone();
    let ws_pretty = ws_ent.clone();
    let ws_search = ws_ent.clone();
    let ws_search_close = ws_ent.clone();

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
                .child(div().text_xs().text_color(c.text_muted).child(time_text))
                .child(div().text_xs().text_color(c.text_muted).child(size_text)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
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

    let sub_tabs = div()
        .px_3()
        .border_b_1()
        .border_color(c.border_subtle)
        .child(
            Tabs::underline()
                .size(ControlSize::Sm)
                .item(
                    TabItem::new("res-sub-body", "Body")
                        .active(active_sub == ResponseSubTab::Body)
                        .on_click(move |_, cx| {
                            ws_body.update(cx, |w, cx| w.set_res_subtab(ResponseSubTab::Body, cx));
                        }),
                )
                .item(
                    TabItem::new("res-sub-headers", "Headers")
                        .badge(header_count.to_string())
                        .active(active_sub == ResponseSubTab::Headers)
                        .on_click(move |_, cx| {
                            ws_hdrs
                                .update(cx, |w, cx| w.set_res_subtab(ResponseSubTab::Headers, cx));
                        }),
                )
                .item(cookies_tab),
        );

    let content = match active_sub {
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
                                .children(matching_lines.into_iter().map(|line| {
                                    div()
                                        .text_xs()
                                        .text_color(c.text_secondary)
                                        .truncate()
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
                        div()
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
                                div()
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
