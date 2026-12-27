//! The application shell: navigation, background jobs, toasts and dialogs.

use crate::boost::{self, BoostSession, Report};
use crate::config::{AppliedTweak, Config, Game, LogKind};
use crate::monitor::{Monitor, Snapshot};
use crate::netcheck::NetState;
use crate::platform::{self, Priority, StartupItem};
use crate::theme::{self, alpha, Palette, BORDER, SIDEBAR, TEXT, TEXT_DIM, TEXT_FAINT};
use crate::widgets;
use egui::{vec2, Align2, Color32, CornerRadius, FontId, Id, Key, Margin, RichText, Sense, Stroke};
use egui_phosphor::regular as ic;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Dashboard,
    Games,
    Boost,
    Processes,
    Memory,
    Network,
    Startup,
    Tweaks,
    Activity,
    Settings,
    About,
}

impl Page {
    pub const ALL: [Page; 11] = [
        Page::Dashboard,
        Page::Games,
        Page::Boost,
        Page::Processes,
        Page::Memory,
        Page::Network,
        Page::Startup,
        Page::Tweaks,
        Page::Activity,
        Page::Settings,
        Page::About,
    ];
    pub fn icon(self) -> &'static str {
        match self {
            Page::Dashboard => ic::GAUGE,
            Page::Games => ic::GAME_CONTROLLER,
            Page::Boost => ic::LIGHTNING,
            Page::Processes => ic::LIST_BULLETS,
            Page::Memory => ic::MEMORY,
            Page::Network => ic::WIFI_HIGH,
            Page::Startup => ic::ROCKET_LAUNCH,
            Page::Tweaks => ic::SLIDERS_HORIZONTAL,
            Page::Activity => ic::CLOCK_COUNTER_CLOCKWISE,
            Page::Settings => ic::GEAR_SIX,
            Page::About => ic::INFO,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Games => "Games",
            Page::Boost => "Boost",
            Page::Processes => "Processes",
            Page::Memory => "Memory",
            Page::Network => "Network",
            Page::Startup => "Startup apps",
            Page::Tweaks => "Tweaks",
            Page::Activity => "Activity",
            Page::Settings => "Settings",
            Page::About => "About",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            Page::Dashboard => "Live view of your system",
            Page::Games => "Your library, boosted in one click",
            Page::Boost => "What a boost does, and what's running now",
            Page::Processes => "Everything running on your machine",
            Page::Memory => "Free up RAM before you play",
            Page::Network => "Latency to the services games use",
            Page::Startup => "Choose what starts when you sign in",
            Page::Tweaks => "System settings for gaming, each one undoable",
            Page::Activity => "Every change Rust Booster made",
            Page::Settings => "Make it yours",
            Page::About => "Rust Booster",
        }
    }
}

#[allow(dead_code)]
pub enum Job {
    Boosted(BoostSession, Report, u64),
    Restored(Report),
    Log(LogKind, String),
    Toast(LogKind, String),
    Games(Vec<Game>),
    Startup(Vec<StartupItem>),
    StartupToggled(String, bool, Result<(), String>),
    TweakStates(Vec<(String, bool)>),
    TweakApplied(String, Result<AppliedTweak, String>),
    TweakUndone(String, Result<(), String>),
    MemCleaned(Result<String, String>, u64),
    Recovered(Report, Vec<boost::ClosedApp>),
    Optimized(Vec<String>, Vec<String>, u64),
}

#[derive(Clone)]
pub enum Confirm {
    StartBoost { game: Option<Game>, to_close: Vec<String> },
    KillProcess { pid: u32, name: String },
    PriorityElevated { pid: u32, name: String, priority: Priority },
    ApplyTweak(String),
    UndoTweak(String),
    CleanMemory,
    FlushDns,
    RemoveGame(String),
    ResetAll,
    ReopenApps(Vec<boost::ClosedApp>),
}

pub struct Toast {
    pub kind: LogKind,
    pub text: String,
    pub born: Instant,
}

pub struct RustBooster {
    pub cfg: Config,
    pub page: Page,
    pub page_changed: Instant,
    pub monitor: Monitor,
    pub snap: Snapshot,
    pub tx: Sender<Job>,
    rx: Receiver<Job>,
    pub session: Option<BoostSession>,
    pub boosting: bool,
    pub restoring: bool,
    pub toasts: Vec<Toast>,
    pub confirm: Option<Confirm>,
    pub net: Arc<Mutex<NetState>>,
    pub startup: Vec<StartupItem>,
    pub startup_loading: bool,
    pub tweak_states: std::collections::HashMap<String, bool>,
    pub tweaks_busy: std::collections::HashSet<String>,
    pub tweaks_loading: bool,
    pub scanning: bool,
    pub mem_busy: bool,
    pub mem_last: Option<String>,
    // page-local UI state
    pub game_search: String,
    pub game_filter: u8,
    pub edit_profile: Option<String>,
    pub proc_search: String,
    pub proc_sort: u8,
    pub new_close_name: String,
    pub log_filter: u8,
    pub style_dirty: bool,
    pub ctx: egui::Context,
    pub ticks_seen: u64,
    pub optimize_open: bool,
    pub optimize_skip: std::collections::HashSet<String>,
    pub optimizing: bool,
    pub new_keep_name: String,
}

impl RustBooster {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = if crate::demo::enabled() {
            let mut c = Config::load_default();
            c.games = crate::demo::games();
            c.log = crate::demo::log();
            c.boosts_run = 37;
            c.memory_freed_mb = 48210;
            c.apps_closed = 112;
            c
        } else {
            Config::load()
        };
        theme::install_fonts(&cc.egui_ctx);
        theme::apply_style(&cc.egui_ctx, cfg.settings.accent, cfg.settings.ui_scale);
        let monitor = Monitor::start(cc.egui_ctx.clone(), cfg.settings.refresh_ms);
        let (tx, rx) = channel();
        let mut app = Self {
            cfg,
            page: Page::Dashboard,
            page_changed: Instant::now(),
            monitor,
            snap: Snapshot::default(),
            tx,
            rx,
            session: None,
            boosting: false,
            restoring: false,
            toasts: Vec::new(),
            confirm: None,
            net: Arc::new(Mutex::new(NetState::default())),
            startup: Vec::new(),
            startup_loading: false,
            tweak_states: Default::default(),
            tweaks_busy: Default::default(),
            tweaks_loading: false,
            scanning: false,
            mem_busy: false,
            mem_last: None,
            game_search: String::new(),
            game_filter: 0,
            edit_profile: None,
            proc_search: String::new(),
            proc_sort: 0,
            new_close_name: String::new(),
            log_filter: 0,
            style_dirty: false,
            ctx: cc.egui_ctx.clone(),
            ticks_seen: 0,
            optimize_open: false,
            optimize_skip: Default::default(),
            optimizing: false,
            new_keep_name: String::new(),
        };
        app.cfg.log(LogKind::Info, format!("Rust Booster {} started on {}.", env!("CARGO_PKG_VERSION"), platform::OS_NAME));
        if crate::demo::enabled() {
            app.startup = crate::demo::startup();
            {
                let mut n = app.net.lock().unwrap();
                n.results = crate::demo::net_results();
                n.finished_at = Some(crate::config::now() - 40);
            }
            if std::env::args().any(|a| a == "--demo-optimize") {
                app.optimize_open = true;
            }
            if std::env::args().any(|a| a == "--demo-boost") {
                let game = app.cfg.games.first().cloned();
                app.session = Some(crate::boost::BoostSession {
                    game,
                    profile: app.cfg.default_profile.clone(),
                    started: crate::config::now() - 754,
                    prev_power: Some("balanced".into()),
                    closed: ["spotify", "onedrive", "dropbox"].iter().map(|n| crate::boost::ClosedApp { name: n.to_string(), exe: None }).collect(),
                    boosted_pids: vec![1200],
                    game_seen: true,
                    missing_ticks: 0,
                    waiting_ticks: 0,
                    priority_warned: false,
                    mem_freed_mb: 1840,
                });
            }
        } else {
            if app.cfg.settings.auto_scan_on_start {
                app.scan_games();
            }
            if let Some(left) = boost::take_leftover() {
                app.restoring = true;
                app.spawn(move || {
                    let closed: Vec<boost::ClosedApp> = left.closed.iter().filter(|c| c.exe.is_some()).cloned().collect();
                    Job::Recovered(boost::recover(left), closed)
                });
            }
        }
        app.refresh_tweaks();
        // `--page=games` opens a page directly (handy for shortcuts and screenshots).
        if let Some(name) = std::env::args().find_map(|a| a.strip_prefix("--page=").map(|s| s.to_lowercase())) {
            if let Some(p) = Page::ALL.iter().find(|p| p.label().to_lowercase().starts_with(&name)) {
                app.go(*p);
            }
        }
        app
    }

    pub fn pal(&self) -> Palette {
        theme::palette(self.cfg.settings.accent)
    }

    pub fn anim(&self) -> bool {
        self.cfg.settings.animations
    }

    pub fn spawn(&self, f: impl FnOnce() -> Job + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    pub fn toast(&mut self, kind: LogKind, text: impl Into<String>) {
        self.toasts.push(Toast { kind, text: text.into(), born: Instant::now() });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn log_toast(&mut self, kind: LogKind, text: impl Into<String>) {
        let t = text.into();
        self.cfg.log(kind.clone(), t.clone());
        self.toast(kind, t);
    }

    pub fn go(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_changed = Instant::now();
            match page {
                Page::Startup if self.startup.is_empty() => self.refresh_startup(),
                Page::Tweaks => self.refresh_tweaks(),
                _ => {}
            }
        }
    }

    // ---- actions ----------------------------------------------------------

    pub fn scan_games(&mut self) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        self.spawn(|| Job::Games(crate::games::scan_all()));
    }

    pub fn refresh_startup(&mut self) {
        self.startup_loading = true;
        self.spawn(|| Job::Startup(platform::list_startup()));
    }

    pub fn refresh_tweaks(&mut self) {
        self.tweaks_loading = true;
        self.spawn(|| {
            Job::TweakStates(crate::tweaks::all().iter().map(|t| (t.id.to_string(), crate::tweaks::is_active(t))).collect())
        });
    }

    /// Entry point for every boost. Asks first when apps would be closed.
    pub fn request_boost(&mut self, game: Option<Game>) {
        if self.session.is_some() || self.boosting {
            self.toast(LogKind::Warning, "A boost is already running. End it first.");
            return;
        }
        let profile = self.cfg.profile_for(game.as_ref().map(|g| g.id.as_str()));
        let to_close = self.running_from_list(&profile.apps_to_close);
        if profile.close_apps && !to_close.is_empty() && self.cfg.settings.confirm_before_closing_apps {
            self.confirm = Some(Confirm::StartBoost { game, to_close });
        } else {
            self.start_boost(game);
        }
    }

    pub fn running_from_list(&self, list: &[String]) -> Vec<String> {
        let wanted: Vec<String> = list.iter().map(|n| boost::norm_name(n)).collect();
        let mut out: Vec<String> = self
            .snap
            .processes
            .iter()
            .filter(|p| wanted.contains(&boost::norm_name(&p.name)) && !boost::is_protected(&p.name))
            .map(|p| p.name.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn start_boost(&mut self, game: Option<Game>) {
        let profile = self.cfg.profile_for(game.as_ref().map(|g| g.id.as_str()));
        if let Some(g) = &game {
            if let Some(gg) = self.cfg.games.iter_mut().find(|x| x.id == g.id) {
                gg.play_count += 1;
                gg.last_played = Some(crate::config::now());
            }
        }
        self.boosting = true;
        let procs = self.snap.processes.clone();
        self.spawn(move || {
            let (s, r, freed) = boost::start(profile, game, procs);
            Job::Boosted(s, r, freed)
        });
    }

    pub fn end_boost(&mut self) {
        if let Some(s) = self.session.take() {
            if let Some(g) = &s.game {
                let mins = ((crate::config::now() - s.started).max(0) / 60) as u64;
                if let Some(gg) = self.cfg.games.iter_mut().find(|x| x.id == g.id) {
                    gg.total_minutes += mins;
                }
            }
            self.restoring = true;
            self.spawn(move || Job::Restored(boost::restore(s)));
        }
    }

    pub fn launch_plain(&mut self, g: &Game) {
        let r = if let Some(exe) = g.exe.as_ref().filter(|e| e.exists()) {
            platform::launch_exe(exe, false).map(|_| ())
        } else if let Some(u) = &g.launch_url {
            platform::open_url(u)
        } else {
            Err("No way to launch this game is known.".into())
        };
        match r {
            Ok(()) => self.log_toast(LogKind::Info, format!("Launched {} without boosting.", g.name)),
            Err(e) => self.log_toast(LogKind::Error, e),
        }
    }

    pub fn clean_memory(&mut self) {
        if self.mem_busy {
            return;
        }
        self.mem_busy = true;
        let before = self.snap.mem_available;
        self.spawn(move || Job::MemCleaned(platform::clean_memory(), before));
    }

    pub fn flush_dns(&mut self) {
        self.spawn(|| match platform::flush_dns() {
            Ok(m) => Job::Toast(LogKind::Change, m),
            Err(e) => Job::Toast(LogKind::Error, e),
        });
    }

    pub fn apply_tweak(&mut self, id: String) {
        let Some(t) = crate::tweaks::all().into_iter().find(|t| t.id == id) else { return };
        self.tweaks_busy.insert(id.clone());
        self.spawn(move || Job::TweakApplied(id, crate::tweaks::apply(&t)));
    }

    pub fn undo_tweak(&mut self, id: String) {
        let Some(t) = crate::tweaks::all().into_iter().find(|t| t.id == id) else { return };
        let Some(applied) = self.cfg.applied_tweaks.iter().find(|a| a.id == id).cloned() else { return };
        self.tweaks_busy.insert(id.clone());
        self.spawn(move || Job::TweakUndone(id, crate::tweaks::undo(&t, &applied)));
    }

    pub fn kill_process(&mut self, pid: u32, name: &str) {
        let mut sys = sysinfo::System::new().expect("system info");
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[sysinfo::Pid::from_u32(pid)]), true);
        let ok = sys.process(sysinfo::Pid::from_u32(pid)).map(|p| p.kill()).unwrap_or(false);
        if ok {
            self.cfg.apps_closed += 1;
            self.log_toast(LogKind::Change, format!("Ended {name} (PID {pid})."));
            self.monitor.force.store(true, std::sync::atomic::Ordering::Relaxed);
        } else {
            self.log_toast(LogKind::Error, format!("Couldn't end {name}. It may need admin rights or has already closed."));
        }
    }

    pub fn set_priority(&mut self, pid: u32, name: &str, p: Priority) {
        match platform::set_priority(pid, p) {
            Ok(()) => self.log_toast(LogKind::Change, format!("Set {name} to {} priority.", p.label())),
            Err(_) if !platform::is_admin() => {
                self.confirm = Some(Confirm::PriorityElevated { pid, name: name.to_string(), priority: p });
            }
            Err(e) => self.log_toast(LogKind::Error, format!("Couldn't change {name}'s priority: {e}")),
        }
    }

    // ---- job handling -------------------------------------------------------

    fn handle_jobs(&mut self) {
        while let Ok(job) = self.rx.try_recv() {
            match job {
                Job::Boosted(s, rep, freed) => {
                    self.boosting = false;
                    let errors = rep.iter().any(|(k, _)| *k == LogKind::Error);
                    let closed = s.closed.len() as u64;
                    for (k, t) in rep {
                        self.cfg.log(k, t);
                    }
                    self.cfg.boosts_run += 1;
                    self.cfg.apps_closed += closed;
                    self.cfg.memory_freed_mb += freed;
                    let name = s.game.as_ref().map(|g| g.name.clone());
                    boost::persist(&s);
                    self.session = Some(s);
                    let msg = match name {
                        Some(n) if !errors => format!("Boost on. Enjoy {n}!"),
                        Some(n) => format!("Boost on, but {n} may not have launched. See Activity."),
                        None => "Boost on. Your system is tuned for gaming.".into(),
                    };
                    self.toast(if errors { LogKind::Warning } else { LogKind::Change }, msg);
                    self.cfg.save();
                }
                Job::Restored(rep) => {
                    self.restoring = false;
                    if !rep.iter().any(|(k, _)| *k == LogKind::Error) {
                        boost::clear_persisted();
                    }
                    for (k, t) in rep {
                        self.cfg.log(k, t);
                    }
                    self.toast(LogKind::Undo, "Boost ended and your settings are restored.");
                    self.cfg.save();
                }
                Job::Recovered(rep, closed) => {
                    self.restoring = false;
                    let ok = !rep.iter().any(|(k, _)| *k == LogKind::Error);
                    for (k, t) in rep {
                        self.cfg.log(k, t);
                    }
                    if ok {
                        self.toast(LogKind::Undo, "Rust Booster closed unexpectedly during a boost last time. Your power mode is back.");
                    } else {
                        self.toast(LogKind::Error, "Rust Booster couldn't fully undo the boost left from last time. See Activity.");
                    }
                    if !closed.is_empty() {
                        self.confirm = Some(Confirm::ReopenApps(closed));
                    }
                    self.cfg.save();
                }
                Job::Optimized(ok, failed, freed) => {
                    self.optimizing = false;
                    self.cfg.apps_closed += ok.len() as u64;
                    self.cfg.memory_freed_mb += freed;
                    if !ok.is_empty() {
                        self.cfg.log(LogKind::Change, format!("Optimize closed {} app(s): {}.", ok.len(), ok.join(", ")));
                    }
                    if !failed.is_empty() {
                        self.cfg.log(LogKind::Warning, format!("Couldn't close: {}. They may need admin rights.", failed.join(", ")));
                    }
                    let msg = if ok.is_empty() {
                        "Optimize couldn't close any apps.".to_string()
                    } else {
                        format!("Optimized: closed {} app(s) and freed about {}.", ok.len(), fmt_mb(freed))
                    };
                    self.toast(if ok.is_empty() { LogKind::Warning } else { LogKind::Change }, msg);
                    self.monitor.force.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.cfg.save();
                }
                Job::Log(k, t) => self.cfg.log(k, t),
                Job::Toast(k, t) => self.log_toast(k, t),
                Job::Games(found) => {
                    self.scanning = false;
                    let mut added = 0;
                    for g in found {
                        if !self.cfg.games.iter().any(|x| x.id == g.id) {
                            self.cfg.games.push(g);
                            added += 1;
                        }
                    }
                    self.cfg.games.sort_by_key(|g| g.name.to_lowercase());
                    if added > 0 {
                        self.log_toast(LogKind::Info, format!("Found {added} new game(s)."));
                        self.cfg.save();
                    }
                }
                Job::Startup(items) => {
                    self.startup_loading = false;
                    self.startup = items;
                }
                Job::StartupToggled(name, enabled, r) => {
                    match r {
                        Ok(()) => self.log_toast(
                            if enabled { LogKind::Undo } else { LogKind::Change },
                            format!("{} {} at startup.", name, if enabled { "will start" } else { "won't start" }),
                        ),
                        Err(e) => self.log_toast(LogKind::Error, format!("Couldn't change {name}: {e}")),
                    }
                    self.refresh_startup();
                }
                Job::TweakStates(v) => {
                    self.tweaks_loading = false;
                    self.tweak_states = v.into_iter().collect();
                }
                Job::TweakApplied(id, r) => {
                    self.tweaks_busy.remove(&id);
                    let name = crate::tweaks::all().into_iter().find(|t| t.id == id).map(|t| t.name).unwrap_or("Tweak");
                    match r {
                        Ok(a) => {
                            self.cfg.applied_tweaks.retain(|x| x.id != id);
                            self.cfg.applied_tweaks.push(a);
                            self.log_toast(LogKind::Change, format!("Applied: {name}."));
                        }
                        Err(e) => self.log_toast(LogKind::Error, format!("{name} failed: {e}")),
                    }
                    self.cfg.save();
                    self.refresh_tweaks();
                }
                Job::TweakUndone(id, r) => {
                    self.tweaks_busy.remove(&id);
                    let name = crate::tweaks::all().into_iter().find(|t| t.id == id).map(|t| t.name).unwrap_or("Tweak");
                    match r {
                        Ok(()) => {
                            self.cfg.applied_tweaks.retain(|x| x.id != id);
                            self.log_toast(LogKind::Undo, format!("Undid: {name}."));
                        }
                        Err(e) => self.log_toast(LogKind::Error, format!("Undo of {name} failed: {e}")),
                    }
                    self.cfg.save();
                    self.refresh_tweaks();
                }
                Job::MemCleaned(r, before) => {
                    self.mem_busy = false;
                    match r {
                        Ok(msg) => {
                            // measure on the next sample
                            let mut sys = sysinfo::System::new().expect("system info");
                            sys.refresh_memory();
                            let freed = sys.available_memory().saturating_sub(before) / (1024 * 1024);
                            self.cfg.memory_freed_mb += freed;
                            let t = format!("{msg} About {freed} MB more is free now.");
                            self.mem_last = Some(t.clone());
                            self.log_toast(LogKind::Change, t);
                            self.monitor.force.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        Err(e) => self.log_toast(LogKind::Error, format!("Memory clean-up failed: {e}")),
                    }
                    self.cfg.save();
                }
            }
        }
    }

    fn tick_boost(&mut self) {
        if crate::demo::enabled() {
            return;
        }
        if self.snap.seq == self.ticks_seen {
            return;
        }
        self.ticks_seen = self.snap.seq;
        let mut rep = Vec::new();
        let before = self.session.as_ref().map(|s| (s.game_seen, s.boosted_pids.len()));
        let ended = match self.session.as_mut() {
            Some(s) => boost::watch(s, &self.snap.processes, &mut rep),
            None => false,
        };
        if let Some(s) = &self.session {
            if before != Some((s.game_seen, s.boosted_pids.len())) {
                boost::persist(s);
            }
        }
        for (k, t) in rep {
            self.cfg.log(k, t);
        }
        if ended {
            let auto = self.session.as_ref().map(|s| s.profile.restore_on_exit).unwrap_or(false);
            let name = self.session.as_ref().and_then(|s| s.game.as_ref().map(|g| g.name.clone())).unwrap_or_default();
            if auto {
                self.cfg.log(LogKind::Info, format!("{name} closed."));
                self.end_boost();
            } else if let Some(s) = self.session.as_mut() {
                s.game = None;
                boost::persist(s);
                self.toast(LogKind::Info, format!("{name} closed. The boost stays on until you end it."));
            }
        }
    }

    // ---- shell UI ---------------------------------------------------------

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
            widgets::logo(ui.painter(), rect.center(), 34.0, pal);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Rust Booster").font(FontId::new(17.0, theme::bold())).color(TEXT));
                ui.label(RichText::new(format!("v{}  ·  {}", env!("CARGO_PKG_VERSION"), platform::OS_NAME)).size(11.0).color(TEXT_FAINT));
            });
        });
        ui.add_space(22.0);
        for (i, page) in Page::ALL.iter().enumerate() {
            if matches!(page, Page::Activity) {
                ui.add_space(10.0);
                ui.label(RichText::new("   MORE").size(10.5).color(TEXT_FAINT));
                ui.add_space(2.0);
            }
            if self.nav_item(ui, *page, i) {
                self.go(*page);
            }
        }
        // boost status at the bottom
        let avail = ui.available_height();
        if avail > 130.0 {
            ui.add_space(avail - 124.0);
        }
        egui::Frame::new()
            .fill(theme::CARD)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(12))
            .outer_margin(Margin::symmetric(8, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let active = self.session.is_some();
                ui.horizontal(|ui| {
                    let t = ui.input(|i| i.time) as f32;
                    let pulse = if active && self.anim() { 0.5 + 0.5 * (t * 3.0).sin() } else { 1.0 };
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                    let col = if active { theme::GOOD } else { TEXT_FAINT };
                    ui.painter().circle_filled(r.center(), 7.0 * pulse, alpha(col, 0.25));
                    ui.painter().circle_filled(r.center(), 4.0, col);
                    ui.label(RichText::new(if active { "Boost active" } else { "Not boosting" }).color(TEXT).size(13.0));
                    if active && self.anim() {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                    }
                });
                ui.add_space(6.0);
                let label = if self.boosting {
                    "Boosting…".to_string()
                } else if self.restoring {
                    "Restoring…".to_string()
                } else if self.session.is_some() {
                    format!("{}  End boost", ic::STOP_CIRCLE)
                } else {
                    format!("{}  Boost now", ic::LIGHTNING)
                };
                let w = ui.available_width();
                if widgets::primary_button(ui, &label, pal, w).clicked() && !self.boosting && !self.restoring {
                    if self.session.is_some() { self.end_boost() } else { self.request_boost(None) }
                }
            });
        ui.add_space(14.0);
    }

    fn nav_item(&mut self, ui: &mut egui::Ui, page: Page, idx: usize) -> bool {
        let pal = self.pal();
        let selected = self.page == page;
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 38.0), Sense::click());
        let rect = rect.shrink2(vec2(8.0, 1.0));
        let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
        let sel = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, 0.2);
        let p = ui.painter();
        if hov > 0.0 || sel > 0.0 {
            p.rect_filled(rect, CornerRadius::same(10), alpha(Color32::WHITE, 0.035 * hov.max(sel)));
        }
        if sel > 0.0 {
            p.rect_filled(rect, CornerRadius::same(10), alpha(pal.a, 0.12 * sel));
            let bar = egui::Rect::from_min_size(rect.left_top() + vec2(0.0, 9.0), vec2(3.0, (rect.height() - 18.0) * sel));
            p.rect_filled(bar, CornerRadius::same(2), pal.a);
        }
        let col = theme::lerp(TEXT_DIM, TEXT, hov.max(sel));
        let icol = theme::lerp(TEXT_DIM, pal.a, sel);
        p.text(rect.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, page.icon(), FontId::proportional(18.0), icol);
        p.text(rect.left_center() + vec2(44.0, 0.0), Align2::LEFT_CENTER, page.label(), FontId::proportional(14.0), col);
        if page == Page::Boost && self.session.is_some() {
            p.circle_filled(rect.right_center() - vec2(14.0, 0.0), 4.0, theme::GOOD);
        }
        if idx < 9 {
            let resp = resp.on_hover_text(format!("Ctrl+{}", idx + 1));
            return resp.clicked();
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(self.page.label()).font(FontId::new(26.0, theme::bold())).color(TEXT));
                ui.label(RichText::new(self.page.subtitle()).color(TEXT_DIM));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.snap.ready {
                    let s = &self.snap;
                    let chip = |ui: &mut egui::Ui, icon: &str, text: String, col: Color32| {
                        egui::Frame::new()
                            .fill(theme::CARD)
                            .stroke(Stroke::new(1.0, BORDER))
                            .corner_radius(CornerRadius::same(255))
                            .inner_margin(Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.label(RichText::new(format!("{icon} {text}")).size(12.5).color(col));
                            });
                    };
                    if let Some(t) = s.cpu_temp {
                        chip(ui, ic::THERMOMETER_SIMPLE, self.fmt_temp(t), theme::load_color(t));
                    }
                    let memp = s.mem_used as f32 / s.mem_total.max(1) as f32 * 100.0;
                    chip(ui, ic::MEMORY, format!("{memp:.0}%"), theme::load_color(memp));
                    chip(ui, ic::CPU, format!("{:.0}%", s.cpu_total), theme::load_color(s.cpu_total));
                }
            });
        });
    }

    pub fn fmt_temp(&self, c: f32) -> String {
        if self.cfg.settings.temperature_fahrenheit { format!("{:.0}°F", c * 9.0 / 5.0 + 32.0) } else { format!("{c:.0}°C") }
    }

    fn toasts_ui(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|t| now.duration_since(t.born).as_secs_f32() < 5.0);
        if self.toasts.is_empty() {
            return;
        }
        let screen = ctx.content_rect();
        let mut y = screen.bottom() - 20.0;
        for (i, t) in self.toasts.iter().enumerate().rev() {
            let age = now.duration_since(t.born).as_secs_f32();
            let fade_in = if self.anim() { (age / 0.25).min(1.0) } else { 1.0 };
            let fade_out = ((5.0 - age) / 0.5).clamp(0.0, 1.0);
            let a = fade_in.min(fade_out);
            let (icon, col) = kind_style(&t.kind);
            let id = Id::unique(("toast", i, t.born));
            let width = 380.0;
            let galley = ctx.fonts_mut(|f| f.layout(t.text.clone(), FontId::proportional(13.5), TEXT, width - 64.0));
            let h = galley.size().y + 28.0;
            let x = screen.right() - width - 20.0 + (1.0 - fade_in) * 40.0;
            let rect = egui::Rect::from_min_size(egui::pos2(x, y - h), vec2(width, h));
            egui::Area::new(id).order(egui::Order::Tooltip).fixed_pos(rect.min).interactable(false).show(ctx, |ui| {
                let p = ui.painter();
                p.rect_filled(rect.translate(vec2(0.0, 6.0)).expand(2.0), CornerRadius::same(14), Color32::from_black_alpha((80.0 * a) as u8));
                p.rect(rect, CornerRadius::same(12), alpha(theme::CARD_HI, a), Stroke::new(1.0, alpha(col, 0.5 * a)), egui::StrokeKind::Inside);
                p.text(rect.left_center() + vec2(22.0, 0.0), Align2::CENTER_CENTER, icon, FontId::proportional(18.0), alpha(col, a));
                p.galley_with_override_text_color(rect.left_top() + vec2(44.0, 14.0), galley, alpha(TEXT, a));
            });
            y -= h + 10.0;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    fn confirm_ui(&mut self, ctx: &egui::Context) {
        let Some(c) = self.confirm.clone() else { return };
        let pal = self.pal();
        let (title, body, ok_label, danger): (String, String, String, bool) = match &c {
            Confirm::StartBoost { game, to_close } => (
                match game {
                    Some(g) => format!("Boost {}?", g.name),
                    None => "Start a boost?".into(),
                },
                format!(
                    "These apps will close while you play. Save anything open in them first:\n\n{}\n\nYou can change this list on the Boost page.",
                    to_close.iter().map(|n| format!("•  {n}")).collect::<Vec<_>>().join("\n")
                ),
                format!("{}  Close them and boost", ic::LIGHTNING),
                false,
            ),
            Confirm::KillProcess { pid, name } => (
                format!("End {name}?"),
                format!("Anything unsaved in {name} (PID {pid}) will be lost. This can't be undone."),
                "End process".into(),
                true,
            ),
            Confirm::PriorityElevated { name, priority, .. } => (
                "Admin rights needed".into(),
                format!("Setting {name} to {} priority needs administrator rights. {}", priority.label(), platform::admin_tool_hint()),
                "Continue".into(),
                false,
            ),
            Confirm::ApplyTweak(id) | Confirm::UndoTweak(id) => {
                let t = crate::tweaks::all().into_iter().find(|t| &t.id == id);
                let name = t.as_ref().map(|t| t.name).unwrap_or("this tweak");
                let undo = matches!(c, Confirm::UndoTweak(_));
                (
                    "Admin rights needed".into(),
                    format!(
                        "{} \"{name}\" changes a system-wide setting, so it needs administrator rights. {}\n\nRust Booster records the old value, so you can undo it later.",
                        if undo { "Undoing" } else { "Applying" },
                        platform::admin_tool_hint()
                    ),
                    "Continue".into(),
                    false,
                )
            }
            Confirm::CleanMemory => (
                "Admin rights needed".into(),
                format!("{} {}", platform::memory_clean_description(), platform::admin_tool_hint()),
                "Continue".into(),
                false,
            ),
            Confirm::FlushDns => (
                "Admin rights needed".into(),
                format!("Flushing the DNS cache on {} needs administrator rights. {}", platform::OS_NAME, platform::admin_tool_hint()),
                "Continue".into(),
                false,
            ),
            Confirm::RemoveGame(id) => {
                let name = self.cfg.games.iter().find(|g| &g.id == id).map(|g| g.name.clone()).unwrap_or_default();
                (format!("Remove {name}?"), "It's only removed from Rust Booster's library. The game itself stays installed.".into(), "Remove".into(), true)
            }
            Confirm::ReopenApps(apps) => (
                "Reopen the apps the boost closed?".into(),
                format!(
                    "Last time, these apps were closed for a boost before Rust Booster closed unexpectedly:\n\n{}",
                    apps.iter().map(|a| format!("•  {}", a.name)).collect::<Vec<_>>().join("\n")
                ),
                format!("{}  Reopen them", ic::ARROW_COUNTER_CLOCKWISE),
                false,
            ),
            Confirm::ResetAll => (
                "Reset Rust Booster?".into(),
                "This clears your library, profiles, settings and activity log. Tweaks that are still applied stay applied, so undo them first if you want them gone.".into(),
                "Reset".into(),
                true,
            ),
        };
        let mut close = false;
        let mut ok = false;
        let frame = egui::Frame::new()
            .fill(theme::CARD)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(24));
        let resp = egui::Modal::new(Id::unique("confirm")).frame(frame).backdrop_color(Color32::from_black_alpha(170)).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(&title).font(FontId::new(20.0, theme::bold())).color(TEXT));
            ui.add_space(8.0);
            ui.label(RichText::new(&body).color(TEXT_DIM));
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = if danger { widgets::danger_button(ui, &ok_label) } else { widgets::primary_button(ui, &ok_label, pal, 120.0) };
                    if r.clicked() {
                        ok = true;
                    }
                    if widgets::ghost_button(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            });
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                ok = true;
            }
        });
        if resp.should_close() {
            close = true;
        }
        if ok {
            self.confirm = None;
            match c {
                Confirm::StartBoost { game, .. } => self.start_boost(game),
                Confirm::KillProcess { pid, name } => self.kill_process(pid, &name),
                Confirm::PriorityElevated { pid, name, priority } => {
                    self.spawn(move || match platform::set_priority_elevated(pid, priority) {
                        Ok(()) => Job::Toast(LogKind::Change, format!("Set {name} to {} priority.", priority.label())),
                        Err(e) => Job::Toast(LogKind::Error, format!("Couldn't change {name}'s priority: {e}")),
                    });
                }
                Confirm::ApplyTweak(id) => self.apply_tweak(id),
                Confirm::UndoTweak(id) => self.undo_tweak(id),
                Confirm::CleanMemory => self.clean_memory(),
                Confirm::FlushDns => self.flush_dns(),
                Confirm::RemoveGame(id) => {
                    self.cfg.games.retain(|g| g.id != id);
                    self.cfg.profiles.remove(&id);
                    self.cfg.save();
                }
                Confirm::ReopenApps(apps) => {
                    let mut n = 0;
                    for a in &apps {
                        if let Some(exe) = &a.exe {
                            if platform::launch_exe(exe, false).is_ok() {
                                n += 1;
                            }
                        }
                    }
                    self.log_toast(LogKind::Undo, format!("Reopened {n} app(s) that the last boost closed."));
                }
                Confirm::ResetAll => {
                    let log_keep = Vec::new();
                    let applied = std::mem::take(&mut self.cfg.applied_tweaks);
                    self.cfg = Config::load_default();
                    self.cfg.applied_tweaks = applied;
                    self.cfg.log = log_keep;
                    self.cfg.log(LogKind::Info, "Reset all settings.");
                    self.cfg.save();
                    self.style_dirty = true;
                }
            }
        } else if close {
            self.confirm = None;
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.confirm.is_some() || self.edit_profile.is_some() || self.optimize_open {
            return;
        }
        let (mut goto, mut boost, mut optimize) = (None, false, false);
        ctx.input(|i| {
            if i.modifiers.command {
                let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
                for (n, k) in keys.iter().enumerate() {
                    if i.key_pressed(*k) {
                        goto = Some(Page::ALL[n]);
                    }
                }
                if i.key_pressed(Key::B) {
                    boost = true;
                }
                if i.key_pressed(Key::O) {
                    optimize = true;
                }
            }
        });
        if let Some(p) = goto {
            self.go(p);
        }
        if optimize {
            self.open_optimize();
        }
        if boost && !self.boosting && !self.restoring {
            if self.session.is_some() { self.end_boost() } else { self.request_boost(None) }
        }
    }
}

pub fn fmt_mb(mb: u64) -> String {
    if mb >= 1024 { format!("{:.1} GB", mb as f64 / 1024.0) } else { format!("{mb} MB") }
}

impl RustBooster {
    pub fn open_optimize(&mut self) {
        if self.optimizing {
            return;
        }
        self.optimize_skip.clear();
        self.optimize_open = true;
    }

    pub fn closable_now(&self) -> Vec<boost::AppGroup> {
        let game = self.session.as_ref().and_then(|s| s.game.as_ref());
        boost::closable_groups(&self.snap.processes, &self.cfg.settings.keep_apps, game)
    }

    fn optimize_ui(&mut self, ctx: &egui::Context) {
        if !self.optimize_open {
            return;
        }
        let pal = self.pal();
        let groups = self.closable_now();
        let chosen: Vec<&boost::AppGroup> = groups.iter().filter(|g| !self.optimize_skip.contains(&boost::norm_name(&g.name))).collect();
        let total: u64 = chosen.iter().map(|g| g.mem).sum();
        let mut go = false;
        let mut close = false;
        let mut keep_add: Option<String> = None;
        let frame = egui::Frame::new().fill(theme::CARD).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(18)).inner_margin(Margin::same(24));
        let resp = egui::Modal::new(Id::unique("optimize")).frame(frame).backdrop_color(Color32::from_black_alpha(170)).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(ic::BROOM).size(26.0).color(pal.a));
                ui.vertical(|ui| {
                    ui.label(RichText::new("Optimize").font(FontId::new(20.0, theme::bold())).color(TEXT));
                    ui.label(RichText::new("Close background apps to free memory. System processes and apps on your keep list are never touched.").color(TEXT_DIM).size(13.0));
                });
            });
            ui.add_space(10.0);
            if groups.is_empty() {
                widgets::empty_state(ui, ic::CHECK_CIRCLE, "Nothing to close", "Only system processes and apps you keep are running.");
            } else {
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for g in &groups {
                        let key = boost::norm_name(&g.name);
                        let mut on = !self.optimize_skip.contains(&key);
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut on, "").changed() {
                                if on { self.optimize_skip.remove(&key); } else { self.optimize_skip.insert(key.clone()); }
                            }
                            let heavy = g.mem > 500 * 1024 * 1024;
                            ui.label(RichText::new(&g.name).color(if on { theme::BAD } else { TEXT_DIM }));
                            if g.pids.len() > 1 {
                                ui.label(RichText::new(format!("×{}", g.pids.len())).size(11.5).color(TEXT_FAINT));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button(format!("{} Keep", ic::PUSH_PIN)).on_hover_text("Never close this app").clicked() {
                                    keep_add = Some(key.clone());
                                }
                                ui.label(RichText::new(crate::monitor::fmt_bytes(g.mem)).color(if heavy { theme::BAD } else { TEXT_DIM }));
                            });
                        });
                    }
                });
                ui.add_space(6.0);
                widgets::faint(ui, "Unsaved work in these apps will be lost. Untick anything you're using.");
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !chosen.is_empty() {
                        let label = format!("{}  Close {} app{} · free ~{}", ic::BROOM, chosen.len(), if chosen.len() == 1 { "" } else { "s" }, crate::monitor::fmt_bytes(total));
                        if widgets::primary_button(ui, &label, pal, 200.0).clicked() {
                            go = true;
                        }
                    }
                    if widgets::ghost_button(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            });
        });
        if let Some(k) = keep_add {
            if !self.cfg.settings.keep_apps.contains(&k) {
                self.cfg.settings.keep_apps.push(k.clone());
                self.cfg.save();
                self.toast(LogKind::Info, format!("{k} is on your keep list now."));
            }
        }
        if go {
            let selected: Vec<boost::AppGroup> = chosen.into_iter().cloned().collect();
            self.optimize_open = false;
            self.optimizing = true;
            self.spawn(move || {
                let (ok, failed, freed) = boost::optimize(selected);
                Job::Optimized(ok, failed, freed)
            });
        } else if close || resp.should_close() {
            self.optimize_open = false;
        }
    }
}

pub fn kind_style(k: &LogKind) -> (&'static str, Color32) {
    match k {
        LogKind::Info => (ic::INFO, theme::INFO),
        LogKind::Change => (ic::CHECK_CIRCLE, theme::GOOD),
        LogKind::Undo => (ic::ARROW_COUNTER_CLOCKWISE, Color32::from_rgb(167, 139, 250)),
        LogKind::Warning => (ic::WARNING, theme::WARN),
        LogKind::Error => (ic::X_CIRCLE, theme::BAD),
    }
}

impl Config {
    pub fn load_default() -> Self {
        let mut c = Config::default();
        c.default_profile.apps_to_close = boost::default_close_list();
        c
    }
}

impl eframe::App for RustBooster {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.style_dirty {
            self.style_dirty = false;
            theme::apply_style(&ctx, self.cfg.settings.accent, self.cfg.settings.ui_scale);
            self.monitor.interval_ms.store(self.cfg.settings.refresh_ms, std::sync::atomic::Ordering::Relaxed);
        }
        if let Ok(s) = self.monitor.data.read() {
            self.snap = s.clone();
        }
        self.handle_jobs();
        self.tick_boost();
        self.shortcuts(&ctx);

        egui::Panel::left("sidebar")
            .exact_size(232.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(SIDEBAR).stroke(Stroke::new(1.0, BORDER)))
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin { left: 30, right: 26, top: 24, bottom: 0 }))
            .show(ui, |ui| {
                self.header(ui);
                ui.add_space(18.0);
                let t = self.page_changed.elapsed().as_secs_f32();
                let k = if self.anim() { (t / 0.28).min(1.0) } else { 1.0 };
                let ease = 1.0 - (1.0 - k).powi(3);
                if k < 1.0 {
                    ui.ctx().request_repaint();
                }
                egui::ScrollArea::vertical().id_salt(("page", self.page as u8)).auto_shrink([false, false]).show(ui, |ui| {
                    ui.multiply_opacity(ease);
                    ui.add_space((1.0 - ease) * 18.0);
                    match self.page {
                        Page::Dashboard => self.page_dashboard(ui),
                        Page::Games => self.page_games(ui),
                        Page::Boost => self.page_boost(ui),
                        Page::Processes => self.page_processes(ui),
                        Page::Memory => self.page_memory(ui),
                        Page::Network => self.page_network(ui),
                        Page::Startup => self.page_startup(ui),
                        Page::Tweaks => self.page_tweaks(ui),
                        Page::Activity => self.page_activity(ui),
                        Page::Settings => self.page_settings(ui),
                        Page::About => self.page_about(ui),
                    }
                    ui.add_space(30.0);
                });
            });

        self.profile_editor(&ctx);
        self.optimize_ui(&ctx);
        self.confirm_ui(&ctx);
        self.toasts_ui(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if crate::demo::enabled() {
            return;
        }
        if let Some(s) = self.session.take() {
            let rep = boost::restore(s);
            if !rep.iter().any(|(k, _)| *k == LogKind::Error) {
                boost::clear_persisted();
            }
            for (k, t) in rep {
                self.cfg.log(k, t);
            }
        }
        self.cfg.save();
    }
}
