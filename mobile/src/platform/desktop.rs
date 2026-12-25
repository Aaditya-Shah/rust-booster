//! Desktop preview: real CPU and memory, everything phone-only is shown as unavailable.

use super::{AppEntry, Battery, CpuInfo, SettingsPage};
use std::path::PathBuf;
use sysinfo::{MemoryRefreshKind, RefreshKind, System, CpuRefreshKind};

pub const OS_NAME: &str = "Desktop preview";
pub const CAN_LIST_APPS: bool = false;
pub const CAN_DND: bool = false;

pub struct Backend {
    sys: Option<System>,
}

impl Backend {
    pub fn new() -> Self {
        Backend { sys: System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing().with_usage()).with_memory(MemoryRefreshKind::nothing().with_ram())).ok(), }
    }
    pub fn cpu(&mut self) -> CpuInfo {
        let Some(sys) = self.sys.as_mut() else { return CpuInfo { cores: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), ..Default::default() } };
        sys.refresh_cpu_usage();
        CpuInfo { cores: sys.cpus().len(), usage: Some(sys.global_cpu_usage()), ..Default::default() }
    }
    pub fn memory(&mut self) -> Option<(u64, u64)> {
        let sys = self.sys.as_mut()?;
        sys.refresh_memory();
        Some((sys.total_memory(), sys.available_memory()))
    }
    pub fn battery(&mut self) -> Battery {
        Battery::default()
    }
    pub fn thermal(&mut self) -> Option<u8> {
        None
    }
    pub fn storage(&mut self) -> Option<(u64, u64)> {
        super::disk_space(&data_dir().parent().map(PathBuf::from).unwrap_or_else(|| "/".into()))
    }
}

pub fn extra(_name: &str) -> Option<String> {
    None
}
pub fn apps() -> Vec<AppEntry> {
    Vec::new()
}
pub fn launch(_package: &str) -> Result<(), String> {
    Err("Opening other apps only works on Android.".into())
}
pub fn dnd_access() -> Option<bool> {
    None
}
pub fn dnd_on() -> Option<bool> {
    None
}
pub fn set_dnd(_on: bool) -> Result<(), String> {
    Err("Do Not Disturb is only available on Android.".into())
}
pub fn open_settings(_page: SettingsPage) -> Result<(), String> {
    Err("Phone settings aren't available in the preview.".into())
}
pub fn keep_screen_on(_on: bool) {}
pub fn data_dir() -> PathBuf {
    super::fallback_data_dir()
}
