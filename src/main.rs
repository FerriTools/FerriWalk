mod audio;
mod db;
mod i18n;
mod icon;
mod library;
mod models;
mod tray;
mod ui;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use directories::ProjectDirs;
use eframe::egui;

use crate::ui::WalkmanApp;

fn crash_log_path() -> Option<PathBuf> {
    let dirs = ProjectDirs::from("com", "ferritools", "ferriwalk")?;
    let dir = dirs.config_dir();
    let _ = fs::create_dir_all(dir);
    Some(dir.join("crash.log"))
}

fn append_crash_log(message: &str) {
    eprintln!("{message}");
    if let Some(path) = crash_log_path()
        && let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path)
    {
        let _ = writeln!(file, "{message}");
    }
}

fn install_panic_logger() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        append_crash_log(&format!("[FerriWalk panic] {info}"));
        default_hook(info);
    }));
}

fn main() -> eframe::Result<()> {
    install_panic_logger();

    // Ensure Wayland compositors can resolve our app_id ("ferriwalk") to our FerriWalk icon.
    icon::ensure_wayland_desktop_entry();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(icon::APP_ID)
            .with_title("FerriWalk")
            .with_icon(icon::window_icon())
            .with_decorations(false)
            .with_transparent(true)
            .with_inner_size([1120.0, 680.0])
            .with_min_inner_size([432.0, 388.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    let result = eframe::run_native(
        "FerriWalk",
        options,
        Box::new(|cc| Ok(Box::new(WalkmanApp::new(cc)))),
    );

    if let Err(ref err) = result {
        append_crash_log(&format!("[FerriWalk startup error] {err}"));
    }

    result
}
