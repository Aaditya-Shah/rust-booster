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
    #[allow(unused_mut)]
    let mut o = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rust Booster")
            .with_app_id("rust-booster-mobile")
            // Phone-sized window for the desktop preview; ignored on phones.
            .with_inner_size([412.0, 892.0]),
        ..Default::default()
    };
    // Ask the GPU only for what it has. The iPhone Simulator, for one, offers
    // less than wgpu's defaults, and asking for more stops the app at start.
    #[cfg(target_os = "ios")]
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(c) = &mut o.wgpu_options.wgpu_setup {
        c.device_descriptor = std::sync::Arc::new(|adapter| eframe::wgpu::DeviceDescriptor {
            label: Some("Rust Booster"),
            required_limits: adapter.limits(),
            ..Default::default()
        });
    }
    o
}

/// Prints log lines to stderr (seen in Xcode, the Simulator console and terminals).
#[cfg(not(target_os = "android"))]
struct StderrLog;

#[cfg(not(target_os = "android"))]
impl log::Log for StderrLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn || (m.level() <= log::Level::Info && (m.target().starts_with("eframe") || m.target().starts_with("egui")))
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            eprintln!("[{}] {}: {}", r.level(), r.target(), r.args());
        }
    }
    fn flush(&self) {}
}

#[cfg(not(target_os = "android"))]
pub fn run_native() -> eframe::Result {
    static LOGGER: StderrLog = StderrLog;
    let _ = log::set_logger(&LOGGER).map(|()| log::set_max_level(log::LevelFilter::Info));
    std::panic::set_hook(Box::new(|p| eprintln!("Rust Booster panicked: {p}")));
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
