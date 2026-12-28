// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::{AppSettings, Collection, Environment, HistoryEntry, HttpMethod, SavedRequest};
use crate::vault::{SecretVault, VaultBackend};
use chrono::Utc;
use klpod221_vault::MasterKey;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Vault error: {0}")]
    Vault(String),
}

pub type StorageResult<T> = Result<T, StorageError>;

pub struct DatabaseService {
    pool: SqlitePool,
    vault: Arc<SecretVault>,
}

impl DatabaseService {
    pub fn vault(&self) -> &SecretVault {
        &self.vault
    }

    pub fn default_db_path() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("kreq")
            .join("kreq.db")
    }

    pub async fn open_default() -> StorageResult<Self> {
        let path = Self::default_db_path();
        Self::open_path(&path).await
    }

    pub async fn open_path(path: &Path) -> StorageResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let opts = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(opts)
            .await?;
        let svc = Self {
            pool,
            vault: Arc::new(SecretVault::open_default()),
        };
        svc.migrate().await?;
        Ok(svc)
    }

    pub async fn open_in_memory() -> StorageResult<Self> {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")?;
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?;
        let svc = Self {
            pool,
            vault: Arc::new(SecretVault::from_key(
                MasterKey::generate(),
                VaultBackend::Ephemeral,
            )),
        };
        svc.migrate().await?;
        Ok(svc)
    }

    async fn migrate(&self) -> StorageResult<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS collections (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS saved_requests (
                id TEXT PRIMARY KEY,
                collection_id TEXT NOT NULL,
                name TEXT NOT NULL,
                request_json TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                FOREIGN KEY (collection_id) REFERENCES collections(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS environments (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                variables_json TEXT NOT NULL,
                is_active INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS history (
                id TEXT PRIMARY KEY,
                method TEXT NOT NULL,
                url TEXT NOT NULL,
                status INTEGER,
                elapsed_ms INTEGER,
                request_json TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        // Idempotent column migrations for existing databases.
        let _ = sqlx::query(
            "ALTER TABLE collections ADD COLUMN default_auth_json TEXT NOT NULL DEFAULT '{\"type\":\"none\"}'",
        )
        .execute(&self.pool)
        .await;
        let _ = sqlx::query(
            "ALTER TABLE collections ADD COLUMN default_headers_json TEXT NOT NULL DEFAULT '[]'",
        )
        .execute(&self.pool)
        .await;
        let _ = sqlx::query(
            "ALTER TABLE saved_requests ADD COLUMN folder_path TEXT NOT NULL DEFAULT ''",
        )
        .execute(&self.pool)
        .await;

        Ok(())
    }

    // ---- Collections ----

    pub async fn list_collections(&self) -> StorageResult<Vec<Collection>> {
        let rows = sqlx::query(
            "SELECT id, name, description, default_auth_json, default_headers_json, created_at, updated_at FROM collections ORDER BY name ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let auth_json: String = r.get("default_auth_json");
                let headers_json: String = r.get("default_headers_json");
                Collection {
                    id: r.get("id"),
                    name: r.get("name"),
                    description: r.get("description"),
                    default_auth: serde_json::from_str(&auth_json).unwrap_or_default(),
                    default_headers: serde_json::from_str(&headers_json).unwrap_or_default(),
                    created_at: r.get("created_at"),
                    updated_at: r.get("updated_at"),
                }
            })
            .collect())
    }

    pub async fn create_collection(&self, name: &str, description: &str) -> StorageResult<Collection> {
        let now = Utc::now().timestamp();
        let col = Collection {
            id: Uuid::new_v4().to_string(),
            name: name.trim().to_string(),
            description: description.to_string(),
            default_auth: crate::models::AuthConfig::None,
            default_headers: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        sqlx::query(
            "INSERT INTO collections (id, name, description, default_auth_json, default_headers_json, created_at, updated_at) VALUES (?, ?, ?, '{\"type\":\"none\"}', '[]', ?, ?)",
        )
        .bind(&col.id)
        .bind(&col.name)
        .bind(&col.description)
        .bind(col.created_at)
        .bind(col.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(col)
    }

    pub async fn update_collection(&self, col: &Collection) -> StorageResult<()> {
        let auth_json = serde_json::to_string(&col.default_auth)?;
        let headers_json = serde_json::to_string(&col.default_headers)?;
        let now = Utc::now().timestamp();
        sqlx::query(
            "UPDATE collections SET name = ?, description = ?, default_auth_json = ?, default_headers_json = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&col.name)
        .bind(&col.description)
        .bind(auth_json)
        .bind(headers_json)
        .bind(now)
        .bind(&col.id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_collection(&self, id: &str) -> StorageResult<()> {
        sqlx::query("DELETE FROM saved_requests WHERE collection_id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM collections WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Saved Requests ----

    pub async fn list_saved_requests(&self) -> StorageResult<Vec<SavedRequest>> {
        let rows = sqlx::query(
            "SELECT id, collection_id, folder_path, name, request_json, created_at, updated_at FROM saved_requests ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let json: String = r.get("request_json");
            let request = serde_json::from_str(&json)?;
            out.push(SavedRequest {
                id: r.get("id"),
                collection_id: r.get("collection_id"),
                folder_path: r.get("folder_path"),
                name: r.get("name"),
                request,
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            });
        }
        Ok(out)
    }

    pub async fn upsert_saved_request(&self, req: &SavedRequest) -> StorageResult<()> {
        let json = serde_json::to_string(&req.request)?;
        sqlx::query(
            r#"
            INSERT INTO saved_requests (id, collection_id, folder_path, name, request_json, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                collection_id = excluded.collection_id,
                folder_path = excluded.folder_path,
                name = excluded.name,
                request_json = excluded.request_json,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&req.id)
        .bind(&req.collection_id)
        .bind(&req.folder_path)
        .bind(&req.name)
        .bind(json)
        .bind(req.created_at)
        .bind(req.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_saved_request(&self, id: &str) -> StorageResult<()> {
        sqlx::query("DELETE FROM saved_requests WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Environments ----

    pub async fn list_environments(&self) -> StorageResult<Vec<Environment>> {
        let rows = sqlx::query(
            "SELECT id, name, variables_json, is_active, created_at, updated_at FROM environments ORDER BY name ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let json: String = r.get("variables_json");
            let variables = self
                .vault
                .decrypt_variables(&json)
                .map_err(StorageError::Vault)?;
            let is_active: i64 = r.get("is_active");
            out.push(Environment {
                id: r.get("id"),
                name: r.get("name"),
                variables,
                is_active: is_active != 0,
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            });
        }
        Ok(out)
    }

    pub async fn upsert_environment(&self, env: &Environment) -> StorageResult<()> {
        let json = self
            .vault
            .encrypt_variables(&env.variables)
            .map_err(StorageError::Vault)?;
        sqlx::query(
            r#"
            INSERT INTO environments (id, name, variables_json, is_active, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                variables_json = excluded.variables_json,
                is_active = excluded.is_active,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&env.id)
        .bind(&env.name)
        .bind(json)
        .bind(if env.is_active { 1_i64 } else { 0_i64 })
        .bind(env.created_at)
        .bind(env.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_environment(&self, id: &str) -> StorageResult<()> {
        sqlx::query("DELETE FROM environments WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_active_environment(&self, id: Option<&str>) -> StorageResult<()> {
        sqlx::query("UPDATE environments SET is_active = 0")
            .execute(&self.pool)
            .await?;
        if let Some(target_id) = id {
            sqlx::query("UPDATE environments SET is_active = 1 WHERE id = ?")
                .bind(target_id)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    // ---- History (capped at 200 entries) ----

    pub async fn add_history(&self, entry: &HistoryEntry) -> StorageResult<()> {
        let json = serde_json::to_string(&entry.request)?;
        sqlx::query(
            "INSERT INTO history (id, method, url, status, elapsed_ms, request_json, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&entry.id)
        .bind(entry.method.as_str())
        .bind(&entry.url)
        .bind(entry.status.map(|s| s as i64))
        .bind(entry.elapsed_ms.map(|e| e as i64))
        .bind(json)
        .bind(entry.created_at)
        .execute(&self.pool)
        .await?;

        sqlx::query(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY created_at DESC LIMIT 200)",
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_history(&self, limit: i64) -> StorageResult<Vec<HistoryEntry>> {
        let rows = sqlx::query(
            "SELECT id, method, url, status, elapsed_ms, request_json, created_at FROM history ORDER BY created_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let json: String = r.get("request_json");
            let method_str: String = r.get("method");
            let status: Option<i64> = r.get("status");
            let elapsed: Option<i64> = r.get("elapsed_ms");
            out.push(HistoryEntry {
                id: r.get("id"),
                method: HttpMethod::from_str_lossy(&method_str),
                url: r.get("url"),
                status: status.map(|s| s as u16),
                elapsed_ms: elapsed.map(|e| e as u64),
                request: serde_json::from_str(&json)?,
                created_at: r.get("created_at"),
            });
        }
        Ok(out)
    }

    pub async fn clear_history(&self) -> StorageResult<()> {
        sqlx::query("DELETE FROM history").execute(&self.pool).await?;
        Ok(())
    }

    // ---- Settings ----

    pub async fn load_settings(&self) -> StorageResult<AppSettings> {
        let row = sqlx::query("SELECT value_json FROM app_settings WHERE key = 'app'")
            .fetch_optional(&self.pool)
            .await?;
        if let Some(r) = row {
            let json: String = r.get("value_json");
            Ok(serde_json::from_str(&json).unwrap_or_default())
        } else {
            Ok(AppSettings::default())
        }
    }

    pub async fn save_settings(&self, settings: &AppSettings) -> StorageResult<()> {
        let json = serde_json::to_string(settings)?;
        sqlx::query(
            "INSERT INTO app_settings (key, value_json) VALUES ('app', ?) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        )
        .bind(json)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RequestData;

    #[tokio::test]
    async fn sqlite_crud_round_trip() {
        let db = DatabaseService::open_in_memory().await.unwrap();

        let mut col = db.create_collection("Core API", "Main").await.unwrap();
        assert_eq!(db.list_collections().await.unwrap().len(), 1);
        col.default_auth = crate::models::AuthConfig::Bearer {
            token: "col-token".into(),
        };
        db.update_collection(&col).await.unwrap();
        let reloaded = db.list_collections().await.unwrap();
        assert_eq!(reloaded[0].default_auth, col.default_auth);

        let now = Utc::now().timestamp();
        let req = SavedRequest {
            id: Uuid::new_v4().to_string(),
            collection_id: col.id.clone(),
            folder_path: "Auth/OAuth".to_string(),
            name: "Get Users".to_string(),
            request: RequestData {
                url: "https://httpbin.org/get".to_string(),
                ..Default::default()
            },
            created_at: now,
            updated_at: now,
        };
        db.upsert_saved_request(&req).await.unwrap();
        let saved = db.list_saved_requests().await.unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].folder_path, "Auth/OAuth");

        let hist = HistoryEntry {
            id: Uuid::new_v4().to_string(),
            method: HttpMethod::Get,
            url: "https://httpbin.org/get".to_string(),
            status: Some(200),
            elapsed_ms: Some(123),
            request: req.request.clone(),
            created_at: now,
        };
        db.add_history(&hist).await.unwrap();
        assert_eq!(db.list_history(50).await.unwrap().len(), 1);

        let mut settings = db.load_settings().await.unwrap();
        settings.theme_mode = "light".to_string();
        db.save_settings(&settings).await.unwrap();
        assert_eq!(db.load_settings().await.unwrap().theme_mode, "light");

        // Verify environment variables are encrypted at rest in SQLite
        let env = Environment {
            id: Uuid::new_v4().to_string(),
            name: "Production".to_string(),
            variables: vec![crate::models::KeyValueRow::new(
                "OPENAI_API_KEY",
                "sk-plain-must-not-leak",
            )],
            is_active: true,
            created_at: now,
            updated_at: now,
        };
        db.upsert_environment(&env).await.unwrap();
        let raw_row = sqlx::query("SELECT variables_json FROM environments WHERE id = ?")
            .bind(&env.id)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        let raw_json: String = raw_row.get("variables_json");
        assert!(raw_json.starts_with("kreq-vault:v1:"));
        assert!(!raw_json.contains("sk-plain-must-not-leak"));

        let envs = db.list_environments().await.unwrap();
        assert_eq!(envs.len(), 1);
        assert_eq!(envs[0].variables[0].value, "sk-plain-must-not-leak");

        db.delete_collection(&col.id).await.unwrap();
        assert!(db.list_collections().await.unwrap().is_empty());
        assert!(db.list_saved_requests().await.unwrap().is_empty());
    }
}
