mod audio;
mod db;
mod i18n;
mod icon;
mod library;
mod models;
mod tray;
mod ui;

use eframe::egui;

use crate::ui::WalkmanApp;

fn main() -> eframe::Result<()> {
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

    eframe::run_native(
        "FerriWalk",
        options,
        Box::new(|cc| Ok(Box::new(WalkmanApp::new(cc)))),
    )
}
