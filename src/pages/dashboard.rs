use crate::app::{Page, RustBooster};
use crate::monitor::{fmt_bytes, fmt_rate, fmt_uptime};
use crate::theme::{self, alpha, card_frame, Palette, TEXT, TEXT_DIM};
use crate::widgets;
use egui::{vec2, Color32, FontId, RichText, Ui};
use egui_phosphor::regular as ic;

impl RustBooster {
    pub fn page_dashboard(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let s = self.snap.clone();
        let anim = self.anim();

        // Hero
        let hero = card_frame().fill(theme::CARD).inner_margin(egui::Margin::same(22));
        hero.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let r = ui.max_rect();
            let glow = egui::Rect::from_min_max(r.left_top() - vec2(22.0, 22.0), r.right_bottom() + vec2(22.0, 22.0));
            widgets::gradient_rect(&ui.painter_at(glow.shrink(1.0)), glow.shrink(6.0), alpha(pal.a, 0.0), alpha(pal.b, 0.07));
            ui.horizontal(|ui| {
                let score = health_score(&s);
                let (rect, _) = ui.allocate_exact_size(vec2(92.0, 92.0), egui::Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                widgets::ring_gauge(&mut child, "health", Some(score), "", &format!("{score:.0}"), "health", pal, 92.0, anim);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    let (title, sub) = if self.session.is_some() {
                        ("Boost is on", "Background apps are closed and your system is in performance mode.")
                    } else if score >= 75.0 {
                        ("Ready to play", "Your system has plenty of headroom. Boost to squeeze out a bit more.")
                    } else if score >= 50.0 {
                        ("Could be faster", "Some apps are using a lot of CPU or memory. A boost will help.")
                    } else {
                        ("Under heavy load", "Your PC is busy. Boost now to free up resources for your game.")
                    };
                    ui.label(RichText::new(title).font(FontId::new(22.0, theme::bold())).color(TEXT));
                    ui.label(RichText::new(sub).color(TEXT_DIM));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let label = if self.session.is_some() { format!("{}  End boost", ic::STOP_CIRCLE) } else { format!("{}  Boost now", ic::LIGHTNING) };
                        if widgets::primary_button(ui, &label, pal, 150.0).clicked() && !self.boosting && !self.restoring {
                            if self.session.is_some() { self.end_boost() } else { self.request_boost(None) }
                        }
                        let n = self.closable_now().len();
                        let opt = if self.optimizing { format!("{}  Optimizing…", ic::SPINNER) } else { format!("{}  Optimize ({n})", ic::BROOM) };
                        if widgets::ghost_button(ui, &opt).on_hover_text("Close background apps to free memory (Ctrl+O)").clicked() {
                            self.open_optimize();
                        }
                        if widgets::ghost_button(ui, &format!("{}  Check latency", ic::WIFI_HIGH)).clicked() {
                            crate::netcheck::start(self.net.clone(), ui.ctx().clone());
                            self.go(Page::Network);
                        }
                    });
                });
            });
        });
        ui.add_space(16.0);

        // Gauges
        let memp = s.mem_used as f32 / s.mem_total.max(1) as f32 * 100.0;
        let disk = s.disks.iter().find(|d| d.mount == "/" || d.mount.eq_ignore_ascii_case("C:\\")).or_else(|| s.disks.iter().max_by_key(|d| d.total));
        let diskp = disk.map(|d| d.used as f32 / d.total.max(1) as f32 * 100.0);
        let cols = 4;
        let gap = 14.0;
        let w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let gauge_card = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| {
                theme::card(ui, |ui| {
                    ui.set_width(w - 38.0);
                    ui.vertical_centered(|ui| f(ui));
                });
            };
            let size = (w - 70.0).clamp(110.0, 150.0);
            gauge_card(ui, &mut |ui| {
                widgets::ring_gauge(ui, "cpu", Some(s.cpu_total), "CPU", &format!("{:.0}%", s.cpu_total), &format!("{:.1} GHz", s.cpu_freq_mhz as f32 / 1000.0), pal, size, anim);
            });
            gauge_card(ui, &mut |ui| {
                widgets::ring_gauge(ui, "mem", Some(memp), "Memory", &format!("{memp:.0}%"), &format!("{} free", fmt_bytes(s.mem_available)), pal, size, anim);
            });
            gauge_card(ui, &mut |ui| match (s.gpu_usage, s.cpu_temp) {
                (Some(g), _) => {
                    widgets::ring_gauge(ui, "gpu", Some(g), "GPU", &format!("{g:.0}%"), "load", pal, size, anim);
                }
                (None, Some(t)) => {
                    widgets::ring_gauge(ui, "temp", Some(t.min(100.0)), "CPU temperature", &self.fmt_temp(t), "package", hot_pal(t), size, anim);
                }
                _ => {
                    if s.swap_total > 0 {
                        widgets::ring_gauge(ui, "swap", Some(s.swap_used as f32 / s.swap_total as f32 * 100.0), "Swap", &fmt_bytes(s.swap_used), &format!("of {}", fmt_bytes(s.swap_total)), pal, size, anim);
                    } else {
                        let busy = s.processes.iter().filter(|p| p.cpu > 1.0).count() as f32;
                        widgets::ring_gauge(ui, "procs", Some((busy * 5.0).min(100.0)), "Active apps", &format!("{busy:.0}"), &format!("of {} running", s.processes.len()), pal, size, anim);
                    }
                }
            });
            gauge_card(ui, &mut |ui| {
                widgets::ring_gauge(ui, "disk", diskp, "Disk", &diskp.map(|d| format!("{d:.0}%")).unwrap_or("–".into()), &disk.map(|d| format!("{} free", fmt_bytes(d.total - d.used))).unwrap_or_default(), pal, size, anim);
            });
        });
        ui.add_space(16.0);

        // Charts
        let half = ((ui.available_width() - gap) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                chart_head(ui, ic::CPU, "CPU load", &format!("{:.0}%", s.cpu_total), pal.a);
                widgets::area_chart(ui, &s.hist_cpu, Some(100.0), pal.a, 110.0);
            });
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                chart_head(ui, ic::MEMORY, "Memory", &format!("{} of {}", fmt_bytes(s.mem_used), fmt_bytes(s.mem_total)), pal.b);
                widgets::area_chart(ui, &s.hist_mem, Some(100.0), pal.b, 110.0);
            });
        });
        ui.add_space(16.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                chart_head(ui, ic::ARROW_DOWN, "Download", &fmt_rate(s.net_rx_bps), theme::GOOD);
                widgets::area_chart(ui, &s.hist_rx, None, theme::GOOD, 70.0);
                ui.add_space(6.0);
                chart_head(ui, ic::ARROW_UP, "Upload", &fmt_rate(s.net_tx_bps), theme::INFO);
                widgets::area_chart(ui, &s.hist_tx, None, theme::INFO, 70.0);
            });
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                widgets::section_title(ui, "This machine");
                ui.add_space(6.0);
                let row = |ui: &mut Ui, k: &str, v: String| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(k).color(TEXT_DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(v).color(TEXT)).truncate());
                        });
                    });
                };
                row(ui, "Processor", if s.cpu_name.is_empty() { "–".into() } else { s.cpu_name.clone() });
                row(ui, "Cores", format!("{} threads{}", s.cpu_cores.len(), s.physical_cores.map(|p| format!(", {p} cores")).unwrap_or_default()));
                row(ui, "Graphics", s.gpu_name.clone().unwrap_or_else(|| "Not detected".into()));
                row(ui, "Memory", fmt_bytes(s.mem_total));
                row(ui, "System", s.os_label.clone());
                row(ui, "Uptime", fmt_uptime(s.uptime_secs));
                row(ui, "Processes", s.processes.len().to_string());
            });
        });
        ui.add_space(16.0);

        // Cores + top apps + lifetime stats
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                widgets::section_title(ui, "Per-core load");
                ui.add_space(8.0);
                let n = s.cpu_cores.len().max(1);
                let per_row = if n > 16 { 8 } else { 4 };
                egui::Grid::new("cores").num_columns(per_row).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                    let cw = (half - 60.0 - 10.0 * (per_row as f32 - 1.0)) / per_row as f32;
                    for (i, c) in s.cpu_cores.iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.set_width(cw);
                            ui.label(RichText::new(format!("{i:>2}  {c:.0}%")).size(11.0).color(TEXT_DIM));
                            widgets::bar(ui, c / 100.0, theme::load_color(*c), 6.0);
                        });
                        if (i + 1) % per_row == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
            theme::card(ui, |ui| {
                ui.set_width(half - 38.0);
                widgets::section_title(ui, "Busiest apps");
                ui.add_space(6.0);
                let mut top: Vec<_> = s.processes.iter().collect();
                top.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
                for p in top.iter().take(6) {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(RichText::new(&p.name).color(TEXT)).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(fmt_bytes(p.mem)).color(TEXT_DIM).size(12.0));
                            ui.label(RichText::new(format!("{:.1}%", p.cpu)).color(theme::load_color(p.cpu * 2.0)).size(12.0));
                        });
                    });
                }
                ui.add_space(4.0);
                if ui.link(format!("See all processes {}", ic::ARROW_RIGHT)).clicked() {
                    self.go(Page::Processes);
                }
            });
        });
        ui.add_space(16.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let w4 = (ui.available_width() / 4.0).floor();
                for (icon, val, cap, col) in [
                    (ic::LIGHTNING, self.cfg.boosts_run.to_string(), "boosts run", pal.a),
                    (ic::BROOM, format!("{} MB", self.cfg.memory_freed_mb), "memory freed", theme::GOOD),
                    (ic::X_SQUARE, self.cfg.apps_closed.to_string(), "apps closed for games", theme::WARN),
                    (ic::GAME_CONTROLLER, self.cfg.games.len().to_string(), "games in library", theme::INFO),
                ] {
                    ui.allocate_ui(vec2(w4, 44.0), |ui| widgets::stat(ui, icon, &val, cap, col));
                }
            });
        });
    }

    /// Clean memory, asking first when admin rights are needed.
    pub fn memory_action(&mut self) {
        if crate::platform::memory_clean_needs_admin() {
            self.confirm = Some(crate::app::Confirm::CleanMemory);
        } else {
            self.clean_memory();
        }
    }
}

fn chart_head(ui: &mut Ui, icon: &str, title: &str, value: &str, col: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(icon).size(16.0).color(col));
        ui.label(RichText::new(title).font(FontId::new(14.0, theme::bold())).color(TEXT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).color(TEXT_DIM));
        });
    });
}

fn hot_pal(t: f32) -> Palette {
    Palette { a: theme::GOOD, b: theme::load_color(t) }
}

pub fn health_score(s: &crate::monitor::Snapshot) -> f32 {
    if !s.ready {
        return 100.0;
    }
    let memp = s.mem_used as f32 / s.mem_total.max(1) as f32 * 100.0;
    let mut score = 100.0 - (s.cpu_total - 20.0).max(0.0) * 0.6 - (memp - 50.0).max(0.0) * 0.8;
    if let Some(t) = s.cpu_temp {
        score -= (t - 75.0).max(0.0) * 1.2;
    }
    score.clamp(5.0, 100.0)
}
