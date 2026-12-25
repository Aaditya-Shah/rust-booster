//! Custom painted widgets: gauges, charts, switches and buttons.

use crate::theme::{self, alpha, lerp, Palette, BORDER, CARD_HI, TEXT, TEXT_DIM, TEXT_FAINT};
use egui::epaint::{Mesh, PathShape, PathStroke, Vertex, WHITE_UV};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};
use std::collections::VecDeque;
use std::f32::consts::TAU;

pub fn anim(ui: &Ui, id: Id, target: f32, enabled: bool) -> f32 {
    if enabled { ui.ctx().animate_value_with_time(id, target, 0.45) } else { target }
}

/// A circular gauge with a gradient arc.
pub fn ring_gauge(ui: &mut Ui, id: &str, value: Option<f32>, title: &str, center_text: &str, sub: &str, pal: Palette, size: f32, animate: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size + 26.0), Sense::hover());
    let painter = ui.painter_at(rect.expand(4.0));
    let c = pos2(rect.center().x, rect.top() + size / 2.0);
    let r = size / 2.0 - 10.0;
    let thick = (size * 0.075).max(7.0);
    let v = anim(ui, Id::unique(("ring", id)), value.unwrap_or(0.0).clamp(0.0, 100.0), animate) / 100.0;

    // track
    painter.circle_stroke(c, r, Stroke::new(thick, CARD_HI));
    let start = -TAU * 0.25;
    if value.is_some() && v > 0.002 {
        let segs = (90.0 * v).max(6.0) as usize;
        let mut prev: Option<Pos2> = None;
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let ang = start + TAU * v * t;
            let p = c + vec2(ang.cos(), ang.sin()) * r;
            if let Some(pp) = prev {
                let col = lerp(pal.a, pal.b, t);
                painter.line_segment([pp, p], Stroke::new(thick, col));
            }
            prev = Some(p);
        }
        // rounded caps + glow at the tip
        let p0 = c + vec2(start.cos(), start.sin()) * r;
        painter.circle_filled(p0, thick / 2.0, pal.a);
        let end = start + TAU * v;
        let p1 = c + vec2(end.cos(), end.sin()) * r;
        painter.circle_filled(p1, thick * 1.1, alpha(pal.b, 0.25));
        painter.circle_filled(p1, thick / 2.0, pal.b);
    }
    painter.text(c - vec2(0.0, 4.0), Align2::CENTER_CENTER, center_text, FontId::new(size * 0.17, theme::bold()), TEXT);
    painter.text(c + vec2(0.0, size * 0.13), Align2::CENTER_CENTER, sub, FontId::proportional(11.5), TEXT_DIM);
    painter.text(pos2(c.x, rect.bottom() - 9.0), Align2::CENTER_CENTER, title, FontId::new(13.0, theme::bold()), TEXT_DIM);
    resp
}

/// Smooth area chart with a fading gradient fill.
pub fn area_chart(ui: &mut Ui, data: &VecDeque<f32>, max: Option<f32>, color: Color32, height: f32) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    let painter = ui.painter_at(rect);
    // grid lines
    for i in 1..4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        painter.hline(rect.x_range(), y, Stroke::new(1.0, alpha(BORDER, 0.5)));
    }
    if data.len() < 2 {
        return resp;
    }
    let maxv = max.unwrap_or_else(|| data.iter().cloned().fold(0.0f32, f32::max).max(1.0) * 1.15);
    let n = crate::monitor::HISTORY.max(data.len());
    let step = rect.width() / (n - 1) as f32;
    let off = (n - data.len()) as f32 * step;
    let pts: Vec<Pos2> = data
        .iter()
        .enumerate()
        .map(|(i, v)| pos2(rect.left() + off + i as f32 * step, rect.bottom() - (v / maxv).clamp(0.0, 1.0) * (rect.height() - 2.0)))
        .collect();
    let mut mesh = Mesh::default();
    for (i, p) in pts.iter().enumerate() {
        let top = Vertex { pos: *p, uv: WHITE_UV, color: alpha(color, 0.30) };
        let bot = Vertex { pos: pos2(p.x, rect.bottom()), uv: WHITE_UV, color: alpha(color, 0.0) };
        mesh.vertices.push(top);
        mesh.vertices.push(bot);
        if i > 0 {
            let b = (i as u32) * 2;
            mesh.indices.extend_from_slice(&[b - 2, b - 1, b, b - 1, b + 1, b]);
        }
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::Path(PathShape { points: pts.clone(), closed: false, fill: Color32::TRANSPARENT, stroke: PathStroke::new(2.0, color) }));
    if let Some(last) = pts.last() {
        painter.circle_filled(*last, 6.0, alpha(color, 0.25));
        painter.circle_filled(*last, 3.0, color);
    }
    resp
}

/// A thin rounded bar.
pub fn bar(ui: &mut Ui, frac: f32, color: Color32, height: f32) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    let r = CornerRadius::same((height / 2.0) as u8);
    ui.painter().rect_filled(rect, r, CARD_HI);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let mut fr = rect;
        fr.set_width((rect.width() * f).max(height));
        ui.painter().rect_filled(fr, r, color);
    }
    resp
}

#[allow(dead_code)]
pub fn gradient_bar(ui: &mut Ui, frac: f32, pal: Palette, height: f32) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same((height / 2.0) as u8), CARD_HI);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let mut fr = rect;
        fr.set_width((rect.width() * f).max(height));
        gradient_rect(ui.painter(), fr.shrink2(vec2(height / 2.0, 0.0)), pal.a, lerp(pal.a, pal.b, f));
        ui.painter().circle_filled(pos2(fr.left() + height / 2.0, fr.center().y), height / 2.0, pal.a);
        ui.painter().circle_filled(pos2(fr.right() - height / 2.0, fr.center().y), height / 2.0, lerp(pal.a, pal.b, f));
    }
    resp
}

pub fn gradient_rect(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    let mut mesh = Mesh::default();
    let v = |p: Pos2, c: Color32| Vertex { pos: p, uv: WHITE_UV, color: c };
    mesh.vertices.push(v(rect.left_top(), left));
    mesh.vertices.push(v(rect.right_top(), right));
    mesh.vertices.push(v(rect.right_bottom(), right));
    mesh.vertices.push(v(rect.left_bottom(), left));
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

/// Animated on/off switch.
pub fn switch(ui: &mut Ui, on: &mut bool, pal: Palette) -> Response {
    let size = vec2(42.0, 24.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.18);
    let bg = lerp(CARD_HI, pal.a, t);
    let r = CornerRadius::same(12);
    ui.painter().rect(rect, r, bg, Stroke::new(1.0, if *on { alpha(pal.a, 0.0) } else { BORDER }), egui::StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    let knob = if resp.hovered() { 9.5 } else { 9.0 };
    ui.painter().circle_filled(pos2(x, rect.center().y + 1.0), knob, Color32::from_black_alpha(60));
    ui.painter().circle_filled(pos2(x, rect.center().y), knob, Color32::WHITE);
    resp
}

/// The main call-to-action button: a glowing gradient pill.
pub fn primary_button(ui: &mut Ui, text: &str, pal: Palette, min_width: f32) -> Response {
    let font = FontId::new(14.5, theme::bold());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = vec2((galley.size().x + 36.0).max(min_width), 40.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
    let p = ui.painter();
    let glow = rect.expand(2.0 + hover * 4.0);
    p.rect_filled(glow, CornerRadius::same(14), alpha(pal.a, 0.10 + hover * 0.15));
    let r = rect.height() / 2.0;
    let pressed = resp.is_pointer_button_down_on();
    let inner = if pressed { rect.shrink(1.0) } else { rect };
    let left = lerp(pal.a, Color32::WHITE, hover * 0.12);
    let right = lerp(pal.b, Color32::WHITE, hover * 0.12);
    gradient_rect(p, inner.shrink2(vec2(r, 0.0)), left, right);
    p.circle_filled(pos2(inner.left() + r, inner.center().y), inner.height() / 2.0, left);
    p.circle_filled(pos2(inner.right() - r, inner.center().y), inner.height() / 2.0, right);
    p.galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A quiet secondary button.
pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(egui::RichText::new(text).color(TEXT)).corner_radius(CornerRadius::same(10)).min_size(vec2(0.0, 34.0)))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(Color32::WHITE))
            .fill(Color32::from_rgb(170, 50, 58))
            .corner_radius(CornerRadius::same(10))
            .min_size(vec2(0.0, 34.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = FontId::new(11.0, theme::bold());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let size = galley.size() + vec2(14.0, 6.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(255), alpha(color, 0.14));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    resp
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(FontId::new(16.0, theme::bold())).color(TEXT));
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text.into()).color(TEXT_DIM))
}

pub fn faint(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text.into()).color(TEXT_FAINT).size(12.0))
}

/// Big number + caption tile.
pub fn stat(ui: &mut Ui, icon: &str, value: &str, caption: &str, color: Color32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(12), alpha(color, 0.14));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(20.0), color);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(egui::RichText::new(value).font(FontId::new(18.0, theme::bold())).color(TEXT));
            ui.label(egui::RichText::new(caption).size(12.0).color(TEXT_DIM));
        });
    });
}

/// Draws the Rust Booster mark: a hexagon with a lightning bolt.
pub fn logo(painter: &egui::Painter, center: Pos2, size: f32, pal: Palette) {
    let r = size / 2.0;
    let hex: Vec<Pos2> = (0..6)
        .map(|i| {
            let a = TAU / 6.0 * i as f32 - TAU / 4.0;
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    painter.add(Shape::convex_polygon(hex.clone(), alpha(pal.a, 0.18), Stroke::NONE));
    let mut closed = hex.clone();
    closed.push(hex[0]);
    painter.add(Shape::line(closed, Stroke::new(size * 0.06, pal.a)));
    let s = size / 24.0;
    let bolt = |x: f32, y: f32| center + vec2(x * s, y * s);
    let top = vec![bolt(2.0, -8.0), bolt(-5.0, 1.5), bolt(-0.5, 1.5)];
    let bot = vec![bolt(0.5, -1.5), bolt(5.0, -1.5), bolt(-2.0, 8.0)];
    painter.add(Shape::convex_polygon(top, pal.b, Stroke::NONE));
    painter.add(Shape::convex_polygon(bot, pal.b, Stroke::NONE));
    painter.add(Shape::convex_polygon(vec![bolt(-0.5, 1.5), bolt(0.5, -1.5), bolt(2.6, -1.5), bolt(-2.6, 1.5)], pal.b, Stroke::NONE));
}

/// Coloured tile with a game's initials, used when no art is available.
pub fn game_art(painter: &egui::Painter, rect: Rect, name: &str, hover: f32) {
    let hue = crate::games::hue_of(name);
    let c1: Color32 = egui::ecolor::Hsva::new(hue, 0.65, 0.55, 1.0).into();
    let c2: Color32 = egui::ecolor::Hsva::new((hue + 0.12) % 1.0, 0.75, 0.30, 1.0).into();
    let mut mesh = Mesh::default();
    let v = |p: Pos2, c: Color32| Vertex { pos: p, uv: WHITE_UV, color: c };
    mesh.vertices.push(v(rect.left_top(), c1));
    mesh.vertices.push(v(rect.right_top(), lerp(c1, c2, 0.5)));
    mesh.vertices.push(v(rect.right_bottom(), c2));
    mesh.vertices.push(v(rect.left_bottom(), lerp(c1, c2, 0.5)));
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
    // decorative rings
    let cc = rect.right_top() + vec2(-rect.width() * 0.15, rect.height() * 0.2);
    painter.circle_stroke(cc, rect.width() * 0.45, Stroke::new(18.0, Color32::from_white_alpha(10)));
    painter.circle_stroke(cc, rect.width() * 0.22, Stroke::new(10.0, Color32::from_white_alpha(14)));
    let ini = crate::games::initials(name);
    painter.text(
        rect.center() - vec2(0.0, 6.0 + hover * 4.0),
        Align2::CENTER_CENTER,
        ini,
        FontId::new(rect.width() * 0.26, theme::bold()),
        Color32::from_white_alpha(230),
    );
}

pub fn empty_state(ui: &mut Ui, icon: &str, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(30.0);
        ui.label(egui::RichText::new(icon).size(46.0).color(TEXT_FAINT));
        ui.add_space(6.0);
        ui.label(egui::RichText::new(title).font(FontId::new(17.0, theme::bold())).color(TEXT));
        ui.label(egui::RichText::new(body).color(TEXT_DIM));
        ui.add_space(20.0);
    });
}

pub fn toggle_row(ui: &mut Ui, on: &mut bool, title: &str, desc: &str, pal: Palette) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 60.0).max(120.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(egui::RichText::new(title).color(TEXT));
            if !desc.is_empty() {
                ui.label(egui::RichText::new(desc).size(12.0).color(TEXT_DIM));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if switch(ui, on, pal).changed() {
                changed = true;
            }
        });
    });
    changed
}

/// Paints the area outside a rounded corner, so square content looks rounded.
pub fn inverse_corner(painter: &egui::Painter, c: Pos2, sx: f32, sy: f32, r: f32, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex { pos: c, uv: WHITE_UV, color });
    let center = c + vec2(sx * r, sy * r);
    let n = 10;
    for k in 0..=n {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / n as f32;
        // from the top edge point to the side edge point
        let p = center + vec2(-sx * r * a.sin(), -sy * r * a.cos());
        mesh.vertices.push(Vertex { pos: p, uv: WHITE_UV, color });
        if k > 0 {
            mesh.indices.extend_from_slice(&[0, k as u32, k as u32 + 1]);
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[allow(dead_code)]
pub fn size2(x: f32, y: f32) -> Vec2 {
    vec2(x, y)
}
