//! Colours, fonts and the egui style for Rust Booster's dark look.

use crate::config::Accent;
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(9, 11, 16);
pub const SIDEBAR: Color32 = Color32::from_rgb(13, 15, 22);
pub const CARD: Color32 = Color32::from_rgb(19, 22, 31);
pub const CARD_HI: Color32 = Color32::from_rgb(26, 30, 42);
pub const BORDER: Color32 = Color32::from_rgb(36, 41, 56);
pub const TEXT: Color32 = Color32::from_rgb(234, 238, 246);
pub const TEXT_DIM: Color32 = Color32::from_rgb(140, 149, 168);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(92, 100, 118);
pub const GOOD: Color32 = Color32::from_rgb(52, 211, 153);
pub const WARN: Color32 = Color32::from_rgb(251, 191, 36);
pub const BAD: Color32 = Color32::from_rgb(248, 113, 113);
pub const INFO: Color32 = Color32::from_rgb(96, 165, 250);

#[derive(Clone, Copy)]
pub struct Palette {
    pub a: Color32,
    pub b: Color32,
}

pub fn palette(accent: Accent) -> Palette {
    match accent {
        Accent::Ember => Palette { a: Color32::from_rgb(255, 96, 54), b: Color32::from_rgb(255, 184, 64) },
        Accent::Cyan => Palette { a: Color32::from_rgb(34, 211, 238), b: Color32::from_rgb(59, 130, 246) },
        Accent::Violet => Palette { a: Color32::from_rgb(167, 139, 250), b: Color32::from_rgb(236, 72, 153) },
        Accent::Lime => Palette { a: Color32::from_rgb(163, 230, 53), b: Color32::from_rgb(34, 197, 94) },
        Accent::Rose => Palette { a: Color32::from_rgb(251, 113, 133), b: Color32::from_rgb(244, 63, 94) },
    }
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Green → amber → red for a 0..100 load value.
pub fn load_color(v: f32) -> Color32 {
    if v < 60.0 {
        lerp(GOOD, WARN, v / 60.0)
    } else {
        lerp(WARN, BAD, (v - 60.0) / 40.0)
    }
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))),
    );
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    // Inter (subset without private-use glyphs), then icons, then egui's fallbacks.
    let rest: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f != "phosphor")
        .collect();
    let mut prop = vec!["inter".to_string(), "phosphor".to_string()];
    prop.extend(rest.iter().cloned());
    let mut b = vec!["inter-semibold".to_string(), "phosphor".to_string()];
    b.extend(rest);
    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(bold(), b);
    ctx.set_fonts(fonts);
}

pub fn apply_style(ctx: &egui::Context, accent: Accent, scale: f32) {
    let pal = palette(accent);
    ctx.set_pixels_per_point(native_ppp(ctx) * scale.clamp(0.75, 1.75));
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(26.0, bold())),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = CornerRadius::same(16);
        v.window_shadow = Shadow { offset: [0, 18], blur: 48, spread: 0, color: Color32::from_black_alpha(160) };
        v.popup_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(140) };
        v.menu_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = Color32::from_rgb(12, 14, 20);
        v.faint_bg_color = CARD_HI;
        v.hyperlink_color = pal.b;
        v.selection.bg_fill = alpha(pal.a, 0.35);
        v.selection.stroke = Stroke::new(1.0, pal.a);
        v.slider_trailing_fill = true;

        let r = CornerRadius::same(9);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = CARD;
        w.noninteractive.weak_bg_fill = CARD;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = CARD_HI;
        w.inactive.weak_bg_fill = CARD_HI;
        w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = Color32::from_rgb(34, 39, 54);
        w.hovered.weak_bg_fill = Color32::from_rgb(34, 39, 54);
        w.hovered.bg_stroke = Stroke::new(1.0, alpha(pal.a, 0.6));
        w.hovered.fg_stroke = Stroke::new(1.5, TEXT);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 1.0;
        w.active.bg_fill = alpha(pal.a, 0.45);
        w.active.weak_bg_fill = alpha(pal.a, 0.45);
        w.active.bg_stroke = Stroke::new(1.0, pal.a);
        w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
        w.active.corner_radius = r;
        w.open = w.hovered;
    });
}

fn native_ppp(ctx: &egui::Context) -> f32 {
    ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0)
}

/// A card whose content always stacks top-down, even inside a horizontal row.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    card_frame().show(ui, |ui| ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner)
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(18))
}
