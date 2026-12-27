// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

pub const DEFAULT_ACCENT_HEX_DARK: u32 = 0x84cc16;
pub const DEFAULT_ACCENT_HEX_LIGHT: u32 = 0x65a30d;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme_mode: String,
    pub accent_hex: u32,
    pub default_timeout_ms: u64,
    pub verify_ssl: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_mode: "dark".to_string(),
            accent_hex: DEFAULT_ACCENT_HEX_DARK,
            default_timeout_ms: 30_000,
            verify_ssl: true,
        }
    }
}
