//! Latency check: times TCP connections to well-known services.
//! No admin rights or raw sockets needed, so it works the same on every OS.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct TargetResult {
    pub name: &'static str,
    pub host: &'static str,
    pub samples: Vec<Option<f32>>,
}

impl TargetResult {
    pub fn ok(&self) -> Vec<f32> {
        self.samples.iter().flatten().copied().collect()
    }
    pub fn avg(&self) -> Option<f32> {
        let v = self.ok();
        if v.is_empty() { None } else { Some(v.iter().sum::<f32>() / v.len() as f32) }
    }
    pub fn best(&self) -> Option<f32> {
        self.ok().into_iter().reduce(f32::min)
    }
    pub fn jitter(&self) -> Option<f32> {
        let v = self.ok();
        if v.len() < 2 {
            return None;
        }
        let d: f32 = v.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        Some(d / (v.len() - 1) as f32)
    }
    pub fn loss(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        self.samples.iter().filter(|s| s.is_none()).count() as f32 / self.samples.len() as f32 * 100.0
    }
}

#[derive(Default)]
pub struct NetState {
    pub running: bool,
    pub results: Vec<TargetResult>,
    pub finished_at: Option<i64>,
}

pub const TARGETS: [(&str, &str); 6] = [
    ("Cloudflare", "1.1.1.1:443"),
    ("Google", "8.8.8.8:443"),
    ("Quad9", "9.9.9.9:443"),
    ("Steam", "store.steampowered.com:443"),
    ("Epic Games", "store.epicgames.com:443"),
    ("Xbox Live", "xboxlive.com:443"),
];

pub const SAMPLES: usize = 8;

pub fn start(state: Arc<Mutex<NetState>>, ctx: egui::Context) {
    {
        let mut s = state.lock().unwrap();
        if s.running {
            return;
        }
        s.running = true;
        s.results = TARGETS.iter().map(|(n, h)| TargetResult { name: n, host: h, samples: Vec::new() }).collect();
    }
    std::thread::spawn(move || {
        let handles: Vec<_> = TARGETS
            .iter()
            .enumerate()
            .map(|(i, (_, host))| {
                let st = state.clone();
                let c = ctx.clone();
                std::thread::spawn(move || {
                    let addr = host.to_socket_addrs().ok().and_then(|mut a| a.next());
                    for _ in 0..SAMPLES {
                        let r = addr.and_then(|a| {
                            let t = Instant::now();
                            TcpStream::connect_timeout(&a, Duration::from_secs(2)).ok().map(|_| t.elapsed().as_secs_f32() * 1000.0)
                        });
                        st.lock().unwrap().results[i].samples.push(r);
                        c.request_repaint();
                        std::thread::sleep(Duration::from_millis(150));
                    }
                })
            })
            .collect();
        for h in handles {
            let _ = h.join();
        }
        let mut s = state.lock().unwrap();
        s.running = false;
        s.finished_at = Some(crate::config::now());
        ctx.request_repaint();
    });
}

/// 0..=100 score, used for the big grade.
pub fn score(results: &[TargetResult]) -> Option<f32> {
    let avgs: Vec<f32> = results.iter().filter_map(|r| r.avg()).collect();
    if avgs.is_empty() {
        return None;
    }
    let mut a = avgs.clone();
    a.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let median = a[a.len() / 2];
    let jitter: f32 = results.iter().filter_map(|r| r.jitter()).sum::<f32>() / results.len().max(1) as f32;
    let loss: f32 = results.iter().map(|r| r.loss()).sum::<f32>() / results.len().max(1) as f32;
    let s = 100.0 - (median - 15.0).max(0.0) * 0.45 - jitter * 0.8 - loss * 1.5;
    Some(s.clamp(0.0, 100.0))
}

pub fn grade(score: f32) -> (&'static str, &'static str) {
    match score as u32 {
        90..=100 => ("S", "Excellent for competitive play"),
        75..=89 => ("A", "Great for online games"),
        60..=74 => ("B", "Good, fine for most games"),
        40..=59 => ("C", "Playable, expect some lag"),
        _ => ("D", "Laggy, check your connection"),
    }
}
