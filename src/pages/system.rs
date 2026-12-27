use crate::app::{Confirm, Job, RustBooster};
use crate::monitor::{fmt_bytes, fmt_rate};
use crate::netcheck;
use crate::platform::{self, Priority};
use crate::theme::{self, alpha, card_frame, BORDER, TEXT, TEXT_DIM, TEXT_FAINT};
use crate::widgets;
use egui::{vec2, Color32, CornerRadius, FontId, Margin, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ic;

impl RustBooster {
    // ---- Processes --------------------------------------------------------
    pub fn page_processes(&mut self, ui: &mut Ui) {
        use crate::boost::ProcStatus;
        let pal = self.pal();
        let keep = self.cfg.settings.keep_apps.clone();
        let groups = self.closable_now();
        let closable_mem: u64 = groups.iter().map(|g| g.mem).sum();
        // Optimize banner
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(12), alpha(theme::BAD, 0.15));
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, ic::BROOM, FontId::proportional(22.0), theme::BAD);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(format!("{} app{} can be closed", groups.len(), if groups.len() == 1 { "" } else { "s" })).font(FontId::new(16.0, theme::bold())).color(TEXT));
                    ui.label(RichText::new(format!("They use {} of memory. Red rows are safe to close; system processes and apps you keep are protected.", fmt_bytes(closable_mem))).color(TEXT_DIM).size(12.5));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.optimizing { format!("{}  Optimizing…", ic::SPINNER) } else { format!("{}  Optimize", ic::BROOM) };
                    if widgets::primary_button(ui, &label, pal, 140.0).on_hover_text("Ctrl+O").clicked() {
                        self.open_optimize();
                    }
                });
            });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.proc_search)
                    .hint_text(format!("{}  Filter by name or PID", ic::MAGNIFYING_GLASS))
                    .desired_width(260.0)
                    .margin(Margin::symmetric(10, 8)),
            );
            for (i, l) in ["Memory", "CPU", "Name", "Closable first"].iter().enumerate() {
                let sel = self.proc_sort == i as u8;
                let b = egui::Button::new(RichText::new(*l).color(if sel { Color32::WHITE } else { TEXT_DIM }))
                    .fill(if sel { alpha(pal.a, 0.35) } else { theme::CARD })
                    .corner_radius(CornerRadius::same(255));
                if ui.add(b).clicked() {
                    self.proc_sort = i as u8;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::faint(ui, format!("{} processes", self.snap.processes.len()));
            });
        });
        ui.add_space(12.0);
        let q = self.proc_search.to_lowercase();
        let mut list: Vec<_> = self
            .snap
            .processes
            .iter()
            .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.pid.to_string() == q)
            .map(|p| (p.clone(), crate::boost::status_of(p, &keep)))
            .collect();
        match self.proc_sort {
            1 => list.sort_by(|a, b| b.0.cpu.partial_cmp(&a.0.cpu).unwrap_or(std::cmp::Ordering::Equal)),
            2 => list.sort_by_key(|p| p.0.name.to_lowercase()),
            3 => list.sort_by_key(|p| (p.1 != ProcStatus::Closable, std::cmp::Reverse(p.0.mem))),
            _ => {}
        }
        let total_mem = self.snap.mem_total.max(1) as f32;
        let mut keep_toggle: Option<(String, bool)> = None;
        card_frame().inner_margin(Margin::symmetric(8, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let w = ui.available_width();
            let cols = [w - 600.0, 64.0, 70.0, 110.0, 110.0, 246.0];
            {
                let (hr, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
                let mut x = hr.left() + 8.0;
                for (i, h) in ["Name", "PID", "CPU", "Memory", "Status", ""].iter().enumerate() {
                    ui.painter().text(egui::pos2(x, hr.center().y), egui::Align2::LEFT_CENTER, *h, FontId::proportional(12.0), TEXT_FAINT);
                    x += if i == 0 { cols[0] - 8.0 } else { cols[i] };
                }
            }
            ui.separator();
            let row_h = 34.0;
            let mut act: Option<(u32, String, Option<Priority>)> = None;
            for (p, st) in list.iter().take(400) {
                let st = *st;
                let closable = st == ProcStatus::Closable;
                let heavy = p.mem > 500 * 1024 * 1024 || p.cpu > 15.0;
                let (rect, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::hover());
                if closable {
                    ui.painter().rect_filled(rect, CornerRadius::same(8), alpha(theme::BAD, if resp.hovered() { 0.14 } else { 0.07 }));
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(8), theme::CARD_HI);
                }
                let mut x = rect.left() + 8.0;
                let mut child = |ui: &mut Ui, width: f32, f: &mut dyn FnMut(&mut Ui)| {
                    let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), vec2(width, row_h));
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    f(&mut c);
                    x += width;
                };
                child(ui, cols[0] - 8.0, &mut |ui| {
                    let col = if closable { theme::BAD } else { TEXT };
                    ui.add(egui::Label::new(RichText::new(&p.name).color(col)).truncate());
                });
                child(ui, cols[1], &mut |ui| {
                    ui.label(RichText::new(p.pid.to_string()).color(TEXT_DIM).size(12.5));
                });
                child(ui, cols[2], &mut |ui| {
                    ui.label(RichText::new(format!("{:.1}%", p.cpu)).color(theme::load_color(p.cpu * 2.0)).size(12.5));
                });
                child(ui, cols[3], &mut |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(5.0);
                        let mc = if closable && heavy { theme::BAD } else { TEXT_DIM };
                        ui.label(RichText::new(fmt_bytes(p.mem)).color(mc).size(12.5));
                        ui.set_width(90.0);
                        widgets::bar(ui, p.mem as f32 / total_mem * 4.0, if closable { theme::BAD } else { alpha(pal.b, 0.8) }, 3.0);
                    });
                });
                child(ui, cols[4], &mut |ui| match st {
                    ProcStatus::Closable => {
                        widgets::badge(ui, if heavy { "Heavy · closable" } else { "Closable" }, theme::BAD);
                    }
                    ProcStatus::Kept => {
                        widgets::badge(ui, "Kept", theme::INFO);
                    }
                    ProcStatus::System => {
                        widgets::badge(ui, "System", TEXT_FAINT).on_hover_text("Part of your system. Rust Booster won't close it.");
                    }
                    ProcStatus::Me => {
                        widgets::badge(ui, "Rust Booster", pal.a);
                    }
                });
                child(ui, cols[5], &mut |ui| {
                    if closable {
                        let b = egui::Button::new(RichText::new(format!("{} Close", ic::X_CIRCLE)).size(12.5).color(Color32::WHITE))
                            .fill(Color32::from_rgb(190, 52, 60))
                            .corner_radius(CornerRadius::same(8));
                        if ui.add(b).on_hover_text("Closes this app. Unsaved work in it will be lost.").clicked() {
                            act = Some((p.pid, p.name.clone(), None));
                        }
                    }
                    let hovered = resp.hovered() || ui.rect_contains_pointer(ui.max_rect());
                    if hovered && matches!(st, ProcStatus::Closable | ProcStatus::Kept) {
                        let kept = st == ProcStatus::Kept;
                        let label = if kept { format!("{} Unkeep", ic::PUSH_PIN_SLASH) } else { format!("{} Keep", ic::PUSH_PIN) };
                        if ui.small_button(label).on_hover_text("Apps you keep are never closed by Optimize").clicked() {
                            keep_toggle = Some((crate::boost::norm_name(&p.name), !kept));
                        }
                    }
                    if hovered && st != ProcStatus::Me {
                        ui.menu_button(RichText::new(ic::GAUGE).size(13.0), |ui| {
                            ui.label(RichText::new("Priority").size(12.0).color(TEXT_FAINT));
                            let cur = platform::get_priority(p.pid);
                            for pr in Priority::ALL {
                                let mark = if Some(pr) == cur { ic::CHECK } else { " " };
                                if ui.button(format!("{mark}  {}", pr.label())).clicked() {
                                    act = Some((p.pid, p.name.clone(), Some(pr)));
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            }
            if list.len() > 400 {
                widgets::faint(ui, format!("Showing 400 of {}. Use the filter to find others.", list.len()));
            }
            if let Some((pid, name, pr)) = act {
                match pr {
                    Some(pr) => self.set_priority(pid, &name, pr),
                    None => self.confirm = Some(Confirm::KillProcess { pid, name }),
                }
            }
        });
        if let Some((n, add)) = keep_toggle {
            if add {
                if !self.cfg.settings.keep_apps.contains(&n) {
                    self.cfg.settings.keep_apps.push(n.clone());
                }
                self.toast(crate::config::LogKind::Info, format!("{n} is on your keep list. Optimize won't close it."));
            } else {
                self.cfg.settings.keep_apps.retain(|k| crate::boost::norm_name(k) != n);
                self.toast(crate::config::LogKind::Info, format!("{n} is off your keep list."));
            }
            self.cfg.save();
        }
    }

    // ---- Memory -----------------------------------------------------------
    pub fn page_memory(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let s = self.snap.clone();
        let memp = s.mem_used as f32 / s.mem_total.max(1) as f32 * 100.0;
        let half = ((ui.available_width() - 16.0) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                ui.vertical_centered(|ui| {
                    widgets::ring_gauge(ui, "mempage", Some(memp), "Memory in use", &format!("{memp:.0}%"), &format!("{} of {}", fmt_bytes(s.mem_used), fmt_bytes(s.mem_total)), pal, 200.0, self.anim());
                    ui.add_space(10.0);
                    let label = if self.mem_busy { format!("{}  Cleaning…", ic::SPINNER) } else { format!("{}  Clean memory", ic::BROOM) };
                    if widgets::primary_button(ui, &label, pal, 200.0).clicked() && !self.mem_busy {
                        self.memory_action();
                    }
                    ui.add_space(6.0);
                    let n = self.closable_now().len();
                    if widgets::ghost_button(ui, &format!("{}  Optimize: close {n} background app{}", ic::BROOM, if n == 1 { "" } else { "s" })).clicked() {
                        self.open_optimize();
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(platform::memory_clean_description()).color(TEXT_DIM).size(12.5));
                    if let Some(m) = &self.mem_last {
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("{}  {m}", ic::CHECK_CIRCLE)).color(theme::GOOD).size(12.5));
                    }
                });
            });
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                widgets::section_title(ui, "Breakdown");
                ui.add_space(6.0);
                let rows = [
                    ("In use", s.mem_used, pal.a),
                    ("Available", s.mem_available, theme::GOOD),
                    ("Swap in use", s.swap_used, theme::WARN),
                ];
                for (k, v, c) in rows {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(k).color(TEXT_DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(fmt_bytes(v)).color(TEXT));
                        });
                    });
                    let total = if k.starts_with("Swap") { s.swap_total } else { s.mem_total };
                    widgets::bar(ui, v as f32 / total.max(1) as f32, c, 6.0);
                    ui.add_space(4.0);
                }
                ui.add_space(6.0);
                widgets::area_chart(ui, &s.hist_mem, Some(100.0), pal.b, 90.0);
                ui.add_space(10.0);
                widgets::section_title(ui, "Using the most memory");
                ui.add_space(4.0);
                for p in s.processes.iter().take(8) {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(RichText::new(&p.name).color(TEXT)).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(fmt_bytes(p.mem)).color(TEXT_DIM));
                        });
                    });
                }
            });
        });
    }

    // ---- Network ----------------------------------------------------------
    pub fn page_network(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let (running, results, finished) = {
            let n = self.net.lock().unwrap();
            (n.running, n.results.clone(), n.finished_at)
        };
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let score = netcheck::score(&results);
                let (rect, _) = ui.allocate_exact_size(vec2(110.0, 110.0), Sense::hover());
                let p = ui.painter();
                p.circle_filled(rect.center(), 52.0, theme::CARD_HI);
                match score {
                    Some(sc) if !running || results.iter().all(|r| !r.samples.is_empty()) => {
                        let (g, _) = netcheck::grade(sc);
                        let col = theme::load_color(100.0 - sc);
                        p.circle_stroke(rect.center(), 52.0, Stroke::new(4.0, col));
                        p.text(rect.center() - vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, g, FontId::new(42.0, theme::bold()), col);
                        p.text(rect.center() + vec2(0.0, 28.0), egui::Align2::CENTER_CENTER, format!("{sc:.0}/100"), FontId::proportional(11.5), TEXT_DIM);
                    }
                    _ => {
                        p.text(rect.center(), egui::Align2::CENTER_CENTER, ic::WIFI_HIGH, FontId::proportional(40.0), TEXT_FAINT);
                    }
                }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(12.0);
                    let (title, sub) = match netcheck::score(&results) {
                        Some(sc) if !running => {
                            let (_, msg) = netcheck::grade(sc);
                            (msg.to_string(), finished.map(|f| format!("Checked {}", crate::config::fmt_time(f))).unwrap_or_default())
                        }
                        _ if running => ("Checking your connection…".to_string(), "Timing connections to game and DNS services.".to_string()),
                        _ => ("How's your connection?".to_string(), "Measures latency, jitter and dropped connections to services games rely on.".to_string()),
                    };
                    ui.label(RichText::new(title).font(FontId::new(21.0, theme::bold())).color(TEXT));
                    ui.label(RichText::new(sub).color(TEXT_DIM));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let label = if running { format!("{}  Testing…", ic::SPINNER) } else { format!("{}  Run test", ic::PLAY) };
                        if widgets::primary_button(ui, &label, pal, 140.0).clicked() && !running {
                            netcheck::start(self.net.clone(), ui.ctx().clone());
                        }
                        if widgets::ghost_button(ui, &format!("{}  Flush DNS cache", ic::BROOM)).clicked() {
                            if cfg!(target_os = "macos") && !platform::is_admin() {
                                self.confirm = Some(Confirm::FlushDns);
                            } else {
                                self.flush_dns();
                            }
                        }
                    });
                });
            });
        });
        ui.add_space(16.0);
        if !results.is_empty() {
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                let w = ui.available_width();
                egui::Grid::new("net").num_columns(6).spacing(vec2(18.0, 12.0)).min_col_width(60.0).show(ui, |ui| {
                    for h in ["Service", "Latency", "", "Best", "Jitter", "Loss"] {
                        ui.label(RichText::new(h).size(12.0).color(TEXT_FAINT));
                    }
                    ui.end_row();
                    let maxavg = results.iter().filter_map(|r| r.avg()).fold(50.0f32, f32::max);
                    for r in &results {
                        ui.vertical(|ui| {
                            ui.set_min_width(130.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add(egui::Label::new(RichText::new(r.name).color(TEXT)).extend());
                            ui.add(egui::Label::new(RichText::new(r.host.split(':').next().unwrap_or("")).size(11.0).color(TEXT_FAINT)).extend());
                        });
                        match r.avg() {
                            Some(a) => ui.label(RichText::new(format!("{a:.0} ms")).font(FontId::new(15.0, theme::bold())).color(latency_color(a))),
                            None if r.samples.is_empty() => ui.label(RichText::new("…").color(TEXT_DIM)),
                            None => ui.label(RichText::new("No reply").color(theme::BAD)),
                        };
                        ui.allocate_ui(vec2((w - 600.0).max(120.0), 20.0), |ui| {
                            ui.set_width((w - 600.0).max(120.0));
                            widgets::bar(ui, r.avg().map(|a| a / maxavg).unwrap_or(0.0), r.avg().map(latency_color).unwrap_or(BORDER), 8.0);
                        });
                        ui.label(RichText::new(r.best().map(|b| format!("{b:.0} ms")).unwrap_or("–".into())).color(TEXT_DIM));
                        ui.label(RichText::new(r.jitter().map(|j| format!("{j:.1} ms")).unwrap_or("–".into())).color(TEXT_DIM));
                        let loss = r.loss();
                        ui.label(RichText::new(format!("{loss:.0}%")).color(if loss > 0.0 { theme::BAD } else { TEXT_DIM }));
                        ui.end_row();
                    }
                });
            });
            ui.add_space(16.0);
        }
        let s = &self.snap;
        let half = ((ui.available_width() - 16.0) / 2.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                ui.label(RichText::new(format!("{}  Download  {}", ic::ARROW_DOWN, fmt_rate(s.net_rx_bps))).color(theme::GOOD));
                widgets::area_chart(ui, &s.hist_rx, None, theme::GOOD, 90.0);
            });
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                ui.label(RichText::new(format!("{}  Upload  {}", ic::ARROW_UP, fmt_rate(s.net_tx_bps))).color(theme::INFO));
                widgets::area_chart(ui, &s.hist_tx, None, theme::INFO, 90.0);
            });
        });
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    // ---- Startup ----------------------------------------------------------
    pub fn page_startup(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        ui.horizontal(|ui| {
            let on = self.startup.iter().filter(|i| i.enabled).count();
            widgets::muted(ui, format!("{on} of {} start when you sign in. Changes apply from your next sign-in, and turned-off items are kept so you can turn them back on.", self.startup.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::ghost_button(ui, &format!("{}  Refresh", ic::ARROWS_CLOCKWISE)).clicked() {
                    self.refresh_startup();
                }
            });
        });
        ui.add_space(12.0);
        if self.startup_loading && self.startup.is_empty() {
            ui.spinner();
            return;
        }
        if self.startup.is_empty() {
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::empty_state(ui, ic::ROCKET_LAUNCH, "Nothing starts automatically", "No startup apps were found for your account.");
            });
            return;
        }
        let mut toggle: Option<(usize, bool)> = None;
        card_frame().inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, item) in self.startup.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(10), alpha(if item.enabled { pal.a } else { TEXT_FAINT }, 0.15));
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, crate::games::initials(&item.name), FontId::new(13.0, theme::bold()), if item.enabled { pal.a } else { TEXT_DIM });
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 80.0).max(100.0));
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&item.name).color(TEXT));
                            widgets::badge(ui, &item.location, TEXT_DIM);
                        });
                        ui.add(egui::Label::new(RichText::new(&item.command).size(11.5).color(TEXT_FAINT)).truncate()).on_hover_text(&item.command);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut on = item.enabled;
                        if item.can_toggle {
                            if widgets::switch(ui, &mut on, pal).changed() {
                                toggle = Some((i, on));
                            }
                        } else {
                            ui.label(RichText::new(ic::LOCK_SIMPLE).color(TEXT_FAINT)).on_hover_text("Applies to all users. Change it in your system settings as an administrator.");
                        }
                    });
                });
            }
        });
        if let Some((i, on)) = toggle {
            let item = self.startup[i].clone();
            self.startup[i].enabled = on;
            self.spawn(move || {
                let r = platform::set_startup_enabled(&item, on);
                Job::StartupToggled(item.name.clone(), on, r)
            });
        }
    }
}

fn latency_color(ms: f32) -> Color32 {
    if ms < 40.0 {
        theme::GOOD
    } else if ms < 90.0 {
        theme::WARN
    } else {
        theme::BAD
    }
}
