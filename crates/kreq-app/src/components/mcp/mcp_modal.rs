// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{
    alert_box, empty_state, form_field, AlertKind, Badge, Button, CodeEditor, ControlSize,
    ListRow, Modal, TabItem, Tabs, TextInput, ToastKind,
};
use gpui::{
    div, px, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};
use kreq_core::mcp::{mcp_call_tool, mcp_discover, McpDiscovery, McpTransport};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransportMode {
    Http,
    Stdio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResultTab {
    Tools,
    Resources,
    Prompts,
}

pub struct McpTesterModal {
    mode: TransportMode,
    result_tab: ResultTab,
    url_input: Entity<TextInput>,
    token_input: Entity<TextInput>,
    cmd_input: Entity<TextInput>,
    args_input: Entity<TextInput>,
    args_editor: Entity<CodeEditor>,
    output_editor: Entity<CodeEditor>,
    discovery: Option<McpDiscovery>,
    selected_tool: Option<usize>,
    loading: bool,
    calling: bool,
    error: Option<String>,
}

impl McpTesterModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let url_input = cx.new(|cx| {
            let mut i = TextInput::new("http://127.0.0.1:8080/mcp", cx).size(ControlSize::Sm);
            i.set_value("http://127.0.0.1:8080/mcp", cx);
            i
        });
        let token_input = cx.new(|cx| {
            TextInput::new("Optional Bearer token", cx)
                .size(ControlSize::Sm)
                .password(true)
        });
        let cmd_input = cx.new(|cx| {
            let mut i = TextInput::new("kerminal-mcp", cx).size(ControlSize::Sm);
            i.set_value("kerminal-mcp", cx);
            i
        });
        let args_input = cx.new(|cx| {
            let mut i = TextInput::new("--stdio", cx).size(ControlSize::Sm);
            i.set_value("--stdio", cx);
            i
        });
        let args_editor = cx.new(|cx| CodeEditor::new("{}", "args.json", cx));
        let output_editor =
            cx.new(|cx| CodeEditor::new("", "result.json", cx).read_only(true));

        Self {
            mode: TransportMode::Http,
            result_tab: ResultTab::Tools,
            url_input,
            token_input,
            cmd_input,
            args_input,
            args_editor,
            output_editor,
            discovery: None,
            selected_tool: None,
            loading: false,
            calling: false,
            error: None,
        }
    }

    fn current_transport(&self, cx: &Context<Self>) -> McpTransport {
        match self.mode {
            TransportMode::Http => McpTransport::StreamableHttp {
                url: self.url_input.read(cx).value().to_string(),
                bearer_token: self.token_input.read(cx).value().to_string(),
            },
            TransportMode::Stdio => {
                let raw_args = self.args_input.read(cx).value().to_string();
                let args: Vec<String> = raw_args
                    .split_whitespace()
                    .map(str::to_string)
                    .collect();
                McpTransport::Stdio {
                    command: self.cmd_input.read(cx).value().to_string(),
                    args,
                    env: Vec::new(),
                }
            }
        }
    }

    fn discover(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = None;
        let transport = self.current_transport(cx);
        let rt = app_store(cx).read(cx).rt.clone();
        cx.notify();

        rt.spawn_to_gpui(
            cx,
            async move { mcp_discover(&transport).await },
            |this, res, cx| {
                this.loading = false;
                match res {
                    Ok(disc) => {
                        let tool_count = disc.tools.len();
                        this.selected_tool = if tool_count > 0 { Some(0) } else { None };
                        this.discovery = Some(disc);
                        this.result_tab = ResultTab::Tools;
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Success,
                                format!("Connected: discovered {tool_count} tool(s)"),
                                cx,
                            );
                        });
                    }
                    Err(e) => {
                        this.error = Some(e);
                    }
                }
                cx.notify();
            },
        );
    }

    fn call_selected_tool(&mut self, cx: &mut Context<Self>) {
        if self.calling {
            return;
        }
        let Some(disc) = &self.discovery else {
            return;
        };
        let Some(idx) = self.selected_tool else {
            return;
        };
        let Some(tool) = disc.tools.get(idx) else {
            return;
        };
        let tool_name = tool.name.clone();
        let session_id = disc.session_id.clone();
        let raw_args = self.args_editor.read(cx).content();
        let args_val: serde_json::Value = if raw_args.trim().is_empty() {
            serde_json::json!({})
        } else {
            match serde_json::from_str(raw_args.trim()) {
                Ok(v) => v,
                Err(e) => {
                    self.error = Some(format!("Invalid tool arguments JSON: {e}"));
                    cx.notify();
                    return;
                }
            }
        };

        self.calling = true;
        self.error = None;
        let transport = self.current_transport(cx);
        let rt = app_store(cx).read(cx).rt.clone();
        cx.notify();

        rt.spawn_to_gpui(
            cx,
            async move { mcp_call_tool(&transport, session_id.as_deref(), &tool_name, args_val).await },
            |this, res, cx| {
                this.calling = false;
                match res {
                    Ok(val) => {
                        let pretty = serde_json::to_string_pretty(&val)
                            .unwrap_or_else(|_| val.to_string());
                        this.output_editor.update(cx, |e, cx| {
                            e.set_language("result.json", cx);
                            e.reset_content(&pretty, cx);
                        });
                    }
                    Err(e) => {
                        this.error = Some(e);
                    }
                }
                cx.notify();
            },
        );
    }
}

impl Render for McpTesterModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::active(cx).colors;
        let store_close = app_store(cx);
        let self_http = cx.entity().clone();
        let self_stdio = cx.entity().clone();
        let self_disc = cx.entity().clone();
        let self_call = cx.entity().clone();
        let self_t = cx.entity().clone();
        let self_r = cx.entity().clone();
        let self_p = cx.entity().clone();

        let mode = self.mode;
        let result_tab = self.result_tab;
        let server_badge = self.discovery.as_ref().map(|d| {
            let v = if d.server_info.version.is_empty() {
                d.server_info.name.clone()
            } else {
                format!("{} v{}", d.server_info.name, d.server_info.version)
            };
            Badge::new(v).sm().success()
        });

        let mut conn_row = div().flex().items_end().gap_2();
        conn_row = match mode {
            TransportMode::Http => conn_row
                .child(div().flex_1().child(form_field("MCP Endpoint URL", self.url_input.clone())))
                .child(div().w(px(180.0)).child(form_field("Bearer Token", self.token_input.clone()))),
            TransportMode::Stdio => conn_row
                .child(div().w(px(200.0)).child(form_field("Command", self.cmd_input.clone())))
                .child(div().flex_1().child(form_field("Arguments", self.args_input.clone()))),
        };
        conn_row = conn_row.child(
            Button::new(
                "mcp-connect-btn",
                if self.loading {
                    "Connecting..."
                } else {
                    "Connect & Discover"
                },
            )
            .primary()
            .sm()
            .icon("plug")
            .on_click(move |_, cx| {
                self_disc.update(cx, |this, cx| this.discover(cx));
            }),
        );

        let body_area = if let Some(disc) = &self.discovery {
            let tools_count = disc.tools.len();
            let res_count = disc.resources.len();
            let prompts_count = disc.prompts.len();
            let tools = disc.tools.clone();
            let resources = disc.resources.clone();
            let prompts = disc.prompts.clone();
            let selected_idx = self.selected_tool;

            let tabs = Tabs::underline()
                .size(ControlSize::Sm)
                .item(
                    TabItem::new("mcp-tab-tools", "Tools")
                        .badge(tools_count.to_string())
                        .active(result_tab == ResultTab::Tools)
                        .on_click(move |_, cx| {
                            self_t.update(cx, |this, cx| {
                                this.result_tab = ResultTab::Tools;
                                cx.notify();
                            });
                        }),
                )
                .item(
                    TabItem::new("mcp-tab-resources", "Resources")
                        .badge(res_count.to_string())
                        .active(result_tab == ResultTab::Resources)
                        .on_click(move |_, cx| {
                            self_r.update(cx, |this, cx| {
                                this.result_tab = ResultTab::Resources;
                                cx.notify();
                            });
                        }),
                )
                .item(
                    TabItem::new("mcp-tab-prompts", "Prompts")
                        .badge(prompts_count.to_string())
                        .active(result_tab == ResultTab::Prompts)
                        .on_click(move |_, cx| {
                            self_p.update(cx, |this, cx| {
                                this.result_tab = ResultTab::Prompts;
                                cx.notify();
                            });
                        }),
                );

            let tab_content = match result_tab {
                ResultTab::Tools => {
                    if tools.is_empty() {
                        div()
                            .flex_1()
                            .child(empty_state(
                                "wrench",
                                "No tools reported",
                                "This MCP server did not expose any tools.",
                                None,
                            ))
                            .into_any_element()
                    } else {
                        let self_sel = cx.entity().clone();
                        let active_tool = selected_idx.and_then(|i| tools.get(i)).cloned();
                        let list = div()
                            .id("mcp-tools-list")
                            .w(px(230.0))
                            .h_full()
                            .flex_shrink_0()
                            .overflow_y_scroll()
                            .border_r_1()
                            .border_color(c.border_subtle)
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .children(tools.into_iter().enumerate().map(|(idx, t)| {
                                let is_sel = selected_idx == Some(idx);
                                let s_click = self_sel.clone();
                                ListRow::new(SharedString::from(format!("mcp-tool-{idx}")))
                                    .selected(is_sel)
                                    .compact()
                                    .leading(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(c.text_primary)
                                                    .truncate()
                                                    .child(t.name),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(c.text_dim)
                                                    .truncate()
                                                    .child(t.description),
                                            ),
                                    )
                                    .on_click(move |_, cx| {
                                        s_click.update(cx, |this, cx| {
                                            this.selected_tool = Some(idx);
                                            cx.notify();
                                        });
                                    })
                            }));

                        let detail = if let Some(tool) = active_tool {
                            let schema_str = serde_json::to_string_pretty(&tool.input_schema)
                                .unwrap_or_else(|_| "{}".to_string());
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .p_3()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(c.text_primary)
                                                        .child(tool.name),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(c.text_muted)
                                                        .truncate()
                                                        .child(tool.description),
                                                ),
                                        )
                                        .child(
                                            Button::new(
                                                "mcp-call-btn",
                                                if self.calling { "Calling..." } else { "Call Tool" },
                                            )
                                            .primary()
                                            .sm()
                                            .icon("play")
                                            .on_click(move |_, cx| {
                                                self_call.update(cx, |this, cx| {
                                                    this.call_selected_tool(cx)
                                                });
                                            }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_dim)
                                        .truncate()
                                        .child(format!("Schema: {}", schema_str.replace('\n', " "))),
                                )
                                .child(
                                    div()
                                        .h(px(110.0))
                                        .border_1()
                                        .border_color(c.border_subtle)
                                        .rounded_md()
                                        .overflow_hidden()
                                        .flex()
                                        .flex_col()
                                        .child(self.args_editor.clone()),
                                )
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
                                        .child(self.output_editor.clone()),
                                )
                        } else {
                            div().flex_1().child(empty_state(
                                "wrench",
                                "Select a tool",
                                "Choose a tool from the left list to inspect schema and invoke it.",
                                None,
                            ))
                        };

                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_row()
                            .border_1()
                            .border_color(c.border_subtle)
                            .rounded_md()
                            .overflow_hidden()
                            .child(list)
                            .child(detail)
                            .into_any_element()
                    }
                }
                ResultTab::Resources => div()
                    .id("mcp-res-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(resources.into_iter().map(|r| {
                        div()
                            .p_2p5()
                            .rounded_md()
                            .border_1()
                            .border_color(c.border_subtle)
                            .bg(c.bg_secondary)
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.accent)
                                    .child(r.uri),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child(format!("{} — {}", r.name, r.description)),
                            )
                    }))
                    .into_any_element(),
                ResultTab::Prompts => div()
                    .id("mcp-prompts-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(prompts.into_iter().map(|p| {
                        div()
                            .p_2p5()
                            .rounded_md()
                            .border_1()
                            .border_color(c.border_subtle)
                            .bg(c.bg_secondary)
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .child(p.name),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child(p.description),
                            )
                    }))
                    .into_any_element(),
            };

            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(tabs)
                .child(tab_content)
                .into_any_element()
        } else {
            div()
                .flex_1()
                .child(empty_state(
                    "plug",
                    "MCP Server Tester",
                    "Connect to a Streamable HTTP or Stdio MCP server (e.g. kerminal-mcp --stdio) to discover and invoke tools.",
                    None,
                ))
                .into_any_element()
        };

        let mut content = div()
            .p_4()
            .w_full()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        Tabs::pill()
                            .size(ControlSize::Sm)
                            .item(
                                TabItem::new("mcp-mode-http", "Streamable HTTP")
                                    .icon("globe")
                                    .active(mode == TransportMode::Http)
                                    .on_click(move |_, cx| {
                                        self_http.update(cx, |this, cx| {
                                            this.mode = TransportMode::Http;
                                            this.error = None;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                TabItem::new("mcp-mode-stdio", "Stdio")
                                    .icon("terminal")
                                    .active(mode == TransportMode::Stdio)
                                    .on_click(move |_, cx| {
                                        self_stdio.update(cx, |this, cx| {
                                            this.mode = TransportMode::Stdio;
                                            this.error = None;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    .child(
                        server_badge
                            .map(|b| b.into_any_element())
                            .unwrap_or_else(|| div().into_any_element()),
                    ),
            )
            .child(conn_row);

        if let Some(err) = &self.error {
            content = content.child(alert_box(AlertKind::Error, err.clone()));
        }
        content = content.child(body_area);

        Modal::new("MCP Server Tester", px(880.0), px(620.0), content)
            .icon("plug")
            .fixed_height()
            .on_close(move |_, cx| {
                store_close.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
