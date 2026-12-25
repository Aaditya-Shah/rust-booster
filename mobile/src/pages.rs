//! The five tabs.

use crate::app::{MobileApp, Tab};
use crate::config::Accent;
use crate::monitor::{fmt_bytes, thermal_label};
use crate::platform::{self, SettingsPage};
use crate::theme::{self, alpha, BAD, GOOD, INFO, TEXT, TEXT_DIM, TEXT_FAINT, WARN};
use crate::{netcheck, widgets};
use egui::{vec2, CornerRadius, FontId, RichText, Sense, Ui};
use egui_phosphor::regular as ic;

fn full(ui: &mut Ui) {
    ui.set_width(ui.available_width());
}

fn gap(ui: &mut Ui) {
    ui.add_space(12.0);
}

/// One line in a "works / needs your OK / not possible" list.
fn support_row(ui: &mut Ui, ok: Option<bool>, title: &str, desc: &str) {
    let (icon, col, tag) = match ok {
        Some(true) => (ic::CHECK_CIRCLE, GOOD, "Works"),
        None => (ic::HAND_TAP, WARN, "Needs your OK"),
        Some(false) => (ic::PROHIBIT, TEXT_FAINT, "Not possible"),
    };
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(icon).size(18.0).color(col));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(title).color(TEXT));
                widgets::badge(ui, tag, col);
            });
            ui.label(RichText::new(desc).size(12.0).color(TEXT_DIM));
        });
    });
    ui.add_space(6.0);
}

impl MobileApp {
    // ---------------------------------------------------------------- Home
    pub fn page_home(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let s = self.mon.snap.clone();
        let anim = self.anim();

        theme::card(ui, |ui| {
            full(ui);
            let w = ui.available_width();
            let size = ((w - 16.0) / 3.0).min(118.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (cpu_title, cpu_v, cpu_sub) = match (s.cpu.usage, s.cpu.speed_pct) {
                    (Some(u), _) => ("CPU", Some(u), "load".to_string()),
                    (None, Some(p)) => ("CPU speed", Some(p), s.cpu.cur_mhz.map(|m| format!("{m} MHz")).unwrap_or_default()),
                    _ => ("CPU", None, "hidden".to_string()),
                };
                let txt = cpu_v.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into());
                widgets::ring_gauge(ui, "cpu", cpu_v, cpu_title, &txt, &cpu_sub, pal, size, anim);
                let m = s.mem_pct();
                let mt = m.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into());
                let ms = if s.mem_total > 0 { fmt_bytes(s.mem_total - s.mem_avail) } else { String::new() };
                widgets::ring_gauge(ui, "mem", m, "Memory", &mt, &ms, theme::palette(Accent::Cyan), size, anim);
                let b = s.battery.level;
                let bt = b.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into());
                let bs = match s.battery.charging {
                    Some(true) => "charging",
                    Some(false) => "on battery",
                    None => "",
                };
                widgets::ring_gauge(ui, "bat", b, "Battery", &bt, bs, theme::palette(Accent::Lime), size, anim);
            });
        });
        gap(ui);

        // Four small stat cards in a 2 x 2 grid.
        let half = (ui.available_width() - 10.0) / 2.0;
        let temp = s.battery.temp_c.map(|t| format!("{t:.1} °C")).unwrap_or_else(|| "—".into());
        let temp_col = s.battery.temp_c.map(|t| if t < 38.0 { GOOD } else if t < 43.0 { WARN } else { BAD }).unwrap_or(TEXT_FAINT);
        let (heat, heat_col) = s.thermal.map(thermal_label).unwrap_or(("Not shared", TEXT_FAINT));
        let storage = s.storage.map(|(_, f)| fmt_bytes(f)).unwrap_or_else(|| "—".into());
        let cores = if s.cpu.cores > 0 { format!("{} cores", s.cpu.cores) } else { "—".into() };
        let cores_sub = s.cpu.max_mhz.map(|m| format!("up to {:.1} GHz", m as f32 / 1000.0)).unwrap_or_else(|| "processor".into());
        let tiles = [
            (ic::THERMOMETER, temp, "Battery temp".to_string(), temp_col),
            (ic::FIRE, heat.to_string(), "Heat level".to_string(), heat_col),
            (ic::HARD_DRIVES, storage, "Storage free".to_string(), INFO),
            (ic::CPU, cores, cores_sub, pal.a),
        ];
        for row in tiles.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (icon, v, c, col) in row {
                    ui.allocate_ui(vec2(half, 70.0), |ui| {
                        theme::card_frame().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                            ui.set_width(half - 26.0);
                            widgets::stat(ui, icon, v, c, *col);
                        });
                    });
                }
            });
            ui.add_space(10.0);
        }

        theme::card(ui, |ui| {
            full(ui);
            ui.horizontal(|ui| {
                widgets::section_title(ui, if s.cpu.usage.is_some() { "CPU load" } else { "CPU speed" });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    widgets::faint(ui, "last 90 s");
                });
            });
            if self.mon.cpu_hist.len() < 2 && s.cpu.load_pct().is_none() {
                widgets::muted(ui, "This phone doesn't share CPU numbers with apps.");
            } else {
                widgets::area_chart(ui, &self.mon.cpu_hist, Some(100.0), pal.a, 90.0);
            }
            ui.add_space(8.0);
            widgets::section_title(ui, "Memory in use");
            widgets::area_chart(ui, &self.mon.mem_hist, Some(100.0), theme::palette(Accent::Cyan).a, 90.0);
        });
        gap(ui);

        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "Ready to play?");
            widgets::muted(ui, "Game mode turns on Do Not Disturb and keeps track of your play time.");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if self.session.is_some() {
                    if widgets::primary_button(ui, &format!("{}  Open game mode", ic::LIGHTNING), pal, 0.0).clicked() {
                        self.tab = Tab::Boost;
                    }
                } else if widgets::primary_button(ui, &format!("{}  Start game mode", ic::LIGHTNING), pal, 0.0).clicked() {
                    self.start_session(None);
                }
                if widgets::ghost_button(ui, &format!("{}  Test latency", ic::WIFI_HIGH)).clicked() {
                    self.tab = Tab::Network;
                    netcheck::start(self.net.clone(), ui.ctx().clone());
                }
            });
        });
    }

    // ---------------------------------------------------------------- Games
    pub fn page_games(&mut self, ui: &mut Ui) {
        if !platform::CAN_LIST_APPS && !platform::demo() {
            return self.page_games_ios(ui);
        }
        self.load_apps();
        self.refresh_dnd();
        let pal = self.pal();
        let show_all = self.cfg.show_all_apps;
        let list: Vec<_> = self.apps.iter().filter(|a| show_all || a.is_game).cloned().collect();
        let games = self.apps.iter().filter(|a| a.is_game).count();

        theme::card(ui, |ui| {
            full(ui);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new(format!("{games} games found")).font(FontId::new(17.0, theme::bold())).color(TEXT));
                    widgets::faint(ui, "Tap a game for its settings");
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::switch(ui, &mut self.cfg.show_all_apps, pal).changed() {
                        self.save();
                    }
                    widgets::muted(ui, "All apps");
                });
            });
        });
        gap(ui);

        if list.is_empty() {
            theme::card(ui, |ui| {
                full(ui);
                widgets::empty_state(ui, ic::GAME_CONTROLLER, "No games found", "Some games don't tell Android they are games. Turn on All apps to pick them.");
            });
            return;
        }

        let mut launch = None;
        for a in &list {
            let open = self.expanded.as_deref() == Some(a.package.as_str());
            let mut prof = self.cfg.profile(&a.package);
            let before = prof.clone();
            let played = self.cfg.play_minutes.get(&a.package).copied().unwrap_or(0);
            let resp = theme::card_frame().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                full(ui);
                let head = ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                    widgets::game_art(ui.painter(), rect, &a.label, 0.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.set_width((ui.available_width() - 86.0).max(80.0));
                        ui.add(egui::Label::new(RichText::new(&a.label).font(FontId::new(15.5, theme::bold())).color(TEXT)).truncate());
                        let sub = if played > 0 { format!("Played {}h {:02}m", played / 60, played % 60) } else if a.is_game { "Game".into() } else { "App".into() };
                        widgets::faint(ui, sub);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::primary_button(ui, &format!("{} Play", ic::PLAY), pal, 78.0).clicked() {
                            launch = Some(a.clone());
                        }
                    });
                });
                if open {
                    ui.add_space(6.0);
                    ui.separator();
                    let dnd_note = match self.dnd_access {
                        Some(true) => "Silences calls and notifications, then puts them back when you end game mode.",
                        _ => "Needs your OK once: Game mode tab, Allow access.",
                    };
                    widgets::toggle_row(ui, &mut prof.dnd, "Do Not Disturb while playing", dnd_note, pal);
                    widgets::toggle_row(ui, &mut prof.game_mode, "Count play time", "Shows how long you've played in Game mode.", pal);
                    ui.label(RichText::new("Break reminder").color(TEXT));
                    ui.horizontal(|ui| {
                        for m in [0u32, 30, 60, 90] {
                            let label = if m == 0 { "Off".to_string() } else { format!("{m} min") };
                            if ui.selectable_label(prof.break_minutes == m, label).clicked() {
                                prof.break_minutes = m;
                            }
                        }
                    });
                    widgets::faint(ui, "The reminder shows when you come back to Rust Booster.");
                }
                head.response
            });
            if resp.inner.interact(Sense::click()).clicked() {
                self.expanded = if open { None } else { Some(a.package.clone()) };
            }
            if prof != before {
                self.cfg.profiles.insert(a.package.clone(), prof);
                self.save();
            }
            ui.add_space(8.0);
        }
        if let Some(g) = launch {
            if self.session.is_some() {
                self.end_session();
            }
            self.start_session(Some(g));
        }
    }

    fn page_games_ios(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "Games on iPhone");
            widgets::muted(
                ui,
                "iOS keeps every app sealed off, so Rust Booster can't see or open your games. Pick the kind of game you play and follow its checklist before you start.",
            );
        });
        gap(ui);
        const KINDS: [(&str, &str, &[&str]); 4] = [
            ("Shooter or battle royale", ic::CROSSHAIR, &["Turn on a Focus (Gaming) in Control Center", "Use Wi-Fi rather than mobile data, and test latency here first", "Turn off Low Power Mode, it slows the processor", "Close video calls and downloads in the background"]),
            ("Racing or sports", ic::FLAG_CHECKERED, &["Turn on a Focus (Gaming)", "Lock screen rotation so the view doesn't flip", "Turn off Low Power Mode"]),
            ("Strategy or MOBA", ic::SWORD, &["Turn on a Focus (Gaming)", "Test latency here first, pick the steadiest network", "Keep the phone cool: take the case off for long games"]),
            ("Puzzle or casual", ic::PUZZLE_PIECE, &["Low Power Mode is fine and saves battery", "Turn down brightness for longer play"]),
        ];
        ui.horizontal_wrapped(|ui| {
            for (i, (name, icon, _)) in KINDS.iter().enumerate() {
                if ui.selectable_label(self.ios_kind == i, format!("{icon}  {name}")).clicked() {
                    self.ios_kind = i;
                }
            }
        });
        gap(ui);
        let (name, _, steps) = KINDS[self.ios_kind.min(KINDS.len() - 1)];
        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, &format!("Before you play: {name}"));
            ui.add_space(4.0);
            for (i, st) in steps.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    widgets::badge(ui, &format!("{}", i + 1), pal.a);
                    ui.label(RichText::new(*st).color(TEXT));
                });
            }
            ui.add_space(8.0);
            if self.session.is_none() {
                if widgets::primary_button(ui, &format!("{}  Start game mode", ic::LIGHTNING), pal, 0.0).clicked() {
                    self.start_session(None);
                }
            } else if widgets::ghost_button(ui, "Open game mode").clicked() {
                self.tab = Tab::Boost;
            }
        });
    }

    // ---------------------------------------------------------------- Game mode
    pub fn page_boost(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        self.refresh_dnd();
        let active = self.session.is_some();
        theme::card(ui, |ui| {
            full(ui);
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::hover());
                let t = ui.input(|i| i.time) as f32;
                if active && self.anim() {
                    for o in [0.0, 0.5] {
                        let k = (t * 0.8 + o).fract();
                        ui.painter().circle_stroke(rect.center(), 36.0 + k * 24.0, egui::Stroke::new(2.0, alpha(pal.a, (1.0 - k) * 0.8)));
                    }
                    ui.ctx().request_repaint();
                }
                let p = if active { pal } else { theme::Palette { a: TEXT_FAINT, b: TEXT_DIM } };
                widgets::logo(ui.painter(), rect.center(), 64.0, p);
                if let Some(s) = &self.session {
                    let secs = s.started.elapsed().as_secs();
                    let what = s.game.as_ref().map(|g| g.label.clone()).unwrap_or_else(|| "Game mode".into());
                    ui.label(RichText::new(format!("Playing · {what}")).font(FontId::new(19.0, theme::bold())).color(TEXT));
                    ui.label(RichText::new(format!("{}h {:02}m {:02}s", secs / 3600, secs / 60 % 60, secs % 60)).font(FontId::new(30.0, theme::bold())).color(pal.a));
                    ui.horizontal_wrapped(|ui| {
                        if s.dnd_set {
                            widgets::badge(ui, "Do Not Disturb on", GOOD);
                        }
                        if self.cfg.keep_screen_on {
                            widgets::badge(ui, "Screen stays on here", INFO);
                        }
                        if s.break_minutes > 0 {
                            widgets::badge(ui, &format!("Break at {}m", s.break_minutes), WARN);
                        }
                    });
                    ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
                } else {
                    ui.label(RichText::new("Game mode is off").font(FontId::new(19.0, theme::bold())).color(TEXT));
                    widgets::muted(ui, "Start it here, or press Play on a game.");
                }
                ui.add_space(10.0);
                if active {
                    if widgets::danger_button(ui, &format!("{}  End game mode", ic::STOP_CIRCLE)).clicked() {
                        self.end_session();
                    }
                } else if widgets::primary_button(ui, &format!("{}  Start game mode", ic::LIGHTNING), pal, 220.0).clicked() {
                    self.start_session(None);
                }
            });
        });
        gap(ui);

        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "Settings");
            ui.add_space(4.0);
            if platform::CAN_DND || platform::demo() {
                let note = match self.dnd_access {
                    Some(true) => "Allowed. Alarms and starred contacts still come through.",
                    _ => "Android asks you once to allow this.",
                };
                if widgets::toggle_row(ui, &mut self.cfg.dnd_in_game_mode, "Do Not Disturb in game mode", note, pal) {
                    self.save();
                }
                if self.dnd_access != Some(true) {
                    if widgets::ghost_button(ui, &format!("{}  Allow access", ic::SHIELD_CHECK)).clicked() {
                        if let Err(e) = platform::open_settings(SettingsPage::DndAccess) {
                            self.toast(e);
                        }
                    }
                    widgets::faint(ui, "Find Rust Booster in the list, turn it on, then come back.");
                }
                ui.add_space(6.0);
            }
            if widgets::toggle_row(ui, &mut self.cfg.keep_screen_on, "Keep the screen on in Rust Booster", "Handy for watching the monitor while charging. It doesn't affect other apps.", pal) {
                self.save();
            }
        });
        gap(ui);

        let android = platform::CAN_DND;
        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "What a phone booster can and can't do");
            ui.add_space(6.0);
            if android || platform::demo() {
                support_row(ui, Some(true), "Open games with your settings", "Your games are listed and start from the Games tab.");
                support_row(ui, self.dnd_access.filter(|a| *a), "Do Not Disturb while you play", "Turns on when game mode starts and goes back after.");
                support_row(ui, Some(true), "Live battery, heat, memory and storage", "Read straight from Android.");
                support_row(ui, Some(false), "Closing other apps", "Android stops apps from closing each other. It closes background apps itself when a game needs memory.");
                support_row(ui, Some(false), "CPU or GPU overclocking", "Only possible on rooted phones, which Rust Booster doesn't need or ask for.");
                support_row(ui, Some(false), "Changing brightness or refresh rate for other apps", "Use your phone's own Game Mode or Game Dashboard for these.");
            } else {
                support_row(ui, Some(true), "Live battery, heat, memory and storage", "Read from iOS.");
                support_row(ui, Some(true), "Latency test and game checklists", "See the Network and Games tabs.");
                support_row(ui, Some(false), "Seeing or opening your games", "iOS keeps apps sealed off from each other.");
                support_row(ui, Some(false), "Do Not Disturb or Focus", "Only you can turn on a Focus, from Control Center.");
                support_row(ui, Some(false), "Closing apps or speeding up the processor", "iOS manages this itself. iOS 18 and later turn on Game Mode by themselves when a game is open.");
            }
        });
    }

    // ---------------------------------------------------------------- Network
    pub fn page_network(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let (running, results) = {
            let n = self.net.lock().unwrap();
            (n.running, n.results.clone())
        };
        let score = netcheck::score(&results);
        theme::card(ui, |ui| {
            full(ui);
            ui.vertical_centered(|ui| {
                let (center, sub) = match score {
                    Some(s) => (netcheck::grade(s).0.to_string(), format!("{s:.0} / 100")),
                    None => ("—".into(), "not tested".into()),
                };
                widgets::ring_gauge(ui, "net", score, "Connection score", &center, &sub, pal, 150.0, self.anim());
                if let Some(s) = score {
                    widgets::muted(ui, netcheck::grade(s).1);
                }
                ui.add_space(8.0);
                let label = if running { "Testing…".to_string() } else { format!("{}  Run latency test", ic::PLAY) };
                if widgets::primary_button(ui, &label, pal, 220.0).clicked() && !running {
                    netcheck::start(self.net.clone(), ui.ctx().clone());
                }
                widgets::faint(ui, "Times a connection to each service 8 times. No data is sent.");
            });
        });
        gap(ui);
        if results.is_empty() {
            return;
        }
        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "Results");
            ui.add_space(4.0);
            for r in &results {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.set_width((ui.available_width() - 110.0).max(80.0));
                        ui.label(RichText::new(r.name).color(TEXT));
                        let j = r.jitter().map(|j| format!("jitter {j:.0} ms")).unwrap_or_default();
                        let loss = if r.loss() > 0.0 { format!(" · {:.0}% lost", r.loss()) } else { String::new() };
                        widgets::faint(ui, format!("{j}{loss}"));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match r.avg() {
                            Some(a) => {
                                let col = if a < 60.0 { GOOD } else if a < 120.0 { WARN } else { BAD };
                                ui.label(RichText::new(format!("{a:.0} ms")).font(FontId::new(17.0, theme::bold())).color(col));
                            }
                            None if r.samples.len() < netcheck::SAMPLES => {
                                ui.spinner();
                            }
                            None => {
                                ui.label(RichText::new("no answer").color(BAD));
                            }
                        }
                    });
                });
                let frac = r.samples.len() as f32 / netcheck::SAMPLES as f32;
                if frac < 1.0 {
                    widgets::gradient_bar(ui, frac, pal, 4.0);
                }
                ui.add_space(4.0);
            }
        });
    }

    // ---------------------------------------------------------------- More
    pub fn page_more(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let s = self.mon.snap.clone();
        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "Storage");
            match s.storage {
                Some((total, free)) => {
                    let used = total.saturating_sub(free);
                    ui.label(RichText::new(format!("{} free of {}", fmt_bytes(free), fmt_bytes(total))).font(FontId::new(17.0, theme::bold())).color(TEXT));
                    widgets::gradient_bar(ui, used as f32 / total.max(1) as f32, pal, 10.0);
                }
                None => {
                    widgets::muted(ui, "Not available.");
                }
            }
            ui.add_space(4.0);
            widgets::muted(
                ui,
                if platform::CAN_DND || platform::demo() {
                    "Android doesn't let apps clear other apps' caches. Settings shows which apps use the most space and lets you clear them."
                } else {
                    "iOS clears app caches by itself when space runs low. Settings, General, iPhone Storage shows what uses the most."
                },
            );
            if (platform::CAN_DND || platform::demo()) && widgets::ghost_button(ui, &format!("{}  Open storage settings", ic::HARD_DRIVES)).clicked() {
                if let Err(e) = platform::open_settings(SettingsPage::Storage) {
                    self.toast(e);
                }
            }
        });
        gap(ui);

        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "Battery");
            let b = &s.battery;
            let lvl = b.level.map(|l| format!("{l:.0}%")).unwrap_or_else(|| "—".into());
            let state = match (b.charging, b.low_power) {
                (Some(true), _) => "Charging",
                (_, Some(true)) => "Battery saver is on, games may run slower",
                (Some(false), _) => "On battery",
                _ => "",
            };
            ui.label(RichText::new(lvl).font(FontId::new(17.0, theme::bold())).color(TEXT));
            if !state.is_empty() {
                widgets::muted(ui, state);
            }
            if (platform::CAN_DND || platform::demo()) && widgets::ghost_button(ui, &format!("{}  Battery settings", ic::BATTERY_CHARGING)).clicked() {
                if let Err(e) = platform::open_settings(SettingsPage::Battery) {
                    self.toast(e);
                }
            }
        });
        gap(ui);

        theme::card(ui, |ui| {
            full(ui);
            widgets::section_title(ui, "Look");
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for a in Accent::ALL {
                    let p = theme::palette(a);
                    let (rect, resp) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
                    widgets::gradient_rect(ui.painter(), rect.shrink(6.0), p.a, p.b);
                    if self.cfg.accent == a {
                        ui.painter().rect_stroke(rect.shrink(2.0), CornerRadius::same(10), egui::Stroke::new(2.0, TEXT), egui::StrokeKind::Inside);
                    }
                    if resp.clicked() {
                        self.cfg.accent = a;
                        self.restyle();
                        self.save();
                    }
                }
            });
            if widgets::toggle_row(ui, &mut self.cfg.animations, "Animations", "", pal) {
                self.save();
            }
        });
        gap(ui);

        theme::card(ui, |ui| {
            full(ui);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                widgets::logo(ui.painter(), rect.center(), 50.0, pal);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new("Rust Booster").font(FontId::new(20.0, theme::bold())).color(TEXT));
                    widgets::faint(ui, format!("Version {} · {}", crate::VERSION, platform::OS_NAME));
                });
            });
            ui.add_space(6.0);
            widgets::muted(ui, "A fast, honest game booster written in Rust. Free and open source under the MIT licence.");
            ui.add_space(8.0);
            widgets::section_title(ui, "Developer");
            ui.label(RichText::new("Aaditya Shah").font(FontId::new(16.0, theme::bold())).color(TEXT));
            ui.horizontal_wrapped(|ui| {
                ui.hyperlink_to(format!("{}  LinkedIn", ic::LINKEDIN_LOGO), "https://www.linkedin.com/in/skillaaditya/");
                ui.add_space(12.0);
                ui.hyperlink_to(format!("{}  GitHub", ic::GITHUB_LOGO), "https://github.com/Aaditya-Shah");
            });
            ui.hyperlink_to(format!("{}  Desktop app and source code", ic::DESKTOP), "https://github.com/Aaditya-Shah/rust-booster");
        });
    }
}
