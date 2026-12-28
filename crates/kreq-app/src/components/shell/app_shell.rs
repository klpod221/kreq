// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::environments::{CollectionSettingsModal, EnvironmentModal};
use crate::components::import_export::{CodeGenModal, ImportModal};
use crate::components::request::{render_request_panel, render_url_bar};
use crate::components::response::render_response_panel;
use crate::components::settings::SettingsModal;
use crate::components::shell::{render_top_bar, CommandPaletteModal};
use crate::components::sidebar::SidebarView;
use crate::state::{app_store, workspace_store, ActiveModal};
use crate::theme::Theme;
use crate::ui::{
    render_context_menu_overlay, render_toast_stack, Button, ContextMenuStore,
    ContextMenuStoreHandle, Modal, ResizeHandle,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, AnyView, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, MouseMoveEvent, ParentElement, Pixels, Render, Styled, Window,
};
use parking_lot::Mutex;
use std::sync::Arc;

pub struct AppShell {
    focus_handle: FocusHandle,
    sidebar: Entity<SidebarView>,
    active_modal: Option<(ActiveModal, AnyView)>,
    resizing_sidebar: bool,
    resizing_workbench: bool,
    workbench_ratio: f32,
    workbench_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
}

impl AppShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let ctx_menu = cx.new(|_| ContextMenuStore::default());
        cx.set_global(ContextMenuStoreHandle(ctx_menu.clone()));
        cx.observe(&ctx_menu, |_, _, cx| cx.notify()).detach();

        let store = app_store(cx);
        cx.observe(&store, |this, store, cx| {
            let desired = store.read(cx).active_modal.clone();
            let current = this.active_modal.as_ref().map(|(m, _)| m.clone());
            if current.as_ref() != Some(&desired) {
                this.active_modal = match desired.clone() {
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
                    ActiveModal::CollectionSettings(cid) => Some((
                        ActiveModal::CollectionSettings(cid.clone()),
                        AnyView::from(cx.new(|cx| CollectionSettingsModal::new(cid, cx))),
                    )),
                    ActiveModal::ConfirmCloseTab(_) => None,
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
            resizing_workbench: false,
            workbench_ratio: 0.5,
            workbench_bounds: Arc::new(Mutex::new(None)),
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key.as_str() == "escape" {
            let has_modal = app_store(cx).read(cx).active_modal != ActiveModal::None;
            if has_modal {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                cx.stop_propagation();
                return;
            }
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
            "f" => {
                workspace_store(cx).update(cx, |w, cx| w.toggle_resp_search(cx));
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
        let (sidebar_open, layout_horizontal, toasts, active_modal_state) = {
            let s = store_ent.read(cx);
            (
                s.sidebar_open,
                s.layout_horizontal,
                s.toasts.clone(),
                s.active_modal.clone(),
            )
        };

        let self_move = cx.entity().clone();
        let self_up = cx.entity().clone();
        let self_up_out = cx.entity().clone();
        let self_drag = cx.entity().clone();
        let self_wb_drag = cx.entity().clone();
        let wb_bounds_ref = self.workbench_bounds.clone();
        let wb_ratio = self.workbench_ratio.clamp(0.2, 0.8);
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
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .when(layout_horizontal, |el| el.flex_row())
                    .when(!layout_horizontal, |el| el.flex_col())
                    .child(
                        gpui::canvas(
                            |_, _, _| {},
                            move |bounds, _, _, _| {
                                *wb_bounds_ref.lock() = Some(bounds);
                            },
                        )
                        .absolute()
                        .inset_0()
                        .size_full(),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .when(layout_horizontal, |el| el.w(gpui::relative(wb_ratio)))
                            .when(!layout_horizontal, |el| el.h(gpui::relative(wb_ratio)))
                            .child(render_request_panel(cx)),
                    )
                    .child(
                        (if layout_horizontal {
                            ResizeHandle::vertical("workbench-split-h")
                        } else {
                            ResizeHandle::horizontal("workbench-split-v")
                        })
                        .active(self.resizing_workbench)
                        .on_mouse_down(move |ev, _, cx| {
                            self_wb_drag.update(cx, |this, cx| {
                                if ev.click_count >= 2 {
                                    this.workbench_ratio = 0.5;
                                    this.resizing_workbench = false;
                                } else {
                                    this.resizing_workbench = true;
                                }
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(render_response_panel(cx)),
                    ),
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
                let (is_resizing_sb, is_resizing_wb, wb_bounds) = {
                    let s = self_move.read(cx);
                    (
                        s.resizing_sidebar,
                        s.resizing_workbench,
                        *s.workbench_bounds.lock(),
                    )
                };
                if is_resizing_sb {
                    let new_w = f32::from(event.position.x).clamp(180.0, 420.0);
                    app_store(cx).update(cx, |s, cx| {
                        s.sidebar_width = new_w;
                        cx.notify();
                    });
                } else if is_resizing_wb {
                    if let Some(bounds) = wb_bounds {
                        let ratio = if layout_horizontal {
                            let w = f32::from(bounds.size.width).max(1.0);
                            (f32::from(event.position.x - bounds.origin.x) / w).clamp(0.2, 0.8)
                        } else {
                            let h = f32::from(bounds.size.height).max(1.0);
                            (f32::from(event.position.y - bounds.origin.y) / h).clamp(0.2, 0.8)
                        };
                        self_move.update(cx, |this, cx| {
                            this.workbench_ratio = ratio;
                            cx.notify();
                        });
                    }
                }
            })
            .on_mouse_up(gpui::MouseButton::Left, move |_, _, cx| {
                let any_resizing = {
                    let s = self_up.read(cx);
                    s.resizing_sidebar || s.resizing_workbench
                };
                if any_resizing {
                    self_up.update(cx, |this, cx| {
                        this.resizing_sidebar = false;
                        this.resizing_workbench = false;
                        cx.notify();
                    });
                }
            })
            .on_mouse_up_out(gpui::MouseButton::Left, move |_, _, cx| {
                let any_resizing = {
                    let s = self_up_out.read(cx);
                    s.resizing_sidebar || s.resizing_workbench
                };
                if any_resizing {
                    self_up_out.update(cx, |this, cx| {
                        this.resizing_sidebar = false;
                        this.resizing_workbench = false;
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
        } else if let ActiveModal::ConfirmCloseTab(tab_id) = active_modal_state {
            let tid_save = tab_id.clone();
            let tid_disc = tab_id;
            let s_close = store_ent.clone();
            let s_save = store_ent.clone();
            let s_disc = store_ent.clone();
            let footer = div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(Button::new("cct-cancel", "Cancel").sm().on_click(move |_, cx| {
                    s_close.update(cx, |s, cx| s.close_modal(cx));
                }))
                .child(
                    Button::new("cct-discard", "Discard")
                        .sm()
                        .danger()
                        .on_click(move |_, cx| {
                            s_disc.update(cx, |s, cx| s.close_modal(cx));
                            workspace_store(cx).update(cx, |w, cx| {
                                w.force_close_tab(tid_disc.clone(), cx);
                            });
                        }),
                )
                .child(
                    Button::new("cct-save", "Save & Close")
                        .sm()
                        .primary()
                        .on_click(move |_, cx| {
                            s_save.update(cx, |s, cx| s.close_modal(cx));
                            workspace_store(cx).update(cx, |w, cx| {
                                w.select_tab(tid_save.clone(), cx);
                                w.save_active_request(cx);
                                w.force_close_tab(tid_save.clone(), cx);
                            });
                        }),
                );
            let s_on_close = store_ent.clone();
            let body = div()
                .p_4()
                .text_xs()
                .text_color(c.text_muted)
                .child("This tab has unsaved changes. Your edits will be lost if you close without saving.");
            root.child(
                Modal::new("Unsaved Changes", gpui::px(420.0), gpui::px(180.0), body)
                    .icon("triangle-alert")
                    .footer(footer)
                    .on_close(move |_, cx| {
                        s_on_close.update(cx, |s, cx| s.close_modal(cx));
                    }),
            )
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
