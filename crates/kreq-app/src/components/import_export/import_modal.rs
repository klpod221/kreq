// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store};
use crate::theme::Theme;
use crate::ui::{
    alert_box, form_field, AlertKind, Button, CodeEditor, ControlSize, Modal, TabItem, Tabs,
    TextInput, TextInputAction, ToastKind,
};
use gpui::{
    div, px, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
};
use kreq_core::importers::{fetch_and_import_url, import_auto, ImportOutput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImportTab {
    Paste,
    Url,
}

pub struct ImportModal {
    tab: ImportTab,
    editor: Entity<CodeEditor>,
    url_input: Entity<TextInput>,
    loading: bool,
    error: Option<String>,
}

impl ImportModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| CodeEditor::new("", "spec.json", cx));
        let self_ent = cx.entity().clone();
        let url_input = cx.new(|cx| {
            TextInput::new("https://petstore3.swagger.io/api/v3/openapi.json", cx)
                .size(ControlSize::Md)
                .with_left_icon("globe")
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Submit(_)) {
                        self_ent.update(cx, |this, cx| this.run_url_import(cx));
                    }
                })
        });
        Self {
            tab: ImportTab::Paste,
            editor,
            url_input,
            loading: false,
            error: None,
        }
    }

    fn apply_output(&mut self, output: ImportOutput, cx: &mut Context<Self>) {
        match output {
            ImportOutput::SingleRequest { name, request } => {
                workspace_store(cx).update(cx, |w, cx| w.open_imported_request(name, request, cx));
                app_store(cx).update(cx, |s, cx| {
                    s.close_modal(cx);
                    s.push_toast(ToastKind::Success, "Imported cURL request into new tab", cx);
                });
            }
            ImportOutput::Collection(bundle) => {
                app_store(cx).update(cx, |s, cx| s.import_bundle(bundle, cx));
            }
        }
    }

    fn run_paste_import(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).content();
        match import_auto(&text) {
            Ok(out) => {
                self.error = None;
                self.apply_output(out, cx);
            }
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    fn run_url_import(&mut self, cx: &mut Context<Self>) {
        let url = self.url_input.read(cx).value().to_string();
        if url.trim().is_empty() {
            self.error = Some("Enter a URL to fetch the API document.".to_string());
            cx.notify();
            return;
        }
        self.loading = true;
        self.error = None;
        cx.notify();

        let rt = app_store(cx).read(cx).rt.clone();
        rt.spawn_to_gpui(
            cx,
            async move { fetch_and_import_url(&url).await },
            |this, res, cx| {
                this.loading = false;
                match res {
                    Ok(out) => {
                        this.error = None;
                        this.apply_output(out, cx);
                    }
                    Err(e) => {
                        this.error = Some(e.to_string());
                        cx.notify();
                    }
                }
            },
        );
    }
}

impl Render for ImportModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let store_close = app_store(cx);
        let self_p = cx.entity().clone();
        let self_u = cx.entity().clone();
        let self_run = cx.entity().clone();
        let tab = self.tab;

        let mut content = div()
            .p_4()
            .w_full()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                Tabs::pill()
                    .size(ControlSize::Sm)
                    .item(
                        TabItem::new("imp-tab-paste", "Paste Spec / cURL")
                            .icon("code")
                            .active(tab == ImportTab::Paste)
                            .on_click(move |_, cx| {
                                self_p.update(cx, |this, cx| {
                                    this.tab = ImportTab::Paste;
                                    this.error = None;
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        TabItem::new("imp-tab-url", "Import from URL")
                            .icon("globe")
                            .active(tab == ImportTab::Url)
                            .on_click(move |_, cx| {
                                self_u.update(cx, |this, cx| {
                                    this.tab = ImportTab::Url;
                                    this.error = None;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div().text_xs().text_color(c.text_muted).child(
                    "Auto-detects: cURL • OpenAPI 3.x (JSON/YAML) • Swagger 2.0 • Postman v2.1 • Insomnia v4 • KReq JSON",
                ),
            );

        if let Some(err) = &self.error {
            content = content.child(alert_box(AlertKind::Error, err.clone()));
        }

        content = match tab {
            ImportTab::Paste => content.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(c.border_subtle)
                    .rounded_md()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(self.editor.clone()),
            ),
            ImportTab::Url => content
                .child(form_field("OpenAPI / Swagger / Collection URL", self.url_input.clone()))
                .child(
                    div().text_xs().text_color(c.text_dim).child(
                        "Example: http://localhost:8000/openapi.json or https://petstore3.swagger.io/api/v3/openapi.json",
                    ),
                ),
        };

        let store_cancel = store_close.clone();
        let self_file = cx.entity().clone();
        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .child(
                Button::new("imp-open-file", "Open File...")
                    .sm()
                    .icon("folder-open")
                    .on_click(move |_, cx| {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("API Specs", &["json", "yaml", "yml", "txt"])
                            .pick_file()
                        {
                            match std::fs::read_to_string(&path) {
                                Ok(contents) => {
                                    self_file.update(cx, |this, cx| {
                                        this.tab = ImportTab::Paste;
                                        this.error = None;
                                        this.editor.update(cx, |e, cx| {
                                            e.reset_content(&contents, cx);
                                        });
                                        cx.notify();
                                    });
                                }
                                Err(e) => {
                                    self_file.update(cx, |this, cx| {
                                        this.error = Some(format!("Failed to read file: {e}"));
                                        cx.notify();
                                    });
                                }
                            }
                        }
                    }),
            )
            .child(Button::new("imp-cancel", "Cancel").sm().on_click(move |_, cx| {
                store_cancel.update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new(
                    "imp-submit",
                    if self.loading {
                        "Fetching..."
                    } else if tab == ImportTab::Url {
                        "Fetch & Import"
                    } else {
                        "Import"
                    },
                )
                .primary()
                .sm()
                .icon("download")
                .on_click(move |_, cx| {
                    self_run.update(cx, |this, cx| {
                        if this.loading {
                            return;
                        }
                        if this.tab == ImportTab::Url {
                            this.run_url_import(cx);
                        } else {
                            this.run_paste_import(cx);
                        }
                    });
                }),
            );

        Modal::new("Import API / Document", px(700.0), px(540.0), content)
            .icon("download")
            .fixed_height()
            .footer(footer)
            .on_close(move |_, cx| {
                store_close.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
