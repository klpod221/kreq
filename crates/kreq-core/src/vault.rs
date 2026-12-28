// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::KeyValueRow;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use klpod221_vault::{decrypt_str, encrypt_str, EncryptedPayload, MasterKey, KEY_LEN};
use std::path::PathBuf;

const KEYCHAIN_SERVICE: &str = "com.klpod221.kreq";
const KEYCHAIN_ACCOUNT: &str = "master-key";
const ENVELOPE_PREFIX: &str = "kreq-vault:v1:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultBackend {
    OsKeychain,
    LocalKeyfile,
    Ephemeral,
}

impl VaultBackend {
    pub fn label(&self) -> &'static str {
        match self {
            Self::OsKeychain => "OS Keychain · AES-256-GCM",
            Self::LocalKeyfile => "Local Keyfile · AES-256-GCM",
            Self::Ephemeral => "Ephemeral · AES-256-GCM",
        }
    }
}

/// Transparent AES-256-GCM secret vault backed by `klpod221-vault` for encrypting
/// KReq environment variables at rest in SQLite.
pub struct SecretVault {
    key: MasterKey,
    backend: VaultBackend,
}

impl SecretVault {
    pub fn from_key(key: MasterKey, backend: VaultBackend) -> Self {
        Self { key, backend }
    }

    /// Loads or initializes the vault master key from the OS keychain, falling back to a
    /// mode-`0600` local keyfile when no Secret Service / keychain is available.
    pub fn open_default() -> Self {
        if let Some(key) = load_or_create_keychain_key() {
            return Self::from_key(key, VaultBackend::OsKeychain);
        }
        if let Some(key) = load_or_create_keyfile() {
            return Self::from_key(key, VaultBackend::LocalKeyfile);
        }
        log::warn!("Vault falling back to ephemeral in-memory master key");
        Self::from_key(MasterKey::generate(), VaultBackend::Ephemeral)
    }

    pub fn backend(&self) -> VaultBackend {
        self.backend
    }

    pub fn encrypt_variables(&self, vars: &[KeyValueRow]) -> Result<String, String> {
        let json = serde_json::to_string(vars).map_err(|e| e.to_string())?;
        let payload = encrypt_str(&self.key, &json).map_err(|e| e.to_string())?;
        let encoded = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        Ok(format!("{ENVELOPE_PREFIX}{encoded}"))
    }

    /// Decrypts `kreq-vault:v1:` envelopes. Legacy plaintext JSON arrays remain readable
    /// for seamless migration on first save.
    pub fn decrypt_variables(&self, raw: &str) -> Result<Vec<KeyValueRow>, String> {
        if let Some(rest) = raw.strip_prefix(ENVELOPE_PREFIX) {
            let payload: EncryptedPayload =
                serde_json::from_str(rest).map_err(|e| e.to_string())?;
            let json = decrypt_str(&self.key, &payload).map_err(|e| e.to_string())?;
            serde_json::from_str(&json).map_err(|e| e.to_string())
        } else {
            serde_json::from_str(raw).map_err(|e| e.to_string())
        }
    }
}

fn decode_master_key(b64: &str) -> Option<MasterKey> {
    let bytes = B64.decode(b64.trim()).ok()?;
    let arr: [u8; KEY_LEN] = bytes.try_into().ok()?;
    Some(MasterKey::from_bytes(arr))
}

fn load_or_create_keychain_key() -> Option<MasterKey> {
    match klpod221_vault::keychain::load_secret(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT) {
        Ok(Some(existing)) => decode_master_key(&existing),
        Ok(None) => {
            let key = MasterKey::generate();
            let b64 = B64.encode(key.as_bytes());
            if klpod221_vault::keychain::store_secret(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, &b64)
                .is_ok()
            {
                Some(key)
            } else {
                None
            }
        }
        Err(_) => None,
    }
}

fn keyfile_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("kreq")
        .join(".vault.key")
}

fn load_or_create_keyfile() -> Option<MasterKey> {
    let path = keyfile_path();
    if path.exists() {
        let content = std::fs::read_to_string(&path).ok()?;
        return decode_master_key(&content);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok()?;
    }
    let key = MasterKey::generate();
    let b64 = B64.encode(key.as_bytes());
    std::fs::write(&path, &b64).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypts_and_decrypts_environment_variables_without_plaintext_leak() {
        let vault = SecretVault::from_key(MasterKey::generate(), VaultBackend::Ephemeral);
        let vars = vec![
            KeyValueRow::new("OPENAI_API_KEY", "sk-super-secret-value"),
            KeyValueRow::new("BASE_URL", "https://api.example.com"),
        ];

        let sealed = vault.encrypt_variables(&vars).unwrap();
        assert!(sealed.starts_with(ENVELOPE_PREFIX));
        assert!(!sealed.contains("sk-super-secret-value"));
        assert!(!sealed.contains("OPENAI_API_KEY"));

        let opened = vault.decrypt_variables(&sealed).unwrap();
        assert_eq!(opened, vars);
    }

    #[test]
    fn reads_legacy_plaintext_variables_json() {
        let vault = SecretVault::from_key(MasterKey::generate(), VaultBackend::Ephemeral);
        let legacy = r#"[{"enabled":true,"key":"API_KEY","value":"old-plain","description":""}]"#;
        let vars = vault.decrypt_variables(legacy).unwrap();
        assert_eq!(vars.len(), 1);
        assert_eq!(vars[0].key, "API_KEY");
        assert_eq!(vars[0].value, "old-plain");
    }
}
