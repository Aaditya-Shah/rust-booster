//! Samples the phone's live numbers about once a second and keeps a short history.

use crate::platform::{self, Battery, CpuInfo};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const HISTORY: usize = 90;

#[derive(Default, Clone)]
pub struct Snapshot {
    pub cpu: CpuInfo,
    pub mem_total: u64,
    pub mem_avail: u64,
    pub battery: Battery,
    pub thermal: Option<u8>,
    pub storage: Option<(u64, u64)>,
}

impl Snapshot {
    pub fn mem_pct(&self) -> Option<f32> {
        (self.mem_total > 0).then(|| (1.0 - self.mem_avail as f32 / self.mem_total as f32) * 100.0)
    }
}

pub struct Monitor {
    pub snap: Snapshot,
    pub cpu_hist: VecDeque<f32>,
    pub mem_hist: VecDeque<f32>,
    pub temp_hist: VecDeque<f32>,
    last: Option<Instant>,
    slow_last: Option<Instant>,
    sampler: platform::Sampler,
}

fn push(h: &mut VecDeque<f32>, v: f32) {
    if h.len() >= HISTORY {
        h.pop_front();
    }
    h.push_back(v);
}

impl Monitor {
    pub fn new() -> Self {
        Monitor {
            snap: Snapshot::default(),
            cpu_hist: VecDeque::new(),
            mem_hist: VecDeque::new(),
            temp_hist: VecDeque::new(),
            last: None,
            slow_last: None,
            sampler: platform::Sampler::new(),
        }
    }

    /// Call every frame; does real work only once a second.
    pub fn tick(&mut self, ctx: &egui::Context) {
        let due = self.last.map(|t| t.elapsed() >= Duration::from_millis(1000)).unwrap_or(true);
        if due {
            self.last = Some(Instant::now());
            self.snap.cpu = self.sampler.cpu();
            if let Some((t, a)) = self.sampler.memory() {
                self.snap.mem_total = t;
                self.snap.mem_avail = a;
            }
            let slow = self.slow_last.map(|t| t.elapsed() >= Duration::from_secs(4)).unwrap_or(true);
            if slow {
                self.slow_last = Some(Instant::now());
                self.snap.battery = self.sampler.battery();
                self.snap.thermal = self.sampler.thermal();
                self.snap.storage = self.sampler.storage();
            }
            if let Some(v) = self.snap.cpu.load_pct() {
                push(&mut self.cpu_hist, v);
            }
            if let Some(v) = self.snap.mem_pct() {
                push(&mut self.mem_hist, v);
            }
            if let Some(v) = self.snap.battery.temp_c {
                push(&mut self.temp_hist, v);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(1000));
    }
}

pub fn thermal_label(level: u8) -> (&'static str, egui::Color32) {
    use crate::theme::{BAD, GOOD, WARN};
    match level {
        0 => ("Cool", GOOD),
        1 => ("Warm", GOOD),
        2 => ("Hot", WARN),
        3 => ("Very hot", BAD),
        _ => ("Overheating", BAD),
    }
}

pub fn fmt_bytes(b: u64) -> String {
    let gb = b as f64 / 1024f64.powi(3);
    if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{:.0} MB", b as f64 / 1024f64.powi(2)) }
}
