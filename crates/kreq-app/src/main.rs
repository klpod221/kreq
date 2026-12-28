// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod assets;
mod components;
mod state;

pub use klpod221_ui::{theme, ui};

use crate::assets::{KReqAssets, FIRA_CODE_NERD_FONT};
use crate::components::shell::AppShell;
use crate::state::{AppStore, AppStoreHandle, WorkspaceStore, WorkspaceStoreHandle};
use gpui::{
    actions, px, size, App, AppContext, Bounds, Menu, MenuItem, WindowBounds, WindowOptions,
};
use klpod221_core::logging::{self, LogConfig};
use klpod221_gpui::{apply_theme, TokioRuntime};
use klpod221_ui::{CompositeAssetSource, UiKitAssets};
use kreq_core::models::DEFAULT_ACCENT_HEX_DARK;
use kreq_core::state::AppState;
use std::borrow::Cow;
use std::sync::Arc;

actions!(kreq, [Quit]);

fn open_main_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
    let window_options = WindowOptions {
        app_id: Some("com.klpod221.KReq".to_string()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui::TitlebarOptions {
            title: Some("KReq".into()),
            ..Default::default()
        }),
        ..Default::default()
    };

    let task = cx.open_window(window_options, move |_window, cx| cx.new(AppShell::new));
    cx.spawn(async move |_cx| {
        if let Err(e) = task.await {
            log::error!("Failed to open KReq window: {e}");
        }
    })
    .detach();
    cx.activate(true);
}

fn main() {
    let _log_guard = logging::init(&LogConfig::new(
        "com.klpod221.kreq",
        "kreq.log",
        "warn,kreq=info,kreq_core=info,klpod221_ui=info",
    ));

    let rt = TokioRuntime::new("kreq-tokio", 8).expect("failed to start Tokio runtime");
    let (app_state, settings, collections, saved_requests, environments, history) =
        rt.block_on(async {
            let state = Arc::new(AppState::init().await.expect("failed to initialize AppState"));
            let settings = state.db.load_settings().await.unwrap_or_default();
            let collections = state.db.list_collections().await.unwrap_or_default();
            let saved_requests = state.db.list_saved_requests().await.unwrap_or_default();
            let environments = state.db.list_environments().await.unwrap_or_default();
            let history = state.db.list_history(200).await.unwrap_or_default();
            (state, settings, collections, saved_requests, environments, history)
        });

    let app = gpui_platform::application().with_assets(CompositeAssetSource::new(
        KReqAssets,
        UiKitAssets,
    ));
    app.run(move |cx: &mut App| {
        let _ = cx
            .text_system()
            .add_fonts(vec![Cow::Borrowed(FIRA_CODE_NERD_FONT)]);

        let is_light = settings.theme_mode == "light";
        let accent = if settings.accent_hex == 0 {
            DEFAULT_ACCENT_HEX_DARK
        } else {
            settings.accent_hex
        };
        apply_theme(cx, is_light, accent);

        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![Menu {
            name: "KReq".into(),
            items: vec![MenuItem::action("Quit KReq", Quit)],
            disabled: false,
        }]);

        let store = cx.new(|_| {
            AppStore::new(
                app_state.clone(),
                rt.clone(),
                settings,
                collections,
                saved_requests,
                environments,
                history,
            )
        });
        let store_for_upd = store.clone();
        cx.set_global(AppStoreHandle(store));

        let ws = cx.new(WorkspaceStore::new);
        cx.set_global(WorkspaceStoreHandle(ws));

        open_main_window(cx);
        store_for_upd.update(cx, |s, cx| s.check_for_updates(true, cx));
    });
}
