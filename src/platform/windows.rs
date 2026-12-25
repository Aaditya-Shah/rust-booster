use super::{home, run, Priority, StartupItem};
use std::path::PathBuf;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    GetPriorityClass, OpenProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS,
    HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA, REALTIME_PRIORITY_CLASS,
};
use windows_sys::Win32::UI::Shell::IsUserAnAdmin;

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn admin_tool_hint() -> &'static str {
    "Windows will show a User Account Control prompt."
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn win_arg(s: &str) -> String {
    if s.is_empty() || s.contains([' ', '\t', '"']) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        s.to_string()
    }
}

/// Runs a command with administrator rights. If Rust Booster is not elevated,
/// Windows shows its User Account Control prompt.
pub fn run_elevated(program: &str, args: &[&str]) -> Result<String, String> {
    if is_admin() {
        return run(program, args);
    }
    let arglist = args.iter().map(|a| win_arg(a)).collect::<Vec<_>>().join(" ");
    let script = if arglist.is_empty() {
        format!("$p = Start-Process -FilePath {} -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode", ps_quote(program))
    } else {
        format!(
            "$p = Start-Process -FilePath {} -ArgumentList {} -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode",
            ps_quote(program),
            ps_quote(&arglist)
        )
    };
    run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script])
        .map_err(|e| if e.contains("canceled") || e.contains("cancelled") { "You cancelled the admin prompt.".into() } else { e })
}

fn class_of(p: Priority) -> u32 {
    match p {
        Priority::Low => BELOW_NORMAL_PRIORITY_CLASS,
        Priority::Normal => NORMAL_PRIORITY_CLASS,
        Priority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
        Priority::High => HIGH_PRIORITY_CLASS,
    }
}

pub fn set_priority(pid: u32, p: Priority) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return Err("Windows didn't allow changing this process (try running as administrator).".into());
        }
        let ok = SetPriorityClass(h, class_of(p));
        CloseHandle(h);
        if ok != 0 { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) }
    }
}

pub fn set_priority_elevated(pid: u32, p: Priority) -> Result<(), String> {
    let class = match p {
        Priority::Low => "BelowNormal",
        Priority::Normal => "Normal",
        Priority::AboveNormal => "AboveNormal",
        Priority::High => "High",
    };
    let script = format!("(Get-Process -Id {pid}).PriorityClass = '{class}'");
    run_elevated("powershell", &["-NoProfile", "-Command", &script]).map(|_| ())
}

pub fn get_priority(pid: u32) -> Option<Priority> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let c = GetPriorityClass(h);
        CloseHandle(h);
        Some(match c {
            x if x == HIGH_PRIORITY_CLASS || x == REALTIME_PRIORITY_CLASS => Priority::High,
            x if x == ABOVE_NORMAL_PRIORITY_CLASS => Priority::AboveNormal,
            x if x == BELOW_NORMAL_PRIORITY_CLASS || x == IDLE_PRIORITY_CLASS => Priority::Low,
            0 => return None,
            _ => Priority::Normal,
        })
    }
}

pub fn memory_clean_needs_admin() -> bool {
    false
}

pub fn memory_clean_description() -> &'static str {
    "Asks every app you're allowed to touch to hand back memory it isn't using right now (working-set trim). Nothing is closed."
}

/// Trims the working set of every process we may open. Safe: pages are only
/// moved out of RAM and come back on demand.
pub fn clean_memory() -> Result<String, String> {
    let mut sys = sysinfo::System::new().expect("system info");
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut trimmed = 0u32;
    for pid in sys.processes().keys() {
        let pid = pid.as_u32();
        if pid <= 4 {
            continue;
        }
        unsafe {
            let h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, 0, pid);
            if !h.is_null() {
                if K32EmptyWorkingSet(h) != 0 {
                    trimmed += 1;
                }
                CloseHandle(h);
            }
        }
    }
    Ok(format!("Trimmed memory of {trimmed} processes."))
}

// ---- Power -------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PowerMode {
    pub id: String,
    pub label: String,
}

const HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

fn parse_scheme(line: &str) -> Option<PowerMode> {
    // "Power Scheme GUID: 381b4222-...  (Balanced) *"
    let idx = line.find(':')?;
    let rest = line[idx + 1..].trim();
    let mut parts = rest.splitn(2, ' ');
    let id = parts.next()?.trim().to_string();
    if id.len() != 36 {
        return None;
    }
    let label = parts
        .next()
        .and_then(|r| {
            let a = r.find('(')?;
            let b = r.rfind(')')?;
            Some(r[a + 1..b].to_string())
        })
        .unwrap_or_else(|| id.clone());
    Some(PowerMode { id, label })
}

pub fn power_modes() -> Vec<PowerMode> {
    run("powercfg", &["/list"])
        .map(|o| o.lines().filter_map(parse_scheme).collect())
        .unwrap_or_default()
}

pub fn power_current() -> Option<PowerMode> {
    run("powercfg", &["/getactivescheme"]).ok().and_then(|o| o.lines().find_map(parse_scheme))
}

pub fn power_performance_id() -> Option<String> {
    let modes = power_modes();
    if let Some(m) = modes.iter().find(|m| m.id == ULTIMATE) {
        return Some(m.id.clone());
    }
    if let Some(m) = modes.iter().find(|m| m.id == HIGH_PERF) {
        return Some(m.id.clone());
    }
    // Some laptops hide High performance; this duplicates it (no admin needed).
    if let Ok(out) = run("powercfg", &["-duplicatescheme", HIGH_PERF]) {
        if let Some(m) = out.lines().find_map(parse_scheme) {
            return Some(m.id);
        }
    }
    None
}

pub fn power_set(id: &str) -> Result<(), String> {
    run("powercfg", &["/setactive", id]).map(|_| ())
}

pub fn power_unavailable_reason() -> &'static str {
    "Windows didn't report any power plans."
}

// ---- Network -----------------------------------------------------------

pub fn flush_dns() -> Result<String, String> {
    run("ipconfig", &["/flushdns"]).map(|_| "Flushed the Windows DNS cache.".into())
}

// ---- Registry helpers (via reg.exe) -------------------------------------

pub fn reg_read(key: &str, name: &str) -> Option<String> {
    let out = run("reg", &["query", key, "/v", name]).ok()?;
    for line in out.lines() {
        let t = line.trim();
        if t.starts_with(name) {
            let parts: Vec<&str> = t.split_whitespace().collect();
            if parts.len() >= 3 {
                // name may contain spaces: value type is the first token starting with REG_
                let ti = parts.iter().position(|p| p.starts_with("REG_"))?;
                let val = parts[ti + 1..].join(" ");
                let ty = parts[ti];
                return Some(format!("{ty}|{val}"));
            }
        }
    }
    None
}

/// Writes a value. `typed` is "REG_DWORD|1" style. Elevates for HKLM.
pub fn reg_write(key: &str, name: &str, typed: &str) -> Result<(), String> {
    let (ty, val) = typed.split_once('|').unwrap_or(("REG_SZ", typed));
    let val = if ty == "REG_DWORD" {
        if let Some(h) = val.strip_prefix("0x") { u32::from_str_radix(h, 16).map(|v| v.to_string()).unwrap_or(val.to_string()) } else { val.to_string() }
    } else {
        val.to_string()
    };
    let args = ["add", key, "/v", name, "/t", ty, "/d", val.as_str(), "/f"];
    if key.starts_with("HKLM") { run_elevated("reg", &args).map(|_| ()) } else { run("reg", &args).map(|_| ()) }
}

pub fn reg_delete(key: &str, name: &str) -> Result<(), String> {
    let args = ["delete", key, "/v", name, "/f"];
    if key.starts_with("HKLM") { run_elevated("reg", &args).map(|_| ()) } else { run("reg", &args).map(|_| ()) }
}

fn reg_values(key: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    if let Ok(out) = run("reg", &["query", key]) {
        for line in out.lines() {
            let t = line.trim_end();
            if !line.starts_with("    ") {
                continue;
            }
            let parts: Vec<&str> = t.split("    ").filter(|s| !s.trim().is_empty()).collect();
            if parts.len() >= 3 && parts[1].trim().starts_with("REG_") {
                v.push((parts[0].trim().to_string(), parts[2..].join("    ").trim().to_string()));
            }
        }
    }
    v
}

// ---- Startup apps ------------------------------------------------------

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const DISABLED_KEY: &str = r"HKCU\Software\RustBooster\DisabledRun";

fn startup_folder() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| home().join("AppData").join("Roaming"))
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
}

fn disabled_folder() -> PathBuf {
    crate::config::config_dir().join("disabled-startup")
}

pub fn list_startup() -> Vec<StartupItem> {
    let mut out = Vec::new();
    for (name, cmd) in reg_values(RUN_KEY) {
        out.push(StartupItem { id: format!("run:{name}"), name, command: cmd, location: "Registry (Run)".into(), enabled: true, can_toggle: true });
    }
    for (name, cmd) in reg_values(DISABLED_KEY) {
        out.push(StartupItem { id: format!("run:{name}"), name, command: cmd, location: "Registry (Run)".into(), enabled: false, can_toggle: true });
    }
    for (dir, enabled) in [(startup_folder(), true), (disabled_folder(), false)] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                let fname = e.file_name().to_string_lossy().into_owned();
                if fname.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(fname.clone());
                out.push(StartupItem { id: format!("file:{fname}"), name, command: p.display().to_string(), location: "Startup folder".into(), enabled, can_toggle: true });
            }
        }
    }
    for (name, cmd) in reg_values(r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run") {
        out.push(StartupItem { id: format!("hklm:{name}"), name, command: cmd, location: "All users (needs admin)".into(), enabled: true, can_toggle: false });
    }
    out.sort_by_key(|i| i.name.to_lowercase());
    out
}

pub fn set_startup_enabled(item: &StartupItem, enabled: bool) -> Result<(), String> {
    if let Some(name) = item.id.strip_prefix("run:") {
        let (from, to) = if enabled { (DISABLED_KEY, RUN_KEY) } else { (RUN_KEY, DISABLED_KEY) };
        run("reg", &["add", to, "/v", name, "/t", "REG_SZ", "/d", &item.command, "/f"])?;
        run("reg", &["delete", from, "/v", name, "/f"]).map(|_| ())
    } else if let Some(fname) = item.id.strip_prefix("file:") {
        let (from, to) = if enabled { (disabled_folder(), startup_folder()) } else { (startup_folder(), disabled_folder()) };
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        std::fs::rename(from.join(fname), to.join(fname)).map_err(|e| e.to_string())
    } else {
        Err("This entry is for all users and needs admin rights to change.".into())
    }
}

pub fn gpu_name() -> Option<String> {
    let out = run("powershell", &["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController | Select-Object -First 1).Name"]).ok()?;
    let s = out.trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

pub fn gpu_usage() -> Option<f32> {
    nvidia_smi_usage()
}

pub fn nvidia_smi_usage() -> Option<f32> {
    let out = run("nvidia-smi", &["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"]).ok()?;
    out.lines().next()?.trim().parse().ok()
}
