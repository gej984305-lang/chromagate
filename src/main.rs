#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod i18n;
mod logic;
mod nvidia;
mod preview;
mod sys;
mod theme;
mod ui;
mod win;

fn log_crash(path: &std::path::Path, text: &str) {
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "ChromaGate {}: {text}", env!("CARGO_PKG_VERSION"));
    }
}

fn main() -> eframe::Result {
    if !win::single_instance() { return Ok(()); }
    i18n::init(None);
    let start_hidden = std::env::args().any(|a| a == "--tray");
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Into::into)).unwrap_or_else(|| std::path::PathBuf::from("."));
    let log = dir.join("crash.log");
    let panic_log = log.clone();
    std::panic::set_hook(Box::new(move |info| log_crash(&panic_log, &info.to_string())));
    let (shared, rx) = engine::new_shared(dir.join("config.json"));
    {
        let s = engine::lock(&shared);
        i18n::init(s.cfg.language.as_deref());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1340.0, 800.0]).with_min_inner_size([1100.0, 620.0])
            .with_icon(eframe::egui::IconData { rgba: include_bytes!("icon.rgba").to_vec(), width: 256, height: 256 }),
        ..Default::default()
    };
    let mut driver = None;
    let result = eframe::run_native(
        i18n::t().window_title,
        options,
        Box::new(|cc| {
            win::remember_window(cc);
            win::spawn_tray(shared.clone());
            driver = Some(engine::spawn_driver(shared.clone(), rx, cc.egui_ctx.clone()));
            engine::spawn_watcher(shared.clone(), cc.egui_ctx.clone());
            Ok(Box::new(ui::App::new(cc, shared.clone(), start_hidden)))
        }),
    );
    if let Some(driver) = driver {
        {
            let mut s = engine::lock(&shared);
            s.save();
            let _ = s.jobs.send(s.quit_job());
        }
        let _ = driver.join();
    }
    win::remove_tray();
    if let Err(e) = &result { log_crash(&log, &i18n::fmt1(i18n::t().err_window_start_fmt, e)); }
    result
}
