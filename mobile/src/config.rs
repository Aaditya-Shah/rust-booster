//! Settings and per-game profiles, saved as JSON in the app's own folder.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Accent {
    #[default]
    Ember,
    Cyan,
    Violet,
    Lime,
    Rose,
}

impl Accent {
    pub const ALL: [Accent; 5] = [Accent::Ember, Accent::Cyan, Accent::Violet, Accent::Lime, Accent::Rose];
    pub fn name(self) -> &'static str {
        match self {
            Accent::Ember => "Ember",
            Accent::Cyan => "Cyan",
            Accent::Violet => "Violet",
            Accent::Lime => "Lime",
            Accent::Rose => "Rose",
        }
    }
}

/// What Rust Booster does when a game starts from the Games tab.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Profile {
    /// Turn on Do Not Disturb (Android, after the user allows it).
    pub dnd: bool,
    /// Turn game mode on (keeps Rust Booster's screen awake and starts the timer).
    pub game_mode: bool,
    /// Remind about a break after this many minutes (0 = off).
    pub break_minutes: u32,
}

impl Default for Profile {
    fn default() -> Self {
        Profile { dnd: true, game_mode: true, break_minutes: 0 }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub accent: Accent,
    pub animations: bool,
    pub show_all_apps: bool,
    pub keep_screen_on: bool,
    pub dnd_in_game_mode: bool,
    pub default_profile: Profile,
    /// Per-game profiles, keyed by Android package name or game type on iPhone.
    pub profiles: BTreeMap<String, Profile>,
    /// Play time in minutes per game.
    pub play_minutes: BTreeMap<String, u64>,
    pub favourites: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            accent: Accent::Ember,
            animations: true,
            show_all_apps: false,
            keep_screen_on: true,
            dnd_in_game_mode: true,
            default_profile: Profile::default(),
            profiles: BTreeMap::new(),
            play_minutes: BTreeMap::new(),
            favourites: Vec::new(),
        }
    }
}

impl Config {
    fn path() -> std::path::PathBuf {
        crate::platform::data_dir().join("rust-booster-mobile.json")
    }
    pub fn load() -> Self {
        if crate::platform::demo() {
            return Config::default();
        }
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if crate::platform::demo() {
            return;
        }
        let p = Self::path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }
    pub fn profile(&self, key: &str) -> Profile {
        self.profiles.get(key).cloned().unwrap_or_else(|| self.default_profile.clone())
    }
}

/// Seconds since 1970, used by the shared latency test.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
