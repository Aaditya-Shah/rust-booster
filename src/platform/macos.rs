use super::{command_exists, home, run, Priority, StartupItem};
use std::path::PathBuf;

pub fn is_admin() -> bool {
    unsafe { libc::geteuid() == 0 }
}

pub fn admin_tool_hint() -> &'static str {
    "macOS will ask for your password."
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Runs a command as root through macOS's own password dialog.
pub fn run_elevated(program: &str, args: &[&str]) -> Result<String, String> {
    if is_admin() {
        return run(program, args);
    }
    let mut cmd = sh_quote(program);
    for a in args {
        cmd.push(' ');
        cmd.push_str(&sh_quote(a));
    }
    let escaped = cmd.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("do shell script \"{escaped}\" with administrator privileges");
    run("osascript", &["-e", &script]).map_err(|e| if e.contains("-128") { "You cancelled the password prompt.".into() } else { e })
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
        Err("Raising priority above normal needs your admin password on macOS.".into())
    } else {
        Err(std::io::Error::last_os_error().to_string())
    }
}

pub fn set_priority_elevated(pid: u32, p: Priority) -> Result<(), String> {
    let n = nice_of(p).to_string();
    let pid = pid.to_string();
    run_elevated("/usr/bin/renice", &[&n, "-p", &pid]).map(|_| ())
}

pub fn get_priority(pid: u32) -> Option<Priority> {
    unsafe { *libc::__error() = 0 };
    let v = unsafe { libc::getpriority(libc::PRIO_PROCESS, pid as libc::id_t) };
    if v == -1 && unsafe { *libc::__error() } != 0 {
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
    "Runs macOS's purge tool, which clears the disk cache so more memory shows as free. Needs your password."
}

pub fn clean_memory() -> Result<String, String> {
    run_elevated("/usr/sbin/purge", &[]).map(|_| "Purged the disk cache.".to_string())
}

// ---- Power -------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PowerMode {
    pub id: String,
    pub label: String,
}

pub fn power_modes() -> Vec<PowerMode> {
    vec![
        PowerMode { id: "normal".into(), label: "Automatic".into() },
        PowerMode { id: "low".into(), label: "Low Power".into() },
        PowerMode { id: "high".into(), label: "High Power".into() },
    ]
}

pub fn power_current() -> Option<PowerMode> {
    let out = run("pmset", &["-g"]).ok()?;
    for l in out.lines() {
        let t = l.trim();
        if let Some(v) = t.strip_prefix("powermode").or_else(|| t.strip_prefix("lowpowermode")) {
            let n = v.trim().parse::<i32>().unwrap_or(0);
            let id = match (t.starts_with("powermode"), n) {
                (true, 1) => "low",
                (true, 2) => "high",
                (false, 1) => "low",
                _ => "normal",
            };
            return power_modes().into_iter().find(|m| m.id == id);
        }
    }
    power_modes().into_iter().next()
}

pub fn power_performance_id() -> Option<String> {
    Some("normal".into())
}

pub fn power_set(id: &str) -> Result<(), String> {
    let v = match id {
        "low" => "1",
        "high" => "2",
        _ => "0",
    };
    let r = run_elevated("pmset", &["-a", "powermode", v]);
    if r.is_err() && v != "2" {
        return run_elevated("pmset", &["-a", "lowpowermode", v]).map(|_| ());
    }
    r.map(|_| ())
}

pub fn power_unavailable_reason() -> &'static str {
    "Changing the power mode on macOS needs your password."
}

// ---- Network -----------------------------------------------------------

pub fn flush_dns() -> Result<String, String> {
    run_elevated("sh", &["-c", "dscacheutil -flushcache; killall -HUP mDNSResponder"]).map(|_| "Flushed the macOS DNS cache.".into())
}

// ---- Startup apps ------------------------------------------------------

fn agents_dir() -> PathBuf {
    home().join("Library").join("LaunchAgents")
}

fn disabled_dir() -> PathBuf {
    crate::config::config_dir().join("disabled-launchagents")
}

pub fn list_startup() -> Vec<StartupItem> {
    let mut out = Vec::new();
    for (dir, enabled) in [(agents_dir(), true), (disabled_dir(), false)] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().map(|x| x == "plist").unwrap_or(false) {
                    let fname = e.file_name().to_string_lossy().into_owned();
                    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(fname.clone());
                    let command = std::fs::read_to_string(&p)
                        .ok()
                        .and_then(|t| {
                            let i = t.find("<string>/")?;
                            let rest = &t[i + 8..];
                            Some(rest[..rest.find("</string>")?].to_string())
                        })
                        .unwrap_or_default();
                    out.push(StartupItem { id: fname, name, command, location: "Launch agent (your account)".into(), enabled, can_toggle: true });
                }
            }
        }
    }
    if let Ok(rd) = std::fs::read_dir("/Library/LaunchAgents") {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "plist").unwrap_or(false) {
                let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(StartupItem { id: format!("sys:{name}"), name, command: p.display().to_string(), location: "All users (needs admin)".into(), enabled: true, can_toggle: false });
            }
        }
    }
    out.sort_by_key(|i| i.name.to_lowercase());
    out
}

pub fn set_startup_enabled(item: &StartupItem, enabled: bool) -> Result<(), String> {
    if !item.can_toggle {
        return Err("This launch agent is for all users and needs admin rights to change.".into());
    }
    let (from, to) = if enabled { (disabled_dir(), agents_dir()) } else { (agents_dir(), disabled_dir()) };
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    let src = from.join(&item.id);
    if !enabled && command_exists("launchctl") {
        let _ = run("launchctl", &["unload", &src.to_string_lossy()]);
    }
    std::fs::rename(&src, to.join(&item.id)).map_err(|e| e.to_string())
}

pub fn gpu_name() -> Option<String> {
    let out = run("system_profiler", &["SPDisplaysDataType"]).ok()?;
    out.lines().find_map(|l| l.trim().strip_prefix("Chipset Model:").map(|s| s.trim().to_string()))
}

pub fn gpu_usage() -> Option<f32> {
    None
}

#[allow(dead_code)]
pub fn nvidia_smi_usage() -> Option<f32> {
    None
}
