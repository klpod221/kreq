// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::ui::{
    form_field, select_field_sized, Button, ControlSize, KeyValueEntry, KeyValueTable, Modal,
    SelectOption, TextInput,
};
use gpui::{
    div, px, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
};
use kreq_core::models::{ApiKeyLocation, AuthConfig, Collection, KeyValueRow};

pub struct CollectionSettingsModal {
    collection_id: String,
    name_input: Entity<TextInput>,
    auth_kind: String,
    bearer_input: Entity<TextInput>,
    basic_user_input: Entity<TextInput>,
    basic_pass_input: Entity<TextInput>,
    api_key_name_input: Entity<TextInput>,
    api_key_value_input: Entity<TextInput>,
    headers_table: Entity<KeyValueTable>,
}

impl CollectionSettingsModal {
    pub fn new(collection_id: String, cx: &mut Context<Self>) -> Self {
        let col = app_store(cx)
            .read(cx)
            .collections
            .iter()
            .find(|c| c.id == collection_id)
            .cloned();

        let (name, default_auth, default_headers) = match col {
            Some(c) => (c.name, c.default_auth, c.default_headers),
            None => (String::new(), AuthConfig::None, Vec::new()),
        };

        let name_input = cx.new(|cx| {
            let mut i = TextInput::new("Collection name", cx).size(ControlSize::Sm);
            i.set_value(name, cx);
            i
        });

        let (auth_kind, b_tok, u, p, ak, av) = match default_auth {
            AuthConfig::Bearer { token } => ("bearer", token, String::new(), String::new(), String::new(), String::new()),
            AuthConfig::Basic { username, password } => ("basic", String::new(), username, password, String::new(), String::new()),
            AuthConfig::ApiKey { key, value, location: ApiKeyLocation::Header } => ("api_key_header", String::new(), String::new(), String::new(), key, value),
            AuthConfig::ApiKey { key, value, location: ApiKeyLocation::Query } => ("api_key_query", String::new(), String::new(), String::new(), key, value),
            _ => ("none", String::new(), String::new(), String::new(), String::new(), String::new()),
        };

        let bearer_input = cx.new(|cx| {
            let mut i = TextInput::new("Default Bearer token", cx).password(true);
            i.set_value(b_tok, cx);
            i
        });
        let basic_user_input = cx.new(|cx| {
            let mut i = TextInput::new("Username", cx);
            i.set_value(u, cx);
            i
        });
        let basic_pass_input = cx.new(|cx| {
            let mut i = TextInput::new("Password", cx).password(true);
            i.set_value(p, cx);
            i
        });
        let api_key_name_input = cx.new(|cx| {
            let mut i = TextInput::new("X-API-Key", cx);
            i.set_value(ak, cx);
            i
        });
        let api_key_value_input = cx.new(|cx| {
            let mut i = TextInput::new("API key value", cx).password(true);
            i.set_value(av, cx);
            i
        });

        let kv_entries: Vec<KeyValueEntry> = default_headers
            .into_iter()
            .map(|h| KeyValueEntry {
                enabled: h.enabled,
                key: h.key,
                value: h.value,
                description: h.description,
            })
            .collect();
        let headers_table = cx.new(|cx| {
            KeyValueTable::new(kv_entries, cx).with_placeholders("Header", "Value", "Description")
        });

        Self {
            collection_id,
            name_input,
            auth_kind: auth_kind.to_string(),
            bearer_input,
            basic_user_input,
            basic_pass_input,
            api_key_name_input,
            api_key_value_input,
            headers_table,
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let store = app_store(cx);
        let Some(existing) = store
            .read(cx)
            .collections
            .iter()
            .find(|c| c.id == self.collection_id)
            .cloned()
        else {
            return;
        };

        let name = self.name_input.read(cx).value().trim().to_string();
        let default_auth = match self.auth_kind.as_str() {
            "bearer" => AuthConfig::Bearer {
                token: self.bearer_input.read(cx).value().to_string(),
            },
            "basic" => AuthConfig::Basic {
                username: self.basic_user_input.read(cx).value().to_string(),
                password: self.basic_pass_input.read(cx).value().to_string(),
            },
            "api_key_header" => AuthConfig::ApiKey {
                key: self.api_key_name_input.read(cx).value().to_string(),
                value: self.api_key_value_input.read(cx).value().to_string(),
                location: ApiKeyLocation::Header,
            },
            "api_key_query" => AuthConfig::ApiKey {
                key: self.api_key_name_input.read(cx).value().to_string(),
                value: self.api_key_value_input.read(cx).value().to_string(),
                location: ApiKeyLocation::Query,
            },
            _ => AuthConfig::None,
        };
        let default_headers: Vec<KeyValueRow> = self
            .headers_table
            .read(cx)
            .entries(cx)
            .into_iter()
            .map(|e| KeyValueRow {
                enabled: e.enabled,
                key: e.key,
                value: e.value,
                description: e.description,
            })
            .collect();

        let updated = Collection {
            name: if name.is_empty() { existing.name } else { name },
            default_auth,
            default_headers,
            ..existing
        };

        store.update(cx, |s, cx| {
            s.update_collection(updated, cx);
            s.close_modal(cx);
        });
    }
}

impl Render for CollectionSettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store_close = app_store(cx);
        let store_cancel = store_close.clone();
        let self_auth = cx.entity().clone();
        let self_save = cx.entity().clone();

        let auth_options = vec![
            SelectOption::new("none", "No Auth"),
            SelectOption::new("bearer", "Bearer Token"),
            SelectOption::new("basic", "Basic Auth"),
            SelectOption::new("api_key_header", "API Key (Header)"),
            SelectOption::new("api_key_query", "API Key (Query Param)"),
        ];

        let mut content = div()
            .p_4()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Collection Name", self.name_input.clone()))
            .child(form_field(
                "Default Auth (used by requests set to Inherit)",
                select_field_sized(
                    "col-auth-type",
                    auth_options,
                    Some(self.auth_kind.clone()),
                    "No Auth",
                    Some("lock"),
                    ControlSize::Sm,
                    move |val, _, cx| {
                        self_auth.update(cx, |this, cx| {
                            this.auth_kind = val;
                            cx.notify();
                        });
                    },
                ),
            ));

        content = match self.auth_kind.as_str() {
            "bearer" => content.child(form_field("Token", self.bearer_input.clone())),
            "basic" => content
                .child(form_field("Username", self.basic_user_input.clone()))
                .child(form_field("Password", self.basic_pass_input.clone())),
            "api_key_header" | "api_key_query" => content
                .child(form_field("Key Name", self.api_key_name_input.clone()))
                .child(form_field("Value", self.api_key_value_input.clone())),
            _ => content,
        };

        content = content.child(form_field(
            "Default Headers (merged into every request)",
            self.headers_table.clone(),
        ));

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .child(Button::new("col-set-cancel", "Cancel").sm().on_click(move |_, cx| {
                store_cancel.update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("col-set-save", "Save Collection")
                    .primary()
                    .sm()
                    .icon("save")
                    .on_click(move |_, cx| {
                        self_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new("Collection Settings", px(620.0), px(520.0), content)
            .icon("folder")
            .fixed_height()
            .footer(footer)
            .on_close(move |_, cx| {
                store_close.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
