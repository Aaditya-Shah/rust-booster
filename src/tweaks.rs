//! System tweaks. Each one records the previous value of everything it
//! touches, so it can be undone with one click, even after a restart.

use crate::config::{now, AppliedTweak};
#[allow(unused_imports)]
use crate::platform;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum Op {
    /// Windows registry value, written as "REG_DWORD|1".
    Reg { key: &'static str, name: &'static str, value: &'static str },
    /// Switch to the best performance power plan / profile.
    PowerPerformance,
    /// Linux sysctl, e.g. vm.swappiness.
    Sysctl { key: &'static str, value: &'static str },
    /// Linux CPU frequency governor for every core.
    Governor { value: &'static str },
    /// macOS `defaults` key, value like "-bool|true".
    Defaults { domain: &'static str, key: &'static str, value: &'static str },
}

#[derive(Clone, Debug)]
pub struct Tweak {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub note: &'static str,
    pub needs_admin: bool,
    pub ops: Vec<Op>,
}

pub fn all() -> Vec<Tweak> {
    let mut v = Vec::new();
    if cfg!(windows) {
        v.push(Tweak {
            id: "win_game_mode",
            name: "Turn on Windows Game Mode",
            category: "Gaming",
            description: "Windows gives the game you're playing priority and pauses Windows Update installs and notifications while you play.",
            note: "Takes effect right away.",
            needs_admin: false,
            ops: vec![
                Op::Reg { key: r"HKCU\Software\Microsoft\GameBar", name: "AutoGameModeEnabled", value: "REG_DWORD|1" },
                Op::Reg { key: r"HKCU\Software\Microsoft\GameBar", name: "AllowAutoGameMode", value: "REG_DWORD|1" },
            ],
        });
        v.push(Tweak {
            id: "win_game_dvr_off",
            name: "Stop background game recording",
            category: "Gaming",
            description: "Turns off Xbox Game Bar's always-on background capture, which records gameplay in the background and costs FPS.",
            note: "Takes effect the next time you start a game.",
            needs_admin: false,
            ops: vec![
                Op::Reg { key: r"HKCU\System\GameConfigStore", name: "GameDVR_Enabled", value: "REG_DWORD|0" },
                Op::Reg { key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR", name: "AppCaptureEnabled", value: "REG_DWORD|0" },
            ],
        });
        v.push(Tweak {
            id: "win_power_plan",
            name: "Use the High performance power plan",
            category: "Power",
            description: "Keeps the CPU at full speed instead of saving power. Uses more battery on laptops.",
            note: "Takes effect right away.",
            needs_admin: false,
            ops: vec![Op::PowerPerformance],
        });
        v.push(Tweak {
            id: "win_mouse_accel_off",
            name: "Turn off mouse acceleration",
            category: "Input",
            description: "Turns off 'Enhance pointer precision', so the cursor moves the same distance for the same hand movement. Most players prefer this for aiming.",
            note: "Takes effect after you sign out and back in.",
            needs_admin: false,
            ops: vec![
                Op::Reg { key: r"HKCU\Control Panel\Mouse", name: "MouseSpeed", value: "REG_SZ|0" },
                Op::Reg { key: r"HKCU\Control Panel\Mouse", name: "MouseThreshold1", value: "REG_SZ|0" },
                Op::Reg { key: r"HKCU\Control Panel\Mouse", name: "MouseThreshold2", value: "REG_SZ|0" },
            ],
        });
        v.push(Tweak {
            id: "win_visual_fx",
            name: "Favour performance over visual effects",
            category: "Desktop",
            description: "Turns off window animations and shadows in Windows itself. Helps most on older or low-end PCs.",
            note: "Takes effect after you sign out and back in.",
            needs_admin: false,
            ops: vec![Op::Reg { key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects", name: "VisualFXSetting", value: "REG_DWORD|2" }],
        });
        v.push(Tweak {
            id: "win_hags",
            name: "Hardware-accelerated GPU scheduling",
            category: "Graphics",
            description: "Lets the graphics card manage its own memory, which can lower latency. Needs a recent GPU and driver.",
            note: "Takes effect after a restart.",
            needs_admin: true,
            ops: vec![Op::Reg { key: r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers", name: "HwSchMode", value: "REG_DWORD|2" }],
        });
        v.push(Tweak {
            id: "win_net_throttle",
            name: "Turn off network throttling for games",
            category: "Network",
            description: "Stops Windows from limiting network traffic while media is playing, and gives games more CPU time for multimedia tasks.",
            note: "Takes effect after a restart.",
            needs_admin: true,
            ops: vec![
                Op::Reg { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", name: "NetworkThrottlingIndex", value: "REG_DWORD|0xffffffff" },
                Op::Reg { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", name: "SystemResponsiveness", value: "REG_DWORD|10" },
            ],
        });
        v.push(Tweak {
            id: "win_games_priority",
            name: "Higher scheduling priority for games",
            category: "Gaming",
            description: "Tells the Windows multimedia scheduler to give games more GPU and CPU priority.",
            note: "Takes effect after a restart.",
            needs_admin: true,
            ops: vec![
                Op::Reg { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "GPU Priority", value: "REG_DWORD|8" },
                Op::Reg { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "Priority", value: "REG_DWORD|6" },
            ],
        });
    } else if cfg!(target_os = "linux") {
        v.push(Tweak {
            id: "linux_power_profile",
            name: "Use the Performance power profile",
            category: "Power",
            description: "Switches power-profiles-daemon to Performance so the CPU and GPU stay at full speed.",
            note: "Needs power-profiles-daemon.",
            needs_admin: false,
            ops: vec![Op::PowerPerformance],
        });
        v.push(Tweak {
            id: "linux_governor",
            name: "CPU governor: performance",
            category: "Power",
            description: "Locks every CPU core's frequency governor to 'performance', so clocks don't drop mid-game.",
            note: "Resets at reboot. Uses more power.",
            needs_admin: true,
            ops: vec![Op::Governor { value: "performance" }],
        });
        v.push(Tweak {
            id: "linux_swappiness",
            name: "Keep games in RAM (swappiness 10)",
            category: "Memory",
            description: "Makes Linux much less eager to move memory to swap, which avoids stutter when RAM fills up.",
            note: "Resets at reboot.",
            needs_admin: true,
            ops: vec![Op::Sysctl { key: "vm.swappiness", value: "10" }],
        });
        v.push(Tweak {
            id: "linux_max_map_count",
            name: "Raise the memory map limit",
            category: "Gaming",
            description: "Raises vm.max_map_count to the value SteamOS uses. Some games (often through Proton) crash without it.",
            note: "Resets at reboot.",
            needs_admin: true,
            ops: vec![Op::Sysctl { key: "vm.max_map_count", value: "2147483642" }],
        });
        v.push(Tweak {
            id: "linux_watchdog",
            name: "Turn off the NMI watchdog",
            category: "Latency",
            description: "Stops a kernel debugging timer that interrupts every CPU regularly. Frees a little CPU time and power.",
            note: "Resets at reboot.",
            needs_admin: true,
            ops: vec![Op::Sysctl { key: "kernel.nmi_watchdog", value: "0" }],
        });
    } else if cfg!(target_os = "macos") {
        v.push(Tweak {
            id: "mac_app_nap",
            name: "Turn off App Nap",
            category: "Gaming",
            description: "Stops macOS from slowing down apps that are in the background, such as a launcher or voice chat while you play.",
            note: "Takes effect for apps opened after the change.",
            needs_admin: false,
            ops: vec![Op::Defaults { domain: "NSGlobalDomain", key: "NSAppSleepDisabled", value: "-bool|true" }],
        });
        v.push(Tweak {
            id: "mac_power",
            name: "Turn off Low Power Mode",
            category: "Power",
            description: "Makes sure macOS isn't holding the CPU back to save battery.",
            note: "Asks for your password.",
            needs_admin: true,
            ops: vec![Op::PowerPerformance],
        });
        v.push(Tweak {
            id: "mac_window_anim",
            name: "Faster window animations",
            category: "Desktop",
            description: "Turns off the animation when windows open, so switching back to the game feels instant.",
            note: "Takes effect for windows opened after the change.",
            needs_admin: false,
            ops: vec![Op::Defaults { domain: "NSGlobalDomain", key: "NSAutomaticWindowAnimationsEnabled", value: "-bool|false" }],
        });
        v.push(Tweak {
            id: "mac_dock_fast",
            name: "Instant Dock",
            category: "Desktop",
            description: "Removes the delay before the Dock shows when it's set to hide, so it doesn't pop up slowly mid-game.",
            note: "The Dock restarts.",
            needs_admin: false,
            ops: vec![Op::Defaults { domain: "com.apple.dock", key: "autohide-delay", value: "-float|0" }],
        });
    }
    v
}

fn read_op(op: &Op) -> Option<String> {
    match op {
        #[cfg(windows)]
        Op::Reg { key, name, .. } => platform::reg_read(key, name),
        Op::PowerPerformance => platform::power_current().map(|m| m.id),
        #[cfg(target_os = "linux")]
        Op::Sysctl { key, .. } => std::fs::read_to_string(format!("/proc/sys/{}", key.replace('.', "/"))).ok().map(|s| s.trim().to_string()),
        #[cfg(target_os = "linux")]
        Op::Governor { .. } => std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor").ok().map(|s| s.trim().to_string()),
        #[cfg(target_os = "macos")]
        Op::Defaults { domain, key, .. } => platform::run("defaults", &["read", domain, key]).ok().map(|s| {
            let t = s.trim();
            // normalise to the same "-type|value" form we write
            let ty = if t == "0" || t == "1" { "-bool" } else { "-float" };
            let val = match (ty, t) {
                ("-bool", "1") => "true",
                ("-bool", "0") => "false",
                _ => t,
            };
            format!("{ty}|{val}")
        }),
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

fn target_of(op: &Op) -> Option<String> {
    match op {
        Op::Reg { value, .. } => Some(value.to_string()),
        Op::PowerPerformance => platform::power_performance_id(),
        Op::Sysctl { value, .. } => Some(value.to_string()),
        Op::Governor { value } => Some(value.to_string()),
        Op::Defaults { value, .. } => Some(value.to_string()),
    }
}

#[allow(unused_variables)]
fn write_op(op: &Op, value: Option<&str>) -> Result<(), String> {
    match op {
        #[cfg(windows)]
        Op::Reg { key, name, .. } => match value {
            Some(v) => platform::reg_write(key, name, v),
            None => platform::reg_delete(key, name),
        },
        Op::PowerPerformance => match value {
            Some(v) => platform::power_set(v),
            None => Ok(()),
        },
        #[cfg(target_os = "linux")]
        Op::Sysctl { key, .. } => match value {
            Some(v) => platform::run_elevated("sysctl", &["-w", &format!("{key}={v}")]).map(|_| ()),
            None => Ok(()),
        },
        #[cfg(target_os = "linux")]
        Op::Governor { .. } => match value {
            Some(v) => {
                if !v.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return Err("Unexpected governor name.".into());
                }
                let script = format!("for f in /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor; do echo {v} > \"$f\"; done");
                platform::run_elevated("sh", &["-c", &script]).map(|_| ())
            }
            None => Ok(()),
        },
        #[cfg(target_os = "macos")]
        Op::Defaults { domain, key, .. } => {
            let r = match value {
                Some(v) => {
                    let (ty, val) = v.split_once('|').unwrap_or(("-string", v));
                    platform::run("defaults", &["write", domain, key, ty, val]).map(|_| ())
                }
                None => platform::run("defaults", &["delete", domain, key]).map(|_| ()),
            };
            if *domain == "com.apple.dock" {
                let _ = platform::run("killall", &["Dock"]);
            }
            r
        }
        #[allow(unreachable_patterns)]
        _ => Err(format!("This tweak isn't available on {}.", platform::OS_NAME)),
    }
}

pub fn is_active(t: &Tweak) -> bool {
    t.ops.iter().all(|op| {
        let cur = read_op(op);
        let tgt = target_of(op);
        match (cur, tgt) {
            (Some(c), Some(t)) => normalise(&c) == normalise(&t),
            _ => false,
        }
    })
}

fn normalise(v: &str) -> String {
    let v = v.trim().to_ascii_lowercase();
    if let Some((ty, val)) = v.split_once('|') {
        if ty == "reg_dword" {
            let n = val.strip_prefix("0x").map(|h| u64::from_str_radix(h, 16).ok()).unwrap_or_else(|| val.parse().ok());
            if let Some(n) = n {
                return format!("dword|{n}");
            }
        }
    }
    v
}

pub fn apply(t: &Tweak) -> Result<AppliedTweak, String> {
    let mut previous = Vec::new();
    for op in &t.ops {
        previous.push(read_op(op));
    }
    for (i, op) in t.ops.iter().enumerate() {
        let target = target_of(op).ok_or_else(|| "This system doesn't offer a performance mode to switch to.".to_string())?;
        if let Err(e) = write_op(op, Some(&target)) {
            // roll back what we already changed
            for (j, prev_op) in t.ops.iter().enumerate().take(i) {
                let _ = write_op(prev_op, previous[j].as_deref());
            }
            return Err(e);
        }
    }
    Ok(AppliedTweak { id: t.id.to_string(), previous, applied_at: now() })
}

pub fn undo(t: &Tweak, applied: &AppliedTweak) -> Result<(), String> {
    let mut errors = Vec::new();
    for (i, op) in t.ops.iter().enumerate() {
        let prev = applied.previous.get(i).cloned().flatten();
        if let Err(e) = write_op(op, prev.as_deref()) {
            errors.push(e);
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}
