//! Persistent user settings for TaskView.
//!
//! Stored as JSON at `~/Library/Application Support/TaskView/settings.json`.
//! Loading never fails: missing or corrupt files fall back to defaults.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Display style of the menu bar text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayStyle {
    /// `CPU 12%  RAM 62%  GPU 8%  68°C`
    Full,
    /// `C12 R62 G8 68°`
    Compact,
}

impl Default for DisplayStyle {
    fn default() -> Self {
        Self::Full
    }
}

fn default_true() -> bool {
    true
}

fn default_refresh_ms() -> u64 {
    1000
}

fn default_temp_interval_ms() -> u64 {
    3000
}

fn default_warn_pct() -> f32 {
    70.0
}

fn default_crit_pct() -> f32 {
    85.0
}

fn default_warn_temp_c() -> f32 {
    80.0
}

fn default_crit_temp_c() -> f32 {
    95.0
}

/// User-configurable options, persisted between launches.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub show_cpu: bool,
    pub show_ram: bool,
    pub show_gpu: bool,
    pub show_temp: bool,
    /// Whether the logger started automatically at login (mirrors the login item state).
    pub launch_at_login: bool,
    pub style: DisplayStyle,
    pub refresh_ms: u64,
    pub temp_interval_ms: u64,
    pub colorize: bool,
    pub warn_pct: f32,
    pub crit_pct: f32,
    pub warn_temp_c: f32,
    pub crit_temp_c: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_cpu: default_true(),
            show_ram: default_true(),
            show_gpu: default_true(),
            show_temp: default_true(),
            launch_at_login: false,
            style: DisplayStyle::Full,
            refresh_ms: default_refresh_ms(),
            temp_interval_ms: default_temp_interval_ms(),
            colorize: default_true(),
            warn_pct: default_warn_pct(),
            crit_pct: default_crit_pct(),
            warn_temp_c: default_warn_temp_c(),
            crit_temp_c: default_crit_temp_c(),
        }
    }
}

/// Allowed refresh intervals offered in the settings UI (milliseconds).
pub const REFRESH_CHOICES_MS: [u64; 4] = [500, 1000, 2000, 5000];

impl Settings {
    /// Clamp values into supported ranges and repair inverted thresholds.
    pub fn sanitize(&mut self) {
        if self.refresh_ms < 500 {
            self.refresh_ms = 500;
        } else if self.refresh_ms > 5000 {
            self.refresh_ms = 5000;
        }
        // Snap to the nearest offered choice so the UI popup always has a match.
        self.refresh_ms = *REFRESH_CHOICES_MS
            .iter()
            .min_by_key(|&&v| v.abs_diff(self.refresh_ms))
            .unwrap_or(&1000);

        if self.temp_interval_ms < 1000 {
            self.temp_interval_ms = 1000;
        } else if self.temp_interval_ms > 30_000 {
            self.temp_interval_ms = 30_000;
        }

        self.warn_pct = self.warn_pct.clamp(1.0, 99.0);
        self.crit_pct = self.crit_pct.clamp(self.warn_pct + 1.0, 100.0);
        self.warn_temp_c = self.warn_temp_c.clamp(20.0, 140.0);
        self.crit_temp_c = self.crit_temp_c.clamp(self.warn_temp_c + 1.0, 150.0);

        // At least one metric should stay visible; CPU is the safe fallback.
        if !self.show_cpu && !self.show_ram && !self.show_gpu && !self.show_temp {
            self.show_cpu = true;
        }
    }

    /// Path of the settings file: `~/Library/Application Support/TaskView/settings.json`.
    pub fn config_path() -> PathBuf {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join("Library/Application Support/TaskView/settings.json")
    }

    /// Load settings from the default location, falling back to defaults when missing/invalid.
    pub fn load() -> Self {
        Self::load_from_path(&Self::config_path())
    }

    /// Loads settings from an arbitrary JSON file; missing/corrupt content yields defaults.
    pub fn load_from_path(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(mut settings) => {
                settings.sanitize();
                settings
            }
            Err(_) => Self::default(),
        }
    }

    /// Persist settings atomically to the default location.
    pub fn save(&self) -> Result<(), String> {
        self.save_to_path(&Self::config_path())
    }

    /// Persist settings atomically to `path` (write temp file in the same directory, then rename).
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let Some(dir) = path.parent() else {
            return Err("invalid settings path".to_string());
        };
        fs::create_dir_all(dir).map_err(|e| format!("create settings dir: {e}"))?;

        let mut clean = self.clone();
        clean.sanitize();
        let json =
            serde_json::to_string_pretty(&clean).map_err(|e| format!("serialize settings: {e}"))?;

        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("write settings temp: {e}"))?;
        fs::rename(&tmp, path).map_err(|e| format!("rename settings: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let mut s = Settings::default();
        s.sanitize();
        assert_eq!(s.refresh_ms, 1000);
        assert!(s.show_cpu && s.show_ram && s.show_gpu && s.show_temp);
        assert!(s.crit_pct > s.warn_pct);
        assert!(s.crit_temp_c > s.warn_temp_c);
    }

    #[test]
    fn sanitize_clamps_and_snaps_refresh() {
        let mut s = Settings {
            refresh_ms: 1234,
            warn_pct: 90.0,
            crit_pct: 50.0,
            ..Default::default()
        };
        s.sanitize();
        assert_eq!(s.refresh_ms, 1000);
        assert!(s.crit_pct > s.warn_pct);
    }

    #[test]
    fn sanitize_keeps_one_metric_visible() {
        let mut s = Settings {
            show_cpu: false,
            show_ram: false,
            show_gpu: false,
            show_temp: false,
            ..Default::default()
        };
        s.sanitize();
        assert!(s.show_cpu);
    }

    #[test]
    fn save_and_load_roundtrip_is_atomic_and_repairs_corrupt_files() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("_tmp/test-settings");
        let path = dir.join(format!("settings-{}.json", std::process::id()));
        let _ = fs::remove_file(&path);

        let mut original = Settings::default();
        original.show_gpu = false;
        original.style = DisplayStyle::Compact;
        original.refresh_ms = 2000;
        original.warn_pct = 75.0;
        original.crit_pct = 90.0;
        original.warn_temp_c = 70.0;
        original.crit_temp_c = 88.0;

        original.save_to_path(&path).expect("save should succeed");
        assert!(path.exists(), "settings file should exist after save");
        assert!(
            !path.with_extension("json.tmp").exists(),
            "temp file must be renamed away"
        );

        let loaded = Settings::load_from_path(&path);
        assert!(!loaded.show_gpu);
        assert_eq!(loaded.style, DisplayStyle::Compact);
        assert_eq!(loaded.refresh_ms, 2000);
        assert_eq!(loaded.warn_pct, 75.0);
        assert_eq!(loaded.crit_pct, 90.0);
        assert_eq!(loaded.warn_temp_c, 70.0);
        assert_eq!(loaded.crit_temp_c, 88.0);

        // Corrupt content falls back to defaults instead of failing.
        fs::write(&path, "{ not valid json").expect("write corrupt settings");
        let fallback = Settings::load_from_path(&path);
        assert_eq!(fallback.style, DisplayStyle::Full);
        assert!(fallback.show_gpu);

        // Missing file falls back to defaults too.
        let missing = Settings::load_from_path(&dir.join("does-not-exist.json"));
        assert_eq!(missing.refresh_ms, 1000);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn json_roundtrip_handles_missing_fields() {
        let parsed: Settings =
            serde_json::from_str(r#"{"show_gpu": false, "style": "compact"}"#).unwrap();
        assert!(!parsed.show_gpu);
        assert!(parsed.show_cpu);
        assert_eq!(parsed.style, DisplayStyle::Compact);
        assert_eq!(parsed.refresh_ms, 1000);
    }
}
