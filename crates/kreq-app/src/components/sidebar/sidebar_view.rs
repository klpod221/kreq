// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store, SidebarTab};
use crate::theme::Theme;
use crate::ui::{
    context_menu_store, empty_state, icon, Badge, Button, ContextMenuItem, ControlSize, ListRow,
    TabItem, Tabs, TextInput, TextInputAction, ToastKind,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, AppContext, ClipboardItem, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use kreq_core::importers::{export_kreq_json, generate_curl};
use std::collections::{BTreeMap, HashSet};

pub struct SidebarView {
    search_input: Entity<TextInput>,
    new_col_input: Entity<TextInput>,
    folder_input: Entity<TextInput>,
    adding_collection: bool,
    editing_folder_req_id: Option<String>,
    collapsed_folders: HashSet<(String, String)>,
}

impl SidebarView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| {
            TextInput::new("Filter...", cx)
                .size(ControlSize::Sm)
                .with_left_icon("search")
        });
        cx.observe(&search_input, |_, input, cx| {
            let q = input.read(cx).value().to_string();
            app_store(cx).update(cx, |s, cx| s.set_sidebar_search(q, cx));
        })
        .detach();

        let self_ent = cx.entity().clone();
        let new_col_input = cx.new(|cx| {
            TextInput::new("Collection name...", cx)
                .size(ControlSize::Sm)
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Submit(name) => {
                        app_store(cx).update(cx, |s, cx| s.create_collection(name, cx));
                        self_ent.update(cx, |this, cx| {
                            this.adding_collection = false;
                            this.new_col_input.update(cx, |i, cx| i.set_value("", cx));
                            cx.notify();
                        });
                    }
                    TextInputAction::Escape => {
                        self_ent.update(cx, |this, cx| {
                            this.adding_collection = false;
                            cx.notify();
                        });
                    }
                    _ => {}
                })
        });

        let self_folder = cx.entity().clone();
        let folder_input = cx.new(|cx| {
            TextInput::new("folder/subfolder (empty = root)", cx)
                .size(ControlSize::Sm)
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Submit(folder) => {
                        let req_id = self_folder.read(cx).editing_folder_req_id.clone();
                        if let Some(id) = req_id {
                            app_store(cx).update(cx, |s, cx| s.set_request_folder(id, folder, cx));
                        }
                        self_folder.update(cx, |this, cx| {
                            this.editing_folder_req_id = None;
                            this.folder_input.update(cx, |i, cx| i.set_value("", cx));
                            cx.notify();
                        });
                    }
                    TextInputAction::Escape => {
                        self_folder.update(cx, |this, cx| {
                            this.editing_folder_req_id = None;
                            cx.notify();
                        });
                    }
                    _ => {}
                })
        });

        Self {
            search_input,
            new_col_input,
            folder_input,
            adding_collection: false,
            editing_folder_req_id: None,
            collapsed_folders: HashSet::new(),
        }
    }
}

impl Render for SidebarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let is_light = theme.is_light;

        let store_ent = app_store(cx);
        let store = store_ent.read(cx);
        let sidebar_tab = store.sidebar_tab;
        let width = store.sidebar_width;
        let query = store.sidebar_search.trim().to_ascii_lowercase();
        let collections = store.collections.clone();
        let saved_requests = store.saved_requests.clone();
        let expanded = store.expanded_collections.clone();
        let history = store.history.clone();

        let s_col = store_ent.clone();
        let s_hist = store_ent.clone();
        let s_clear = store_ent.clone();
        let self_add = cx.entity().clone();
        let self_view = cx.entity().clone();
        let editing_folder_id = self.editing_folder_req_id.clone();
        let folder_input_ent = self.folder_input.clone();

        div()
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(c.bg_secondary)
            .child(
                // Switcher header
                div()
                    .p_2()
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        Tabs::pill()
                            .size(ControlSize::Xs)
                            .item(
                                TabItem::new("sb-tab-collections", "Collections")
                                    .icon("folder")
                                    .active(sidebar_tab == SidebarTab::Collections)
                                    .on_click(move |_, cx| {
                                        s_col.update(cx, |s, cx| {
                                            s.set_sidebar_tab(SidebarTab::Collections, cx)
                                        });
                                    }),
                            )
                            .item(
                                TabItem::new("sb-tab-history", "History")
                                    .icon("history")
                                    .badge(history.len().to_string())
                                    .active(sidebar_tab == SidebarTab::History)
                                    .on_click(move |_, cx| {
                                        s_hist.update(cx, |s, cx| {
                                            s.set_sidebar_tab(SidebarTab::History, cx)
                                        });
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().flex_1().min_w_0().child(self.search_input.clone()))
                            .when(sidebar_tab == SidebarTab::Collections, |el| {
                                el.child(
                                    Button::icon_only("sb-add-col", "folder-plus")
                                        .sm()
                                        .on_click(move |_, cx| {
                                            self_add.update(cx, |this, cx| {
                                                this.adding_collection = !this.adding_collection;
                                                cx.notify();
                                            });
                                        }),
                                )
                            })
                            .when(sidebar_tab == SidebarTab::History && !history.is_empty(), |el| {
                                el.child(
                                    Button::icon_only("sb-clear-hist", "trash-2")
                                        .sm()
                                        .on_click(move |_, cx| {
                                            s_clear.update(cx, |s, cx| s.clear_history(cx));
                                        }),
                                )
                            }),
                    )
                    .when(
                        sidebar_tab == SidebarTab::Collections && self.adding_collection,
                        |el| {
                            let self_save = cx.entity().clone();
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().flex_1().min_w_0().child(self.new_col_input.clone()))
                                    .child(
                                        Button::icon_only("sb-confirm-col", "check")
                                            .sm()
                                            .on_click(move |_, cx| {
                                                self_save.update(cx, |this, cx| {
                                                    let name = this
                                                        .new_col_input
                                                        .read(cx)
                                                        .value()
                                                        .to_string();
                                                    app_store(cx).update(cx, |s, cx| {
                                                        s.create_collection(name, cx)
                                                    });
                                                    this.adding_collection = false;
                                                    this.new_col_input
                                                        .update(cx, |i, cx| i.set_value("", cx));
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            )
                        },
                    ),
            )
            // Body
            .child(
                div()
                    .id("sidebar-scroll-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(sidebar_tab == SidebarTab::Collections, |el| {
                        if collections.is_empty() {
                            return el.child(empty_state(
                                "folder",
                                "No collections yet",
                                "Save a request (Ctrl+S) or click + to create a collection.",
                                None,
                            ));
                        }
                        el.children(collections.into_iter().map(|col| {
                            let is_exp = expanded.contains(&col.id);
                            let col_id_tog = col.id.clone();
                            let col_id_del = col.id.clone();
                            let col_for_menu = col.clone();
                            let reqs_for_export = saved_requests
                                .iter()
                                .filter(|r| r.collection_id == col.id)
                                .cloned()
                                .collect::<Vec<_>>();
                            let s_tog = store_ent.clone();
                            let s_del = store_ent.clone();

                            let reqs: Vec<_> = saved_requests
                                .iter()
                                .filter(|r| r.collection_id == col.id)
                                .filter(|r| {
                                    query.is_empty()
                                        || r.name.to_ascii_lowercase().contains(&query)
                                        || r.request.url.to_ascii_lowercase().contains(&query)
                                })
                                .cloned()
                                .collect();

                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("col-hdr-{}", col.id)))
                                        .h(px(28.0))
                                        .px_1p5()
                                        .rounded_md()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_1()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(c.surface_hover))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            s_tog.update(cx, |s, cx| {
                                                s.toggle_collection_expanded(&col_id_tog, cx)
                                            });
                                        })
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            move |event: &MouseDownEvent, _, cx| {
                                                let col_m = col_for_menu.clone();
                                                let col_new_id = col_m.id.clone();
                                                let col_del_id = col_m.id.clone();
                                                let export_reqs = reqs_for_export.clone();
                                                let items = vec![
                                                    ContextMenuItem::new(
                                                        "col-ctx-new-req",
                                                        "New Request",
                                                        move |_, cx| {
                                                            app_store(cx).update(cx, |s, cx| {
                                                                s.create_request_in_collection(
                                                                    col_new_id.clone(),
                                                                    "New Request".to_string(),
                                                                    |sr, cx| {
                                                                        workspace_store(cx).update(
                                                                            cx,
                                                                            |w, cx| {
                                                                                w.open_saved_request(
                                                                                    sr, cx,
                                                                                )
                                                                            },
                                                                        );
                                                                    },
                                                                    cx,
                                                                );
                                                            });
                                                        },
                                                    )
                                                    .icon("plus"),
                                                    ContextMenuItem::new(
                                                        "col-ctx-settings",
                                                        "Collection Settings...",
                                                        {
                                                            let cid = col_m.id.clone();
                                                            move |_, cx| {
                                                                app_store(cx).update(cx, |s, cx| {
                                                                    s.open_modal(
                                                                        crate::state::ActiveModal::CollectionSettings(cid.clone()),
                                                                        cx,
                                                                    );
                                                                });
                                                            }
                                                        },
                                                    )
                                                    .icon("settings"),
                                                    ContextMenuItem::new(
                                                        "col-ctx-export-file",
                                                        "Export to File...",
                                                        {
                                                            let col_f = col_m.clone();
                                                            let reqs_f = export_reqs.clone();
                                                            move |_, cx| {
                                                                let default_name = format!(
                                                                    "{}.kreq.json",
                                                                    col_f
                                                                        .name
                                                                        .to_lowercase()
                                                                        .replace(' ', "-")
                                                                );
                                                                if let Some(path) =
                                                                    rfd::FileDialog::new()
                                                                        .set_file_name(default_name)
                                                                        .save_file()
                                                                {
                                                                    let json = export_kreq_json(
                                                                        &col_f, &reqs_f,
                                                                    );
                                                                    match std::fs::write(
                                                                        &path, json,
                                                                    ) {
                                                                        Ok(()) => {
                                                                            app_store(cx).update(
                                                                                cx,
                                                                                |s, cx| {
                                                                                    s.push_toast(
                                                                                        ToastKind::Success,
                                                                                        format!(
                                                                                            "Exported to {}",
                                                                                            path.display()
                                                                                        ),
                                                                                        cx,
                                                                                    );
                                                                                },
                                                                            );
                                                                        }
                                                                        Err(e) => {
                                                                            app_store(cx).update(
                                                                                cx,
                                                                                |s, cx| {
                                                                                    s.push_toast(
                                                                                        ToastKind::Error,
                                                                                        format!(
                                                                                            "Export failed: {e}"
                                                                                        ),
                                                                                        cx,
                                                                                    );
                                                                                },
                                                                            );
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        },
                                                    )
                                                    .icon("save"),
                                                    ContextMenuItem::new(
                                                        "col-ctx-export",
                                                        "Copy Export JSON",
                                                        move |_, cx| {
                                                            let json = export_kreq_json(
                                                                &col_m,
                                                                &export_reqs,
                                                            );
                                                            cx.write_to_clipboard(
                                                                ClipboardItem::new_string(json),
                                                            );
                                                            app_store(cx).update(cx, |s, cx| {
                                                                s.push_toast(
                                                                    ToastKind::Success,
                                                                    "Collection JSON copied",
                                                                    cx,
                                                                );
                                                            });
                                                        },
                                                    )
                                                    .icon("copy"),
                                                    ContextMenuItem::new(
                                                        "col-ctx-del",
                                                        "Delete Collection",
                                                        move |_, cx| {
                                                            app_store(cx).update(cx, |s, cx| {
                                                                s.delete_collection(
                                                                    col_del_id.clone(),
                                                                    cx,
                                                                );
                                                            });
                                                        },
                                                    )
                                                    .icon("trash-2")
                                                    .danger(true)
                                                    .divider_before(),
                                                ];
                                                context_menu_store(cx).update(cx, |m, cx| {
                                                    m.show(event.position, items, cx);
                                                });
                                                cx.stop_propagation();
                                            },
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .min_w_0()
                                                .flex_1()
                                                .child(icon(
                                                    if is_exp {
                                                        "chevron-down"
                                                    } else {
                                                        "chevron-right"
                                                    },
                                                    13.0,
                                                    c.text_muted,
                                                ))
                                                .child(icon("folder", 13.0, c.accent))
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(c.text_primary)
                                                        .child(col.name),
                                                ),
                                        )
                                        .child(
                                            Button::icon_only(
                                                SharedString::from(format!("col-del-{}", col.id)),
                                                "trash-2",
                                            )
                                            .xs()
                                            .on_click(move |_, cx| {
                                                s_del.update(cx, |s, cx| {
                                                    s.delete_collection(col_id_del.clone(), cx)
                                                });
                                            }),
                                        ),
                                )
                                .when(is_exp, |el| {
                                    let mut groups: BTreeMap<String, Vec<_>> = BTreeMap::new();
                                    for req in reqs {
                                        let key = req.folder_path.trim().trim_matches('/').to_string();
                                        groups.entry(key).or_default().push(req);
                                    }

                                    let render_req = |req: kreq_core::SavedRequest| {
                                        let req_open = req.clone();
                                        let req_ctx = req.clone();
                                        let req_id_del = req.id.clone();
                                        let is_editing_folder =
                                            editing_folder_id.as_deref() == Some(req.id.as_str());
                                        let s_del_req = store_ent.clone();
                                        let self_set_folder = self_view.clone();
                                        let m_hex = req.request.badge_color_hex(is_light);
                                        let m_str = req.request.badge_label().to_string();

                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "saved-req-wrap-{}",
                                                        req.id
                                                    )))
                                                    .on_mouse_down(
                                                        MouseButton::Right,
                                                        move |event: &MouseDownEvent, _, cx| {
                                                            let r_open = req_ctx.clone();
                                                            let r_dup = req_ctx.clone();
                                                            let r_curl = req_ctx.clone();
                                                            let r_folder_id = req_ctx.id.clone();
                                                            let r_folder_val = req_ctx.folder_path.clone();
                                                            let r_del_id = req_ctx.id.clone();
                                                            let sf = self_set_folder.clone();
                                                            let items = vec![
                                                                ContextMenuItem::new(
                                                                    "req-ctx-open",
                                                                    "Open",
                                                                    move |_, cx| {
                                                                        workspace_store(cx).update(
                                                                            cx,
                                                                            |w, cx| {
                                                                                w.open_saved_request(
                                                                                    r_open.clone(),
                                                                                    cx,
                                                                                )
                                                                            },
                                                                        );
                                                                    },
                                                                )
                                                                .icon("play"),
                                                                ContextMenuItem::new(
                                                                    "req-ctx-folder",
                                                                    "Set Folder...",
                                                                    move |_, cx| {
                                                                        sf.update(cx, |this, cx| {
                                                                            this.editing_folder_req_id =
                                                                                Some(r_folder_id.clone());
                                                                            this.folder_input.update(
                                                                                cx,
                                                                                |i, cx| {
                                                                                    i.set_value(
                                                                                        r_folder_val.clone(),
                                                                                        cx,
                                                                                    )
                                                                                },
                                                                            );
                                                                            cx.notify();
                                                                        });
                                                                    },
                                                                )
                                                                .icon("folder"),
                                                                ContextMenuItem::new(
                                                                    "req-ctx-dup",
                                                                    "Duplicate",
                                                                    move |_, cx| {
                                                                        app_store(cx).update(
                                                                            cx,
                                                                            |s, cx| {
                                                                                s.duplicate_saved_request(
                                                                                    r_dup.clone(),
                                                                                    cx,
                                                                                )
                                                                            },
                                                                        );
                                                                    },
                                                                )
                                                                .icon("copy-plus"),
                                                                ContextMenuItem::new(
                                                                    "req-ctx-curl",
                                                                    "Copy as cURL",
                                                                    move |_, cx| {
                                                                        let vars = app_store(cx)
                                                                            .read(cx)
                                                                            .active_vars();
                                                                        let cmd = generate_curl(
                                                                            &r_curl.request,
                                                                            &vars,
                                                                        );
                                                                        cx.write_to_clipboard(
                                                                            ClipboardItem::new_string(
                                                                                cmd,
                                                                            ),
                                                                        );
                                                                        app_store(cx).update(
                                                                            cx,
                                                                            |s, cx| {
                                                                                s.push_toast(
                                                                                    ToastKind::Success,
                                                                                    "cURL copied",
                                                                                    cx,
                                                                                )
                                                                            },
                                                                        );
                                                                    },
                                                                )
                                                                .icon("copy"),
                                                                ContextMenuItem::new(
                                                                    "req-ctx-del",
                                                                    "Delete",
                                                                    move |_, cx| {
                                                                        app_store(cx).update(
                                                                            cx,
                                                                            |s, cx| {
                                                                                s.delete_saved_request(
                                                                                    r_del_id.clone(),
                                                                                    cx,
                                                                                )
                                                                            },
                                                                        );
                                                                    },
                                                                )
                                                                .icon("trash-2")
                                                                .danger(true)
                                                                .divider_before(),
                                                            ];
                                                            context_menu_store(cx).update(
                                                                cx,
                                                                |m, cx| {
                                                                    m.show(event.position, items, cx)
                                                                },
                                                            );
                                                            cx.stop_propagation();
                                                        },
                                                    )
                                                    .child(
                                                        ListRow::new(SharedString::from(format!(
                                                            "saved-req-{}",
                                                            req.id
                                                        )))
                                                        .compact()
                                                        .leading(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .text_size(px(10.0))
                                                                        .font_weight(
                                                                            FontWeight::BOLD,
                                                                        )
                                                                        .text_color(rgb(m_hex))
                                                                        .flex_shrink_0()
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
                                                        .trailing(
                                                            Button::icon_only(
                                                                SharedString::from(format!(
                                                                    "saved-req-del-{}",
                                                                    req.id
                                                                )),
                                                                "x",
                                                            )
                                                            .xs()
                                                            .on_click(move |_, cx| {
                                                                s_del_req.update(cx, |s, cx| {
                                                                    s.delete_saved_request(
                                                                        req_id_del.clone(),
                                                                        cx,
                                                                    )
                                                                });
                                                            }),
                                                        )
                                                        .on_click(move |_, cx| {
                                                            workspace_store(cx).update(
                                                                cx,
                                                                |w, cx| {
                                                                    w.open_saved_request(
                                                                        req_open.clone(),
                                                                        cx,
                                                                    )
                                                                },
                                                            );
                                                        }),
                                                    ),
                                            )
                                            .when(is_editing_folder, |row_el| {
                                                let self_cancel = self_view.clone();
                                                let self_save = self_view.clone();
                                                let save_id = req.id.clone();
                                                let fi = folder_input_ent.clone();
                                                row_el.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .px_1()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .child(folder_input_ent.clone()),
                                                        )
                                                        .child(
                                                            Button::icon_only(
                                                                SharedString::from(format!(
                                                                    "folder-save-{}",
                                                                    req.id
                                                                )),
                                                                "check",
                                                            )
                                                            .xs()
                                                            .on_click(move |_, cx| {
                                                                let val = fi
                                                                    .read(cx)
                                                                    .value()
                                                                    .to_string();
                                                                app_store(cx).update(cx, |s, cx| {
                                                                    s.set_request_folder(
                                                                        save_id.clone(),
                                                                        val,
                                                                        cx,
                                                                    )
                                                                });
                                                                self_save.update(cx, |this, cx| {
                                                                    this.editing_folder_req_id =
                                                                        None;
                                                                    cx.notify();
                                                                });
                                                            }),
                                                        )
                                                        .child(
                                                            Button::icon_only(
                                                                SharedString::from(format!(
                                                                    "folder-cancel-{}",
                                                                    req.id
                                                                )),
                                                                "x",
                                                            )
                                                            .xs()
                                                            .on_click(move |_, cx| {
                                                                self_cancel.update(
                                                                    cx,
                                                                    |this, cx| {
                                                                        this.editing_folder_req_id =
                                                                            None;
                                                                        cx.notify();
                                                                    },
                                                                );
                                                            }),
                                                        ),
                                                )
                                            })
                                    };

                                    el.child(
                                        div().pl_4().flex().flex_col().gap_1().children(
                                            groups.into_iter().map(|(folder, folder_reqs)| {
                                                if folder.is_empty() {
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1()
                                                        .children(folder_reqs.into_iter().map(render_req))
                                                } else {
                                                    let col_id_f = col.id.clone();
                                                    let folder_key = (col_id_f, folder.clone());
                                                    let is_folder_collapsed =
                                                        self_view.read(cx).collapsed_folders.contains(&folder_key);
                                                    let self_toggle_f = self_view.clone();
                                                    let folder_key_toggle = folder_key.clone();
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .id(SharedString::from(format!(
                                                                    "folder-{}-{}",
                                                                    folder_key.0, folder_key.1
                                                                )))
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .px_1p5()
                                                                .py_0p5()
                                                                .rounded_sm()
                                                                .cursor_pointer()
                                                                .hover(|s| s.bg(c.surface_hover))
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        self_toggle_f.update(
                                                                            cx,
                                                                            |this, cx| {
                                                                                if !this
                                                                                    .collapsed_folders
                                                                                    .remove(
                                                                                        &folder_key_toggle,
                                                                                    )
                                                                                {
                                                                                    this.collapsed_folders
                                                                                        .insert(
                                                                                            folder_key_toggle
                                                                                                .clone(),
                                                                                        );
                                                                                }
                                                                                cx.notify();
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                )
                                                                .child(icon(
                                                                    if is_folder_collapsed {
                                                                        "chevron-right"
                                                                    } else {
                                                                        "chevron-down"
                                                                    },
                                                                    11.0,
                                                                    c.text_muted,
                                                                ))
                                                                .child(icon(
                                                                    "folder",
                                                                    11.0,
                                                                    c.text_muted,
                                                                ))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(10.5))
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(c.text_muted)
                                                                        .truncate()
                                                                        .child(folder),
                                                                ),
                                                        )
                                                        .when(!is_folder_collapsed, |el| {
                                                            el.child(
                                                                div()
                                                                    .pl_3()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1()
                                                                    .children(
                                                                        folder_reqs
                                                                            .into_iter()
                                                                            .map(render_req),
                                                                    ),
                                                            )
                                                        })
                                                }
                                            }),
                                        ),
                                    )
                                })
                        }))
                    })
                    .when(sidebar_tab == SidebarTab::History, |el| {
                        let filtered: Vec<_> = history
                            .into_iter()
                            .filter(|h| {
                                query.is_empty()
                                    || h.url.to_ascii_lowercase().contains(&query)
                                    || h.method.as_str().to_ascii_lowercase().contains(&query)
                            })
                            .collect();
                        if filtered.is_empty() {
                            return el.child(empty_state(
                                "history",
                                "No history yet",
                                "Send a request to see it recorded here.",
                                None,
                            ));
                        }
                        el.children(filtered.into_iter().map(|entry| {
                            let entry_open = entry.clone();
                            let m_hex = entry.method.badge_color_hex(is_light);
                            let m_str = entry.method.as_str().to_string();
                            let short_url = entry
                                .url
                                .split_once("://")
                                .map(|(_, rest)| rest)
                                .unwrap_or(&entry.url)
                                .to_string();
                            let badge = entry.status.map(|code| {
                                let b = Badge::new(code.to_string()).xs();
                                if (200..300).contains(&code) {
                                    b.success()
                                } else if code >= 400 {
                                    b.danger()
                                } else {
                                    b.accent()
                                }
                            });

                            let entry_ctx = entry.clone();
                            let entry_url = entry.url.clone();
                            ListRow::new(SharedString::from(format!("hist-{}", entry.id)))
                                .compact()
                                .leading(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(m_hex))
                                                .flex_shrink_0()
                                                .child(m_str),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .text_color(c.text_secondary)
                                                .child(short_url),
                                        ),
                                )
                                .when_some(badge, |r, b| r.trailing(b))
                                .on_click(move |_, cx| {
                                    workspace_store(cx).update(cx, |w, cx| {
                                        w.open_history_entry(entry_open.clone(), cx)
                                    });
                                })
                                .on_right_click(move |pos, _, cx| {
                                    let e_open = entry_ctx.clone();
                                    let url_copy = entry_url.clone();
                                    let items = vec![
                                        ContextMenuItem::new(
                                            "hist-open",
                                            "Open in Tab",
                                            move |_, cx| {
                                                workspace_store(cx).update(cx, |w, cx| {
                                                    w.open_history_entry(e_open.clone(), cx)
                                                });
                                            },
                                        )
                                        .icon("plus"),
                                        ContextMenuItem::new(
                                            "hist-copy-url",
                                            "Copy URL",
                                            move |_, cx| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    url_copy.clone(),
                                                ));
                                            },
                                        )
                                        .icon("copy"),
                                    ];
                                    context_menu_store(cx)
                                        .update(cx, |m, cx| m.show(pos, items, cx));
                                })
                        }))
                    }),
            )
    }
}
