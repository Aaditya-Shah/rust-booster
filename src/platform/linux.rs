use super::{command_exists, home, run, Priority, StartupItem};
use std::path::{Path, PathBuf};

pub fn is_admin() -> bool {
    unsafe { libc::geteuid() == 0 }
}

pub fn admin_tool_hint() -> &'static str {
    "Your system will ask for your password (pkexec)."
}

/// Runs a command as root. Uses pkexec, which shows the system's own password prompt.
pub fn run_elevated(program: &str, args: &[&str]) -> Result<String, String> {
    if is_admin() {
        return run(program, args);
    }
    if !command_exists("pkexec") {
        return Err("This needs root, and pkexec is not installed. Run Rust Booster with sudo instead.".into());
    }
    let mut full = vec![program];
    full.extend_from_slice(args);
    run("pkexec", &full)
}

fn nice_of(p: Priority) -> i32 {
    match p {
        Priority::Low => 10,
        Priority::Normal => 0,
        Priority::AboveNormal => -5,
        Priority::High => -10,
    }
}

pub fn set_priority(pid: u32, p: Priority) -> Result<(), String> {
    let nice = nice_of(p);
    let r = unsafe { libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, nice) };
    if r == 0 {
        Ok(())
    } else if nice < 0 && !is_admin() {
        Err("Raising priority above normal needs root on Linux.".into())
    } else {
        Err(std::io::Error::last_os_error().to_string())
    }
}

pub fn set_priority_elevated(pid: u32, p: Priority) -> Result<(), String> {
    let n = nice_of(p).to_string();
    let pid = pid.to_string();
    run_elevated("renice", &["-n", &n, "-p", &pid]).map(|_| ())
}

pub fn get_priority(pid: u32) -> Option<Priority> {
    unsafe { *libc::__errno_location() = 0 };
    let v = unsafe { libc::getpriority(libc::PRIO_PROCESS, pid as libc::id_t) };
    if v == -1 && unsafe { *libc::__errno_location() } != 0 {
        return None;
    }
    Some(match v {
        i32::MIN..=-8 => Priority::High,
        -7..=-1 => Priority::AboveNormal,
        0..=4 => Priority::Normal,
        _ => Priority::Low,
    })
}

pub fn memory_clean_needs_admin() -> bool {
    !is_admin()
}

pub fn memory_clean_description() -> &'static str {
    "Writes cached file data to disk and drops the page cache, so more memory shows as free. Needs root."
}

pub fn clean_memory() -> Result<String, String> {
    run_elevated("sh", &["-c", "sync; echo 3 > /proc/sys/vm/drop_caches"])
        .map(|_| "Dropped the system page cache.".to_string())
}

// ---- Power -------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PowerMode {
    pub id: String,
    pub label: String,
}

pub fn power_modes() -> Vec<PowerMode> {
    if command_exists("powerprofilesctl") {
        if let Ok(out) = run("powerprofilesctl", &["list"]) {
            let mut v = Vec::new();
            for line in out.lines() {
                let t = line.trim().trim_start_matches('*').trim();
                if let Some(name) = t.strip_suffix(':') {
                    if !name.contains(' ') {
                        v.push(PowerMode { id: name.to_string(), label: title(name) });
                    }
                }
            }
            if !v.is_empty() {
                return v;
            }
        }
    }
    Vec::new()
}

fn title(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn power_current() -> Option<PowerMode> {
    if command_exists("powerprofilesctl") {
        if let Ok(out) = run("powerprofilesctl", &["get"]) {
            let id = out.trim().to_string();
            if !id.is_empty() {
                return Some(PowerMode { label: title(&id), id });
            }
        }
    }
    None
}

pub fn power_performance_id() -> Option<String> {
    power_modes().into_iter().find(|m| m.id == "performance").map(|m| m.id)
}

pub fn power_set(id: &str) -> Result<(), String> {
    if !command_exists("powerprofilesctl") {
        return Err("Power profiles aren't available on this system (power-profiles-daemon is not installed).".into());
    }
    run("powerprofilesctl", &["set", id]).map(|_| ())
}

pub fn power_unavailable_reason() -> &'static str {
    "Install power-profiles-daemon to switch power modes, or use the CPU governor tweak."
}

// ---- Network -----------------------------------------------------------

pub fn flush_dns() -> Result<String, String> {
    if command_exists("resolvectl") {
        return run("resolvectl", &["flush-caches"]).map(|_| "Flushed the DNS cache (systemd-resolved).".into());
    }
    Err("No DNS cache service found (systemd-resolved is not running).".into())
}

// ---- Startup apps ------------------------------------------------------

const MARKER: &str = "X-RustBooster-Override=true";

fn user_autostart() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| home().join(".config")).join("autostart")
}

fn parse_desktop(path: &Path) -> Option<(String, String, bool, bool)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut name = None;
    let mut exec = String::new();
    let mut hidden = false;
    let mut marker = false;
    let mut in_entry = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if l == MARKER {
            marker = true;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = l.strip_prefix("Name=") {
            name.get_or_insert_with(|| v.to_string());
        } else if let Some(v) = l.strip_prefix("Exec=") {
            exec = v.to_string();
        } else if l.eq_ignore_ascii_case("Hidden=true") || l.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false") {
            hidden = true;
        }
    }
    let fallback = path.file_stem()?.to_string_lossy().into_owned();
    Some((name.unwrap_or(fallback), exec, hidden, marker))
}

pub fn list_startup() -> Vec<StartupItem> {
    let mut out = Vec::new();
    let user_dir = user_autostart();
    let mut user_files = std::collections::HashSet::new();
    if let Ok(rd) = std::fs::read_dir(&user_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "desktop").unwrap_or(false) {
                if let Some((name, exec, hidden, _)) = parse_desktop(&p) {
                    user_files.insert(e.file_name());
                    out.push(StartupItem {
                        id: p.to_string_lossy().into_owned(),
                        name,
                        command: exec,
                        location: "Your autostart folder".into(),
                        enabled: !hidden,
                        can_toggle: true,
                    });
                }
            }
        }
    }
    if let Ok(rd) = std::fs::read_dir("/etc/xdg/autostart") {
        for e in rd.flatten() {
            let p = e.path();
            if user_files.contains(&e.file_name()) {
                continue; // a user override shadows it and is listed above
            }
            if p.extension().map(|x| x == "desktop").unwrap_or(false) {
                if let Some((name, exec, hidden, _)) = parse_desktop(&p) {
                    out.push(StartupItem {
                        id: p.to_string_lossy().into_owned(),
                        name,
                        command: exec,
                        location: "System autostart".into(),
                        enabled: !hidden,
                        can_toggle: true,
                    });
                }
            }
        }
    }
    out.sort_by_key(|i| i.name.to_lowercase());
    out
}

pub fn set_startup_enabled(item: &StartupItem, enabled: bool) -> Result<(), String> {
    let path = PathBuf::from(&item.id);
    let user_dir = user_autostart();
    let is_user = path.starts_with(&user_dir);
    if is_user {
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let is_override = text.lines().any(|l| l.trim() == MARKER);
        if enabled && is_override {
            return std::fs::remove_file(&path).map_err(|e| e.to_string());
        }
        let mut lines: Vec<String> = text
            .lines()
            .filter(|l| !l.trim().to_ascii_lowercase().starts_with("hidden="))
            .map(String::from)
            .collect();
        if !enabled {
            let pos = lines.iter().position(|l| l.trim() == "[Desktop Entry]").map(|p| p + 1).unwrap_or(lines.len());
            lines.insert(pos, "Hidden=true".into());
        }
        std::fs::write(&path, lines.join("\n") + "\n").map_err(|e| e.to_string())
    } else {
        if enabled {
            return Ok(());
        }
        std::fs::create_dir_all(&user_dir).map_err(|e| e.to_string())?;
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        let pos = lines.iter().position(|l| l.trim() == "[Desktop Entry]").map(|p| p + 1).unwrap_or(0);
        lines.insert(pos, MARKER.into());
        lines.insert(pos, "Hidden=true".into());
        let target = user_dir.join(path.file_name().ok_or("bad file name")?);
        std::fs::write(target, lines.join("\n") + "\n").map_err(|e| e.to_string())
    }
}

pub fn gpu_name() -> Option<String> {
    // Read the first DRM card's vendor and the product from lspci when available.
    if command_exists("lspci") {
        if let Ok(out) = run("lspci", &[]) {
            for l in out.lines() {
                if l.contains("VGA compatible controller") || l.contains("3D controller") {
                    if let Some(idx) = l.find(": ") {
                        return Some(l[idx + 2..].trim().to_string());
                    }
                }
            }
        }
    }
    None
}

/// GPU utilisation in percent where the driver exposes it (AMD/Intel via sysfs, NVIDIA via nvidia-smi).
pub fn gpu_usage() -> Option<f32> {
    for i in 0..4 {
        let p = format!("/sys/class/drm/card{i}/device/gpu_busy_percent");
        if let Ok(s) = std::fs::read_to_string(&p) {
            if let Ok(v) = s.trim().parse::<f32>() {
                return Some(v);
            }
        }
    }
    nvidia_smi_usage()
}

pub fn nvidia_smi_usage() -> Option<f32> {
    let out = run("nvidia-smi", &["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"]).ok()?;
    out.lines().next()?.trim().parse().ok()
}
