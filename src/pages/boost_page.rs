use crate::app::{kind_style, RustBooster};
use crate::config::LogKind;
use crate::pages::games::profile_controls;
use crate::theme::{self, TEXT, TEXT_DIM};
use crate::widgets;
use egui::{vec2, FontId, RichText, Ui};
use egui_phosphor::regular as ic;

impl RustBooster {
    pub fn page_boost(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), egui::Sense::hover());
                let t = ui.input(|i| i.time) as f32;
                let active = self.session.is_some();
                if active && self.anim() {
                    let k = (t * 1.5).fract();
                    ui.painter().circle_stroke(rect.center(), 22.0 + k * 14.0, egui::Stroke::new(2.0, theme::alpha(pal.a, 1.0 - k)));
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                }
                widgets::logo(ui.painter(), rect.center(), 46.0, if active { pal } else { theme::Palette { a: theme::TEXT_FAINT, b: theme::TEXT_DIM } });
                ui.vertical(|ui| {
                    if let Some(s) = &self.session {
                        let mins = (crate::config::now() - s.started).max(0);
                        let what = s.game.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| "Manual boost".into());
                        ui.label(RichText::new(format!("Boosting · {what}")).font(FontId::new(20.0, theme::bold())).color(TEXT));
                        ui.label(RichText::new(format!("Running for {}m {:02}s", mins / 60, mins % 60)).color(TEXT_DIM));
                        ui.horizontal(|ui| {
                            if s.prev_power.is_some() {
                                widgets::badge(ui, "Performance power", theme::GOOD);
                            }
                            if !s.closed.is_empty() {
                                widgets::badge(ui, &format!("{} apps closed", s.closed.len()), theme::WARN);
                            }
                            if !s.boosted_pids.is_empty() {
                                widgets::badge(ui, "High priority", theme::INFO);
                            }
                            if s.mem_freed_mb > 0 {
                                widgets::badge(ui, &format!("{} MB freed", s.mem_freed_mb), theme::GOOD);
                            }
                            if s.game.is_some() && !s.game_seen {
                                widgets::badge(ui, "Waiting for the game to start", TEXT_DIM);
                            }
                        });
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
                    } else {
                        ui.label(RichText::new("Not boosting").font(FontId::new(20.0, theme::bold())).color(TEXT));
                        ui.label(RichText::new("Boost from a game in your library, or boost now and start the game yourself.").color(TEXT_DIM));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.boosting {
                        "Boosting…".to_string()
                    } else if self.restoring {
                        "Restoring…".to_string()
                    } else if self.session.is_some() {
                        format!("{}  End boost & restore", ic::STOP_CIRCLE)
                    } else {
                        format!("{}  Boost now", ic::LIGHTNING)
                    };
                    if widgets::primary_button(ui, &label, pal, 190.0).clicked() && !self.boosting && !self.restoring {
                        if self.session.is_some() { self.end_boost() } else { self.request_boost(None) }
                    }
                });
            });
        });
        ui.add_space(16.0);

        ui.columns(2, |cols| {
            let (l, r) = cols.split_at_mut(1);
            let ui = &mut l[0];
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::section_title(ui, "Default boost profile");
                widgets::faint(ui, "Used by Boost now and by every game without its own profile.");
                ui.add_space(8.0);
                let mut prof = self.cfg.default_profile.clone();
                let mut name = std::mem::take(&mut self.new_close_name);
                profile_controls(ui, &mut prof, pal, &mut name);
                self.new_close_name = name;
                let changed = format!("{:?}", prof) != format!("{:?}", self.cfg.default_profile);
                if changed {
                    self.cfg.default_profile = prof;
                    self.cfg.save();
                }
                ui.add_space(8.0);
                let running = self.running_from_list(&self.cfg.default_profile.apps_to_close);
                if running.is_empty() {
                    widgets::faint(ui, "None of these apps are running right now.");
                } else {
                    widgets::faint(ui, format!("Running now and would close: {}", running.join(", ")));
                }
                if widgets::toggle_row(
                    ui,
                    &mut self.cfg.settings.confirm_before_closing_apps,
                    "Ask before closing apps",
                    "Shows which apps will close before every boost.",
                    pal,
                ) {
                    self.cfg.save();
                }
            });
            let ui = &mut r[0];
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::section_title(ui, "Recent boost activity");
                ui.add_space(6.0);
                let entries: Vec<_> = self
                    .cfg
                    .log
                    .iter()
                    .rev()
                    .filter(|e| e.kind != LogKind::Info || e.text.starts_with("Boost") || e.text.starts_with("Launched") || e.text.starts_with("Detected"))
                    .take(14)
                    .cloned()
                    .collect();
                if entries.is_empty() {
                    widgets::empty_state(ui, ic::CLOCK_COUNTER_CLOCKWISE, "Nothing yet", "Your boosts and what they changed show up here.");
                }
                for e in entries {
                    let (icon, col) = kind_style(&e.kind);
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(icon).color(col));
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new(&e.text).color(TEXT).size(13.0));
                            ui.label(RichText::new(crate::config::fmt_time(e.at)).color(theme::TEXT_FAINT).size(11.0));
                        });
                    });
                }
                ui.add_space(10.0);
                ui.separator();
                widgets::section_title(ui, "How a boost works");
                for (i, line) in [
                    "Switches to performance power mode, if you allow it.",
                    "Closes only the apps on your list. System processes are protected.",
                    "Frees memory, and can flush the DNS cache.",
                    "Launches the game and raises its priority once it starts.",
                    "When the game closes, puts everything back the way it was.",
                ]
                .iter()
                .enumerate()
                {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}", i + 1)).font(FontId::new(13.0, theme::bold())).color(pal.a));
                        ui.label(RichText::new(*line).color(TEXT_DIM).size(13.0));
                    });
                }
            });
        });
    }
}
