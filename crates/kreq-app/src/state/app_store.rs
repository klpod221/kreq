// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use klpod221_gpui::{apply_theme, TokioRuntime};
use crate::ui::{ToastKind, ToastMessage};
use chrono::Utc;
use gpui::{App, Context, Entity, Global};
use kreq_core::importers::ImportedBundle;
use kreq_core::models::{
    AppSettings, Collection, Environment, HistoryEntry, RequestData, SavedRequest,
    DEFAULT_ACCENT_HEX_DARK, DEFAULT_ACCENT_HEX_LIGHT,
};
use kreq_core::state::AppState;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Collections,
    History,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Environments,
    Import,
    CodeGen,
    Settings,
    CommandPalette,
    CollectionSettings(String),
    ConfirmCloseTab(String),
}

#[derive(Clone)]
pub struct AppStoreHandle(pub Entity<AppStore>);
impl Global for AppStoreHandle {}

pub fn app_store(cx: &App) -> Entity<AppStore> {
    cx.global::<AppStoreHandle>().0.clone()
}

pub struct AppStore {
    pub state: Arc<AppState>,
    pub rt: TokioRuntime,
    pub settings: AppSettings,
    pub is_light: bool,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub sidebar_tab: SidebarTab,
    pub sidebar_search: String,
    pub expanded_collections: HashSet<String>,
    pub layout_horizontal: bool,
    pub active_modal: ActiveModal,
    pub collections: Vec<Collection>,
    pub saved_requests: Vec<SavedRequest>,
    pub environments: Vec<Environment>,
    pub active_env_id: Option<String>,
    pub history: Vec<HistoryEntry>,
    pub cookie_jar: kreq_core::CookieJar,
    pub latest_update: Option<klpod221_core::UpdateInfo>,
    pub checking_update: bool,
    pub toasts: Vec<ToastMessage>,
    next_toast_id: u64,
}

impl AppStore {
    pub fn new(
        state: Arc<AppState>,
        rt: TokioRuntime,
        settings: AppSettings,
        collections: Vec<Collection>,
        saved_requests: Vec<SavedRequest>,
        environments: Vec<Environment>,
        history: Vec<HistoryEntry>,
    ) -> Self {
        let is_light = settings.theme_mode == "light";
        let expanded_collections = collections.iter().map(|c| c.id.clone()).collect();
        let active_env_id = environments.iter().find(|e| e.is_active).map(|e| e.id.clone());
        Self {
            state,
            rt,
            settings,
            is_light,
            sidebar_open: true,
            sidebar_width: 250.0,
            sidebar_tab: SidebarTab::Collections,
            sidebar_search: String::new(),
            expanded_collections,
            layout_horizontal: false,
            active_modal: ActiveModal::None,
            collections,
            saved_requests,
            environments,
            active_env_id,
            history,
            cookie_jar: kreq_core::new_cookie_jar(),
            latest_update: None,
            checking_update: false,
            toasts: Vec::new(),
            next_toast_id: 1,
        }
    }

    pub fn active_vars(&self) -> HashMap<String, String> {
        let Some(env_id) = self.active_env_id.as_deref() else {
            return HashMap::new();
        };
        self.environments
            .iter()
            .find(|e| e.id == env_id)
            .map(|e| e.to_map())
            .unwrap_or_default()
    }

    pub fn push_toast(&mut self, kind: ToastKind, text: impl Into<String>, cx: &mut Context<Self>) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastMessage {
            id,
            kind,
            text: text.into(),
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
        cx.notify();

        let store = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                let _ = tx.send_blocking(());
            });
            let _ = rx.recv().await;
            store.update(cx, |s, cx| {
                s.dismiss_toast(id, cx);
            });
        })
        .detach();
    }

    pub fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|t| t.id != id);
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.is_light = !self.is_light;
        self.settings.theme_mode = if self.is_light { "light" } else { "dark" }.to_string();
        let accent = if self.is_light {
            DEFAULT_ACCENT_HEX_LIGHT
        } else {
            DEFAULT_ACCENT_HEX_DARK
        };
        self.settings.accent_hex = accent;
        apply_theme(cx, self.is_light, accent);

        let db = self.state.db.clone();
        let settings = self.settings.clone();
        self.rt.spawn(async move {
            let _ = db.save_settings(&settings).await;
        });
        cx.notify();
    }

    pub fn toggle_auto_save(&mut self, cx: &mut Context<Self>) {
        self.settings.auto_save = !self.settings.auto_save;
        let enabled = self.settings.auto_save;
        let db = self.state.db.clone();
        let settings = self.settings.clone();
        self.rt.spawn(async move {
            let _ = db.save_settings(&settings).await;
        });
        self.push_toast(
            ToastKind::Info,
            if enabled {
                "Auto Save ON"
            } else {
                "Auto Save OFF"
            },
            cx,
        );
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    pub fn set_sidebar_tab(&mut self, tab: SidebarTab, cx: &mut Context<Self>) {
        self.sidebar_tab = tab;
        cx.notify();
    }

    pub fn set_sidebar_search(&mut self, query: String, cx: &mut Context<Self>) {
        self.sidebar_search = query;
        cx.notify();
    }

    pub fn toggle_collection_expanded(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.expanded_collections.remove(id) {
            self.expanded_collections.insert(id.to_string());
        }
        cx.notify();
    }

    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        self.layout_horizontal = !self.layout_horizontal;
        cx.notify();
    }

    pub fn open_modal(&mut self, modal: ActiveModal, cx: &mut Context<Self>) {
        self.active_modal = modal;
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        if self.active_modal != ActiveModal::None {
            self.active_modal = ActiveModal::None;
            cx.notify();
        }
    }

    pub fn update_settings(&mut self, settings: AppSettings, cx: &mut Context<Self>) {
        self.is_light = settings.theme_mode == "light";
        let accent = if settings.accent_hex == 0 {
            if self.is_light {
                DEFAULT_ACCENT_HEX_LIGHT
            } else {
                DEFAULT_ACCENT_HEX_DARK
            }
        } else {
            settings.accent_hex
        };
        self.settings = settings.clone();
        apply_theme(cx, self.is_light, accent);

        let db = self.state.db.clone();
        self.rt.spawn(async move {
            let _ = db.save_settings(&settings).await;
        });
        cx.notify();
    }

    pub fn set_active_env(&mut self, env_id: Option<String>, cx: &mut Context<Self>) {
        self.active_env_id = env_id.clone();
        for env in &mut self.environments {
            env.is_active = env_id.as_deref() == Some(env.id.as_str());
        }
        let db = self.state.db.clone();
        self.rt.spawn(async move {
            let _ = db.set_active_environment(env_id.as_deref()).await;
        });
        cx.notify();
    }

    pub fn create_environment(&mut self, name: String, cx: &mut Context<Self>) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let now = Utc::now().timestamp();
        let env = Environment {
            id: Uuid::new_v4().to_string(),
            name: trimmed,
            variables: Vec::new(),
            is_active: self.environments.is_empty(),
            created_at: now,
            updated_at: now,
        };
        self.save_environment(env, cx);
    }

    pub fn save_environment(&mut self, mut env: Environment, cx: &mut Context<Self>) {
        env.updated_at = Utc::now().timestamp();
        let db = self.state.db.clone();
        let env_clone = env.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move {
                db.upsert_environment(&env_clone).await?;
                if env_clone.is_active {
                    db.set_active_environment(Some(&env_clone.id)).await?;
                }
                Ok::<Environment, kreq_core::StorageError>(env_clone)
            },
            |this, res, cx| match res {
                Ok(saved) => {
                    if saved.is_active {
                        this.active_env_id = Some(saved.id.clone());
                        for e in &mut this.environments {
                            e.is_active = e.id == saved.id;
                        }
                    }
                    if let Some(slot) = this.environments.iter_mut().find(|e| e.id == saved.id) {
                        *slot = saved;
                    } else {
                        this.environments.push(saved);
                        this.environments.sort_by(|a, b| a.name.cmp(&b.name));
                    }
                    this.push_toast(ToastKind::Success, "Environment saved", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Failed to save env: {e}"), cx);
                }
            },
        );
    }

    pub fn delete_environment(&mut self, id: String, cx: &mut Context<Self>) {
        let db = self.state.db.clone();
        let id_clone = id.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move { db.delete_environment(&id_clone).await },
            move |this, res, cx| match res {
                Ok(()) => {
                    this.environments.retain(|e| e.id != id);
                    if this.active_env_id.as_deref() == Some(id.as_str()) {
                        this.active_env_id = None;
                    }
                    this.push_toast(ToastKind::Info, "Environment deleted", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Delete failed: {e}"), cx);
                }
            },
        );
    }

    pub fn import_bundle(&mut self, bundle: ImportedBundle, cx: &mut Context<Self>) {
        let db = self.state.db.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move {
                let col = db
                    .create_collection(&bundle.collection_name, &bundle.description)
                    .await?;
                let now = Utc::now().timestamp();
                let mut saved_reqs = Vec::with_capacity(bundle.requests.len());
                for (name, request) in bundle.requests {
                    let sr = SavedRequest {
                        id: Uuid::new_v4().to_string(),
                        collection_id: col.id.clone(),
                        folder_path: String::new(),
                        name,
                        request,
                        created_at: now,
                        updated_at: now,
                    };
                    db.upsert_saved_request(&sr).await?;
                    saved_reqs.push(sr);
                }
                let created_env = if let Some((env_name, vars)) = bundle.suggested_env {
                    let env = Environment {
                        id: Uuid::new_v4().to_string(),
                        name: env_name,
                        variables: vars,
                        is_active: true,
                        created_at: now,
                        updated_at: now,
                    };
                    db.upsert_environment(&env).await?;
                    db.set_active_environment(Some(&env.id)).await?;
                    Some(env)
                } else {
                    None
                };
                Ok::<(Collection, Vec<SavedRequest>, Option<Environment>), kreq_core::StorageError>(
                    (col, saved_reqs, created_env),
                )
            },
            |this, res, cx| match res {
                Ok((col, reqs, created_env)) => {
                    let count = reqs.len();
                    let col_name = col.name.clone();
                    this.expanded_collections.insert(col.id.clone());
                    this.collections.push(col);
                    this.collections.sort_by(|a, b| a.name.cmp(&b.name));
                    for r in reqs.into_iter().rev() {
                        this.saved_requests.insert(0, r);
                    }
                    if let Some(env) = created_env {
                        this.active_env_id = Some(env.id.clone());
                        for e in &mut this.environments {
                            e.is_active = false;
                        }
                        this.environments.push(env);
                        this.environments.sort_by(|a, b| a.name.cmp(&b.name));
                    }
                    this.active_modal = ActiveModal::None;
                    this.push_toast(
                        ToastKind::Success,
                        format!("Imported '{col_name}' ({count} requests)"),
                        cx,
                    );
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Import failed: {e}"), cx);
                }
            },
        );
    }

    pub fn duplicate_saved_request(&mut self, src: SavedRequest, cx: &mut Context<Self>) {
        let now = Utc::now().timestamp();
        let copy = SavedRequest {
            id: Uuid::new_v4().to_string(),
            collection_id: src.collection_id,
            folder_path: src.folder_path,
            name: format!("{} (Copy)", src.name),
            request: src.request,
            created_at: now,
            updated_at: now,
        };
        let db = self.state.db.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move {
                db.upsert_saved_request(&copy).await?;
                Ok::<SavedRequest, kreq_core::StorageError>(copy)
            },
            |this, res, cx| match res {
                Ok(req) => {
                    this.saved_requests.insert(0, req);
                    this.push_toast(ToastKind::Success, "Request duplicated", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Duplicate failed: {e}"), cx);
                }
            },
        );
    }

    pub fn create_request_in_collection(
        &mut self,
        collection_id: String,
        name: String,
        on_created: impl FnOnce(SavedRequest, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let now = Utc::now().timestamp();
        let sr = SavedRequest {
            id: Uuid::new_v4().to_string(),
            collection_id: collection_id.clone(),
            folder_path: String::new(),
            name,
            request: RequestData {
                auth: kreq_core::models::AuthConfig::Inherit,
                ..Default::default()
            },
            created_at: now,
            updated_at: now,
        };
        let db = self.state.db.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move {
                db.upsert_saved_request(&sr).await?;
                Ok::<SavedRequest, kreq_core::StorageError>(sr)
            },
            move |this, res, cx| match res {
                Ok(req) => {
                    this.expanded_collections.insert(collection_id);
                    this.saved_requests.insert(0, req.clone());
                    this.push_toast(ToastKind::Success, "Request created", cx);
                    on_created(req, cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Create failed: {e}"), cx);
                }
            },
        );
    }

    pub fn create_collection(&mut self, name: String, cx: &mut Context<Self>) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let db = self.state.db.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move { db.create_collection(&trimmed, "").await },
            |this, res, cx| match res {
                Ok(col) => {
                    this.expanded_collections.insert(col.id.clone());
                    this.collections.push(col);
                    this.collections.sort_by(|a, b| a.name.cmp(&b.name));
                    this.push_toast(ToastKind::Success, "Collection created", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Failed to create collection: {e}"), cx);
                }
            },
        );
    }

    pub fn delete_collection(&mut self, id: String, cx: &mut Context<Self>) {
        let db = self.state.db.clone();
        let id_clone = id.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move { db.delete_collection(&id_clone).await },
            move |this, res, cx| match res {
                Ok(()) => {
                    this.collections.retain(|c| c.id != id);
                    this.saved_requests.retain(|r| r.collection_id != id);
                    this.expanded_collections.remove(&id);
                    this.push_toast(ToastKind::Info, "Collection deleted", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Delete failed: {e}"), cx);
                }
            },
        );
    }

    pub fn save_request_with_options(
        &mut self,
        saved_id: Option<String>,
        name: String,
        request: kreq_core::models::RequestData,
        silent: bool,
        on_saved: impl FnOnce(String, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let db = self.state.db.clone();
        let existing_col = saved_id
            .as_deref()
            .and_then(|id| self.saved_requests.iter().find(|r| r.id == id))
            .map(|r| r.collection_id.clone())
            .or_else(|| self.collections.first().map(|c| c.id.clone()));
        let existing_folder = saved_id
            .as_deref()
            .and_then(|id| self.saved_requests.iter().find(|r| r.id == id))
            .map(|r| r.folder_path.clone())
            .unwrap_or_default();
        let existing_created = saved_id
            .as_deref()
            .and_then(|id| self.saved_requests.iter().find(|r| r.id == id))
            .map(|r| r.created_at);

        self.rt.spawn_to_gpui(
            cx,
            async move {
                let (col_id, created_col) = if let Some(cid) = existing_col {
                    (cid, None)
                } else {
                    let col = db.create_collection("My Collection", "").await?;
                    (col.id.clone(), Some(col))
                };
                let now = Utc::now().timestamp();
                let req = SavedRequest {
                    id: saved_id.unwrap_or_else(|| Uuid::new_v4().to_string()),
                    collection_id: col_id,
                    folder_path: existing_folder,
                    name,
                    request,
                    created_at: existing_created.unwrap_or(now),
                    updated_at: now,
                };
                db.upsert_saved_request(&req).await?;
                Ok::<(SavedRequest, Option<Collection>), kreq_core::StorageError>((req, created_col))
            },
            move |this, res, cx| match res {
                Ok((req, created_col)) => {
                    if let Some(col) = created_col {
                        this.expanded_collections.insert(col.id.clone());
                        this.collections.push(col);
                    }
                    let req_id = req.id.clone();
                    if let Some(slot) = this.saved_requests.iter_mut().find(|r| r.id == req_id) {
                        *slot = req;
                    } else {
                        this.saved_requests.insert(0, req);
                    }
                    if !silent {
                        this.push_toast(ToastKind::Success, "Request saved", cx);
                    }
                    on_saved(req_id, cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Save failed: {e}"), cx);
                }
            },
        );
    }

    pub fn delete_saved_request(&mut self, id: String, cx: &mut Context<Self>) {
        let db = self.state.db.clone();
        let id_clone = id.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move { db.delete_saved_request(&id_clone).await },
            move |this, res, cx| match res {
                Ok(()) => {
                    this.saved_requests.retain(|r| r.id != id);
                    this.push_toast(ToastKind::Info, "Request deleted", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Delete failed: {e}"), cx);
                }
            },
        );
    }

    pub fn record_history(&mut self, entry: HistoryEntry, cx: &mut Context<Self>) {
        self.history.insert(0, entry.clone());
        if self.history.len() > 200 {
            self.history.truncate(200);
        }
        let db = self.state.db.clone();
        self.rt.spawn(async move {
            let _ = db.add_history(&entry).await;
        });
        cx.notify();
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        let db = self.state.db.clone();
        self.rt.spawn(async move {
            let _ = db.clear_history().await;
        });
        self.push_toast(ToastKind::Info, "History cleared", cx);
    }

    pub fn update_collection(&mut self, col: Collection, cx: &mut Context<Self>) {
        let db = self.state.db.clone();
        let col_clone = col.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move {
                db.update_collection(&col_clone).await?;
                Ok::<Collection, kreq_core::StorageError>(col_clone)
            },
            |this, res, cx| match res {
                Ok(updated) => {
                    if let Some(slot) = this.collections.iter_mut().find(|c| c.id == updated.id) {
                        *slot = updated;
                    }
                    this.push_toast(ToastKind::Success, "Collection updated", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Update failed: {e}"), cx);
                }
            },
        );
    }

    pub fn set_request_folder(&mut self, req_id: String, folder: String, cx: &mut Context<Self>) {
        let Some(mut req) = self.saved_requests.iter().find(|r| r.id == req_id).cloned() else {
            return;
        };
        req.folder_path = folder.trim().trim_matches('/').to_string();
        req.updated_at = Utc::now().timestamp();
        let db = self.state.db.clone();
        let req_clone = req.clone();
        self.rt.spawn_to_gpui(
            cx,
            async move {
                db.upsert_saved_request(&req_clone).await?;
                Ok::<SavedRequest, kreq_core::StorageError>(req_clone)
            },
            |this, res, cx| match res {
                Ok(updated) => {
                    if let Some(slot) = this.saved_requests.iter_mut().find(|r| r.id == updated.id) {
                        *slot = updated;
                    }
                    this.push_toast(ToastKind::Success, "Folder updated", cx);
                }
                Err(e) => {
                    this.push_toast(ToastKind::Error, format!("Failed: {e}"), cx);
                }
            },
        );
    }

    pub fn apply_extracted_vars(&mut self, extracted: Vec<(String, String)>, cx: &mut Context<Self>) {
        if extracted.is_empty() {
            return;
        }
        let Some(env_id) = self.active_env_id.clone() else {
            self.push_toast(
                ToastKind::Warning,
                "Select an active Environment to store extracted variables",
                cx,
            );
            return;
        };
        let Some(env) = self.environments.iter_mut().find(|e| e.id == env_id) else {
            return;
        };
        let mut names = Vec::new();
        for (k, v) in extracted {
            names.push(k.clone());
            if let Some(row) = env.variables.iter_mut().find(|r| r.key == k) {
                row.value = v;
                row.enabled = true;
            } else {
                env.variables.push(kreq_core::models::KeyValueRow::new(k, v));
            }
        }
        let env_clone = env.clone();
        let db = self.state.db.clone();
        self.rt.spawn(async move {
            let _ = db.upsert_environment(&env_clone).await;
        });
        self.push_toast(
            ToastKind::Success,
            format!("Extracted {} var(s): {}", names.len(), names.join(", ")),
            cx,
        );
    }

    pub fn clear_cookie_jar(&mut self, cx: &mut Context<Self>) {
        self.cookie_jar = kreq_core::new_cookie_jar();
        self.push_toast(ToastKind::Info, "Session cookies cleared", cx);
    }

    pub fn check_for_updates(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.checking_update {
            return;
        }
        self.checking_update = true;
        cx.notify();
        self.rt.spawn_to_gpui(
            cx,
            async move {
                klpod221_core::check_github_latest("klpod221/kreq", env!("CARGO_PKG_VERSION")).await
            },
            move |this, res, cx| {
                this.checking_update = false;
                match res {
                    Ok(info) => {
                        let available = info.available;
                        let latest = info.latest_version.clone();
                        this.latest_update = Some(info);
                        if !silent {
                            if available {
                                this.push_toast(
                                    ToastKind::Info,
                                    format!("Update available: v{latest}"),
                                    cx,
                                );
                            } else {
                                this.push_toast(
                                    ToastKind::Success,
                                    "You are on the latest version",
                                    cx,
                                );
                            }
                        }
                    }
                    Err(e) => {
                        if !silent {
                            this.push_toast(
                                ToastKind::Warning,
                                format!("Update check failed: {e}"),
                                cx,
                            );
                        }
                    }
                }
                cx.notify();
            },
        );
    }
}
