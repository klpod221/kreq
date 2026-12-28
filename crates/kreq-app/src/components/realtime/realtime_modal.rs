// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{
    alert_box, empty_state, form_field, AlertKind, Badge, Button, CodeEditor, ControlSize, Modal,
    TabItem, Tabs, TextInput, TextInputAction, ToastKind,
};
use chrono::{DateTime, Local};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, ClipboardItem, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};
use kreq_core::realtime::{
    connect_sse, connect_websocket, extract_ai_delta, RealtimeProtocol, StreamDirection,
    StreamEvent,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

const DEFAULT_AI_BODY: &str = r#"{
  "model": "gpt-4o-mini",
  "stream": true,
  "messages": [
    { "role": "user", "content": "Hello!" }
  ]
}"#;

pub struct RealtimeModal {
    protocol: RealtimeProtocol,
    sse_method: &'static str,
    url_input: Entity<TextInput>,
    token_input: Entity<TextInput>,
    body_editor: Entity<CodeEditor>,
    message_input: Entity<TextInput>,
    events: Vec<StreamEvent>,
    ai_stream_text: String,
    connected: bool,
    connecting: bool,
    error: Option<String>,
    cancel_token: Option<CancellationToken>,
    outbound_tx: Option<mpsc::UnboundedSender<String>>,
}

impl Drop for RealtimeModal {
    fn drop(&mut self) {
        if let Some(tok) = self.cancel_token.take() {
            tok.cancel();
        }
    }
}

impl RealtimeModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let url_input = cx.new(|cx| {
            let mut i = TextInput::new("wss://echo.websocket.events", cx).size(ControlSize::Sm);
            i.set_value("wss://echo.websocket.events", cx);
            i
        });
        let token_input = cx.new(|cx| {
            TextInput::new("Optional Bearer token", cx)
                .size(ControlSize::Sm)
                .password(true)
        });
        let body_editor = cx.new(|cx| CodeEditor::new(DEFAULT_AI_BODY, "body.json", cx));
        let self_send = cx.entity().clone();
        let message_input = cx.new(|cx| {
            TextInput::new("Message to send (Enter to send)...", cx)
                .size(ControlSize::Sm)
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(_) = action {
                        self_send.update(cx, |this, cx| this.send_message(cx));
                    }
                })
        });

        Self {
            protocol: RealtimeProtocol::WebSocket,
            sse_method: "GET",
            url_input,
            token_input,
            body_editor,
            message_input,
            events: Vec::new(),
            ai_stream_text: String::new(),
            connected: false,
            connecting: false,
            error: None,
            cancel_token: None,
            outbound_tx: None,
        }
    }

    fn set_protocol(&mut self, proto: RealtimeProtocol, cx: &mut Context<Self>) {
        if self.protocol == proto {
            return;
        }
        self.disconnect(cx);
        self.protocol = proto;
        let current_url = self.url_input.read(cx).value().trim().to_string();
        if proto == RealtimeProtocol::Sse && current_url.starts_with("ws") {
            self.url_input
                .update(cx, |i, cx| i.set_value("http://127.0.0.1:8080/events", cx));
        } else if proto == RealtimeProtocol::WebSocket && current_url.starts_with("http") {
            self.url_input
                .update(cx, |i, cx| i.set_value("wss://echo.websocket.events", cx));
        }
        cx.notify();
    }

    fn set_sse_method(&mut self, method: &'static str, cx: &mut Context<Self>) {
        self.sse_method = method;
        cx.notify();
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        let url = self.url_input.read(cx).value().trim().to_string();
        if url.is_empty() {
            self.error = Some("URL is required".to_string());
            cx.notify();
            return;
        }
        let token = self.token_input.read(cx).value().trim().to_string();
        let mut headers = Vec::new();
        if !token.is_empty() {
            headers.push(("Authorization".to_string(), format!("Bearer {token}")));
        }
        let sse_method = self.sse_method;
        let sse_body = if self.protocol == RealtimeProtocol::Sse && sse_method == "POST" {
            let b = self.body_editor.read(cx).content().to_string();
            (!b.trim().is_empty()).then_some(b)
        } else {
            None
        };

        self.disconnect(cx);
        self.error = None;
        self.ai_stream_text.clear();
        self.connecting = true;
        self.connected = false;
        self.events
            .push(StreamEvent::system(format!("Connecting to {url}...")));

        let cancel = CancellationToken::new();
        self.cancel_token = Some(cancel.clone());

        let (in_tx, mut in_rx) = mpsc::unbounded_channel::<StreamEvent>();
        let (out_tx, out_rx) = mpsc::unbounded_channel::<String>();
        let protocol = self.protocol;
        if protocol == RealtimeProtocol::WebSocket {
            self.outbound_tx = Some(out_tx);
        }

        let rt = app_store(cx).read(cx).rt.clone();
        let (ui_tx, ui_rx) = async_channel::unbounded::<StreamEvent>();
        let (done_tx, done_rx) = async_channel::bounded::<Result<(), String>>(1);

        rt.spawn(async move {
            let forwarder = tokio::spawn(async move {
                while let Some(ev) = in_rx.recv().await {
                    if ui_tx.send(ev).await.is_err() {
                        break;
                    }
                }
            });

            let result = match protocol {
                RealtimeProtocol::WebSocket => {
                    connect_websocket(&url, &headers, out_rx, in_tx, cancel).await
                }
                RealtimeProtocol::Sse => {
                    connect_sse(&url, sse_method, sse_body.as_deref(), &headers, in_tx, cancel)
                        .await
                }
            };

            let _ = forwarder.await;
            let _ = done_tx.send(result).await;
        });

        cx.spawn(async move |this, cx| {
            while let Ok(ev) = ui_rx.recv().await {
                if this
                    .update(cx, |modal, cx| {
                        if ev.direction == StreamDirection::System
                            && ev.payload.contains("Connected")
                        {
                            modal.connecting = false;
                            modal.connected = true;
                        }
                        if ev.direction == StreamDirection::Incoming {
                            if let Some(tok) = extract_ai_delta(&ev.payload) {
                                modal.ai_stream_text.push_str(&tok);
                            }
                        }
                        modal.events.push(ev);
                        if modal.events.len() > 500 {
                            modal.events.drain(0..modal.events.len() - 500);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            if let Ok(res) = done_rx.recv().await {
                let _ = this.update(cx, |modal, cx| {
                    modal.connecting = false;
                    modal.connected = false;
                    modal.outbound_tx = None;
                    modal.cancel_token = None;
                    if let Err(err) = res {
                        modal.error = Some(err.clone());
                        modal
                            .events
                            .push(StreamEvent::system(format!("Error: {err}")));
                    }
                    cx.notify();
                });
            }
        })
        .detach();

        cx.notify();
    }

    fn disconnect(&mut self, cx: &mut Context<Self>) {
        if let Some(tok) = self.cancel_token.take() {
            tok.cancel();
        }
        self.outbound_tx = None;
        self.connecting = false;
        self.connected = false;
        cx.notify();
    }

    fn send_message(&mut self, cx: &mut Context<Self>) {
        let msg = self.message_input.read(cx).value().to_string();
        if msg.is_empty() {
            return;
        }
        let Some(tx) = &self.outbound_tx else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Connect WebSocket first", cx);
            });
            return;
        };
        if tx.send(msg).is_ok() {
            self.message_input.update(cx, |i, cx| i.set_value("", cx));
        }
        cx.notify();
    }

    fn clear_events(&mut self, cx: &mut Context<Self>) {
        self.events.clear();
        self.ai_stream_text.clear();
        cx.notify();
    }
}

fn format_ts(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&Local).format("%H:%M:%S%.3f").to_string())
        .unwrap_or_default()
}

impl Render for RealtimeModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let is_ws = self.protocol == RealtimeProtocol::WebSocket;
        let is_sse_post = !is_ws && self.sse_method == "POST";
        let is_active = self.connected || self.connecting;

        let self_ws = cx.entity().clone();
        let self_sse = cx.entity().clone();
        let self_get = cx.entity().clone();
        let self_post = cx.entity().clone();
        let self_conn = cx.entity().clone();
        let self_disc = cx.entity().clone();
        let self_clear = cx.entity().clone();
        let self_send = cx.entity().clone();

        let status_badge = if self.connected {
            Badge::new("Connected").xs().success()
        } else if self.connecting {
            Badge::new("Connecting").xs().accent()
        } else {
            Badge::new("Disconnected").xs()
        };

        let header_controls = div()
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
                            .items_center()
                            .gap_2()
                            .child(
                                Tabs::new()
                                    .item(
                                        TabItem::new("rt-tab-ws", "WebSocket")
                                            .active(is_ws)
                                            .on_click(move |_, cx| {
                                                self_ws.update(cx, |this, cx| {
                                                    this.set_protocol(
                                                        RealtimeProtocol::WebSocket,
                                                        cx,
                                                    )
                                                });
                                            }),
                                    )
                                    .item(
                                        TabItem::new("rt-tab-sse", "SSE / AI Stream")
                                            .active(!is_ws)
                                            .on_click(move |_, cx| {
                                                self_sse.update(cx, |this, cx| {
                                                    this.set_protocol(RealtimeProtocol::Sse, cx)
                                                });
                                            }),
                                    ),
                            )
                            .when(!is_ws, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new("rt-sse-get", "GET")
                                                .xs()
                                                .active(self.sse_method == "GET")
                                                .on_click(move |_, cx| {
                                                    self_get.update(cx, |this, cx| {
                                                        this.set_sse_method("GET", cx)
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("rt-sse-post", "POST")
                                                .xs()
                                                .active(self.sse_method == "POST")
                                                .on_click(move |_, cx| {
                                                    self_post.update(cx, |this, cx| {
                                                        this.set_sse_method("POST", cx)
                                                    });
                                                }),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(status_badge)
                            .child(
                                Button::new("rt-clear", "Clear")
                                    .xs()
                                    .icon("trash-2")
                                    .on_click(move |_, cx| {
                                        self_clear.update(cx, |this, cx| this.clear_events(cx));
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(form_field("URL", self.url_input.clone())),
                    )
                    .child(
                        div()
                            .w(px(210.0))
                            .child(form_field("Bearer Token", self.token_input.clone())),
                    )
                    .child(if is_active {
                        Button::new("rt-disconnect", "Disconnect")
                            .sm()
                            .danger()
                            .icon("square")
                            .on_click(move |_, cx| {
                                self_disc.update(cx, |this, cx| this.disconnect(cx));
                            })
                    } else {
                        Button::new("rt-connect", "Connect")
                            .sm()
                            .primary()
                            .icon("plug")
                            .on_click(move |_, cx| {
                                self_conn.update(cx, |this, cx| this.connect(cx));
                            })
                    }),
            )
            .when(is_sse_post, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.text_muted)
                                .child("JSON Request Body (OpenAI / Anthropic / Gemini / Ollama)"),
                        )
                        .child(
                            div()
                                .h(px(108.0))
                                .w_full()
                                .rounded_md()
                                .border_1()
                                .border_color(c.border_subtle)
                                .overflow_hidden()
                                .child(self.body_editor.clone()),
                        ),
                )
            })
            .when_some(self.error.clone(), |el, err| {
                el.child(alert_box(AlertKind::Error, err))
            });

        let ai_preview = if !self.ai_stream_text.is_empty() {
            let preview_text = self.ai_stream_text.clone();
            let copy_text = preview_text.clone();
            Some(
                div()
                    .w_full()
                    .max_h(px(150.0))
                    .rounded_md()
                    .border_1()
                    .border_color(c.accent_border)
                    .bg(c.bg_secondary)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .px_2p5()
                            .py_1()
                            .border_b_1()
                            .border_color(c.border_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(Badge::new("AI Stream Preview").xs().accent()),
                            )
                            .child(
                                Button::new("rt-copy-ai", "Copy")
                                    .xs()
                                    .icon("copy")
                                    .on_click(move |_, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_text.clone(),
                                        ));
                                        app_store(cx).update(cx, |s, cx| {
                                            s.push_toast(
                                                ToastKind::Success,
                                                "Stream output copied",
                                                cx,
                                            );
                                        });
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("rt-ai-preview-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_2p5()
                            .text_xs()
                            .text_color(c.text_primary)
                            .child(preview_text),
                    ),
            )
        } else {
            None
        };

        let events_view = if self.events.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "radio",
                    "No events yet",
                    "Connect to a WebSocket, SSE, or AI streaming (POST SSE / NDJSON) endpoint.",
                    None,
                ))
                .into_any_element()
        } else {
            div()
                .id("rt-events-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .children(self.events.iter().rev().enumerate().map(|(idx, ev)| {
                    let badge = match ev.direction {
                        StreamDirection::Incoming => Badge::new("IN").xs().success(),
                        StreamDirection::Outgoing => Badge::new("OUT").xs().accent(),
                        StreamDirection::System => Badge::new("SYS").xs(),
                    };
                    div()
                        .id(SharedString::from(format!("rt-ev-{idx}")))
                        .w_full()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .bg(c.bg_secondary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .flex()
                        .items_start()
                        .gap_2()
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(10.0))
                                .text_color(c.text_dim)
                                .child(format_ts(ev.timestamp_ms)),
                        )
                        .child(div().flex_shrink_0().child(badge))
                        .when_some(ev.event_type.clone(), |el, ev_type| {
                            el.child(div().flex_shrink_0().child(Badge::new(ev_type).xs()))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(c.text_primary)
                                .child(ev.payload.clone()),
                        )
                }))
                .into_any_element()
        };

        let content = div()
            .p_3()
            .w_full()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(header_controls)
            .when_some(ai_preview, |el, p| el.child(p))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded_md()
                    .border_1()
                    .border_color(c.border_subtle)
                    .bg(c.bg_primary)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(events_view),
            )
            .when(is_ws, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(self.message_input.clone()))
                        .child(
                            Button::new("rt-send", "Send")
                                .sm()
                                .primary()
                                .icon("zap")
                                .on_click(move |_, cx| {
                                    self_send.update(cx, |this, cx| this.send_message(cx));
                                }),
                        ),
                )
            });

        Modal::new("WebSocket / SSE / AI Stream", px(860.0), px(640.0), content)
            .icon("radio")
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
