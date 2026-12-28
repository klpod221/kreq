// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

pub const DEFAULT_ACCENT_HEX_DARK: u32 = 0x84cc16;
pub const DEFAULT_ACCENT_HEX_LIGHT: u32 = 0x65a30d;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme_mode: String,
    pub accent_hex: u32,
    pub default_timeout_ms: u64,
    pub verify_ssl: bool,
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default = "default_true")]
    pub use_cookie_jar: bool,
    #[serde(default)]
    pub auto_save: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_mode: "dark".to_string(),
            accent_hex: DEFAULT_ACCENT_HEX_DARK,
            default_timeout_ms: 30_000,
            verify_ssl: true,
            proxy_url: String::new(),
            use_cookie_jar: true,
            auto_save: false,
        }
    }
}
