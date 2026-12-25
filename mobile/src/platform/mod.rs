//! Everything that talks to the phone. Each system gets its own file;
//! `demo` mode swaps in made-up numbers for screenshots.

use std::path::PathBuf;
use std::sync::OnceLock;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::*;

#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "ios")]
pub use ios::*;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use desktop::*;

#[derive(Clone, Default, Debug)]
pub struct CpuInfo {
    pub cores: usize,
    /// Real CPU load, where the system shares it.
    pub usage: Option<f32>,
    /// Current clock speed as a share of the top speed (Android).
    pub speed_pct: Option<f32>,
    pub cur_mhz: Option<u32>,
    pub max_mhz: Option<u32>,
}

impl CpuInfo {
    pub fn load_pct(&self) -> Option<f32> {
        self.usage.or(self.speed_pct)
    }
}

#[derive(Clone, Default, Debug)]
pub struct Battery {
    pub level: Option<f32>,
    pub charging: Option<bool>,
    pub temp_c: Option<f32>,
    pub low_power: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub label: String,
    pub package: String,
    pub is_game: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum SettingsPage {
    DndAccess,
    Storage,
    Battery,
    Display,
}

fn flag(name: &str) -> Option<String> {
    let key = format!("--{name}");
    let pre = format!("--{name}=");
    for a in std::env::args() {
        if a == key {
            return Some(String::new());
        }
        if let Some(v) = a.strip_prefix(&pre) {
            return Some(v.to_string());
        }
    }
    extra(name)
}

/// Made-up data for screenshots and store pages (`--demo`, or the `demo` launch extra on Android).
pub fn demo() -> bool {
    static D: OnceLock<bool> = OnceLock::new();
    *D.get_or_init(|| flag("demo").is_some())
}

/// Page to open first (`--page=games`), used for screenshots.
pub fn start_page() -> Option<String> {
    flag("page").filter(|s| !s.is_empty())
}

/// Total and free bytes of the file system that holds `path`.
pub fn disk_space(path: &std::path::Path) -> Option<(u64, u64)> {
    use std::ffi::CString;
    let c = CString::new(path.to_string_lossy().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let bs = s.f_frsize as u64;
    Some((s.f_blocks as u64 * bs, s.f_bavail as u64 * bs))
}

/// Wraps the real sampler and swaps in made-up numbers in demo mode.
pub struct Sampler {
    real: Backend,
    t0: std::time::Instant,
}

impl Sampler {
    pub fn new() -> Self {
        Sampler { real: Backend::new(), t0: std::time::Instant::now() }
    }
    fn t(&self) -> f32 {
        self.t0.elapsed().as_secs_f32()
    }
    pub fn cpu(&mut self) -> CpuInfo {
        if demo() {
            let t = self.t();
            let v = 34.0 + 14.0 * (t * 0.7).sin() + 7.0 * (t * 2.3).sin();
            return CpuInfo { cores: 8, usage: Some(v), speed_pct: Some(v), cur_mhz: Some((1100.0 + v * 22.0) as u32), max_mhz: Some(3200) };
        }
        self.real.cpu()
    }
    pub fn memory(&mut self) -> Option<(u64, u64)> {
        if demo() {
            let t = self.t();
            let total = 8u64 << 30;
            let used = 0.58 + 0.04 * (t * 0.4).sin();
            return Some((total, (total as f32 * (1.0 - used)) as u64));
        }
        self.real.memory()
    }
    pub fn battery(&mut self) -> Battery {
        if demo() {
            let t = self.t();
            return Battery { level: Some(76.0), charging: Some(false), temp_c: Some(33.5 + 0.8 * (t * 0.3).sin()), low_power: Some(false) };
        }
        self.real.battery()
    }
    pub fn thermal(&mut self) -> Option<u8> {
        if demo() {
            return Some(1);
        }
        self.real.thermal()
    }
    pub fn storage(&mut self) -> Option<(u64, u64)> {
        if demo() {
            return Some((128u64 << 30, 41u64 << 30));
        }
        self.real.storage()
    }
}

/// Made-up game list for demo mode.
pub fn demo_apps() -> Vec<AppEntry> {
    let g = |l: &str, p: &str, game: bool| AppEntry { label: l.into(), package: p.into(), is_game: game };
    vec![
        g("Neon Drift Racing", "com.example.neondrift", true),
        g("Skyforge Legends", "com.example.skyforge", true),
        g("Pixel Pirates", "com.example.pixelpirates", true),
        g("Orbit Arena", "com.example.orbitarena", true),
        g("Block Builder", "com.example.blockbuilder", true),
        g("Word Garden", "com.example.wordgarden", true),
        g("Notes", "com.example.notes", false),
        g("Camera", "com.example.camera", false),
    ]
}

pub fn installed_apps() -> Vec<AppEntry> {
    if demo() {
        return demo_apps();
    }
    let mut v = apps();
    v.sort_by(|a, b| b.is_game.cmp(&a.is_game).then(a.label.to_lowercase().cmp(&b.label.to_lowercase())));
    v
}

pub fn fallback_data_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(".config").join("rust-booster-mobile")
}
