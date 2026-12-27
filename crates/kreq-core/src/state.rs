// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::storage::{DatabaseService, StorageResult};
use std::sync::Arc;

/// Shared backend state holding `kreq-core` services.
pub struct AppState {
    pub db: Arc<DatabaseService>,
}

impl AppState {
    pub async fn init() -> StorageResult<Self> {
        let db = Arc::new(DatabaseService::open_default().await?);
        Ok(Self { db })
    }
}
