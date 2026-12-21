//! Persistent operator settings stored in the app config directory.

use crate::filename::BASE_SYMBOLS;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub media_root: Option<String>,
    pub speed: String,
    pub luka_flash: bool,
    pub gap_ms: u32,
    pub highlight: bool,
    pub active: Vec<String>,
    pub trouble: Vec<String>,
    pub group_count: u32,
    pub group_size: u32,
    pub queue_text: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            media_root: None,
            speed: "20wpm".into(),
            luka_flash: false,
            gap_ms: 450,
            highlight: true,
            active: BASE_SYMBOLS.iter().map(|s| (*s).to_string()).collect(),
            trouble: Vec::new(),
            group_count: 5,
            group_size: 5,
            queue_text: "A".into(),
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        self.gap_ms = self.gap_ms.clamp(0, 4000);
        self.group_count = self.group_count.clamp(1, 24);
        self.group_size = self.group_size.clamp(1, 12);
        if self.speed.trim().is_empty() {
            self.speed = "20wpm".into();
        }
        self.active = unique_symbols(&self.active);
        self.trouble = unique_symbols(&self.trouble)
            .into_iter()
            .filter(|symbol| self.active.contains(symbol) || BASE_SYMBOLS.contains(&symbol.as_str()))
            .collect();
        if self.queue_text.trim().is_empty() {
            self.queue_text = "A".into();
        }
    }
}

fn unique_symbols(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        if let Some(symbol) = crate::filename::canonical_symbol(value) {
            if crate::filename::is_base_symbol(&symbol) && !out.contains(&symbol) {
                out.push(symbol);
            }
        }
    }
    out
}

pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

pub fn load_settings(config_dir: &Path) -> Settings {
    let path = settings_path(config_dir);
    let mut settings = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
        .unwrap_or_default();
    settings.sanitize();
    settings
}

pub fn save_settings(config_dir: &Path, settings: &Settings) -> Result<(), String> {
    fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let path = settings_path(config_dir);
    let raw = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, raw).map_err(|e| e.to_string())
}
