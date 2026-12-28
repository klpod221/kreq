// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store, ActiveModal};
use crate::theme::Theme;
use crate::ui::{
    ControlSize, Kbd, ListRow, Modal, TextInput, TextInputAction,
};
use gpui::{
    div, px, rgb, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};

pub struct CommandPaletteModal {
    input: Entity<TextInput>,
    query: String,
}

impl CommandPaletteModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let self_ent = cx.entity().clone();
        let input = cx.new(|cx| {
            TextInput::new("Type a command or search saved requests...", cx)
                .size(ControlSize::Md)
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Escape) {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    } else if matches!(action, TextInputAction::Changed) {
                        self_ent.update(cx, |this, cx| {
                            this.query = this.input.read(cx).value().to_string();
                            cx.notify();
                        });
                    }
                })
        });
        Self {
            input,
            query: String::new(),
        }
    }
}

impl Render for CommandPaletteModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let is_light = theme.is_light;
        let store_ent = app_store(cx);
        let q = self.query.trim().to_ascii_lowercase();

        let saved_requests = store_ent.read(cx).saved_requests.clone();

        let actions: Vec<(&'static str, &'static str, &'static str, ActiveModalAction)> = vec![
            (
                "New Request Tab",
                "Ctrl+T",
                "plus",
                ActiveModalAction::NewTab,
            ),
            (
                "New WebSocket Tab",
                "",
                "radio",
                ActiveModalAction::NewWsTab,
            ),
            (
                "New MCP Server Tab",
                "",
                "plug",
                ActiveModalAction::NewMcpTab,
            ),
            ("Send Active Request", "Ctrl+Enter", "play", ActiveModalAction::Send),
            ("Save Active Request", "Ctrl+S", "save", ActiveModalAction::Save),
            (
                "Import API / OpenAPI / cURL",
                "",
                "download",
                ActiveModalAction::OpenModal(ActiveModal::Import),
            ),
            (
                "Generate Code Snippet",
                "",
                "code",
                ActiveModalAction::OpenModal(ActiveModal::CodeGen),
            ),
            (
                "Manage Environments",
                "",
                "layers",
                ActiveModalAction::OpenModal(ActiveModal::Environments),
            ),
            (
                "Open Settings",
                "",
                "settings",
                ActiveModalAction::OpenModal(ActiveModal::Settings),
            ),
            ("Toggle Dark / Light Theme", "", "palette", ActiveModalAction::ToggleTheme),
            ("Toggle Split Layout", "", "square-split-horizontal", ActiveModalAction::ToggleLayout),
            ("Toggle Sidebar", "Ctrl+B", "menu", ActiveModalAction::ToggleSidebar),
        ];

        let filtered_actions: Vec<_> = actions
            .into_iter()
            .filter(|(label, _, _, _)| q.is_empty() || label.to_ascii_lowercase().contains(&q))
            .collect();

        let filtered_reqs: Vec<_> = saved_requests
            .into_iter()
            .filter(|r| {
                q.is_empty()
                    || r.name.to_ascii_lowercase().contains(&q)
                    || r.request.url.to_ascii_lowercase().contains(&q)
            })
            .take(15)
            .collect();

        let body = div()
            .p_3()
            .w_full()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.input.clone())
            .child(
                div()
                    .id("cmd-palette-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(filtered_actions.into_iter().enumerate().map(
                        |(idx, (label, shortcut, icon_name, action))| {
                            let row = ListRow::new(SharedString::from(format!("cp-act-{idx}")))
                                .compact()
                                .leading(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(crate::ui::icon(icon_name, 13.0, c.accent))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(c.text_primary)
                                                .child(label),
                                        ),
                                )
                                .on_click(move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                                    match &action {
                                        ActiveModalAction::NewTab => {
                                            workspace_store(cx).update(cx, |w, cx| w.new_tab(cx));
                                        }
                                        ActiveModalAction::NewWsTab => {
                                            workspace_store(cx).update(cx, |w, cx| {
                                                w.new_tab_with_protocol(
                                                    kreq_core::models::RequestProtocol::WebSocket,
                                                    cx,
                                                )
                                            });
                                        }
                                        ActiveModalAction::NewMcpTab => {
                                            workspace_store(cx).update(cx, |w, cx| {
                                                w.new_tab_with_protocol(
                                                    kreq_core::models::RequestProtocol::Mcp,
                                                    cx,
                                                )
                                            });
                                        }
                                        ActiveModalAction::Send => {
                                            workspace_store(cx)
                                                .update(cx, |w, cx| w.send_active_request(cx));
                                        }
                                        ActiveModalAction::Save => {
                                            workspace_store(cx)
                                                .update(cx, |w, cx| w.save_active_request(cx));
                                        }
                                        ActiveModalAction::OpenModal(m) => {
                                            let m = m.clone();
                                            app_store(cx).update(cx, |s, cx| s.open_modal(m, cx));
                                        }
                                        ActiveModalAction::ToggleTheme => {
                                            app_store(cx).update(cx, |s, cx| s.toggle_theme(cx));
                                        }
                                        ActiveModalAction::ToggleLayout => {
                                            app_store(cx).update(cx, |s, cx| s.toggle_layout(cx));
                                        }
                                        ActiveModalAction::ToggleSidebar => {
                                            app_store(cx).update(cx, |s, cx| s.toggle_sidebar(cx));
                                        }
                                    }
                                });
                            if shortcut.is_empty() {
                                row
                            } else {
                                row.trailing(Kbd::new(shortcut))
                            }
                        },
                    ))
                    .children(filtered_reqs.into_iter().map(|req| {
                        let m_hex = req.request.badge_color_hex(is_light);
                        let m_str = req.request.badge_label().to_string();
                        let req_open = req.clone();
                        ListRow::new(SharedString::from(format!("cp-req-{}", req.id)))
                            .compact()
                            .leading(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(m_hex))
                                            .child(m_str),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(c.text_secondary)
                                            .child(req.name),
                                    ),
                            )
                            .on_click(move |_, cx| {
                                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                                workspace_store(cx)
                                    .update(cx, |w, cx| w.open_saved_request(req_open.clone(), cx));
                            })
                    })),
            );

        Modal::new("Command Palette", px(560.0), px(460.0), body)
            .icon("command")
            .fixed_height()
            .on_close(move |_, cx| {
                store_ent.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}

#[derive(Clone)]
enum ActiveModalAction {
    NewTab,
    NewWsTab,
    NewMcpTab,
    Send,
    Save,
    OpenModal(ActiveModal),
    ToggleTheme,
    ToggleLayout,
    ToggleSidebar,
}
