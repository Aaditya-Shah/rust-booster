//! The app shell: header, bottom tabs, toasts and game-mode state.

use crate::config::Config;
use crate::monitor::Monitor;
use crate::netcheck::NetState;
use crate::platform::{self, AppEntry};
use crate::theme::{self, alpha, Palette, BORDER, SIDEBAR, TEXT, TEXT_DIM, TEXT_FAINT};
use crate::widgets;
use egui::{vec2, Align2, CornerRadius, FontId, Margin, RichText, Sense, Stroke};
use egui_phosphor::regular as ic;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Games,
    Boost,
    Network,
    More,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Home, Tab::Games, Tab::Boost, Tab::Network, Tab::More];
    fn icon(self) -> &'static str {
        match self {
            Tab::Home => ic::GAUGE,
            Tab::Games => ic::GAME_CONTROLLER,
            Tab::Boost => ic::LIGHTNING,
            Tab::Network => ic::WIFI_HIGH,
            Tab::More => ic::DOTS_THREE_CIRCLE,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Tab::Home => "Home",
            Tab::Games => "Games",
            Tab::Boost => "Game mode",
            Tab::Network => "Network",
            Tab::More => "More",
        }
    }
    fn from_name(s: &str) -> Option<Tab> {
        Some(match s.to_lowercase().as_str() {
            "home" | "dashboard" => Tab::Home,
            "games" => Tab::Games,
            "boost" | "gamemode" | "game-mode" => Tab::Boost,
            "network" => Tab::Network,
            "more" | "about" | "settings" => Tab::More,
            _ => return None,
        })
    }
}

pub struct Session {
    pub game: Option<AppEntry>,
    pub started: Instant,
    /// Do Not Disturb state before game mode, so it can be put back.
    pub prev_dnd: Option<bool>,
    pub dnd_set: bool,
    pub break_minutes: u32,
    pub reminded: bool,
}

pub struct MobileApp {
    pub cfg: Config,
    pub tab: Tab,
    pub mon: Monitor,
    pub net: Arc<Mutex<NetState>>,
    pub apps: Vec<AppEntry>,
    pub apps_loaded: bool,
    pub expanded: Option<String>,
    pub session: Option<Session>,
    pub ios_kind: usize,
    toast: Option<(String, Instant)>,
    style_dirty: bool,
    tab_changed: Instant,
    pub dnd_access: Option<bool>,
    dnd_checked: Option<Instant>,
    screen_on_applied: Option<bool>,
}

impl MobileApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let cfg = Config::load();
        let tab = platform::start_page().and_then(|p| Tab::from_name(&p)).unwrap_or(Tab::Home);
        let mut app = MobileApp {
            cfg,
            tab,
            mon: Monitor::new(),
            net: Arc::new(Mutex::new(NetState::default())),
            apps: Vec::new(),
            apps_loaded: false,
            expanded: None,
            session: None,
            ios_kind: 0,
            toast: None,
            style_dirty: true,
            tab_changed: Instant::now(),
            dnd_access: None,
            dnd_checked: None,
            screen_on_applied: None,
        };
        if platform::demo() {
            app.expanded = Some("com.example.skyforge".into());
            if tab == Tab::Boost {
                app.session = Some(Session {
                    game: platform::demo_apps().into_iter().nth(1),
                    started: Instant::now() - std::time::Duration::from_secs(23 * 60 + 14),
                    prev_dnd: Some(false),
                    dnd_set: platform::CAN_DND,
                    break_minutes: 45,
                    reminded: false,
                });
            }
            if tab == Tab::Network {
                // Made-up results so screenshots never show a real connection.
                let ms = [[18.0, 21.0, 19.0], [24.0, 22.0, 27.0], [31.0, 29.0, 33.0], [46.0, 52.0, 44.0], [58.0, 61.0, 57.0], [39.0, 41.0, 38.0]];
                let mut n = app.net.lock().unwrap();
                n.results = crate::netcheck::TARGETS
                    .iter()
                    .zip(ms)
                    .map(|((name, host), m)| crate::netcheck::TargetResult { name, host, samples: (0..crate::netcheck::SAMPLES).map(|i| Some(m[i % 3])).collect() })
                    .collect();
            }
        }
        app
    }

    pub fn pal(&self) -> Palette {
        theme::palette(self.cfg.accent)
    }
    pub fn anim(&self) -> bool {
        self.cfg.animations
    }
    pub fn toast(&mut self, t: impl Into<String>) {
        self.toast = Some((t.into(), Instant::now()));
    }
    pub fn restyle(&mut self) {
        self.style_dirty = true;
    }
    pub fn save(&self) {
        self.cfg.save();
    }

    pub fn load_apps(&mut self) {
        if !self.apps_loaded {
            self.apps = platform::installed_apps();
            self.apps_loaded = true;
        }
    }

    /// Do Not Disturb access, checked at most every few seconds (it changes in Settings).
    pub fn refresh_dnd(&mut self) {
        if platform::demo() {
            self.dnd_access = Some(true);
            return;
        }
        if !platform::CAN_DND {
            return;
        }
        let due = self.dnd_checked.map(|t| t.elapsed().as_secs() >= 3).unwrap_or(true);
        if due {
            self.dnd_checked = Some(Instant::now());
            self.dnd_access = platform::dnd_access();
        }
    }

    pub fn start_session(&mut self, game: Option<AppEntry>) {
        let key = game.as_ref().map(|g| g.package.clone());
        let prof = key.as_deref().map(|k| self.cfg.profile(k)).unwrap_or_else(|| self.cfg.default_profile.clone());
        let want_dnd = if game.is_some() { prof.dnd } else { self.cfg.dnd_in_game_mode };
        let mut s = Session { game: game.clone(), started: Instant::now(), prev_dnd: None, dnd_set: false, break_minutes: prof.break_minutes, reminded: false };
        let mut notes = Vec::new();
        if want_dnd && platform::CAN_DND && !platform::demo() {
            s.prev_dnd = platform::dnd_on();
            match platform::set_dnd(true) {
                Ok(()) => {
                    s.dnd_set = true;
                    notes.push("Do Not Disturb on");
                }
                Err(_) => notes.push("Do Not Disturb needs your OK in Game mode"),
            }
        }
        self.session = Some(s);
        if let Some(g) = game {
            if !platform::demo() {
                if let Err(e) = platform::launch(&g.package) {
                    self.toast(e);
                    return;
                }
            }
            let extra = if notes.is_empty() { String::new() } else { format!(" · {}", notes.join(", ")) };
            self.toast(format!("Starting {}{extra}", g.label));
        } else {
            let extra = if notes.is_empty() { String::new() } else { format!(" · {}", notes.join(", ")) };
            self.toast(format!("Game mode on{extra}"));
        }
    }

    pub fn end_session(&mut self) {
        if let Some(s) = self.session.take() {
            if s.dnd_set && s.prev_dnd != Some(true) {
                let _ = platform::set_dnd(false);
            }
            let mins = s.started.elapsed().as_secs() / 60;
            if let Some(g) = &s.game {
                *self.cfg.play_minutes.entry(g.package.clone()).or_default() += mins;
                self.save();
            }
            self.toast(if s.dnd_set { format!("Game mode off after {mins} min · Do Not Disturb put back") } else { format!("Game mode off after {mins} min") });
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
            widgets::logo(ui.painter(), rect.center(), 30.0, pal);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let title = match self.tab {
                    Tab::Home => "Rust Booster",
                    t => t.label(),
                };
                ui.label(RichText::new(title).font(FontId::new(21.0, theme::bold())).color(TEXT));
                ui.label(RichText::new(match self.tab {
                    Tab::Home => "Your phone at a glance",
                    Tab::Games => "Start games with your settings",
                    Tab::Boost => "Fewer interruptions while you play",
                    Tab::Network => "How fast game servers answer",
                    Tab::More => "Storage, look and about",
                }).size(12.0).color(TEXT_DIM));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.session.is_some() {
                    widgets::badge(ui, &format!("{} Game mode", ic::LIGHTNING), pal.a);
                }
            });
        });
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let w = ui.available_width() / Tab::ALL.len() as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for t in Tab::ALL {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 58.0), Sense::click());
                let on = self.tab == t;
                let k = ui.ctx().animate_bool_with_time(resp.id, on, 0.18);
                let col = theme::lerp(TEXT_FAINT, pal.a, k);
                let p = ui.painter();
                if k > 0.01 {
                    let pill = egui::Rect::from_center_size(rect.center() - vec2(0.0, 9.0), vec2(52.0, 28.0));
                    p.rect_filled(pill, CornerRadius::same(14), alpha(pal.a, 0.16 * k));
                }
                p.text(rect.center() - vec2(0.0, 9.0), Align2::CENTER_CENTER, t.icon(), FontId::proportional(21.0), col);
                p.text(rect.center() + vec2(0.0, 15.0), Align2::CENTER_CENTER, t.label(), FontId::new(11.0, if on { theme::bold() } else { egui::FontFamily::Proportional }), if on { TEXT } else { TEXT_DIM });
                if resp.clicked() && !on {
                    self.tab = t;
                    self.tab_changed = Instant::now();
                }
            }
        });
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = self.toast.clone() else { return };
        let age = at.elapsed().as_secs_f32();
        if age > 3.5 {
            self.toast = None;
            return;
        }
        let a = (age / 0.2).min(1.0).min((3.5 - age) / 0.3);
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -86.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(a);
                egui::Frame::new()
                    .fill(theme::CARD_HI)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(320.0);
                        ui.label(RichText::new(text).color(TEXT));
                    });
            });
        ctx.request_repaint();
    }

    fn tick_session(&mut self) {
        let Some(s) = &mut self.session else { return };
        if s.break_minutes > 0 && !s.reminded && s.started.elapsed().as_secs() >= s.break_minutes as u64 * 60 {
            s.reminded = true;
            let m = s.break_minutes;
            self.toast(format!("You've played for {m} minutes. Time for a short break?"));
        }
    }
}

impl eframe::App for MobileApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.style_dirty {
            self.style_dirty = false;
            theme::apply_style(&ctx, self.cfg.accent, 1.0);
            ctx.all_styles_mut(|s| {
                s.spacing.interact_size.y = 36.0;
                s.spacing.button_padding = vec2(16.0, 9.0);
            });
        }
        self.mon.tick(&ctx);
        self.tick_session();
        let want_on = self.cfg.keep_screen_on && self.session.is_some();
        if self.screen_on_applied != Some(want_on) {
            self.screen_on_applied = Some(want_on);
            platform::keep_screen_on(want_on);
        }

        // Keep clear of the notch, Dynamic Island and home indicator (iOS reports these).
        let ins = ctx.input(|i| i.safe_area_insets()).0;
        let m = |base: f32, extra: f32| (base + extra.max(0.0)).min(127.0) as i8;
        egui::Panel::bottom("tabs")
            .resizable(false)
            .frame(egui::Frame::new().fill(SIDEBAR).stroke(Stroke::new(1.0, BORDER)).inner_margin(Margin { left: m(4.0, ins.left), right: m(4.0, ins.right), top: 4, bottom: m(if cfg!(target_os = "android") { 18.0 } else { 6.0 }, ins.bottom * 0.6) }))
            .show(ui, |ui| self.tab_bar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin { left: m(16.0, ins.left), right: m(16.0, ins.right), top: m(14.0, ins.top), bottom: 0 }))
            .show(ui, |ui| {
                self.header(ui);
                ui.add_space(12.0);
                let t = self.tab_changed.elapsed().as_secs_f32();
                let k = if self.anim() { (t / 0.25).min(1.0) } else { 1.0 };
                let ease = 1.0 - (1.0 - k).powi(3);
                if k < 1.0 {
                    ui.ctx().request_repaint();
                }
                egui::ScrollArea::vertical().id_salt(("tab", self.tab as u8)).auto_shrink([false, false]).show(ui, |ui| {
                    ui.multiply_opacity(ease);
                    ui.add_space((1.0 - ease) * 14.0);
                    match self.tab {
                        Tab::Home => self.page_home(ui),
                        Tab::Games => self.page_games(ui),
                        Tab::Boost => self.page_boost(ui),
                        Tab::Network => self.page_network(ui),
                        Tab::More => self.page_more(ui),
                    }
                    ui.add_space(24.0);
                });
            });
        self.toast_ui(&ctx);
    }
}
