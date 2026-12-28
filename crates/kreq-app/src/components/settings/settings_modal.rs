// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::settings::AboutModal;
use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{
    divider, parse_hex_color, toggle_switch, Button, Card, ColorPicker, ControlSize, Kbd, ListRow,
    Modal, SectionHeader, SettingRow, TabItem, Tabs, TextInput, ToastKind,
};
use gpui::{
    div, px, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Appearance,
    Http,
    Shortcuts,
    About,
}

pub struct SettingsModal {
    tab: SettingsTab,
    timeout_input: Entity<TextInput>,
    proxy_input: Entity<TextInput>,
    about: Entity<AboutModal>,
}

impl SettingsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (timeout_ms, proxy_url) = {
            let st = &app_store(cx).read(cx).settings;
            (st.default_timeout_ms, st.proxy_url.clone())
        };
        let timeout_input = cx.new(|cx| {
            let mut input = TextInput::new("30000", cx).size(ControlSize::Sm);
            input.set_value(timeout_ms.to_string(), cx);
            input
        });
        let proxy_input = cx.new(|cx| {
            let mut input =
                TextInput::new("http://127.0.0.1:8080 (optional)", cx).size(ControlSize::Sm);
            input.set_value(proxy_url, cx);
            input
        });
        let about = cx.new(AboutModal::new);
        Self {
            tab: SettingsTab::Appearance,
            timeout_input,
            proxy_input,
            about,
        }
    }
}

impl Render for SettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let store_ent = app_store(cx);
        let settings = store_ent.read(cx).settings.clone();
        let is_light = store_ent.read(cx).is_light;
        let active_tab = self.tab;

        let self_ent = cx.entity().clone();
        let nav_item =
            |id: &'static str, label: &'static str, icon_name: &'static str, tab: SettingsTab| {
                let ent = self_ent.clone();
                TabItem::new(id, label)
                    .icon(icon_name)
                    .active(active_tab == tab)
                    .on_click(move |_, cx| {
                        ent.update(cx, |this, cx| {
                            this.tab = tab;
                            cx.notify();
                        });
                    })
            };

        let sidebar = div()
            .w(px(200.0))
            .flex_shrink_0()
            .h_full()
            .p_3()
            .bg(c.bg_secondary)
            .border_r_1()
            .border_color(c.border_subtle)
            .child(
                Tabs::vertical()
                    .item(nav_item(
                        "set-nav-appearance",
                        "Appearance",
                        "palette",
                        SettingsTab::Appearance,
                    ))
                    .item(nav_item(
                        "set-nav-http",
                        "HTTP Defaults",
                        "globe",
                        SettingsTab::Http,
                    ))
                    .item(nav_item(
                        "set-nav-shortcuts",
                        "Shortcuts",
                        "keyboard",
                        SettingsTab::Shortcuts,
                    ))
                    .divider()
                    .item(nav_item(
                        "set-nav-about",
                        "About",
                        "info",
                        SettingsTab::About,
                    )),
            );

        let content: gpui::AnyElement = match active_tab {
            SettingsTab::Appearance => {
                let s_toggle = store_ent.clone();
                let s_color = store_ent.clone();
                let s_lime = store_ent.clone();
                let current_hex = format!("#{:06x}", settings.accent_hex);

                div()
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        SectionHeader::new("Appearance")
                            .icon("palette")
                            .description("Customize color mode and accent palette across KReq."),
                    )
                    .child(
                        Card::new()
                            .child(
                                SettingRow::new("Light Mode")
                                    .description(
                                        "Switch between calm dark and crisp light palettes.",
                                    )
                                    .control(toggle_switch(
                                        "set-light-toggle",
                                        is_light,
                                        move |_, cx| {
                                            s_toggle.update(cx, |s, cx| s.toggle_theme(cx));
                                        },
                                    )),
                            )
                            .child(divider(cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(c.text_primary)
                                                            .child("Accent Color"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(c.text_muted)
                                                            .child("Derived from the KReq logo (Lime default)."),
                                                    ),
                                            )
                                            .child(
                                                Button::new("set-accent-lime", "Reset Lime")
                                                    .xs()
                                                    .on_click(move |_, cx| {
                                                        s_lime.update(cx, |s, cx| {
                                                            let mut st = s.settings.clone();
                                                            st.accent_hex = 0x84cc16;
                                                            s.update_settings(st, cx);
                                                        });
                                                    }),
                                            ),
                                    )
                                    .child(ColorPicker::new(current_hex, move |hex, _, cx| {
                                        if let Some(val) = parse_hex_color(&hex) {
                                            s_color.update(cx, |s, cx| {
                                                let mut st = s.settings.clone();
                                                st.accent_hex = val;
                                                s.update_settings(st, cx);
                                            });
                                        }
                                    })),
                            ),
                    )
                    .into_any_element()
            }
            SettingsTab::Http => {
                let s_ssl = store_ent.clone();
                let s_ck = store_ent.clone();
                let s_ck_clear = store_ent.clone();
                let s_auto = store_ent.clone();
                let s_save = store_ent.clone();
                let timeout_input = self.timeout_input.clone();
                let timeout_input_read = self.timeout_input.clone();
                let proxy_input = self.proxy_input.clone();
                let proxy_input_read = self.proxy_input.clone();

                div()
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .p_5()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                SectionHeader::new("HTTP Defaults")
                                    .icon("globe")
                                    .description(
                                        "Configure default timeout and TLS verification behavior.",
                                    ),
                            )
                            .child(
                                Card::new()
                                    .child(
                                        SettingRow::new("Default Timeout (ms)")
                                            .description("Timeout applied to outgoing requests.")
                                            .control(div().w(px(120.0)).child(timeout_input)),
                                    )
                                    .child(divider(cx))
                                    .child(
                                        SettingRow::new("Global Proxy URL")
                                            .description("HTTP/HTTPS/SOCKS proxy for all requests.")
                                            .control(div().w(px(220.0)).child(proxy_input)),
                                    )
                                    .child(divider(cx))
                                    .child(
                                        SettingRow::new("Session Cookie Jar")
                                            .description("Persist cookies across requests in memory.")
                                            .control(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        Button::new("set-clear-cookies", "Clear")
                                                            .xs()
                                                            .on_click(move |_, cx| {
                                                                s_ck_clear.update(cx, |s, cx| {
                                                                    s.clear_cookie_jar(cx)
                                                                });
                                                            }),
                                                    )
                                                    .child(toggle_switch(
                                                        "set-cookie-jar-toggle",
                                                        settings.use_cookie_jar,
                                                        move |_, cx| {
                                                            s_ck.update(cx, |s, cx| {
                                                                let mut st = s.settings.clone();
                                                                st.use_cookie_jar =
                                                                    !st.use_cookie_jar;
                                                                s.update_settings(st, cx);
                                                            });
                                                        },
                                                    )),
                                            ),
                                    )
                                    .child(divider(cx))
                                    .child(
                                        SettingRow::new("Auto Save")
                                            .description(
                                                "Automatically save changes to saved requests.",
                                            )
                                            .control(toggle_switch(
                                                "set-auto-save",
                                                settings.auto_save,
                                                move |_, cx| {
                                                    s_auto.update(cx, |s, cx| {
                                                        s.toggle_auto_save(cx)
                                                    });
                                                },
                                            )),
                                    )
                                    .child(divider(cx))
                                    .child(
                                        SettingRow::new("Verify SSL Certificates")
                                            .description(
                                                "Disable only for local self-signed dev servers.",
                                            )
                                            .control(toggle_switch(
                                                "set-ssl-toggle",
                                                settings.verify_ssl,
                                                move |_, cx| {
                                                    s_ssl.update(cx, |s, cx| {
                                                        let mut st = s.settings.clone();
                                                        st.verify_ssl = !st.verify_ssl;
                                                        s.update_settings(st, cx);
                                                    });
                                                },
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .px_5()
                            .py_3()
                            .border_t_1()
                            .border_color(c.border_subtle)
                            .flex()
                            .items_center()
                            .justify_end()
                            .child(
                                Button::new("set-http-save", "Save Defaults")
                                    .primary()
                                    .sm()
                                    .icon("save")
                                    .on_click(move |_, cx| {
                                        let raw = timeout_input_read
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_string();
                                        let proxy = proxy_input_read
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_string();
                                        let ms = raw.parse::<u64>().unwrap_or(30_000).max(1000);
                                        s_save.update(cx, |s, cx| {
                                            let mut st = s.settings.clone();
                                            st.default_timeout_ms = ms;
                                            st.proxy_url = proxy;
                                            s.update_settings(st, cx);
                                            s.push_toast(
                                                ToastKind::Success,
                                                "Settings saved",
                                                cx,
                                            );
                                        });
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            SettingsTab::Shortcuts => {
                let groups: &[(&str, &[(&str, &str)])] = &[
                    (
                        "Requests",
                        &[
                            ("Send active request", "Ctrl+Enter"),
                            ("Save active request", "Ctrl+S"),
                        ],
                    ),
                    (
                        "Workspace",
                        &[
                            ("New request tab", "Ctrl+T"),
                            ("Close active tab", "Ctrl+W"),
                            ("Open Command Palette", "Ctrl+K"),
                            ("Toggle sidebar", "Ctrl+B"),
                            ("Close active modal", "Esc"),
                        ],
                    ),
                ];

                div()
                    .id("shortcuts-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        SectionHeader::new("Keyboard Shortcuts")
                            .icon("keyboard")
                            .description("Reference of all built-in shortcuts in KReq."),
                    )
                    .children(groups.iter().map(|(category, items)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_muted)
                                    .child(*category),
                            )
                            .children(items.iter().enumerate().map(|(idx, (label, binding))| {
                                ListRow::new(SharedString::from(format!(
                                    "sc-row-{category}-{idx}"
                                )))
                                .leading(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_secondary)
                                        .child(*label),
                                )
                                .trailing(Kbd::new(*binding))
                            }))
                    }))
                    .into_any_element()
            }
            SettingsTab::About => self.about.clone().into_any_element(),
        };

        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(content),
            );

        Modal::new("Settings", px(880.0), px(600.0), body)
            .icon("settings")
            .fixed_height()
            .on_close(move |_, cx| {
                store_ent.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
