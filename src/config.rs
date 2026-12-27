//! Persistent settings, game library, per-game profiles and the activity log.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum GameSource {
    Steam,
    Epic,
    Gog,
    Manual,
}

impl GameSource {
    pub fn label(&self) -> &'static str {
        match self {
            GameSource::Steam => "Steam",
            GameSource::Epic => "Epic",
            GameSource::Gog => "GOG",
            GameSource::Manual => "Manual",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub source: GameSource,
    /// Folder the game is installed in, used to recognise its process.
    pub install_dir: Option<PathBuf>,
    /// Direct executable, if known.
    pub exe: Option<PathBuf>,
    /// Launcher URL such as steam://rungameid/123.
    pub launch_url: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub play_count: u32,
    #[serde(default)]
    pub last_played: Option<i64>,
    #[serde(default)]
    pub total_minutes: u64,
}

/// What a boost does. Every game can override the global default.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoostProfile {
    pub close_apps: bool,
    /// Process names (lowercase, without extension) to close while boosting.
    pub apps_to_close: Vec<String>,
    pub high_priority: bool,
    pub performance_power: bool,
    pub clean_memory: bool,
    pub flush_dns: bool,
    pub restore_on_exit: bool,
    pub relaunch_closed_apps: bool,
    /// Linux: launch through Feral GameMode when available.
    #[serde(default)]
    pub use_gamemode: bool,
}

impl Default for BoostProfile {
    fn default() -> Self {
        Self {
            close_apps: true,
            apps_to_close: Vec::new(),
            high_priority: true,
            performance_power: true,
            clean_memory: true,
            flush_dns: false,
            restore_on_exit: true,
            relaunch_closed_apps: false,
            use_gamemode: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Accent {
    Ember,
    Cyan,
    Violet,
    Lime,
    Rose,
}

impl Accent {
    pub const ALL: [Accent; 5] = [Accent::Ember, Accent::Cyan, Accent::Violet, Accent::Lime, Accent::Rose];
    pub fn label(&self) -> &'static str {
        match self {
            Accent::Ember => "Ember",
            Accent::Cyan => "Cyan",
            Accent::Violet => "Violet",
            Accent::Lime => "Lime",
            Accent::Rose => "Rose",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub accent: Accent,
    pub animations: bool,
    pub refresh_ms: u64,
    pub ui_scale: f32,
    pub temperature_fahrenheit: bool,
    pub confirm_before_closing_apps: bool,
    pub auto_scan_on_start: bool,
    /// Apps that Optimize never closes (lowercase names without extension).
    #[serde(default = "default_keep")]
    pub keep_apps: Vec<String>,
}

pub fn default_keep() -> Vec<String> {
    ["steam", "epicgameslauncher", "galaxyclient", "discord", "obs", "obs64", "nvidia share", "nvcontainer", "radeonsoftware", "code", "terminal", "windowsterminal"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent: Accent::Ember,
            animations: true,
            refresh_ms: 1000,
            ui_scale: 1.0,
            temperature_fahrenheit: false,
            confirm_before_closing_apps: true,
            auto_scan_on_start: true,
            keep_apps: default_keep(),
        }
    }
}

/// A tweak that is currently applied, with what is needed to undo it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppliedTweak {
    pub id: String,
    /// Previous values, one per setting the tweak touched (None = did not exist).
    pub previous: Vec<Option<String>>,
    pub applied_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum LogKind {
    Info,
    Change,
    Undo,
    Warning,
    Error,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LogEntry {
    pub at: i64,
    pub kind: LogKind,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub games: Vec<Game>,
    #[serde(default)]
    pub default_profile: BoostProfile,
    #[serde(default)]
    pub profiles: BTreeMap<String, BoostProfile>,
    #[serde(default)]
    pub applied_tweaks: Vec<AppliedTweak>,
    #[serde(default)]
    pub log: Vec<LogEntry>,
    #[serde(default)]
    pub boosts_run: u64,
    #[serde(default)]
    pub memory_freed_mb: u64,
    #[serde(default)]
    pub apps_closed: u64,
}

pub fn config_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("RustBooster")
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

impl Config {
    pub fn load() -> Self {
        let mut cfg: Config = std::fs::read_to_string(config_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if cfg.default_profile.apps_to_close.is_empty() {
            cfg.default_profile.apps_to_close = crate::boost::default_close_list();
        }
        cfg
    }

    pub fn save(&self) {
        if crate::demo::enabled() {
            return;
        }
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = dir.join("config.json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, config_path());
            }
        }
    }

    pub fn log(&mut self, kind: LogKind, text: impl Into<String>) {
        self.log.push(LogEntry { at: now(), kind, text: text.into() });
        if self.log.len() > 2000 {
            let extra = self.log.len() - 2000;
            self.log.drain(0..extra);
        }
    }

    pub fn profile_for(&self, game_id: Option<&str>) -> BoostProfile {
        game_id
            .and_then(|id| self.profiles.get(id).cloned())
            .unwrap_or_else(|| self.default_profile.clone())
    }
}

pub fn now() -> i64 {
    chrono::Local::now().timestamp()
}

pub fn fmt_time(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|t| t.format("%b %d, %H:%M:%S").to_string())
        .unwrap_or_default()
}
