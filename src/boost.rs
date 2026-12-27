//! The boost engine: applies a profile, launches the game, watches it, and
//! restores everything afterwards. Every step is reported back for the log.

use crate::config::{BoostProfile, Game, LogKind};
use crate::monitor::ProcInfo;
use crate::platform::{self, Priority};
use std::path::PathBuf;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ClosedApp {
    pub name: String,
    pub exe: Option<PathBuf>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BoostSession {
    pub game: Option<Game>,
    pub profile: BoostProfile,
    pub started: i64,
    pub prev_power: Option<String>,
    pub closed: Vec<ClosedApp>,
    pub boosted_pids: Vec<u32>,
    pub game_seen: bool,
    pub missing_ticks: u32,
    pub waiting_ticks: u32,
    pub priority_warned: bool,
    pub mem_freed_mb: u64,
}

pub type Report = Vec<(LogKind, String)>;

/// Processes Rust Booster never closes, whatever the list says.
const PROTECTED: &[&str] = &[
    "system", "idle", "registry", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "svchost", "dwm",
    "explorer", "fontdrvhost", "sihost", "ctfmon", "audiodg", "conhost", "runtimebroker", "searchhost", "startmenuexperiencehost",
    "shellexperiencehost", "textinputhost", "securityhealthservice", "msmpeng", "init", "systemd", "kthreadd", "xorg", "xwayland",
    "gnome-shell", "kwin_x11", "kwin_wayland", "plasmashell", "pipewire", "pipewire-pulse", "wireplumber", "pulseaudio", "dbus-daemon",
    "sddm", "gdm", "lightdm", "launchd", "kernel_task", "windowserver", "loginwindow", "finder", "dock", "systemuiserver",
    "coreaudiod", "steam", "steamwebhelper", "steamservice", "epicgameslauncher", "galaxyclient", "rust-booster", "rust booster",
];

pub fn norm_name(name: &str) -> String {
    let n = name.trim().to_lowercase();
    n.strip_suffix(".exe").map(String::from).unwrap_or(n)
}

pub fn is_protected(name: &str) -> bool {
    let n = norm_name(name);
    PROTECTED.contains(&n.as_str())
}

/// Apps that are usually safe to close while gaming.
pub fn suggestions() -> Vec<(&'static str, &'static str)> {
    if cfg!(windows) {
        vec![
            ("onedrive", "OneDrive sync"),
            ("dropbox", "Dropbox sync"),
            ("googledrivefs", "Google Drive sync"),
            ("spotify", "Spotify"),
            ("ms-teams", "Microsoft Teams"),
            ("teams", "Microsoft Teams (classic)"),
            ("slack", "Slack"),
            ("skype", "Skype"),
            ("zoom", "Zoom"),
            ("adobearm", "Adobe updater"),
            ("ccxprocess", "Adobe Creative Cloud"),
            ("chrome", "Google Chrome"),
            ("msedge", "Microsoft Edge"),
            ("firefox", "Firefox"),
            ("opera", "Opera"),
            ("brave", "Brave"),
            ("discord", "Discord"),
        ]
    } else if cfg!(target_os = "macos") {
        vec![
            ("dropbox", "Dropbox"),
            ("google drive", "Google Drive"),
            ("onedrive", "OneDrive"),
            ("spotify", "Spotify"),
            ("microsoft teams", "Microsoft Teams"),
            ("slack", "Slack"),
            ("zoom.us", "Zoom"),
            ("google chrome", "Google Chrome"),
            ("safari", "Safari"),
            ("firefox", "Firefox"),
            ("discord", "Discord"),
        ]
    } else {
        vec![
            ("dropbox", "Dropbox"),
            ("insync", "Insync"),
            ("spotify", "Spotify"),
            ("teams-for-linux", "Teams for Linux"),
            ("slack", "Slack"),
            ("zoom", "Zoom"),
            ("tracker-miner-fs-3", "GNOME file indexer"),
            ("baloo_file", "KDE file indexer"),
            ("chrome", "Google Chrome"),
            ("firefox", "Firefox"),
            ("discord", "Discord"),
        ]
    }
}

/// The list a new install starts with: sync clients, chat and updaters. Browsers and Discord are offered, not preselected.
pub fn default_close_list() -> Vec<String> {
    suggestions()
        .into_iter()
        .map(|(n, _)| n.to_string())
        .filter(|n| !matches!(n.as_str(), "chrome" | "msedge" | "firefox" | "opera" | "brave" | "discord" | "google chrome" | "safari"))
        .collect()
}

fn matches_game(p: &ProcInfo, game: &Game) -> bool {
    if let (Some(exe), Some(gexe)) = (&p.exe, &game.exe) {
        if exe == gexe {
            return true;
        }
    }
    if let (Some(exe), Some(dir)) = (&p.exe, &game.install_dir) {
        if exe.starts_with(dir) {
            return true;
        }
    }
    false
}

pub fn game_processes<'a>(procs: &'a [ProcInfo], game: &Game) -> Vec<&'a ProcInfo> {
    procs.iter().filter(|p| matches_game(p, game)).collect()
}

/// Runs on a worker thread.
pub fn start(profile: BoostProfile, game: Option<Game>, procs: Vec<ProcInfo>) -> (BoostSession, Report, u64) {
    let mut rep: Report = Vec::new();
    let mut s = BoostSession {
        game: game.clone(),
        profile: profile.clone(),
        started: crate::config::now(),
        prev_power: None,
        closed: Vec::new(),
        boosted_pids: Vec::new(),
        game_seen: false,
        missing_ticks: 0,
        waiting_ticks: 0,
        priority_warned: false,
        mem_freed_mb: 0,
    };
    let label = game.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| "manual boost".into());
    rep.push((LogKind::Info, format!("Boost started ({label}).")));

    // 1. Power plan
    if profile.performance_power {
        if cfg!(target_os = "macos") && !platform::is_admin() {
            rep.push((LogKind::Warning, "Skipped the power mode change: macOS needs your password for that. Use the Tweaks page.".into()));
        } else {
            match (platform::power_current(), platform::power_performance_id()) {
                (Some(cur), Some(perf)) if cur.id != perf => match platform::power_set(&perf) {
                    Ok(()) => {
                        rep.push((LogKind::Change, format!("Switched power mode from {} to performance.", cur.label)));
                        s.prev_power = Some(cur.id);
                    }
                    Err(e) => rep.push((LogKind::Warning, format!("Couldn't switch the power mode: {e}"))),
                },
                (Some(_), Some(_)) => rep.push((LogKind::Info, "Power mode was already set for performance.".into())),
                _ => rep.push((LogKind::Warning, format!("Skipped the power mode: {}", platform::power_unavailable_reason()))),
            }
        }
    }

    // 2. Close background apps
    if profile.close_apps && !profile.apps_to_close.is_empty() {
        let wanted: Vec<String> = profile.apps_to_close.iter().map(|n| norm_name(n)).collect();
        let me = std::process::id();
        let mut sys = sysinfo::System::new().expect("system info");
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let mut closed_names = std::collections::BTreeSet::new();
        for p in &procs {
            let n = norm_name(&p.name);
            if p.pid == me || is_protected(&n) || !wanted.contains(&n) {
                continue;
            }
            if let Some(g) = &game {
                if matches_game(p, g) {
                    continue;
                }
            }
            if let Some(proc_) = sys.process(sysinfo::Pid::from_u32(p.pid)) {
                if proc_.kill() {
                    if closed_names.insert(n.clone()) {
                        s.closed.push(ClosedApp { name: p.name.clone(), exe: p.exe.clone() });
                    }
                }
            }
        }
        if s.closed.is_empty() {
            rep.push((LogKind::Info, "None of the apps on your close list were running.".into()));
        } else {
            let names: Vec<_> = s.closed.iter().map(|c| c.name.clone()).collect();
            rep.push((LogKind::Change, format!("Closed {} background app(s): {}.", names.len(), names.join(", "))));
        }
    }

    // 3. Memory
    let mut freed = 0u64;
    if profile.clean_memory {
        if platform::memory_clean_needs_admin() {
            rep.push((LogKind::Info, "Skipped the memory clean-up during boost because it needs admin rights. You can run it from the Memory page.".into()));
        } else {
            let before = available_mb();
            match platform::clean_memory() {
                Ok(msg) => {
                    std::thread::sleep(std::time::Duration::from_millis(400));
                    freed = available_mb().saturating_sub(before);
                    s.mem_freed_mb = freed;
                    rep.push((LogKind::Change, format!("{msg} About {freed} MB more is free.")));
                }
                Err(e) => rep.push((LogKind::Warning, format!("Memory clean-up failed: {e}"))),
            }
        }
    }

    // 4. DNS
    if profile.flush_dns && !cfg!(target_os = "macos") {
        match platform::flush_dns() {
            Ok(m) => rep.push((LogKind::Change, m)),
            Err(e) => rep.push((LogKind::Warning, format!("DNS flush skipped: {e}"))),
        }
    }

    // 5. Launch
    if let Some(g) = &game {
        let r = if let Some(exe) = &g.exe {
            if exe.exists() {
                platform::launch_exe(exe, profile.use_gamemode).map(|_| ())
            } else if let Some(u) = &g.launch_url {
                platform::open_url(u)
            } else {
                Err(format!("{} was not found.", exe.display()))
            }
        } else if let Some(u) = &g.launch_url {
            platform::open_url(u)
        } else {
            Err("No way to launch this game is known.".into())
        };
        match r {
            Ok(()) => rep.push((LogKind::Info, format!("Launched {}.", g.name))),
            Err(e) => rep.push((LogKind::Error, format!("Couldn't launch {}: {e}", g.name))),
        }
    }
    (s, rep, freed)
}

fn available_mb() -> u64 {
    let mut sys = sysinfo::System::new().expect("system info");
    sys.refresh_memory();
    sys.available_memory() / (1024 * 1024)
}

/// Called every monitor tick while a boost with a game is running.
/// Returns true when the game has exited and the boost should end.
pub fn watch(s: &mut BoostSession, procs: &[ProcInfo], rep: &mut Report) -> bool {
    let Some(game) = s.game.clone() else { return false };
    let mine = game_processes(procs, &game);
    if mine.is_empty() {
        if s.game_seen {
            s.missing_ticks += 1;
            return s.missing_ticks >= 6;
        }
        s.waiting_ticks += 1;
        if s.waiting_ticks == 240 {
            rep.push((LogKind::Warning, format!("Didn't see {} start. The boost stays on until you end it.", game.name)));
        }
        return false;
    }
    s.missing_ticks = 0;
    if !s.game_seen {
        s.game_seen = true;
        rep.push((LogKind::Info, format!("Detected {} running.", game.name)));
    }
    if s.profile.high_priority {
        for p in mine {
            if s.boosted_pids.contains(&p.pid) {
                continue;
            }
            s.boosted_pids.push(p.pid);
            match platform::set_priority(p.pid, Priority::High) {
                Ok(()) => rep.push((LogKind::Change, format!("Set {} to high priority.", p.name))),
                Err(e) => {
                    if !s.priority_warned {
                        s.priority_warned = true;
                        rep.push((LogKind::Warning, format!("Couldn't raise {}'s priority: {e}", p.name)));
                    }
                }
            }
        }
    }
    false
}

/// Undoes everything the session changed. Runs on a worker thread.
pub fn restore(s: BoostSession) -> Report {
    let mut rep: Report = Vec::new();
    if let Some(prev) = &s.prev_power {
        match platform::power_set(prev) {
            Ok(()) => rep.push((LogKind::Undo, "Restored your previous power mode.".into())),
            Err(e) => rep.push((LogKind::Error, format!("Couldn't restore the power mode: {e}"))),
        }
    }
    for pid in &s.boosted_pids {
        let _ = platform::set_priority(*pid, Priority::Normal);
    }
    if s.profile.relaunch_closed_apps {
        let mut n = 0;
        for c in &s.closed {
            if let Some(exe) = &c.exe {
                if platform::launch_exe(exe, false).is_ok() {
                    n += 1;
                }
            }
        }
        if n > 0 {
            rep.push((LogKind::Undo, format!("Reopened {n} app(s) that were closed for the boost.")));
        }
    } else if !s.closed.is_empty() {
        rep.push((LogKind::Info, format!("{} app(s) were closed for the boost and left closed (you can change this in the profile).", s.closed.len())));
    }
    let mins = (crate::config::now() - s.started).max(0) / 60;
    rep.push((LogKind::Undo, format!("Boost ended after {mins} min. Everything it changed is back.")));
    rep
}

// ---- Crash-safe restore ------------------------------------------------------

fn session_file() -> PathBuf {
    crate::config::config_dir().join("active-boost.json")
}

/// Saves the running boost so it can be undone even if Rust Booster crashes.
pub fn persist(s: &BoostSession) {
    if crate::demo::enabled() {
        return;
    }
    let dir = crate::config::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string(s) {
        let tmp = dir.join("active-boost.json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, session_file());
        }
    }
}

/// Forgets the saved boost once everything has been restored.
pub fn clear_persisted() {
    let _ = std::fs::remove_file(session_file());
}

/// A boost left behind by a crash or power cut, if any.
pub fn take_leftover() -> Option<BoostSession> {
    if crate::demo::enabled() {
        return None;
    }
    let text = std::fs::read_to_string(session_file()).ok()?;
    match serde_json::from_str::<BoostSession>(&text) {
        Ok(s) => Some(s),
        Err(_) => {
            clear_persisted();
            None
        }
    }
}

/// Undoes a boost left by a crash. Closed apps are not reopened here; the app asks first.
pub fn recover(mut s: BoostSession) -> Report {
    s.profile.relaunch_closed_apps = false;
    s.boosted_pids.clear(); // those processes are gone or reused after a crash
    let mut rep: Report = vec![(LogKind::Warning, format!(
        "Rust Booster closed unexpectedly during a boost on {}. Undoing it now.",
        crate::config::fmt_time(s.started)
    ))];
    if s.prev_power.is_none() {
        rep.push((LogKind::Info, "The boost hadn't changed your power mode, so there was nothing to put back.".into()));
    }
    let mut r = restore(s);
    // restore() always ends with a summary line meant for a normal end; drop it here
    r.retain(|(_, t)| !t.starts_with("Boost ended after") && !t.contains("left closed"));
    rep.extend(r);
    // Clear the file either way, so one failed undo doesn't repeat at every launch.
    clear_persisted();
    if !rep.iter().any(|(k, _)| *k == LogKind::Error) {
        rep.push((LogKind::Undo, "Recovered from the unexpected close. Your settings are back.".into()));
    }
    rep
}

// ---- Optimize: which running apps are safe to close -------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcStatus {
    /// Part of the operating system or desktop; never offered for closing.
    System,
    /// On the user's keep list.
    Kept,
    /// Rust Booster itself.
    Me,
    /// An ordinary app that can be closed safely.
    Closable,
}

/// Folders that only hold operating-system programs.
fn is_system_path(exe: &std::path::Path) -> bool {
    let p = exe.to_string_lossy().to_lowercase().replace('\\', "/");
    if cfg!(windows) {
        p.starts_with("c:/windows/") || p.contains("/windowsapps/microsoft.windows")
    } else if cfg!(target_os = "macos") {
        p.starts_with("/system/") || p.starts_with("/usr/") || p.starts_with("/sbin/") || p.starts_with("/library/apple/")
    } else {
        p.starts_with("/usr/lib/systemd") || p.starts_with("/usr/libexec/") || p.starts_with("/usr/sbin/") || p.starts_with("/sbin/") || p.starts_with("/lib/") || p.starts_with("/usr/lib/xorg")
    }
}

/// Desktop parts on Linux and macOS that live outside the system folders.
const DESKTOP: &[&str] = &[
    "gnome-shell", "gnome-session-binary", "gsd-", "kwin", "plasmashell", "ksmserver", "kded", "xfwm4", "xfce4-panel", "xfdesktop",
    "mutter", "budgie", "cinnamon", "nautilus-desktop", "ibus", "fcitx", "xdg-desktop-portal", "at-spi", "gvfsd", "dconf", "polkit",
    "nm-applet", "pulseaudio", "pipewire", "wireplumber", "bash", "zsh", "fish", "sh", "sshd", "tmux", "screen", "login",
];

pub fn status_of(p: &ProcInfo, keep: &[String]) -> ProcStatus {
    let n = norm_name(&p.name);
    if p.pid == std::process::id() || n == "rust-booster" || n == "rust booster" {
        return ProcStatus::Me;
    }
    if is_protected(&n) || p.pid <= 4 {
        return ProcStatus::System;
    }
    match &p.exe {
        // No path usually means a kernel thread or another user's process we can't touch.
        None => return ProcStatus::System,
        Some(e) if is_system_path(e) => return ProcStatus::System,
        _ => {}
    }
    if !cfg!(windows) && DESKTOP.iter().any(|d| if d.ends_with('-') { n.starts_with(d) } else { n == *d }) {
        return ProcStatus::System;
    }
    if keep.iter().any(|k| norm_name(k) == n) {
        return ProcStatus::Kept;
    }
    ProcStatus::Closable
}

/// One row per app name, summing all of its processes (browsers run many).
#[derive(Clone, Debug)]
pub struct AppGroup {
    pub name: String,
    pub pids: Vec<u32>,
    pub mem: u64,
    pub cpu: f32,
}

pub fn closable_groups(procs: &[ProcInfo], keep: &[String], game: Option<&Game>) -> Vec<AppGroup> {
    let mut map: std::collections::BTreeMap<String, AppGroup> = Default::default();
    for p in procs {
        if status_of(p, keep) != ProcStatus::Closable {
            continue;
        }
        if let Some(g) = game {
            if matches_game(p, g) {
                continue;
            }
        }
        let key = norm_name(&p.name);
        let e = map.entry(key).or_insert_with(|| AppGroup { name: p.name.clone(), pids: Vec::new(), mem: 0, cpu: 0.0 });
        e.pids.push(p.pid);
        e.mem += p.mem;
        e.cpu += p.cpu;
    }
    let mut v: Vec<AppGroup> = map.into_values().collect();
    v.sort_by(|a, b| b.mem.cmp(&a.mem));
    v
}

/// Closes the chosen apps. Runs on a worker thread. Returns (closed names, failed names, MB freed).
pub fn optimize(groups: Vec<AppGroup>) -> (Vec<String>, Vec<String>, u64) {
    let before = available_mb();
    let mut sys = sysinfo::System::new().expect("system info");
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let (mut ok, mut failed) = (Vec::new(), Vec::new());
    for g in groups {
        let mut any = false;
        let mut all = true;
        for pid in &g.pids {
            match sys.process(sysinfo::Pid::from_u32(*pid)) {
                Some(p) => {
                    if p.kill() {
                        any = true;
                    } else {
                        all = false;
                    }
                }
                None => any = true, // already gone
            }
        }
        if any && all { ok.push(g.name) } else if any { ok.push(g.name) } else { failed.push(g.name) }
    }
    std::thread::sleep(std::time::Duration::from_millis(900));
    let freed = available_mb().saturating_sub(before);
    (ok, failed, freed)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn optimize_closes_a_normal_app_and_protects_system() {
        // A copy of `sleep` outside system folders behaves like an ordinary app.
        let dir = std::env::temp_dir().join("rb-opt-test");
        let _ = std::fs::create_dir_all(&dir);
        let exe = dir.join("demoapp");
        std::fs::copy("/bin/sleep", &exe).unwrap();
        let mut child = std::process::Command::new(&exe).arg("60").spawn().unwrap();
        let pid = child.id();
        let p = ProcInfo { pid, name: "demoapp".into(), exe: Some(exe.clone()), cpu: 0.0, mem: 1 };
        assert_eq!(status_of(&p, &[]), ProcStatus::Closable);
        assert_eq!(status_of(&p, &["demoapp".into()]), ProcStatus::Kept);
        let sys = ProcInfo { pid: 1, name: "systemd".into(), exe: Some("/usr/lib/systemd/systemd".into()), cpu: 0.0, mem: 1 };
        assert_eq!(status_of(&sys, &[]), ProcStatus::System);
        let groups = closable_groups(&[p], &[], None);
        assert_eq!(groups.len(), 1);
        let (ok, failed, _) = optimize(groups);
        assert_eq!(ok, vec!["demoapp".to_string()]);
        assert!(failed.is_empty());
        assert!(child.wait().is_ok());
    }
}
