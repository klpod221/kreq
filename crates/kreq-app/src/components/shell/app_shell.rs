// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::environments::EnvironmentModal;
use crate::components::import_export::{CodeGenModal, ImportModal};
use crate::components::request::{render_request_panel, render_url_bar};
use crate::components::response::render_response_panel;
use crate::components::settings::SettingsModal;
use crate::components::shell::{render_top_bar, CommandPaletteModal};
use crate::components::sidebar::SidebarView;
use crate::state::{app_store, workspace_store, ActiveModal};
use crate::theme::Theme;
use crate::ui::{
    render_context_menu_overlay, render_toast_stack, ContextMenuStore, ContextMenuStoreHandle,
    ResizeHandle,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, AnyView, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, MouseMoveEvent, ParentElement, Render, Styled, Window,
};

pub struct AppShell {
    focus_handle: FocusHandle,
    sidebar: Entity<SidebarView>,
    active_modal: Option<(ActiveModal, AnyView)>,
    resizing_sidebar: bool,
}

impl AppShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let ctx_menu = cx.new(|_| ContextMenuStore::default());
        cx.set_global(ContextMenuStoreHandle(ctx_menu.clone()));
        cx.observe(&ctx_menu, |_, _, cx| cx.notify()).detach();

        let store = app_store(cx);
        cx.observe(&store, |this, store, cx| {
            let desired = store.read(cx).active_modal;
            let current = this.active_modal.as_ref().map(|(m, _)| *m);
            if current != Some(desired) {
                this.active_modal = match desired {
                    ActiveModal::None => None,
                    ActiveModal::Environments => {
                        Some((desired, AnyView::from(cx.new(EnvironmentModal::new))))
                    }
                    ActiveModal::Import => {
                        Some((desired, AnyView::from(cx.new(ImportModal::new))))
                    }
                    ActiveModal::CodeGen => {
                        Some((desired, AnyView::from(cx.new(CodeGenModal::new))))
                    }
                    ActiveModal::Settings => {
                        Some((desired, AnyView::from(cx.new(SettingsModal::new))))
                    }
                    ActiveModal::CommandPalette => {
                        Some((desired, AnyView::from(cx.new(CommandPaletteModal::new))))
                    }
                };
            }
            cx.notify();
        })
        .detach();

        let ws = workspace_store(cx);
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();

        let sidebar = cx.new(SidebarView::new);

        Self {
            focus_handle: cx.focus_handle(),
            sidebar,
            active_modal: None,
            resizing_sidebar: false,
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key.as_str() == "escape" && self.active_modal.is_some() {
            app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            cx.stop_propagation();
            return;
        }
        let mods = &event.keystroke.modifiers;
        let ctrl = mods.control || mods.platform;
        if !ctrl {
            return;
        }
        match event.keystroke.key.as_str() {
            "enter" => {
                workspace_store(cx).update(cx, |w, cx| w.send_active_request(cx));
                cx.stop_propagation();
            }
            "s" => {
                workspace_store(cx).update(cx, |w, cx| w.save_active_request(cx));
                cx.stop_propagation();
            }
            "t" => {
                workspace_store(cx).update(cx, |w, cx| w.new_tab(cx));
                cx.stop_propagation();
            }
            "w" => {
                let ws = workspace_store(cx);
                let id = ws.read(cx).active_tab_id.clone();
                ws.update(cx, |w, cx| w.close_tab(id, cx));
                cx.stop_propagation();
            }
            "b" => {
                app_store(cx).update(cx, |s, cx| s.toggle_sidebar(cx));
                cx.stop_propagation();
            }
            "k" => {
                app_store(cx).update(cx, |s, cx| s.open_modal(ActiveModal::CommandPalette, cx));
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let store_ent = app_store(cx);
        let (sidebar_open, layout_horizontal, toasts) = {
            let s = store_ent.read(cx);
            (s.sidebar_open, s.layout_horizontal, s.toasts.clone())
        };

        let self_move = cx.entity().clone();
        let self_up = cx.entity().clone();
        let self_drag = cx.entity().clone();
        let store_toast = store_ent.clone();

        let workbench = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(render_url_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .when(layout_horizontal, |el| el.flex_row())
                    .when(!layout_horizontal, |el| el.flex_col())
                    .child(render_request_panel(cx))
                    .child(if layout_horizontal {
                        ResizeHandle::vertical("workbench-split-h")
                    } else {
                        ResizeHandle::horizontal("workbench-split-v")
                    })
                    .child(render_response_panel(cx)),
            );

        let root = div()
            .id("kreq-app-shell")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .text_color(c.text_primary)
            .when_some(theme.ui_font_family().cloned(), |el, font| el.font_family(font))
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
                let is_resizing = self_move.read(cx).resizing_sidebar;
                if is_resizing {
                    let new_w = f32::from(event.position.x).clamp(180.0, 420.0);
                    app_store(cx).update(cx, |s, cx| {
                        s.sidebar_width = new_w;
                        cx.notify();
                    });
                }
            })
            .on_mouse_up(gpui::MouseButton::Left, move |_, _, cx| {
                if self_up.read(cx).resizing_sidebar {
                    self_up.update(cx, |this, cx| {
                        this.resizing_sidebar = false;
                        cx.notify();
                    });
                }
            })
            .child(render_top_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .when(sidebar_open, |el| {
                        el.child(self.sidebar.clone()).child(
                            ResizeHandle::vertical("sidebar-resize-handle")
                                .active(self.resizing_sidebar)
                                .on_mouse_down(move |_, _, cx| {
                                    self_drag.update(cx, |this, cx| {
                                        this.resizing_sidebar = true;
                                        cx.notify();
                                    });
                                }),
                        )
                    })
                    .child(workbench),
            );

        let root = if let Some((_, modal_view)) = &self.active_modal {
            root.child(modal_view.clone())
        } else {
            root
        };

        let root = if let Some(overlay) = render_context_menu_overlay(window, cx) {
            root.child(overlay)
        } else {
            root
        };

        root.child(render_toast_stack(&toasts, move |id, cx| {
            store_toast.update(cx, |s, cx| s.dismiss_toast(id, cx));
        }))
    }
}
