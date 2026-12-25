//! iPhone and iPad: CPU and memory through the system's own counters, battery
//! and heat through UIKit. iOS doesn't let apps see or open other apps.

use super::{AppEntry, Battery, CpuInfo, SettingsPage};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use std::path::PathBuf;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

pub const OS_NAME: &str = "iOS";
pub const CAN_LIST_APPS: bool = false;
pub const CAN_DND: bool = false;

pub struct Backend {
    sys: Option<System>,
}

fn device() -> Option<Retained<AnyObject>> {
    unsafe { msg_send![class!(UIDevice), currentDevice] }
}

fn process_info() -> Option<Retained<AnyObject>> {
    unsafe { msg_send![class!(NSProcessInfo), processInfo] }
}

impl Backend {
    pub fn new() -> Self {
        if let Some(d) = device() {
            let _: () = unsafe { msg_send![&*d, setBatteryMonitoringEnabled: Bool::YES] };
        }
        Backend {
            sys: System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing().with_usage()).with_memory(MemoryRefreshKind::nothing().with_ram())).ok(),
        }
    }
    pub fn cpu(&mut self) -> CpuInfo {
        let Some(sys) = self.sys.as_mut() else { return CpuInfo { cores: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), ..Default::default() } };
        sys.refresh_cpu_usage();
        let cores = sys.cpus().len().max(std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1));
        let u = sys.global_cpu_usage();
        CpuInfo { cores, usage: (u.is_finite() && u > 0.0).then_some(u), ..Default::default() }
    }
    pub fn memory(&mut self) -> Option<(u64, u64)> {
        let sys = self.sys.as_mut()?;
        sys.refresh_memory();
        let total = sys.total_memory();
        (total > 0).then(|| (total, sys.available_memory()))
    }
    pub fn battery(&mut self) -> Battery {
        let mut b = Battery::default();
        if let Some(d) = device() {
            let level: f32 = unsafe { msg_send![&*d, batteryLevel] };
            if level >= 0.0 {
                b.level = Some(level * 100.0);
            }
            let state: isize = unsafe { msg_send![&*d, batteryState] };
            if state > 0 {
                b.charging = Some(state == 2 || state == 3);
            }
        }
        if let Some(p) = process_info() {
            let low: Bool = unsafe { msg_send![&*p, isLowPowerModeEnabled] };
            b.low_power = Some(low.as_bool());
        }
        b
    }
    pub fn thermal(&mut self) -> Option<u8> {
        let p = process_info()?;
        // 0 nominal, 1 fair, 2 serious, 3 critical
        let s: isize = unsafe { msg_send![&*p, thermalState] };
        Some(match s {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        })
    }
    pub fn storage(&mut self) -> Option<(u64, u64)> {
        super::disk_space(&std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into()))
    }
}

pub fn extra(_name: &str) -> Option<String> {
    None
}
pub fn apps() -> Vec<AppEntry> {
    Vec::new()
}
pub fn launch(_package: &str) -> Result<(), String> {
    Err("iOS doesn't let apps open other apps from a list.".into())
}
pub fn dnd_access() -> Option<bool> {
    None
}
pub fn dnd_on() -> Option<bool> {
    None
}
pub fn set_dnd(_on: bool) -> Result<(), String> {
    Err("On iPhone, turn on a Focus (like Gaming) from Control Center.".into())
}
pub fn open_settings(_page: SettingsPage) -> Result<(), String> {
    // Opens Rust Booster's own page in the Settings app, the only one iOS allows.
    let url: Option<Retained<AnyObject>> = unsafe {
        let s: Option<Retained<AnyObject>> = msg_send![class!(NSString), stringWithUTF8String: c"app-settings:".as_ptr()];
        match s {
            Some(s) => msg_send![class!(NSURL), URLWithString: &*s],
            None => None,
        }
    };
    let app: Option<Retained<AnyObject>> = unsafe { msg_send![class!(UIApplication), sharedApplication] };
    match (app, url) {
        (Some(app), Some(url)) => {
            let empty: Retained<AnyObject> = unsafe { msg_send![class!(NSDictionary), dictionary] };
            let _: () = unsafe { msg_send![&*app, openURL: &*url, options: &*empty, completionHandler: std::ptr::null::<AnyObject>()] };
            Ok(())
        }
        _ => Err("Couldn't open Settings.".into()),
    }
}
pub fn keep_screen_on(on: bool) {
    let app: Option<Retained<AnyObject>> = unsafe { msg_send![class!(UIApplication), sharedApplication] };
    if let Some(app) = app {
        let _: () = unsafe { msg_send![&*app, setIdleTimerDisabled: Bool::new(on)] };
    }
}
pub fn data_dir() -> PathBuf {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support")).unwrap_or_else(super::fallback_data_dir)
}
