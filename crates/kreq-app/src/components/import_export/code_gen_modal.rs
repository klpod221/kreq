// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, workspace_store};
use crate::theme::Theme;
use crate::ui::{Button, CodeEditor, ControlSize, Modal, TabItem, Tabs, ToastKind};
use gpui::{
    div, px, AppContext, ClipboardItem, Context, Entity, IntoElement, ParentElement, Render,
    SharedString, Styled, Window,
};
use kreq_core::importers::{generate_snippet, CodeGenLang};
use kreq_core::models::RequestData;
use std::collections::HashMap;

pub struct CodeGenModal {
    lang: CodeGenLang,
    request: RequestData,
    vars: HashMap<String, String>,
    editor: Entity<CodeEditor>,
}

impl CodeGenModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let request = workspace_store(cx)
            .update(cx, |w, cx| w.active_request_snapshot(cx))
            .unwrap_or_default();
        let vars = app_store(cx).read(cx).active_vars();
        let lang = CodeGenLang::Curl;
        let code = generate_snippet(lang, &request, &vars);
        let editor = cx.new(|cx| CodeEditor::new(&code, lang.filename(), cx).read_only(true));
        Self {
            lang,
            request,
            vars,
            editor,
        }
    }

    fn set_lang(&mut self, lang: CodeGenLang, cx: &mut Context<Self>) {
        self.lang = lang;
        let code = generate_snippet(lang, &self.request, &self.vars);
        self.editor.update(cx, |e, cx| {
            e.set_language(lang.filename(), cx);
            e.reset_content(&code, cx);
        });
        cx.notify();
    }
}

impl Render for CodeGenModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let store_close = app_store(cx);
        let current_lang = self.lang;
        let snippet_for_copy = self.editor.read(cx).content();

        let tabs = Tabs::pill()
            .size(ControlSize::Sm)
            .items(CodeGenLang::ALL.iter().map(|&l| {
                let self_ent = cx.entity().clone();
                TabItem::new(SharedString::from(format!("cg-tab-{}", l.filename())), l.label())
                    .active(current_lang == l)
                    .on_click(move |_, cx| {
                        self_ent.update(cx, |this, cx| this.set_lang(l, cx));
                    })
            }));

        let body = div()
            .p_4()
            .w_full()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(tabs)
            .child(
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
            );

        let store_cancel = store_close.clone();
        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .child(Button::new("cg-close", "Close").sm().on_click(move |_, cx| {
                store_cancel.update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("cg-copy", "Copy Snippet")
                    .primary()
                    .sm()
                    .icon("copy")
                    .on_click(move |_, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(snippet_for_copy.clone()));
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Success, "Code snippet copied", cx);
                        });
                    }),
            );

        Modal::new("Generate Code", px(700.0), px(500.0), body)
            .icon("code")
            .fixed_height()
            .footer(footer)
            .on_close(move |_, cx| {
                store_close.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
