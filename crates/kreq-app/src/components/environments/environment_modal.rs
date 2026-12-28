// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{
    empty_state, form_field, Badge, Button, ControlSize, KeyValueEntry, KeyValueTable, ListRow,
    Modal, TextInput, TextInputAction,
};
use gpui::{
    div, px, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use kreq_core::models::{Environment, KeyValueRow};

fn to_kv_entries(rows: &[KeyValueRow]) -> Vec<KeyValueEntry> {
    rows.iter()
        .map(|r| KeyValueEntry {
            enabled: r.enabled,
            key: r.key.clone(),
            value: r.value.clone(),
            description: r.description.clone(),
        })
        .collect()
}

fn from_kv_entries(entries: Vec<KeyValueEntry>) -> Vec<KeyValueRow> {
    entries
        .into_iter()
        .map(|e| KeyValueRow {
            enabled: e.enabled,
            key: e.key,
            value: e.value,
            description: e.description,
        })
        .collect()
}

pub struct EnvironmentModal {
    selected_id: Option<String>,
    new_env_input: Entity<TextInput>,
    name_input: Entity<TextInput>,
    vars_table: Entity<KeyValueTable>,
}

impl EnvironmentModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let self_ent = cx.entity().clone();
        let new_env_input = cx.new(|cx| {
            TextInput::new("New env name...", cx)
                .size(ControlSize::Sm)
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(name) = action {
                        app_store(cx).update(cx, |s, cx| s.create_environment(name, cx));
                        self_ent.update(cx, |this, cx| {
                            this.new_env_input.update(cx, |i, cx| i.set_value("", cx));
                            cx.notify();
                        });
                    }
                })
        });

        let name_input = cx.new(|cx| TextInput::new("Environment name", cx).size(ControlSize::Sm));
        let vars_table = cx.new(|cx| {
            KeyValueTable::new(Vec::new(), cx)
                .with_placeholders("Variable", "Value", "Description")
        });

        let mut this = Self {
            selected_id: None,
            new_env_input,
            name_input,
            vars_table,
        };

        let first = app_store(cx).read(cx).environments.first().cloned();
        if let Some(env) = first {
            this.select_env(env, cx);
        }
        this
    }

    fn select_env(&mut self, env: Environment, cx: &mut Context<Self>) {
        self.selected_id = Some(env.id);
        self.name_input
            .update(cx, |i, cx| i.set_value(env.name, cx));
        self.vars_table
            .update(cx, |t, cx| t.set_entries(to_kv_entries(&env.variables), cx));
        cx.notify();
    }

    fn save_selected(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        let name = self.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        let vars = from_kv_entries(self.vars_table.read(cx).entries(cx));
        let existing = app_store(cx)
            .read(cx)
            .environments
            .iter()
            .find(|e| e.id == id)
            .cloned();
        if let Some(mut env) = existing {
            env.name = name;
            env.variables = vars;
            app_store(cx).update(cx, |s, cx| s.save_environment(env, cx));
        }
    }
}

impl Render for EnvironmentModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let store_ent = app_store(cx);
        let (envs, active_env_id, vault_label) = {
            let s = store_ent.read(cx);
            (
                s.environments.clone(),
                s.active_env_id.clone(),
                s.state.db.vault().backend().label(),
            )
        };

        if self
            .selected_id
            .as_deref()
            .is_some_and(|id| !envs.iter().any(|e| e.id == id))
        {
            self.selected_id = None;
        }
        if self.selected_id.is_none() {
            if let Some(first) = envs.first().cloned() {
                self.select_env(first, cx);
            }
        }

        let selected_id = self.selected_id.clone();
        let is_selected_active = selected_id.is_some() && selected_id == active_env_id;

        let self_add = cx.entity().clone();
        let self_save = cx.entity().clone();
        let self_del = cx.entity().clone();
        let self_act = cx.entity().clone();
        let store_close = store_ent.clone();

        let left = div()
            .w(px(210.0))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(c.border_subtle)
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(self.new_env_input.clone()))
                    .child(
                        Button::icon_only("env-add-btn", "plus")
                            .sm()
                            .on_click(move |_, cx| {
                                self_add.update(cx, |this, cx| {
                                    let name = this.new_env_input.read(cx).value().to_string();
                                    app_store(cx).update(cx, |s, cx| s.create_environment(name, cx));
                                    this.new_env_input.update(cx, |i, cx| i.set_value("", cx));
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .id("env-list-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(envs.into_iter().map(|env| {
                        let is_sel = selected_id.as_deref() == Some(env.id.as_str());
                        let is_act = active_env_id.as_deref() == Some(env.id.as_str());
                        let self_sel = cx.entity().clone();
                        let env_clone = env.clone();
                        ListRow::new(SharedString::from(format!("env-row-{}", env.id)))
                            .compact()
                            .selected(is_sel)
                            .leading(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .w(px(7.0))
                                            .h(px(7.0))
                                            .rounded_full()
                                            .flex_shrink_0()
                                            .bg(if is_act { c.accent } else { c.border_strong }),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(c.text_primary)
                                            .child(env.name),
                                    ),
                            )
                            .on_click(move |_, cx| {
                                self_sel.update(cx, |this, cx| {
                                    this.select_env(env_clone.clone(), cx);
                                });
                            })
                    })),
            );

        let right = if let Some(sel_id) = selected_id {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(form_field("Environment Name", self.name_input.clone()))
                .child(
                    div()
                        .id("env-vars-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(self.vars_table.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c.text_dim)
                        .child("Use {{var_name}}, {{$uuid}}, {{$timestamp}}, {{$randomInt}} in URLs, headers, auth, or body."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt_2()
                        .border_t_1()
                        .border_color(c.border_subtle)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Badge::new(vault_label).xs().success())
                                .child(
                                    Button::new("env-delete-btn", "Delete")
                                        .danger()
                                        .sm()
                                        .icon("trash-2")
                                        .on_click(move |_, cx| {
                                            let id = sel_id.clone();
                                            app_store(cx)
                                                .update(cx, |s, cx| s.delete_environment(id, cx));
                                            self_del.update(cx, |this, cx| {
                                                this.selected_id = None;
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new(
                                        "env-activate-btn",
                                        if is_selected_active {
                                            "Active"
                                        } else {
                                            "Set Active"
                                        },
                                    )
                                    .sm()
                                    .active(is_selected_active)
                                    .on_click(move |_, cx| {
                                        let id = self_act.read(cx).selected_id.clone();
                                        app_store(cx).update(cx, |s, cx| s.set_active_env(id, cx));
                                    }),
                                )
                                .child(
                                    Button::new("env-save-btn", "Save")
                                        .primary()
                                        .sm()
                                        .icon("save")
                                        .on_click(move |_, cx| {
                                            self_save.update(cx, |this, cx| this.save_selected(cx));
                                        }),
                                ),
                        ),
                )
        } else {
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "layers",
                    "No environment selected",
                    "Create an environment on the left to manage {{variables}}.",
                    None,
                ))
        };

        let body = div().flex().w_full().h_full().min_h_0().child(left).child(right);

        Modal::new("Environments", px(760.0), px(520.0), body)
            .icon("layers")
            .fixed_height()
            .on_close(move |_, cx| {
                store_close.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
