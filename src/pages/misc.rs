use crate::app::{kind_style, Confirm, RustBooster};
use crate::config::{Accent, LogKind};
use crate::platform;
use crate::theme::{self, alpha, TEXT, TEXT_DIM, TEXT_FAINT};
use crate::widgets;
use egui::{vec2, Color32, CornerRadius, FontId, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ic;

impl RustBooster {
    // ---- Tweaks -----------------------------------------------------------
    pub fn page_tweaks(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let tweaks = crate::tweaks::all();
        ui.horizontal(|ui| {
            widgets::muted(ui, format!("{} tweaks for {}. Rust Booster saves the old value before every change.", tweaks.len(), platform::OS_NAME));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let any = !self.cfg.applied_tweaks.is_empty();
                if ui.add_enabled(any, egui::Button::new(format!("{}  Undo all", ic::ARROW_COUNTER_CLOCKWISE))).clicked() {
                    let ids: Vec<String> = self.cfg.applied_tweaks.iter().map(|a| a.id.clone()).collect();
                    for id in ids {
                        let admin = tweaks.iter().find(|t| t.id == id).map(|t| t.needs_admin).unwrap_or(false);
                        if !admin || platform::is_admin() {
                            self.undo_tweak(id);
                        }
                    }
                }
                if self.tweaks_loading {
                    ui.spinner();
                }
            });
        });
        ui.add_space(12.0);
        let mut cats: Vec<&str> = tweaks.iter().map(|t| t.category).collect();
        cats.dedup();
        let mut seen = std::collections::HashSet::new();
        cats.retain(|c| seen.insert(*c));
        let mut action: Option<(String, bool, bool)> = None;
        for cat in cats {
            ui.label(RichText::new(cat.to_uppercase()).size(11.0).color(TEXT_FAINT));
            ui.add_space(4.0);
            for t in tweaks.iter().filter(|t| t.category == cat) {
                let active = self.tweak_states.get(t.id).copied().unwrap_or(false);
                let ours = self.cfg.applied_tweaks.iter().any(|a| a.id == t.id);
                let busy = self.tweaks_busy.contains(t.id);
                theme::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 170.0).max(200.0));
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t.name).font(FontId::new(15.0, theme::bold())).color(TEXT));
                                if active {
                                    widgets::badge(ui, "On", theme::GOOD);
                                }
                                if t.needs_admin {
                                    widgets::badge(ui, "Admin", theme::WARN);
                                }
                            });
                            ui.label(RichText::new(t.description).color(TEXT_DIM).size(13.0));
                            ui.label(RichText::new(t.note).color(TEXT_FAINT).size(12.0));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if busy {
                                ui.spinner();
                            } else if ours {
                                if widgets::ghost_button(ui, &format!("{}  Undo", ic::ARROW_COUNTER_CLOCKWISE)).clicked() {
                                    action = Some((t.id.to_string(), false, t.needs_admin));
                                }
                            } else if active {
                                ui.label(RichText::new("Already on").color(TEXT_DIM));
                            } else if widgets::primary_button(ui, "Apply", pal, 96.0).clicked() {
                                action = Some((t.id.to_string(), true, t.needs_admin));
                            }
                        });
                    });
                });
                ui.add_space(10.0);
            }
            ui.add_space(6.0);
        }
        if let Some((id, apply, admin)) = action {
            if admin && !platform::is_admin() {
                self.confirm = Some(if apply { Confirm::ApplyTweak(id) } else { Confirm::UndoTweak(id) });
            } else if apply {
                self.apply_tweak(id);
            } else {
                self.undo_tweak(id);
            }
        }
    }

    // ---- Activity ---------------------------------------------------------
    pub fn page_activity(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        ui.horizontal(|ui| {
            for (i, l) in ["All", "Changes", "Undone", "Problems"].iter().enumerate() {
                let sel = self.log_filter == i as u8;
                let b = egui::Button::new(RichText::new(*l).color(if sel { Color32::WHITE } else { TEXT_DIM }))
                    .fill(if sel { alpha(pal.a, 0.35) } else { theme::CARD })
                    .corner_radius(CornerRadius::same(255));
                if ui.add(b).clicked() {
                    self.log_filter = i as u8;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::ghost_button(ui, &format!("{}  Clear log", ic::TRASH)).clicked() {
                    self.cfg.log.clear();
                    self.cfg.save();
                }
                if widgets::ghost_button(ui, &format!("{}  Export", ic::EXPORT)).clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_file_name("rust-booster-activity.txt").save_file() {
                        let text: String = self.cfg.log.iter().map(|e| format!("{}  [{:?}]  {}\n", crate::config::fmt_time(e.at), e.kind, e.text)).collect();
                        match std::fs::write(&p, text) {
                            Ok(()) => self.toast(LogKind::Info, "Activity log exported."),
                            Err(e) => self.toast(LogKind::Error, format!("Export failed: {e}")),
                        }
                    }
                }
            });
        });
        ui.add_space(12.0);
        let filter = self.log_filter;
        let entries: Vec<_> = self
            .cfg
            .log
            .iter()
            .rev()
            .filter(|e| match filter {
                1 => e.kind == LogKind::Change,
                2 => e.kind == LogKind::Undo,
                3 => matches!(e.kind, LogKind::Warning | LogKind::Error),
                _ => true,
            })
            .take(500)
            .cloned()
            .collect();
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            if entries.is_empty() {
                widgets::empty_state(ui, ic::CLOCK_COUNTER_CLOCKWISE, "Nothing here yet", "Every change Rust Booster makes is listed here.");
            }
            for e in entries {
                let (icon, col) = kind_style(&e.kind);
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(8), alpha(col, 0.14));
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, icon, FontId::proportional(15.0), col);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(&e.text).color(TEXT));
                        ui.label(RichText::new(crate::config::fmt_time(e.at)).size(11.0).color(TEXT_FAINT));
                    });
                });
                ui.add_space(4.0);
            }
        });
    }

    // ---- Settings ---------------------------------------------------------
    pub fn page_settings(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        let before = format!("{:?}", self.cfg.settings);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Appearance");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Accent").color(TEXT));
                ui.add_space(20.0);
                for a in Accent::ALL {
                    let p = theme::palette(a);
                    let (r, resp) = ui.allocate_exact_size(vec2(64.0, 52.0), Sense::click());
                    let sel = self.cfg.settings.accent == a;
                    let c = egui::pos2(r.center().x, r.top() + 16.0);
                    if sel {
                        ui.painter().circle_stroke(c, 17.0, Stroke::new(2.0, p.a));
                    }
                    ui.painter().circle_filled(c, 13.0, p.a);
                    ui.painter().circle_filled(c + vec2(5.0, 5.0), 7.0, p.b);
                    ui.painter().text(egui::pos2(r.center().x, r.bottom() - 8.0), egui::Align2::CENTER_CENTER, a.label(), FontId::proportional(11.5), if sel { TEXT } else { TEXT_DIM });
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.cfg.settings.accent = a;
                    }
                }
            });
            ui.add_space(6.0);
            widgets::toggle_row(ui, &mut self.cfg.settings.animations, "Animations", "Smooth transitions, gauges and hover effects. Turn off for the lightest CPU use.", pal);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Interface size").color(TEXT));
                ui.add(egui::Slider::new(&mut self.cfg.settings.ui_scale, 0.8..=1.5).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)));
            });
            widgets::toggle_row(ui, &mut self.cfg.settings.temperature_fahrenheit, "Show temperatures in °F", "", pal);
        });
        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Behaviour");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Live monitor refresh").color(TEXT));
                ui.add(egui::Slider::new(&mut self.cfg.settings.refresh_ms, 500..=3000).step_by(250.0).suffix(" ms"));
            });
            widgets::toggle_row(ui, &mut self.cfg.settings.confirm_before_closing_apps, "Ask before closing apps for a boost", "", pal);
            widgets::toggle_row(ui, &mut self.cfg.settings.auto_scan_on_start, "Look for new games at start-up", "", pal);
        });
        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Optimize keep list");
            widgets::faint(ui, "Optimize never closes these apps. System processes are always protected too.");
            ui.add_space(6.0);
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, n) in self.cfg.settings.keep_apps.iter().enumerate() {
                    let chip = egui::Button::new(RichText::new(format!("{} {n}  {}", ic::PUSH_PIN, ic::X)).size(12.5).color(TEXT))
                        .fill(theme::CARD_HI)
                        .corner_radius(CornerRadius::same(255));
                    if ui.add(chip).on_hover_text("Remove from the keep list").clicked() {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                self.cfg.settings.keep_apps.remove(i);
            }
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.new_keep_name).hint_text("Add an app name, e.g. spotify").desired_width(240.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button(format!("{} Keep", ic::PLUS)).clicked() || enter) && !self.new_keep_name.trim().is_empty() {
                    let n = crate::boost::norm_name(&self.new_keep_name);
                    if !self.cfg.settings.keep_apps.contains(&n) {
                        self.cfg.settings.keep_apps.push(n);
                    }
                    self.new_keep_name.clear();
                }
            });
        });
        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Shortcuts");
            ui.add_space(6.0);
            for (k, v) in [("Ctrl + B", "Start or end a boost"), ("Ctrl + O", "Optimize: close background apps"), ("Ctrl + 1 … 9", "Jump to a page"), ("Right-click a game", "More options")] {
                ui.horizontal(|ui| {
                    widgets::badge(ui, k, pal.a);
                    ui.label(RichText::new(v).color(TEXT_DIM));
                });
            }
        });
        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Data");
            ui.add_space(6.0);
            let dir = if crate::demo::enabled() { "~/.config/RustBooster".to_string() } else { crate::config::config_dir().display().to_string() };
            widgets::faint(ui, format!("Settings are stored in {dir}"));
            ui.horizontal(|ui| {
                if widgets::ghost_button(ui, &format!("{}  Open folder", ic::FOLDER_OPEN)).clicked() {
                    let d = crate::config::config_dir();
                    let _ = std::fs::create_dir_all(&d);
                    let _ = platform::open_url(&d.display().to_string());
                }
                if widgets::danger_button(ui, &format!("{}  Reset everything", ic::WARNING)).clicked() {
                    self.confirm = Some(Confirm::ResetAll);
                }
            });
        });
        if format!("{:?}", self.cfg.settings) != before {
            self.style_dirty = true;
            self.cfg.save();
        }
    }

    // ---- About ------------------------------------------------------------
    pub fn page_about(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(84.0, 84.0), Sense::hover());
                widgets::logo(ui.painter(), r.center(), 80.0, pal);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Rust Booster").font(FontId::new(26.0, theme::bold())).color(TEXT));
                    ui.label(RichText::new(format!("Version {} · {}", env!("CARGO_PKG_VERSION"), platform::OS_NAME)).color(TEXT_DIM));
                    ui.label(RichText::new("A fast, safe game booster written in Rust. Every change is logged and can be undone.").color(TEXT_DIM));
                });
            });
        });
        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Developer");
            ui.add_space(6.0);
            ui.label(RichText::new("Aaditya Shah").font(FontId::new(17.0, theme::bold())).color(TEXT));
            ui.horizontal(|ui| {
                ui.hyperlink_to(format!("{}  LinkedIn", egui_phosphor::regular::LINKEDIN_LOGO), "https://www.linkedin.com/in/skillaaditya/");
                ui.add_space(12.0);
                ui.hyperlink_to(format!("{}  GitHub", egui_phosphor::regular::GITHUB_LOGO), "https://github.com/Aaditya-Shah");
            });
        });
        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "What works on each system");
            ui.add_space(6.0);
            egui::Grid::new("support").num_columns(4).spacing(vec2(28.0, 8.0)).show(ui, |ui| {
                for h in ["Feature", "Windows", "Linux", "macOS"] {
                    ui.label(RichText::new(h).size(12.0).color(TEXT_FAINT));
                }
                ui.end_row();
                let rows: [(&str, &str, &str, &str); 9] = [
                    ("Game library", "Steam, Epic, GOG", "Steam, Heroic", "Steam, Epic, Heroic"),
                    ("Close background apps", "Yes", "Yes", "Yes"),
                    ("High priority for games", "Yes", "Needs root", "Needs password"),
                    ("Performance power mode", "Power plans", "power-profiles-daemon", "Needs password"),
                    ("Memory clean-up", "Working-set trim", "Drop caches (root)", "purge (password)"),
                    ("Latency check", "Yes", "Yes", "Yes"),
                    ("Startup apps", "Registry + Startup folder", "Autostart entries", "Launch agents"),
                    ("Tweaks", "8", "5", "4"),
                    ("GPU load", "NVIDIA", "AMD, Intel, NVIDIA", "Not available"),
                ];
                for (a, b, c, d) in rows {
                    ui.label(RichText::new(a).color(TEXT));
                    for v in [b, c, d] {
                        ui.label(RichText::new(v).color(TEXT_DIM));
                    }
                    ui.end_row();
                }
            });
        });
        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Credits");
            widgets::faint(ui, "Built with egui and sysinfo. Inter typeface (SIL Open Font License). Phosphor icons (MIT).");
            widgets::faint(ui, "Rust Booster is an independent app and isn't affiliated with any other game booster.");
        });
    }
}
