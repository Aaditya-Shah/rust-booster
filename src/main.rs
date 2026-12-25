#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod boost;
mod config;
mod demo;
mod games;
mod monitor;
mod netcheck;
mod pages;
mod platform;
mod theme;
mod tweaks;
mod widgets;

/// Draws the app icon (hexagon + lightning bolt) as RGBA pixels.
fn icon(size: u32) -> egui::IconData {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let c = s / 2.0;
    let r = s * 0.47;
    let inside_hex = |x: f32, y: f32| {
        let (dx, dy) = ((x - c).abs(), (y - c).abs());
        // pointy-top hexagon
        dx <= r * 0.866 && dx * 0.577 + dy <= r
    };
    let tri = |p: (f32, f32), a: (f32, f32), b: (f32, f32), cc: (f32, f32)| {
        let sgn = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1);
        let (d1, d2, d3) = (sgn(p, a, b), sgn(p, b, cc), sgn(p, cc, a));
        !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
    };
    let k = s / 24.0;
    let pt = |x: f32, y: f32| (c + x * k, c + y * k);
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = ((y * size + x) * 4) as usize;
            if !inside_hex(fx, fy) {
                continue;
            }
            let t = fy / s;
            let (r0, g0, b0) = (255.0, 96.0 + 40.0 * t, 54.0);
            let bolt = tri((fx, fy), pt(2.5, -9.0), pt(-6.0, 1.8), pt(-0.2, 1.8))
                || tri((fx, fy), pt(0.2, -1.8), pt(6.0, -1.8), pt(-2.5, 9.0))
                || tri((fx, fy), pt(-0.6, 1.8), pt(0.6, -1.8), pt(3.0, -1.8))
                || tri((fx, fy), pt(-0.6, 1.8), pt(-3.0, 1.8), pt(0.6, -1.8));
            let (cr, cg, cb) = if bolt { (255.0, 236.0, 200.0) } else { (r0 * 0.9, g0 * 0.9, b0) };
            rgba[i] = cr as u8;
            rgba[i + 1] = cg as u8;
            rgba[i + 2] = cb as u8;
            rgba[i + 3] = 255;
        }
    }
    egui::IconData { rgba, width: size, height: size }
}

fn main() -> eframe::Result {
    // `--export-icon=<file.pam>` writes the app icon, used when packaging.
    if let Some(path) = std::env::args().find_map(|a| a.strip_prefix("--export-icon=").map(String::from)) {
        let ic = icon(1024);
        let mut out = format!("P7\nWIDTH {0}\nHEIGHT {0}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", ic.width).into_bytes();
        out.extend_from_slice(&ic.rgba);
        std::fs::write(path, out).expect("write icon");
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rust Booster")
            .with_app_id("rust-booster")
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([1040.0, 680.0])
            .with_icon(icon(128)),
        ..Default::default()
    };
    eframe::run_native("Rust Booster", options, Box::new(|cc| Ok(Box::new(app::RustBooster::new(cc)))))
}
