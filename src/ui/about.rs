use egui::{
    Align, Color32, Context, CornerRadius, FontId, Frame, Layout, Margin, RichText, ScrollArea,
    Stroke, Vec2,
};

use crate::i18n::{Language, THIRD_PARTY_CREDITS};

const REPO_URL: &str = "https://github.com/FerriTools/FerriWalk";

/// Renders the localized "About FerriWalk" modal dialog with license and third-party crate credits.
pub fn show_about_window(ctx: &Context, open: &mut bool, lang: Language) {
    if !*open {
        return;
    }
    let tr = lang.tr();
    let mut keep_open = *open;

    egui::Window::new(tr.about_title)
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(540.0, 460.0))
        .frame(
            Frame::new()
                .fill(Color32::from_rgb(20, 25, 36))
                .stroke(Stroke::new(1.2_f32, Color32::from_rgb(76, 118, 182)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("FERRIWALK")
                        .font(FontId::monospace(22.0))
                        .strong()
                        .color(Color32::from_rgb(236, 244, 255)),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .font(FontId::monospace(12.5))
                        .color(Color32::from_rgb(245, 174, 58)),
                );
            });

            ui.add_space(4.0);
            ui.label(
                RichText::new(tr.about_tagline)
                    .size(12.5)
                    .color(Color32::from_rgb(186, 198, 218)),
            );

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr.about_repo_label)
                        .size(12.0)
                        .color(Color32::from_rgb(142, 158, 182)),
                );
                ui.hyperlink_to(
                    RichText::new(REPO_URL)
                        .size(12.0)
                        .color(Color32::from_rgb(96, 174, 248)),
                    REPO_URL,
                );
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            // Project License section
            ui.label(
                RichText::new(tr.about_license_heading)
                    .font(FontId::monospace(12.5))
                    .strong()
                    .color(Color32::from_rgb(232, 238, 248)),
            );
            ui.add_space(3.0);
            Frame::new()
                .fill(Color32::from_rgb(26, 32, 46))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(tr.about_license_body)
                            .size(11.8)
                            .color(Color32::from_rgb(196, 208, 226)),
                    );
                });

            ui.add_space(10.0);

            // Third-party libraries & licenses table
            ui.label(
                RichText::new(tr.about_deps_heading)
                    .font(FontId::monospace(12.5))
                    .strong()
                    .color(Color32::from_rgb(232, 238, 248)),
            );
            ui.add_space(5.0);

            ScrollArea::vertical()
                .id_salt("about_credits_scroll")
                .max_height(190.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (idx, dep) in THIRD_PARTY_CREDITS.iter().enumerate() {
                        let row_bg = if idx % 2 == 0 {
                            Color32::from_rgb(24, 30, 42)
                        } else {
                            Color32::from_rgb(28, 35, 49)
                        };
                        Frame::new()
                            .fill(row_bg)
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.hyperlink_to(
                                        RichText::new(dep.name)
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgb(112, 182, 250)),
                                        dep.url,
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(dep.license)
                                                .font(FontId::monospace(10.5))
                                                .color(Color32::from_rgb(245, 186, 78)),
                                        );
                                    });
                                });
                                ui.label(
                                    RichText::new(dep.purpose)
                                        .size(11.0)
                                        .color(Color32::from_rgb(154, 168, 190)),
                                );
                            });
                        ui.add_space(3.0);
                    }
                });

            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(RichText::new(tr.about_close).size(12.5))
                    .clicked()
                {
                    *open = false;
                }
            });
        });

    if !keep_open {
        *open = false;
    }
}
