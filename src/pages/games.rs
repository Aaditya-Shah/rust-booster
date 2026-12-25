use crate::app::{Confirm, RustBooster};
use crate::config::{BoostProfile, GameSource, LogKind};
use crate::theme::{self, alpha, Palette, BORDER, TEXT, TEXT_DIM, TEXT_FAINT};
use crate::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Margin, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ic;

const FILTERS: [&str; 6] = ["All", "Favorites", "Steam", "Epic", "GOG", "Added by you"];

impl RustBooster {
    pub fn page_games(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        ui.horizontal(|ui| {
            let search = egui::TextEdit::singleline(&mut self.game_search)
                .hint_text(format!("{}  Search your games", ic::MAGNIFYING_GLASS))
                .desired_width(260.0)
                .margin(Margin::symmetric(10, 8));
            ui.add(search);
            for (i, f) in FILTERS.iter().enumerate() {
                let sel = self.game_filter == i as u8;
                let txt = RichText::new(*f).color(if sel { Color32::WHITE } else { TEXT_DIM });
                let b = egui::Button::new(txt).fill(if sel { alpha(pal.a, 0.35) } else { theme::CARD }).corner_radius(CornerRadius::same(255));
                if ui.add(b).clicked() {
                    self.game_filter = i as u8;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::primary_button(ui, &format!("{}  Add a game", ic::PLUS), pal, 0.0).clicked() {
                    self.add_game_dialog();
                }
                let scan = if self.scanning { format!("{}  Scanning…", ic::SPINNER) } else { format!("{}  Scan", ic::ARROWS_CLOCKWISE) };
                if widgets::ghost_button(ui, &scan).clicked() {
                    self.scan_games();
                }
            });
        });
        ui.add_space(14.0);

        let q = self.game_search.to_lowercase();
        let mut list: Vec<usize> = (0..self.cfg.games.len())
            .filter(|&i| {
                let g = &self.cfg.games[i];
                let fm = match self.game_filter {
                    1 => g.favorite,
                    2 => g.source == GameSource::Steam,
                    3 => g.source == GameSource::Epic,
                    4 => g.source == GameSource::Gog,
                    5 => g.source == GameSource::Manual,
                    _ => true,
                };
                fm && (q.is_empty() || g.name.to_lowercase().contains(&q))
            })
            .collect();
        list.sort_by_key(|&i| (!self.cfg.games[i].favorite, std::cmp::Reverse(self.cfg.games[i].last_played.unwrap_or(0))));

        if self.cfg.games.is_empty() {
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::empty_state(
                    ui,
                    ic::GAME_CONTROLLER,
                    if self.scanning { "Looking for your games…" } else { "No games found yet" },
                    "Rust Booster looks in Steam, Epic Games and GOG. You can also add any game's program yourself.",
                );
                ui.vertical_centered(|ui| {
                    if widgets::primary_button(ui, &format!("{}  Add a game", ic::PLUS), pal, 160.0).clicked() {
                        self.add_game_dialog();
                    }
                });
                ui.add_space(10.0);
            });
            return;
        }
        if list.is_empty() {
            widgets::empty_state(ui, ic::MAGNIFYING_GLASS, "No matches", "Try another search or filter.");
            return;
        }

        let tile_w = 188.0;
        let gap = 16.0;
        let cols = (((ui.available_width() + gap) / (tile_w + gap)).floor() as usize).max(1);
        let tile_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let mut action: Option<(usize, u8)> = None;
        for chunk in list.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &i in chunk {
                    if let Some(a) = self.game_tile(ui, i, tile_w, pal) {
                        action = Some((i, a));
                    }
                }
            });
            ui.add_space(gap);
        }
        if let Some((i, a)) = action {
            let g = self.cfg.games[i].clone();
            match a {
                0 => self.request_boost(Some(g)),
                1 => self.launch_plain(&g),
                2 => {
                    self.cfg.games[i].favorite = !self.cfg.games[i].favorite;
                    self.cfg.save();
                }
                3 => self.edit_profile = Some(g.id.clone()),
                4 => {
                    if let Some(d) = &g.install_dir {
                        let _ = crate::platform::open_url(&d.display().to_string());
                    }
                }
                5 => self.confirm = Some(Confirm::RemoveGame(g.id.clone())),
                _ => {}
            }
        }
    }

    /// Returns an action: 0 boost, 1 play, 2 favorite, 3 profile, 4 folder, 5 remove.
    fn game_tile(&mut self, ui: &mut Ui, i: usize, w: f32, pal: Palette) -> Option<u8> {
        let g = &self.cfg.games[i];
        let h = w * 1.18;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let hover = ui.ctx().animate_bool_with_time(Id::unique(("tile", &g.id)), resp.hovered() || resp.context_menu_opened(), 0.15);
        let lift = if self.anim() { hover * 4.0 } else { 0.0 };
        let rect = rect.translate(vec2(0.0, -lift));
        let p = ui.painter();
        p.rect_filled(rect.translate(vec2(0.0, 8.0 + lift)), CornerRadius::same(18), Color32::from_black_alpha((50.0 + 60.0 * hover) as u8));
        let art = egui::Rect::from_min_size(rect.min, vec2(w, h - 62.0));
        let clip = p.with_clip_rect(art);
        widgets::game_art(&clip, art, &g.name, hover);
        // round the art's top corners by painting the card over the rest
        p.rect(rect, CornerRadius::same(16), Color32::TRANSPARENT, Stroke::new(1.0, theme::lerp(BORDER, pal.a, hover)), egui::StrokeKind::Inside);
        let info = egui::Rect::from_min_max(pos2(rect.left(), art.bottom()), rect.max);
        p.rect_filled(info.shrink(0.5), CornerRadius { nw: 0, ne: 0, sw: 16, se: 16 }, theme::CARD);
        // mask the corners of the art
        widgets::inverse_corner(p, rect.left_top(), 1.0, 1.0, 16.0, theme::BG);
        widgets::inverse_corner(p, rect.right_top(), -1.0, 1.0, 16.0, theme::BG);
        let name_galley = p.layout(g.name.clone(), FontId::new(14.0, theme::bold()), TEXT, w - 24.0);
        let name_h = name_galley.size().y.min(36.0);
        p.with_clip_rect(info.shrink(2.0)).galley(pos2(info.left() + 12.0, info.top() + 10.0), name_galley, TEXT);
        let sub = match g.play_count {
            0 => g.source.label().to_string(),
            n => format!("{} · played {n}×", g.source.label()),
        };
        p.text(pos2(info.left() + 12.0, info.top() + 14.0 + name_h), Align2::LEFT_TOP, sub, FontId::proportional(11.5), TEXT_FAINT);
        // favorite star
        let star_c = rect.right_top() + vec2(-20.0, 20.0);
        let star_rect = egui::Rect::from_center_size(star_c, vec2(28.0, 28.0));
        let fav = g.favorite;
        if fav || hover > 0.01 {
            p.circle_filled(star_c, 14.0, Color32::from_black_alpha(90));
            p.text(star_c, Align2::CENTER_CENTER, if fav { ic::STAR } else { ic::STAR }, FontId::proportional(16.0), if fav { theme::WARN } else { Color32::WHITE });
        }
        if self.session.as_ref().and_then(|s| s.game.as_ref()).map(|sg| sg.id == g.id).unwrap_or(false) {
            let b = egui::Rect::from_min_size(rect.left_top() + vec2(10.0, 10.0), vec2(74.0, 22.0));
            p.rect_filled(b, CornerRadius::same(255), theme::GOOD);
            p.text(b.center(), Align2::CENTER_CENTER, "BOOSTED", FontId::new(10.5, theme::bold()), Color32::BLACK);
        }
        // play button on hover
        let mut out = None;
        if hover > 0.01 {
            let br = egui::Rect::from_center_size(art.center() + vec2(0.0, art.height() * 0.28), vec2(w - 40.0, 34.0));
            let bcol = alpha(pal.a, 0.92 * hover);
            p.rect_filled(br, CornerRadius::same(255), bcol);
            p.text(br.center(), Align2::CENTER_CENTER, format!("{}  Boost & Play", ic::LIGHTNING), FontId::new(13.5, theme::bold()), alpha(Color32::WHITE, hover));
            if resp.clicked() {
                let pos = resp.interact_pointer_pos().unwrap_or_default();
                if star_rect.contains(pos) {
                    out = Some(2);
                } else if br.contains(pos) {
                    out = Some(0);
                }
            }
        }
        if resp.double_clicked() {
            out = Some(0);
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.context_menu(|ui| {
            if ui.button(format!("{}  Boost & Play", ic::LIGHTNING)).clicked() {
                out = Some(0);
                ui.close();
            }
            if ui.button(format!("{}  Play without boost", ic::PLAY)).clicked() {
                out = Some(1);
                ui.close();
            }
            if ui.button(format!("{}  Boost profile…", ic::SLIDERS_HORIZONTAL)).clicked() {
                out = Some(3);
                ui.close();
            }
            if ui.button(format!("{}  {}", ic::STAR, if fav { "Remove from favorites" } else { "Add to favorites" })).clicked() {
                out = Some(2);
                ui.close();
            }
            if ui.button(format!("{}  Open install folder", ic::FOLDER_OPEN)).clicked() {
                out = Some(4);
                ui.close();
            }
            ui.separator();
            if ui.button(format!("{}  Remove from library", ic::TRASH)).clicked() {
                out = Some(5);
                ui.close();
            }
        });
        out
    }

    pub fn add_game_dialog(&mut self) {
        let mut dlg = rfd::FileDialog::new().set_title("Choose a game's program");
        if cfg!(windows) {
            dlg = dlg.add_filter("Programs", &["exe", "lnk", "bat"]);
        }
        if let Some(path) = dlg.pick_file() {
            let g = crate::games::manual_game(&path);
            if self.cfg.games.iter().any(|x| x.id == g.id) {
                self.toast(LogKind::Info, format!("{} is already in your library.", g.name));
                return;
            }
            self.log_toast(LogKind::Info, format!("Added {} to your library.", g.name));
            self.cfg.games.push(g);
            self.cfg.games.sort_by_key(|g| g.name.to_lowercase());
            self.cfg.save();
        }
    }

    /// Per-game boost profile window.
    pub fn profile_editor(&mut self, ctx: &egui::Context) {
        let Some(id) = self.edit_profile.clone() else { return };
        let Some(game) = self.cfg.games.iter().find(|g| g.id == id).cloned() else {
            self.edit_profile = None;
            return;
        };
        let pal = self.pal();
        let mut has_custom = self.cfg.profiles.contains_key(&id);
        let mut prof = self.cfg.profile_for(Some(&id));
        let mut name = game.name.clone();
        let mut close = false;
        let frame = egui::Frame::new().fill(theme::CARD).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(18)).inner_margin(Margin::same(24));
        let resp = egui::Modal::new(Id::unique("profile")).frame(frame).backdrop_color(Color32::from_black_alpha(170)).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
                let clip = ui.painter().with_clip_rect(r);
                widgets::game_art(&clip, r, &game.name, 0.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Boost profile").color(TEXT_DIM).size(12.0));
                    ui.add(egui::TextEdit::singleline(&mut name).font(FontId::new(18.0, theme::bold())).frame(egui::Frame::NONE).desired_width(400.0));
                    ui.label(RichText::new(format!("{} · {} min played with Rust Booster", game.source.label(), game.total_minutes)).color(TEXT_FAINT).size(12.0));
                });
            });
            ui.add_space(14.0);
            widgets::toggle_row(ui, &mut has_custom, "Use a custom profile for this game", "Off means it uses your default boost settings from the Boost page.", pal);
            ui.separator();
            ui.add_enabled_ui(has_custom, |ui| {
                profile_controls(ui, &mut prof, pal, &mut self.new_close_name);
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::primary_button(ui, "Done", pal, 100.0).clicked() {
                        close = true;
                    }
                });
            });
        });
        if let Some(g) = self.cfg.games.iter_mut().find(|g| g.id == id) {
            if !name.trim().is_empty() {
                g.name = name;
            }
        }
        if has_custom {
            self.cfg.profiles.insert(id.clone(), prof);
        } else {
            self.cfg.profiles.remove(&id);
        }
        if close || resp.should_close() {
            self.edit_profile = None;
            self.cfg.save();
        }
    }
}

/// Shared by the per-game window and the Boost page.
pub fn profile_controls(ui: &mut Ui, prof: &mut BoostProfile, pal: Palette, new_name: &mut String) {
    widgets::toggle_row(ui, &mut prof.performance_power, "Switch to performance power mode", "Restored when the boost ends.", pal);
    widgets::toggle_row(ui, &mut prof.high_priority, "Give the game high CPU priority", "Set once the game's process starts.", pal);
    widgets::toggle_row(ui, &mut prof.clean_memory, "Free up memory before launch", crate::platform::memory_clean_description(), pal);
    widgets::toggle_row(ui, &mut prof.flush_dns, "Flush the DNS cache", "Can help if a game's servers recently moved.", pal);
    if cfg!(target_os = "linux") {
        widgets::toggle_row(ui, &mut prof.use_gamemode, "Launch through Feral GameMode", "Used for games started from their program file, when gamemoderun is installed.", pal);
    }
    widgets::toggle_row(ui, &mut prof.restore_on_exit, "End the boost when the game closes", "Everything is put back automatically.", pal);
    widgets::toggle_row(ui, &mut prof.close_apps, "Close background apps", "Only the apps in the list below, never system processes.", pal);
    if prof.close_apps {
        widgets::toggle_row(ui, &mut prof.relaunch_closed_apps, "Reopen closed apps afterwards", "Starts them again when the boost ends.", pal);
        ui.add_space(6.0);
        ui.label(RichText::new("Apps to close").color(TEXT).size(13.0));
        ui.horizontal_wrapped(|ui| {
            let mut remove = None;
            for (i, n) in prof.apps_to_close.iter().enumerate() {
                let chip = egui::Button::new(RichText::new(format!("{n}  {}", ic::X)).size(12.5).color(TEXT))
                    .fill(theme::CARD_HI)
                    .corner_radius(CornerRadius::same(255));
                if ui.add(chip).on_hover_text("Remove from the list").clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                prof.apps_to_close.remove(i);
            }
        });
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(new_name).hint_text("Add a process name, e.g. spotify").desired_width(240.0));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(format!("{} Add", ic::PLUS)).clicked() || enter) && !new_name.trim().is_empty() {
                let n = crate::boost::norm_name(new_name);
                if crate::boost::is_protected(&n) {
                    *new_name = String::new();
                } else if !prof.apps_to_close.contains(&n) {
                    prof.apps_to_close.push(n);
                    new_name.clear();
                }
            }
            ui.menu_button(format!("{} Suggestions", ic::LIGHTBULB), |ui| {
                for (n, label) in crate::boost::suggestions() {
                    let mut on = prof.apps_to_close.iter().any(|x| x == n);
                    if ui.checkbox(&mut on, label).changed() {
                        if on {
                            prof.apps_to_close.push(n.to_string());
                        } else {
                            prof.apps_to_close.retain(|x| x != n);
                        }
                    }
                }
            });
        });
    }
}
