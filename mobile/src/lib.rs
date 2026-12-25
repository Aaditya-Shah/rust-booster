#![allow(dead_code)]
//! Rust Booster for phones: the same look as the desktop app, with the
//! features Android and iOS really allow.

#[path = "../../src/theme.rs"]
mod theme;
#[path = "../../src/widgets.rs"]
#[allow(dead_code)]
mod widgets;
#[path = "../../src/netcheck.rs"]
mod netcheck;

mod app;
mod config;
mod games;
mod monitor;
mod pages;
mod platform;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rust Booster")
            .with_app_id("rust-booster-mobile")
            // Phone-sized window for the desktop preview; ignored on phones.
            .with_inner_size([412.0, 892.0]),
        ..Default::default()
    }
}

#[cfg(not(target_os = "android"))]
pub fn run_native() -> eframe::Result {
    eframe::run_native("Rust Booster", options(), Box::new(|cc| Ok(Box::new(app::MobileApp::new(cc)))))
}

#[cfg(target_os = "android")]
pub fn run_native() -> eframe::Result {
    Ok(())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("RustBooster"));
    platform::set_android_app(app.clone());
    let mut opts = options();
    opts.android_app = Some(app);
    if let Err(e) = eframe::run_native("Rust Booster", opts, Box::new(|cc| Ok(Box::new(app::MobileApp::new(cc))))) {
        log::error!("Rust Booster stopped: {e}");
    }
}
