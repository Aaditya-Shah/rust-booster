//! `--demo` mode: made-up system data for screenshots and videos.
//! Nothing in demo mode reads or changes the real machine's settings.

use crate::config::{Game, GameSource, LogEntry, LogKind};
use crate::monitor::{DiskInfo, ProcInfo, Snapshot, HISTORY};
use crate::platform::StartupItem;
use std::collections::VecDeque;
use std::sync::OnceLock;

pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::args().any(|a| a == "--demo"))
}

fn wave(t: f32, base: f32, amp: f32, speed: f32, phase: f32) -> f32 {
    base + amp * ((t * speed + phase).sin() * 0.6 + (t * speed * 2.7 + phase * 1.3).sin() * 0.4)
}

const GB: u64 = 1024 * 1024 * 1024;
const MB: u64 = 1024 * 1024;

pub fn snapshot(tick: u64) -> Snapshot {
    let t = tick as f32;
    let mut s = Snapshot { ready: true, seq: tick + 1, ..Default::default() };
    s.cpu_name = "Demo CPU 8-Core Processor".into();
    s.physical_cores = Some(8);
    s.cpu_cores = (0..16).map(|i| wave(t, 30.0, 22.0, 0.21, i as f32).clamp(2.0, 98.0)).collect();
    s.cpu_total = s.cpu_cores.iter().sum::<f32>() / 16.0;
    s.cpu_freq_mhz = 4650;
    s.mem_total = 32 * GB;
    s.mem_used = (wave(t, 13.5, 1.2, 0.05, 0.3) * GB as f32) as u64;
    s.mem_available = s.mem_total - s.mem_used;
    s.swap_total = 8 * GB;
    s.swap_used = 512 * MB;
    s.net_rx_bps = wave(t, 2.4e6, 1.6e6, 0.33, 1.0).max(1e4) as f64;
    s.net_tx_bps = wave(t, 3.1e5, 2.0e5, 0.27, 2.0).max(1e3) as f64;
    s.disks = vec![DiskInfo { name: "Demo SSD".into(), mount: "/".into(), used: 612 * GB, total: 1000 * GB }];
    s.cpu_temp = Some(wave(t, 61.0, 4.0, 0.08, 0.0));
    s.temps = vec![("CPU package".into(), s.cpu_temp.unwrap())];
    s.gpu_name = Some("Demo GPU 12 GB".into());
    s.gpu_usage = Some(wave(t, 71.0, 12.0, 0.18, 0.5).clamp(0.0, 100.0));
    s.uptime_secs = 3 * 3600 + 27 * 60 + tick;
    s.os_label = "Linux (demo data)".into();
    let procs: [(&str, f32, u64); 16] = [
        ("NeonDrift", 38.0, 6200),
        ("chrome", 6.5, 1850),
        ("chrome", 2.0, 620),
        ("teams", 1.8, 870),
        ("discord", 2.1, 640),
        ("steamwebhelper", 1.4, 520),
        ("spotify", 1.1, 410),
        ("code", 3.2, 980),
        ("onedrive", 0.6, 160),
        ("dropbox", 0.4, 210),
        ("explorer", 0.8, 190),
        ("rust-booster", 0.9, 74),
        ("obs", 4.4, 730),
        ("slack", 0.7, 380),
        ("pipewire", 0.3, 48),
        ("systemd", 0.1, 22),
    ];
    s.processes = procs
        .iter()
        .enumerate()
        .map(|(i, (n, c, m))| ProcInfo {
            pid: 1200 + i as u32 * 137,
            name: n.to_string(),
            exe: Some(std::path::PathBuf::from(match *n {
                "explorer" => "C:/Windows/explorer.exe".to_string(),
                "systemd" | "pipewire" => format!("/usr/lib/systemd/{n}"),
                "NeonDrift" => "/games/NeonDrift/NeonDrift".to_string(),
                _ => format!("/opt/{n}/{n}"),
            })),
            cpu: (wave(t, *c, c * 0.3, 0.4, i as f32)).max(0.0),
            mem: m * MB,
        })
        .collect();
    let mk = |f: &dyn Fn(f32) -> f32| -> VecDeque<f32> { (0..HISTORY).map(|k| f(t - (HISTORY - 1 - k) as f32)).collect() };
    s.hist_cpu = mk(&|x| (0..16).map(|i| wave(x, 30.0, 22.0, 0.21, i as f32).clamp(2.0, 98.0)).sum::<f32>() / 16.0);
    s.hist_mem = mk(&|x| wave(x, 13.5, 1.2, 0.05, 0.3) / 32.0 * 100.0);
    s.hist_rx = mk(&|x| wave(x, 2.4e6, 1.6e6, 0.33, 1.0).max(1e4));
    s.hist_tx = mk(&|x| wave(x, 3.1e5, 2.0e5, 0.27, 2.0).max(1e3));
    s.hist_gpu = mk(&|x| wave(x, 71.0, 12.0, 0.18, 0.5));
    s
}

pub fn games() -> Vec<Game> {
    let list: [(&str, GameSource, bool, u32); 10] = [
        ("Neon Drift", GameSource::Steam, true, 42),
        ("Skyforge Legends", GameSource::Steam, true, 17),
        ("Hollow Sector", GameSource::Epic, false, 9),
        ("Ironclad Tactics", GameSource::Steam, false, 4),
        ("Starfall Outpost", GameSource::Gog, false, 12),
        ("Ember Quest", GameSource::Epic, false, 0),
        ("Velocity Rush", GameSource::Steam, true, 28),
        ("Frostbite Arena", GameSource::Manual, false, 3),
        ("Pixel Harbor", GameSource::Gog, false, 1),
        ("Void Runners", GameSource::Steam, false, 6),
    ];
    list.iter()
        .enumerate()
        .map(|(i, (n, src, fav, plays))| Game {
            id: format!("demo:{i}"),
            name: n.to_string(),
            source: src.clone(),
            install_dir: None,
            exe: None,
            launch_url: None,
            favorite: *fav,
            play_count: *plays,
            last_played: Some(crate::config::now() - i as i64 * 3600),
            total_minutes: *plays as u64 * 47,
        })
        .collect()
}

pub fn startup() -> Vec<StartupItem> {
    [("Discord", true), ("Spotify", false), ("Dropbox", true), ("Steam", true), ("Teams", false), ("OneDrive", false)]
        .iter()
        .map(|(n, on)| StartupItem {
            id: format!("demo:{n}"),
            name: n.to_string(),
            command: format!("/opt/{}/{}", n.to_lowercase(), n.to_lowercase()),
            location: "Your autostart folder".into(),
            enabled: *on,
            can_toggle: true,
        })
        .collect()
}

pub fn log() -> Vec<LogEntry> {
    let now = crate::config::now();
    [
        (LogKind::Info, "Boost started (Neon Drift)."),
        (LogKind::Change, "Switched power mode from Balanced to performance."),
        (LogKind::Change, "Closed 3 background app(s): spotify, onedrive, dropbox."),
        (LogKind::Change, "Trimmed memory of 142 processes. About 1840 MB more is free."),
        (LogKind::Info, "Launched Neon Drift."),
        (LogKind::Info, "Detected Neon Drift running."),
        (LogKind::Change, "Set NeonDrift to high priority."),
        (LogKind::Change, "Applied: Turn on Windows Game Mode."),
        (LogKind::Undo, "Undid: Faster window animations."),
    ]
    .iter()
    .enumerate()
    .map(|(i, (k, t))| LogEntry { at: now - (9 - i as i64) * 95, kind: k.clone(), text: t.to_string() })
    .collect()
}

pub fn net_results() -> Vec<crate::netcheck::TargetResult> {
    let base = [14.0f32, 18.0, 22.0, 31.0, 38.0, 45.0];
    crate::netcheck::TARGETS
        .iter()
        .zip(base)
        .enumerate()
        .map(|(i, ((n, h), b))| crate::netcheck::TargetResult {
            name: n,
            host: h,
            samples: (0..crate::netcheck::SAMPLES).map(|k| Some(b + ((k * 7 + i * 3) % 5) as f32 * 0.8)).collect(),
        })
        .collect()
}
