// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store, ActiveModal};
use crate::theme::Theme;
use crate::ui::{
    context_menu_store, icon, select_field_sized, Button, ContextMenuItem, ControlSize,
    SelectOption,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, App, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};
use kreq_core::models::RequestProtocol;

pub fn render_top_bar(cx: &App) -> impl IntoElement {
    let theme = Theme::active(cx);
    let c = theme.colors;
    let is_light = theme.is_light;

    let store_entity = app_store(cx);
    let store = store_entity.read(cx);
    let sidebar_open = store.sidebar_open;
    let layout_horizontal = store.layout_horizontal;
    let active_modal = store.active_modal.clone();
    let update_available = store.latest_update.as_ref().filter(|u| u.available).cloned();
    let active_env_id = store.active_env_id.clone();
    let env_options: Vec<SelectOption> = std::iter::once(SelectOption::new("", "No Environment"))
        .chain(
            store
                .environments
                .iter()
                .map(|e| SelectOption::new(e.id.clone(), e.name.clone())),
        )
        .collect();

    let ws_entity = workspace_store(cx);
    let ws = ws_entity.read(cx);
    let active_tab_id = ws.active_tab_id.clone();

    let tab_items: Vec<(String, String, String, u32, bool, bool)> = ws
        .tabs
        .iter()
        .map(|t| {
            let is_active = t.id == active_tab_id;
            (
                t.id.clone(),
                t.request.badge_label().to_string(),
                t.name.clone(),
                t.request.badge_color_hex(is_light),
                is_active,
                t.dirty,
            )
        })
        .collect();

    let store_sidebar = store_entity.clone();
    let store_env = store_entity.clone();
    let store_env_modal = store_entity.clone();
    let store_import = store_entity.clone();
    let store_cmd = store_entity.clone();
    let store_settings = store_entity.clone();
    let store_layout = store_entity.clone();
    let ws_new = ws_entity.clone();
    let ws_new_ws = ws_entity.clone();
    let ws_new_mcp = ws_entity.clone();

    div()
        .h(px(36.0))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .bg(c.bg_primary)
        .border_b_1()
        .border_color(c.border_subtle)
        // Left: sidebar toggle + logo
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .px_2()
                .flex_shrink_0()
                .child(
                    Button::icon_only("topbar-sidebar-toggle", "menu")
                        .xs()
                        .active(sidebar_open)
                        .on_click(move |_, cx| {
                            store_sidebar.update(cx, |s, cx| s.toggle_sidebar(cx));
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_1()
                        .child(img("images/logo_250.png").w(px(20.0)).h(px(20.0)))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(c.text_primary)
                                .child("KReq"),
                        ),
                ),
        )
        // Center: request tabs + new tab button
        .child({
            let ws_dbl = ws_entity.clone();
            div()
                .id("topbar-tabs-scroll")
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .overflow_x_scroll()
                .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                    if ev.click_count >= 2 {
                        ws_dbl.update(cx, |w, cx| w.new_tab(cx));
                        cx.stop_propagation();
                    }
                })
                .children(tab_items.into_iter().map(
                    |(tab_id, method, name, method_hex, is_active, dirty)| {
                        let ws_sel = ws_entity.clone();
                        let ws_mid = ws_entity.clone();
                        let ws_ctx = ws_entity.clone();
                        let ws_close = ws_entity.clone();
                        let id_sel = tab_id.clone();
                        let id_mid = tab_id.clone();
                        let id_ctx = tab_id.clone();
                        let id_close = tab_id.clone();

                        div()
                            .id(SharedString::from(format!("req-tab-{tab_id}")))
                            .h(px(26.0))
                            .max_w(px(210.0))
                            .flex_shrink_0()
                            .px_2()
                            .rounded_md()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .bg(if is_active {
                                c.bg_secondary
                            } else {
                                gpui::Rgba::from(gpui::transparent_black())
                            })
                            .border_1()
                            .border_color(if is_active {
                                c.border_strong
                            } else {
                                gpui::Rgba::from(gpui::transparent_black())
                            })
                            .hover(|s| s.bg(c.surface_hover))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                ws_sel.update(cx, |w, cx| w.select_tab(id_sel.clone(), cx));
                                cx.stop_propagation();
                            })
                            .on_mouse_down(MouseButton::Middle, move |_, _, cx| {
                                ws_mid.update(cx, |w, cx| w.close_tab(id_mid.clone(), cx));
                                cx.stop_propagation();
                            })
                            .on_mouse_down(MouseButton::Right, move |ev, _, cx| {
                                let ws_save = ws_ctx.clone();
                                let ws_c = ws_ctx.clone();
                                let ws_co = ws_ctx.clone();
                                let id_save = id_ctx.clone();
                                let id_c = id_ctx.clone();
                                let id_co = id_ctx.clone();
                                let items = vec![
                                    ContextMenuItem::new("tab-save", "Save", move |_, cx| {
                                        ws_save.update(cx, |w, cx| {
                                            w.select_tab(id_save.clone(), cx);
                                            w.save_active_request(cx);
                                        });
                                    })
                                    .icon("save")
                                    .shortcut("Ctrl+S"),
                                    ContextMenuItem::new("tab-close", "Close Tab", move |_, cx| {
                                        ws_c.update(cx, |w, cx| w.close_tab(id_c.clone(), cx));
                                    })
                                    .icon("x")
                                    .divider_before(),
                                    ContextMenuItem::new(
                                        "tab-close-others",
                                        "Close Other Tabs",
                                        move |_, cx| {
                                            ws_co.update(cx, |w, cx| {
                                                let others: Vec<String> = w
                                                    .tabs
                                                    .iter()
                                                    .filter(|t| t.id != id_co)
                                                    .map(|t| t.id.clone())
                                                    .collect();
                                                for oid in others {
                                                    w.close_tab(oid, cx);
                                                }
                                            });
                                        },
                                    )
                                    .danger(true),
                                ];
                                let pos = ev.position;
                                context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(method_hex))
                                    .child(method),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_xs()
                                    .text_color(if is_active {
                                        c.text_primary
                                    } else {
                                        c.text_muted
                                    })
                                    .child(name),
                            )
                            .when(dirty, |el| {
                                el.child(
                                    div()
                                        .w(px(6.0))
                                        .h(px(6.0))
                                        .rounded_full()
                                        .flex_shrink_0()
                                        .bg(c.accent),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("req-tab-close-{tab_id}")))
                                    .w(px(16.0))
                                    .h(px(16.0))
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|s| s.bg(c.ghost_hover))
                                    .child(icon("x", 11.0, c.text_muted))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        ws_close
                                            .update(cx, |w, cx| w.close_tab(id_close.clone(), cx));
                                        cx.stop_propagation();
                                    }),
                            )
                    },
                ))
                .child(
                    Button::icon_only("topbar-new-tab", "plus")
                        .xs()
                        .on_click(move |_, cx| {
                            ws_new.update(cx, |w, cx| w.new_tab(cx));
                        }),
                )
                .child(
                    Button::new("topbar-new-ws-tab", "+WS")
                        .xs()
                        .on_click(move |_, cx| {
                            ws_new_ws.update(cx, |w, cx| {
                                w.new_tab_with_protocol(RequestProtocol::WebSocket, cx)
                            });
                        }),
                )
                .child(
                    Button::new("topbar-new-mcp-tab", "+MCP")
                        .xs()
                        .on_click(move |_, cx| {
                            ws_new_mcp.update(cx, |w, cx| {
                                w.new_tab_with_protocol(RequestProtocol::Mcp, cx)
                            });
                        }),
                )
        })
        // Right: env selector + actions + layout toggle + settings
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .flex_shrink_0()
                .child(
                    div().w(px(140.0)).child(select_field_sized(
                        "topbar-env-select",
                        env_options,
                        Some(active_env_id.unwrap_or_default()),
                        "No Environment",
                        Some("layers"),
                        ControlSize::Xs,
                        move |val, _, cx| {
                            let next = if val.is_empty() { None } else { Some(val) };
                            store_env.update(cx, |s, cx| s.set_active_env(next, cx));
                        },
                    )),
                )
                .when_some(update_available, |el, upd| {
                    let url = upd.release_url.clone();
                    let label = format!("v{}", upd.latest_version);
                    el.child(
                        Button::new("topbar-update-btn", label)
                            .xs()
                            .primary()
                            .icon("download")
                            .on_click(move |_, _| {
                                let _ = open::that(&url);
                            }),
                    )
                })
                .child(
                    Button::icon_only("topbar-env-btn", "layers")
                        .xs()
                        .active(active_modal == ActiveModal::Environments)
                        .on_click(move |_, cx| {
                            store_env_modal
                                .update(cx, |s, cx| s.open_modal(ActiveModal::Environments, cx));
                        }),
                )
                .child(
                    Button::icon_only("topbar-import-btn", "download")
                        .xs()
                        .active(active_modal == ActiveModal::Import)
                        .on_click(move |_, cx| {
                            store_import
                                .update(cx, |s, cx| s.open_modal(ActiveModal::Import, cx));
                        }),
                )
                .child(
                    Button::icon_only("topbar-cmd-btn", "command")
                        .xs()
                        .active(active_modal == ActiveModal::CommandPalette)
                        .on_click(move |_, cx| {
                            store_cmd
                                .update(cx, |s, cx| s.open_modal(ActiveModal::CommandPalette, cx));
                        }),
                )
                .child(
                    Button::icon_only(
                        "topbar-layout-toggle",
                        if layout_horizontal {
                            "square-split-vertical"
                        } else {
                            "square-split-horizontal"
                        },
                    )
                    .xs()
                    .on_click(move |_, cx| {
                        store_layout.update(cx, |s, cx| s.toggle_layout(cx));
                    }),
                )
                .child(
                    Button::icon_only("topbar-settings-btn", "settings")
                        .xs()
                        .active(active_modal == ActiveModal::Settings)
                        .on_click(move |_, cx| {
                            store_settings
                                .update(cx, |s, cx| s.open_modal(ActiveModal::Settings, cx));
                        }),
                ),
        )
}
