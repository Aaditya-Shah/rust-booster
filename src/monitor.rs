//! Background system sampler. Runs on its own thread so the UI never waits.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use sysinfo::{Components, Disks, Gpus, Networks, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System, UpdateKind};

pub const HISTORY: usize = 120;

#[derive(Clone, Debug)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub exe: Option<std::path::PathBuf>,
    pub cpu: f32,
    pub mem: u64,
}

#[derive(Clone, Debug)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub used: u64,
    pub total: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub ready: bool,
    pub seq: u64,
    pub cpu_total: f32,
    pub cpu_cores: Vec<f32>,
    pub cpu_name: String,
    pub cpu_freq_mhz: u64,
    pub physical_cores: Option<usize>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub mem_available: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
    pub disks: Vec<DiskInfo>,
    pub temps: Vec<(String, f32)>,
    pub cpu_temp: Option<f32>,
    pub gpu_name: Option<String>,
    pub gpu_usage: Option<f32>,
    pub processes: Vec<ProcInfo>,
    pub uptime_secs: u64,
    pub os_label: String,
    pub hist_cpu: VecDeque<f32>,
    pub hist_mem: VecDeque<f32>,
    pub hist_rx: VecDeque<f32>,
    pub hist_tx: VecDeque<f32>,
    pub hist_gpu: VecDeque<f32>,
}

pub struct Monitor {
    pub data: Arc<RwLock<Snapshot>>,
    pub interval_ms: Arc<AtomicU64>,
    pub force: Arc<AtomicBool>,
}

fn push(h: &mut VecDeque<f32>, v: f32) {
    if h.len() >= HISTORY {
        h.pop_front();
    }
    h.push_back(v);
}

impl Monitor {
    pub fn start(ctx: egui::Context, interval_ms: u64) -> Self {
        let data = Arc::new(RwLock::new(Snapshot::default()));
        let interval = Arc::new(AtomicU64::new(interval_ms.max(250)));
        let force = Arc::new(AtomicBool::new(false));
        let (d, iv, f) = (data.clone(), interval.clone(), force.clone());
        std::thread::Builder::new()
            .name("monitor".into())
            .spawn(move || run(ctx, d, iv, f))
            .expect("monitor thread");
        Self { data, interval_ms: interval, force }
    }
}

fn run(ctx: egui::Context, data: Arc<RwLock<Snapshot>>, interval: Arc<AtomicU64>, force: Arc<AtomicBool>) {
    if crate::demo::enabled() {
        let mut tick = 200u64;
        loop {
            *data.write().unwrap() = crate::demo::snapshot(tick);
            ctx.request_repaint();
            tick += 1;
            std::thread::sleep(Duration::from_millis(interval.load(Ordering::Relaxed)));
            let _ = force.swap(false, Ordering::Relaxed);
        }
    }
    let Ok(mut sys) = System::new_with_specifics(RefreshKind::everything()) else { return };
    let mut nets = Networks::new_with_refreshed_list().ok();
    let mut comps = Components::new_with_refreshed_list().ok();
    let mut disks = Disks::new_with_refreshed_list().ok();
    let mut gpus = Gpus::new_with_refreshed_list().ok();
    let sys_gpu = gpus.as_ref().and_then(|g| g.iter().next()).map(|g| (g.model().map(String::from), g.usage().is_some()));
    let gpu_name = sys_gpu.as_ref().and_then(|(m, _)| m.clone()).or_else(crate::platform::gpu_name);
    let sys_gpu_usage = sys_gpu.map(|(_, u)| u).unwrap_or(false);
    let gpu_probe = sys_gpu_usage || crate::platform::gpu_usage().is_some();
    let os_label = format!(
        "{} {}",
        System::name().unwrap_or_else(|_| crate::platform::OS_NAME.to_string()),
        System::os_version().unwrap_or_default()
    );
    let proc_kind = ProcessRefreshKind::nothing().with_cpu().with_memory().with_exe(UpdateKind::OnlyIfNotSet);
    let mut last = Instant::now();
    let mut tick: u64 = 0;
    std::thread::sleep(Duration::from_millis(200));
    loop {
        sys.refresh_cpu_all();
        sys.refresh_memory();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_kind);
        let elapsed = last.elapsed().as_secs_f64().max(0.001);
        last = Instant::now();
        if let Some(n) = nets.as_mut() {
            n.refresh(true);
        }
        if tick % 5 == 0 {
            if let Some(c) = comps.as_mut() {
                c.refresh(true);
            }
            if let Some(d) = disks.as_mut() {
                d.refresh(true);
            }
        }
        let ncpu = sys.cpus().len().max(1) as f32;
        let (mut rx, mut tx) = (0u64, 0u64);
        for (name, n) in nets.iter().flat_map(|n| n.iter()) {
            let lname = name.to_string_lossy().to_lowercase();
            if lname == "lo" || lname.starts_with("loopback") {
                continue;
            }
            rx += n.received();
            tx += n.transmitted();
        }
        let temps: Vec<(String, f32)> = comps
            .iter()
            .flat_map(|c| c.iter())
            .filter_map(|c| c.temperature().filter(|t| t.is_finite() && *t > 0.0).map(|t| (c.label().to_string(), t)))
            .collect();
        let cpu_temp = temps
            .iter()
            .find(|(l, _)| {
                let l = l.to_lowercase();
                l.contains("package") || l.contains("tctl") || l.contains("cpu") || l.contains("core")
            })
            .map(|(_, t)| *t)
            .or_else(|| temps.first().map(|(_, t)| *t));
        let gpu_usage = if sys_gpu_usage {
            gpus.as_mut().and_then(|g| {
                g.refresh(true);
                g.iter().next().and_then(|x| x.usage())
            })
        } else if gpu_probe && tick % 2 == 0 {
            crate::platform::gpu_usage()
        } else {
            None
        };

        let mut processes: Vec<ProcInfo> = sys
            .processes()
            .values()
            .filter(|p| p.thread_kind().is_none())
            .map(|p| ProcInfo {
                pid: p.pid().as_u32(),
                name: p.name().to_string_lossy().into_owned(),
                exe: p.exe().map(|e| e.to_path_buf()),
                cpu: p.cpu_usage() / ncpu,
                mem: p.memory(),
            })
            .collect();
        processes.sort_by(|a, b| b.mem.cmp(&a.mem));

        {
            let mut s = data.write().unwrap();
            s.ready = true;
            s.seq += 1;
            s.cpu_total = sys.global_cpu_usage();
            s.cpu_cores = sys.cpus().iter().map(|c| c.usage()).collect();
            if s.cpu_name.is_empty() {
                s.cpu_name = sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
                s.physical_cores = System::physical_core_count().ok();
                s.gpu_name = gpu_name.clone();
                s.os_label = os_label.clone();
            }
            s.cpu_freq_mhz = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0);
            s.mem_used = sys.used_memory();
            s.mem_total = sys.total_memory();
            s.mem_available = sys.available_memory();
            s.swap_used = sys.used_swap();
            s.swap_total = sys.total_swap();
            s.net_rx_bps = rx as f64 / elapsed;
            s.net_tx_bps = tx as f64 / elapsed;
            if tick % 5 == 0 {
                s.disks = disks
                    .iter()
                    .flat_map(|d| d.iter())
                    .filter(|d| d.total_space() > 1_000_000_000)
                    .map(|d| DiskInfo {
                        name: d.name().to_string_lossy().into_owned(),
                        mount: d.mount_point().to_string_lossy().into_owned(),
                        used: d.total_space() - d.available_space(),
                        total: d.total_space(),
                    })
                    .collect();
                s.disks.dedup_by(|a, b| a.name == b.name && a.total == b.total);
            }
            s.temps = temps;
            s.cpu_temp = cpu_temp;
            if gpu_usage.is_some() || !gpu_probe || sys_gpu_usage {
                s.gpu_usage = gpu_usage;
            }
            s.processes = processes;
            s.uptime_secs = System::uptime().unwrap_or(0);
            let cpu = s.cpu_total;
            let memp = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 * 100.0 } else { 0.0 };
            let (rxf, txf) = (s.net_rx_bps as f32, s.net_tx_bps as f32);
            let g = s.gpu_usage.unwrap_or(0.0);
            push(&mut s.hist_cpu, cpu);
            push(&mut s.hist_mem, memp);
            push(&mut s.hist_rx, rxf);
            push(&mut s.hist_tx, txf);
            push(&mut s.hist_gpu, g);
        }
        ctx.request_repaint();
        tick += 1;
        let wait = interval.load(Ordering::Relaxed);
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(wait) {
            if force.swap(false, Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

pub fn fmt_bytes(b: u64) -> String {
    let b = b as f64;
    const K: f64 = 1024.0;
    if b >= K * K * K * K {
        format!("{:.1} TB", b / (K * K * K * K))
    } else if b >= K * K * K {
        format!("{:.1} GB", b / (K * K * K))
    } else if b >= K * K {
        format!("{:.0} MB", b / (K * K))
    } else if b >= K {
        format!("{:.0} KB", b / K)
    } else {
        format!("{b:.0} B")
    }
}

pub fn fmt_rate(bps: f64) -> String {
    let bits = bps * 8.0;
    if bits >= 1e9 {
        format!("{:.2} Gb/s", bits / 1e9)
    } else if bits >= 1e6 {
        format!("{:.1} Mb/s", bits / 1e6)
    } else if bits >= 1e3 {
        format!("{:.0} Kb/s", bits / 1e3)
    } else {
        format!("{bits:.0} b/s")
    }
}

pub fn fmt_uptime(s: u64) -> String {
    let d = s / 86400;
    let h = (s % 86400) / 3600;
    let m = (s % 3600) / 60;
    if d > 0 { format!("{d}d {h}h {m}m") } else if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") }
}
