use std::collections::{BTreeSet, HashMap};

use egui::{
    Align, Color32, ComboBox, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, RichText,
    ScrollArea, Sense, Stroke, TextureHandle, Ui, Vec2,
};

use crate::i18n::{Language, Strings};
use crate::library::ScanProgress;
use crate::models::{Album, format_time};
use crate::ui::cassette::{CassetteRenderParams, paint_cassette, paint_cassette_case};
use crate::ui::icons::{
    hover_anim_t, paint_chevron_icon, paint_close_icon, paint_folder_plus_icon,
    paint_maximize_icon, paint_minimize_icon, paint_music_note_icon, paint_palette_icon,
    paint_refresh_icon, paint_search_icon, paint_trash_icon,
};

/// Filter by release format: full multi-track albums (jewel case) vs single tracks (bare cassette).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FormatFilter {
    #[default]
    All,
    AlbumsOnly,
    SinglesOnly,
}

impl FormatFilter {
    pub fn label(self, tr: &Strings) -> &'static str {
        match self {
            Self::All => tr.format_all,
            Self::AlbumsOnly => tr.format_albums,
            Self::SinglesOnly => tr.format_singles,
        }
    }
}

/// Sort order for the cassette library rack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    ArtistAsc,
    TitleAsc,
    YearDesc,
    YearAsc,
    TracksDesc,
    DurationDesc,
}

impl SortOrder {
    pub const ALL: [Self; 6] = [
        Self::ArtistAsc,
        Self::TitleAsc,
        Self::YearDesc,
        Self::YearAsc,
        Self::TracksDesc,
        Self::DurationDesc,
    ];

    pub fn label(self, tr: &Strings) -> &'static str {
        match self {
            Self::ArtistAsc => tr.sort_artist_asc,
            Self::TitleAsc => tr.sort_title_asc,
            Self::YearDesc => tr.sort_year_desc,
            Self::YearAsc => tr.sort_year_asc,
            Self::TracksDesc => tr.sort_tracks_desc,
            Self::DurationDesc => tr.sort_duration_desc,
        }
    }
}

/// Active search, filter, and sort state for the cassette library.
#[derive(Debug, Default, Clone)]
pub struct LibraryFilters {
    pub query: String,
    pub artist: Option<String>,
    pub year: Option<u32>,
    pub format: FormatFilter,
    pub sort: SortOrder,
}

impl LibraryFilters {
    pub fn has_active_filters(&self) -> bool {
        !self.query.trim().is_empty()
            || self.artist.is_some()
            || self.year.is_some()
            || self.format != FormatFilter::All
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.artist = None;
        self.year = None;
        self.format = FormatFilter::All;
    }
}

/// Actions emitted by the Cassette Library Rack & Tracklist UI.
#[derive(Debug, Clone)]
pub enum LibraryAction {
    AddFolder,
    AddFiles,
    RescanLibrary,
    ClearLibrary,
    /// Single click: inspect album's tracklist without changing the active Walkman cassette.
    InspectAlbum(usize),
    /// Double click (or load button): swap and play this cassette in the Walkman.
    LoadAlbum(usize),
    /// Click a track inside the inspected album's tracklist `(album_idx, track_idx)`.
    SelectTrack(usize, usize),
    CycleAlbumStyle(usize),
    ToggleTracklist,
    SetLanguage(Language),
    OpenAbout,
    MinimizeToTray,
    ToggleMaximize,
    CloseApp,
    DragWindow,
}

/// Renders the Cassette Library Rack on the right side of the window.
#[allow(clippy::too_many_arguments)]
pub fn show_library_panel(
    ui: &mut Ui,
    lang: Language,
    albums: &[Album],
    loaded_album_idx: Option<usize>,
    inspected_album_idx: Option<usize>,
    loaded_track_idx: usize,
    is_playing: bool,
    is_maximized: bool,
    tracklist_visible: bool,
    filters: &mut LibraryFilters,
    covers: &HashMap<String, TextureHandle>,
    scan_progress: Option<&ScanProgress>,
    status_message: Option<&str>,
) -> Vec<LibraryAction> {
    let mut actions = Vec::new();
    let is_scanning = scan_progress.is_some();
    let tr = lang.tr();

    // Title bar: ONLY the left title area is draggable (double-click toggles maximize)
    ui.horizontal(|ui| {
        let title_resp = ui
            .vertical(|ui| {
                ui.label(
                    RichText::new(tr.library_title)
                        .font(FontId::monospace(16.0))
                        .color(Color32::from_rgb(232, 238, 248))
                        .strong(),
                );
                let total_tracks: usize = albums.iter().map(|a| a.tracks.len()).sum();
                ui.label(
                    RichText::new(format!(
                        "{} {}  •  {} {}",
                        albums.len(),
                        tr.tapes_word,
                        total_tracks,
                        tr.tracks_word
                    ))
                    .size(12.0)
                    .color(Color32::from_rgb(142, 156, 178)),
                );
            })
            .response;

        let drag_zone = ui
            .interact(
                title_resp.rect,
                ui.scope_id().with("library_title_drag"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::Grab);
        if drag_zone.double_clicked() {
            actions.push(LibraryAction::ToggleMaximize);
        } else if drag_zone.drag_started() {
            actions.push(LibraryAction::DragWindow);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Custom borderless AnimateIcons window buttons: Close, Maximize/Restore, Minimize to Tray
            let (close_rect, close_resp) =
                ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
            let close_resp = close_resp.on_hover_cursor(CursorIcon::PointingHand);
            let close_bg = if close_resp.hovered() {
                Color32::from_rgb(204, 54, 62)
            } else {
                Color32::from_rgb(38, 44, 58)
            };
            let close_t = hover_anim_t(
                ui.ctx(),
                ui.scope_id().with("lib_close_anim"),
                close_resp.hovered(),
                0.5,
            );
            ui.painter()
                .rect_filled(close_rect, CornerRadius::same(5), close_bg);
            paint_close_icon(
                ui.painter(),
                close_rect.shrink(4.0),
                Color32::from_rgb(240, 244, 250),
                close_t,
            );
            if close_resp.on_hover_text(tr.walkman_close_tip).clicked() {
                actions.push(LibraryAction::CloseApp);
            }

            let (max_rect, max_resp) =
                ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
            let max_resp = max_resp.on_hover_cursor(CursorIcon::PointingHand);
            let max_bg = if max_resp.hovered() {
                Color32::from_rgb(56, 68, 92)
            } else {
                Color32::from_rgb(38, 44, 58)
            };
            let max_t = hover_anim_t(
                ui.ctx(),
                ui.scope_id().with("lib_max_anim"),
                max_resp.hovered(),
                0.55,
            );
            ui.painter()
                .rect_filled(max_rect, CornerRadius::same(5), max_bg);
            paint_maximize_icon(
                ui.painter(),
                max_rect.shrink(4.0),
                is_maximized,
                Color32::from_rgb(232, 238, 248),
                max_t,
            );
            if max_resp
                .on_hover_text(if is_maximized {
                    tr.walkman_restore_tip
                } else {
                    tr.walkman_maximize_tip
                })
                .clicked()
            {
                actions.push(LibraryAction::ToggleMaximize);
            }

            let (min_rect, min_resp) =
                ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
            let min_resp = min_resp.on_hover_cursor(CursorIcon::PointingHand);
            let min_bg = if min_resp.hovered() {
                Color32::from_rgb(56, 68, 92)
            } else {
                Color32::from_rgb(38, 44, 58)
            };
            let min_t = hover_anim_t(
                ui.ctx(),
                ui.scope_id().with("lib_min_anim"),
                min_resp.hovered(),
                0.5,
            );
            ui.painter()
                .rect_filled(min_rect, CornerRadius::same(5), min_bg);
            paint_minimize_icon(
                ui.painter(),
                min_rect.shrink(4.0),
                Color32::from_rgb(232, 238, 248),
                min_t,
            );
            if min_resp.on_hover_text(tr.walkman_minimize_tip).clicked() {
                actions.push(LibraryAction::MinimizeToTray);
            }

            ui.add_space(6.0);

            // About button
            if ui
                .button(RichText::new(tr.btn_about).size(11.5))
                .on_hover_text(tr.btn_about_tip)
                .clicked()
            {
                actions.push(LibraryAction::OpenAbout);
            }

            ui.add_space(4.0);

            // Language switcher pills: CA | ES | EN (right-to-left renders EN | ES | CA)
            for candidate in Language::ALL.into_iter().rev() {
                let active = candidate == lang;
                let btn = egui::Button::new(
                    RichText::new(candidate.code())
                        .font(FontId::monospace(10.5))
                        .color(if active {
                            Color32::from_rgb(252, 248, 240)
                        } else {
                            Color32::from_rgb(162, 176, 198)
                        }),
                )
                .fill(if active {
                    Color32::from_rgb(46, 96, 168)
                } else {
                    Color32::from_rgb(30, 36, 48)
                })
                .corner_radius(CornerRadius::same(4));
                if ui.add(btn).on_hover_text(candidate.native_name()).clicked() {
                    actions.push(LibraryAction::SetLanguage(candidate));
                }
            }
        });
    });

    ui.add_space(10.0);

    // Dedicated spacious action toolbar with larger AnimateIcons buttons
    ui.add_enabled_ui(!is_scanning, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            if paint_icon_action_button(
                ui,
                "btn_add_folder",
                tr.btn_add_folder,
                142.0,
                34.0,
                Color32::from_rgb(42, 92, 166),
                Color32::from_rgb(56, 114, 198),
                Color32::from_rgb(246, 250, 255),
                paint_folder_plus_icon,
            )
            .on_hover_text(tr.btn_add_folder_tip)
            .clicked()
            {
                actions.push(LibraryAction::AddFolder);
            }

            if paint_icon_action_button(
                ui,
                "btn_add_files",
                tr.btn_add_files,
                122.0,
                34.0,
                Color32::from_rgb(38, 48, 66),
                Color32::from_rgb(52, 66, 90),
                Color32::from_rgb(232, 238, 248),
                paint_music_note_icon,
            )
            .on_hover_text(tr.btn_add_files_tip)
            .clicked()
            {
                actions.push(LibraryAction::AddFiles);
            }

            if !albums.is_empty()
                && paint_icon_action_button(
                    ui,
                    "btn_rescan",
                    tr.btn_rescan,
                    126.0,
                    34.0,
                    Color32::from_rgb(34, 42, 56),
                    Color32::from_rgb(48, 60, 80),
                    Color32::from_rgb(216, 224, 238),
                    paint_refresh_icon,
                )
                .on_hover_text(tr.btn_rescan_tip)
                .clicked()
            {
                actions.push(LibraryAction::RescanLibrary);
            }

            if !albums.is_empty()
                && paint_icon_action_button(
                    ui,
                    "btn_clear",
                    tr.btn_clear,
                    92.0,
                    34.0,
                    Color32::from_rgb(52, 32, 38),
                    Color32::from_rgb(76, 42, 50),
                    Color32::from_rgb(242, 186, 192),
                    paint_trash_icon,
                )
                .on_hover_text(tr.btn_clear_tip)
                .clicked()
            {
                actions.push(LibraryAction::ClearLibrary);
            }
        });
    });

    ui.add_space(8.0);

    // Larger, prominent search box with vector magnifying glass + clear button
    Frame::new()
        .fill(Color32::from_rgb(28, 34, 46))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 68, 90)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon_rect, icon_resp) =
                    ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::hover());
                let search_t = hover_anim_t(
                    ui.ctx(),
                    ui.scope_id().with("lib_search_anim"),
                    icon_resp.hovered(),
                    0.85,
                );
                paint_search_icon(
                    ui.painter(),
                    icon_rect,
                    Color32::from_rgb(156, 174, 204),
                    search_t,
                );

                let clear_space = if filters.query.is_empty() { 4.0 } else { 30.0 };
                ui.add(
                    egui::TextEdit::singleline(&mut filters.query)
                        .font(FontId::proportional(14.0))
                        .frame(Frame::NONE)
                        .hint_text(tr.search_hint)
                        .desired_width((ui.available_width() - clear_space).max(80.0)),
                );

                if !filters.query.is_empty() {
                    let (clr_rect, clr_resp) =
                        ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
                    let clr_resp = clr_resp.on_hover_cursor(CursorIcon::PointingHand);
                    let clr_t = hover_anim_t(
                        ui.ctx(),
                        ui.scope_id().with("lib_clear_search_anim"),
                        clr_resp.hovered(),
                        0.45,
                    );
                    if clr_resp.hovered() {
                        ui.painter().rect_filled(
                            clr_rect,
                            CornerRadius::same(4),
                            Color32::from_rgb(52, 62, 82),
                        );
                    }
                    paint_close_icon(
                        ui.painter(),
                        clr_rect.shrink(3.5),
                        Color32::from_rgb(206, 216, 232),
                        clr_t,
                    );
                    if clr_resp.on_hover_text(tr.clear_search_tip).clicked() {
                        filters.query.clear();
                    }
                }
            });
        });

    // Dynamic filters bar: Artist, Year, Format (Album/Single), Sort order
    if !albums.is_empty() {
        ui.add_space(7.0);
        let unique_artists: BTreeSet<&str> = albums.iter().map(|a| a.artist.as_str()).collect();
        let unique_years: BTreeSet<u32> = albums.iter().filter_map(|a| a.year).collect();

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().item_spacing.y = 6.0;

            // Artist filter
            let artist_label = filters.artist.as_deref().unwrap_or(tr.all_artists);
            ComboBox::from_id_salt("filter_artist")
                .width(156.0)
                .selected_text(RichText::new(artist_label).size(12.0))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut filters.artist, None, tr.all_artists);
                    for artist in &unique_artists {
                        ui.selectable_value(
                            &mut filters.artist,
                            Some((*artist).to_owned()),
                            *artist,
                        );
                    }
                });

            // Year filter
            let year_label = filters.year.map_or_else(
                || tr.all_years.to_owned(),
                |y| format!("{} {y}", tr.year_prefix),
            );
            ComboBox::from_id_salt("filter_year")
                .width(118.0)
                .selected_text(RichText::new(year_label).size(12.0))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut filters.year, None, tr.all_years);
                    for &year in unique_years.iter().rev() {
                        ui.selectable_value(&mut filters.year, Some(year), year.to_string());
                    }
                });

            // Format filter (All / Albums / Singles)
            ComboBox::from_id_salt("filter_format")
                .width(102.0)
                .selected_text(
                    RichText::new(format!("{} {}", tr.format_prefix, filters.format.label(tr)))
                        .size(12.0),
                )
                .show_ui(ui, |ui| {
                    for fmt in [
                        FormatFilter::All,
                        FormatFilter::AlbumsOnly,
                        FormatFilter::SinglesOnly,
                    ] {
                        ui.selectable_value(&mut filters.format, fmt, fmt.label(tr));
                    }
                });

            // Sort order
            ComboBox::from_id_salt("filter_sort")
                .width(126.0)
                .selected_text(RichText::new(filters.sort.label(tr)).size(12.0))
                .show_ui(ui, |ui| {
                    for order in SortOrder::ALL {
                        ui.selectable_value(&mut filters.sort, order, order.label(tr));
                    }
                });

            if filters.has_active_filters()
                && ui
                    .button(RichText::new(tr.clear_filters).size(11.5))
                    .clicked()
            {
                filters.clear();
            }
        });
    }

    // Live background scan progress banner
    if let Some(progress) = scan_progress {
        ui.add_space(8.0);
        show_scan_progress_banner(ui, progress, tr);
    } else if let Some(msg) = status_message {
        ui.add_space(4.0);
        ui.label(
            RichText::new(msg)
                .size(11.5)
                .color(Color32::from_rgb(245, 178, 68)),
        );
    }

    ui.add_space(8.0);
    ui.separator();

    // Reserve space at the bottom for the inspected (or loaded) cassette's tracklist
    let preview_album_idx = inspected_album_idx.or(loaded_album_idx);
    let tracklist_height = if preview_album_idx.is_some() {
        if tracklist_visible { 185.0 } else { 32.0 }
    } else {
        0.0
    };
    let rack_height = (ui.available_height() - tracklist_height - 8.0).max(160.0);

    // Cassette Rack Grid
    if albums.is_empty() {
        show_empty_library(ui, rack_height, tr, &mut actions);
    } else {
        let query = filters.query.trim().to_ascii_lowercase();
        let mut filtered: Vec<(usize, &Album)> = albums
            .iter()
            .enumerate()
            .filter(|(_, album)| {
                if let Some(artist) = &filters.artist
                    && album.artist != *artist
                {
                    return false;
                }
                if let Some(year) = filters.year
                    && album.year != Some(year)
                {
                    return false;
                }
                match filters.format {
                    FormatFilter::All => {}
                    FormatFilter::AlbumsOnly if album.tracks.len() <= 1 => return false,
                    FormatFilter::SinglesOnly if album.tracks.len() != 1 => return false,
                    _ => {}
                }
                if query.is_empty() {
                    return true;
                }
                album.title.to_ascii_lowercase().contains(&query)
                    || album.artist.to_ascii_lowercase().contains(&query)
                    || album.year.is_some_and(|y| y.to_string().contains(&query))
                    || album
                        .tracks
                        .iter()
                        .any(|t| t.title.to_ascii_lowercase().contains(&query))
            })
            .collect();

        filtered.sort_by(|(_, a), (_, b)| match filters.sort {
            SortOrder::ArtistAsc => a
                .artist
                .to_ascii_lowercase()
                .cmp(&b.artist.to_ascii_lowercase())
                .then_with(|| {
                    a.title
                        .to_ascii_lowercase()
                        .cmp(&b.title.to_ascii_lowercase())
                }),
            SortOrder::TitleAsc => a
                .title
                .to_ascii_lowercase()
                .cmp(&b.title.to_ascii_lowercase()),
            SortOrder::YearDesc => b.year.unwrap_or(0).cmp(&a.year.unwrap_or(0)).then_with(|| {
                a.title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase())
            }),
            SortOrder::YearAsc => a
                .year
                .unwrap_or(u32::MAX)
                .cmp(&b.year.unwrap_or(u32::MAX))
                .then_with(|| {
                    a.title
                        .to_ascii_lowercase()
                        .cmp(&b.title.to_ascii_lowercase())
                }),
            SortOrder::TracksDesc => b.tracks.len().cmp(&a.tracks.len()).then_with(|| {
                a.title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase())
            }),
            SortOrder::DurationDesc => b.total_duration_secs().total_cmp(&a.total_duration_secs()),
        });

        ScrollArea::vertical()
            .id_salt("cassette_rack_scroll")
            .max_height(rack_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(6.0);
                if filtered.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        ui.label(
                            RichText::new(tr.no_filter_matches)
                                .color(Color32::from_rgb(142, 156, 178)),
                        );
                    });
                    return;
                }

                let avail_w = ui.available_width();
                let spacing = 16.0;
                let cols = ((avail_w + spacing) / 268.0).floor().max(1.0) as usize;
                let card_w =
                    ((avail_w - spacing * (cols - 1) as f32) / cols as f32).clamp(210.0, 310.0);
                let tape_h = card_w / 1.56;

                for row in filtered.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for &(album_idx, album) in row {
                            let is_loaded = loaded_album_idx == Some(album_idx);
                            let is_inspected = preview_album_idx == Some(album_idx);
                            let cover_tex = covers.get(&album.id).map(TextureHandle::id);
                            show_cassette_card(
                                ui,
                                tr,
                                album_idx,
                                album,
                                is_loaded,
                                is_inspected,
                                cover_tex,
                                card_w,
                                tape_h,
                                &mut actions,
                            );
                        }
                    });
                    ui.add_space(14.0);
                }
            });
    }

    // Inspected (or active) Cassette Tracklist Drawer at the bottom (collapsible)
    if let Some(album_idx) = preview_album_idx
        && let Some(album) = albums.get(album_idx)
    {
        ui.separator();
        ui.add_space(4.0);
        let is_loaded_album = loaded_album_idx == Some(album_idx);
        show_active_tracklist(
            ui,
            tr,
            album_idx,
            album,
            is_loaded_album,
            loaded_track_idx,
            is_playing,
            tracklist_visible,
            &mut actions,
        );
    }

    actions
}

#[allow(clippy::too_many_arguments)]
fn show_cassette_card(
    ui: &mut Ui,
    tr: &Strings,
    album_idx: usize,
    album: &Album,
    is_loaded: bool,
    is_inspected: bool,
    cover_tex: Option<egui::TextureId>,
    card_w: f32,
    tape_h: f32,
    actions: &mut Vec<LibraryAction>,
) {
    ui.vertical(|ui| {
        ui.set_width(card_w);

        // Allocate interactive cassette slot
        let (slot_rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, tape_h), Sense::click());

        // Smooth hover lift animation
        let hover_t = ui.ctx().animate_bool_with_time(
            ui.scope_id().with(("cassette_hover", album_idx)),
            resp.hovered(),
            0.14,
        );
        let lifted_rect = slot_rect.translate(Vec2::new(0.0, -hover_t * 5.0));

        // Multi-track albums appear inside a transparent cassette jewel case;
        // single tracks appear directly as a bare cassette tape.
        if album.tracks.len() > 1 {
            paint_cassette_case(
                ui.painter(),
                lifted_rect,
                album,
                cover_tex,
                hover_t,
                is_loaded,
            );
        } else {
            let badge = album.duration_badge();
            let mut params = CassetteRenderParams::from_album(
                album,
                &badge,
                cover_tex,
                if is_loaded { 0.35 } else { 0.18 },
                0.25,
                0.75,
            );
            params.highlight = hover_t;
            params.is_loaded = is_loaded;
            params.compact = card_w < 235.0;

            paint_cassette(ui.painter(), lifted_rect, &params);
        }

        // Subtle selection outline when inspecting a different album than the one in the Walkman
        if is_inspected && !is_loaded {
            ui.painter().rect_stroke(
                lifted_rect.expand(1.5),
                CornerRadius::same(8),
                Stroke::new(1.8_f32, Color32::from_rgb(92, 168, 242)),
                egui::StrokeKind::Outside,
            );
        }

        let resp = resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tr.card_tooltip);
        if resp.double_clicked() {
            actions.push(LibraryAction::LoadAlbum(album_idx));
        } else if resp.clicked() {
            actions.push(LibraryAction::InspectAlbum(album_idx));
        }

        // Metadata & style customizer footer beneath the cassette/case
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let meta_text = if is_loaded {
                RichText::new(tr.card_in_walkman)
                    .size(10.5)
                    .strong()
                    .color(Color32::from_rgb(245, 174, 58))
            } else if is_inspected {
                RichText::new(format!(
                    "{}  •  {} {}",
                    tr.card_viewing,
                    album.tracks.len(),
                    tr.tracks_word
                ))
                .size(10.5)
                .strong()
                .color(Color32::from_rgb(106, 178, 248))
            } else if album.tracks.len() == 1 {
                RichText::new(format!(
                    "{}  •  {}",
                    tr.card_single,
                    format_time(album.total_duration_secs())
                ))
                .size(10.5)
                .color(Color32::from_rgb(148, 160, 180))
            } else {
                RichText::new(format!(
                    "{}  •  {} {}  •  {}",
                    tr.card_album,
                    album.tracks.len(),
                    tr.tracks_word,
                    format_time(album.total_duration_secs())
                ))
                .size(10.5)
                .color(Color32::from_rgb(148, 160, 180))
            };
            ui.label(meta_text);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (swatch_rect, swatch_resp) =
                    ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
                let swatch_resp = swatch_resp.on_hover_cursor(CursorIcon::PointingHand);
                let pal_t = hover_anim_t(
                    ui.ctx(),
                    ui.scope_id().with(("card_palette_anim", album_idx)),
                    swatch_resp.hovered(),
                    0.75,
                );
                if swatch_resp.hovered() {
                    ui.painter().rect_filled(
                        swatch_rect,
                        CornerRadius::same(4),
                        Color32::from_rgb(46, 56, 74),
                    );
                }
                paint_palette_icon(
                    ui.painter(),
                    swatch_rect.shrink(1.5),
                    Color32::from_rgb(192, 204, 224),
                    pal_t,
                );
                if swatch_resp
                    .on_hover_text(format!(
                        "{} ({})",
                        tr.card_style_tip,
                        album.style.display_name()
                    ))
                    .clicked()
                {
                    actions.push(LibraryAction::CycleAlbumStyle(album_idx));
                }
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn paint_icon_action_button(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    width: f32,
    height: f32,
    bg_idle: Color32,
    bg_hover: Color32,
    fg: Color32,
    paint_icon: fn(&egui::Painter, egui::Rect, Color32, f32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let resp = resp
        .with_new_rect(rect)
        .on_hover_cursor(CursorIcon::PointingHand);

    let enabled = ui.is_enabled();
    let anim_t = if enabled {
        hover_anim_t(ui.ctx(), ui.scope_id().with(id_salt), resp.hovered(), 0.7)
    } else {
        0.0
    };
    let fill = if !enabled {
        bg_idle.gamma_multiply(0.55)
    } else if resp.hovered() {
        bg_hover
    } else {
        bg_idle
    };
    let ink = if enabled { fg } else { fg.gamma_multiply(0.55) };

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(7), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(
            1.0_f32,
            if resp.hovered() && enabled {
                Color32::from_white_alpha(85)
            } else {
                Color32::from_white_alpha(32)
            },
        ),
        egui::StrokeKind::Inside,
    );

    let icon_rect = egui::Rect::from_min_size(
        egui::Pos2::new(rect.left() + 9.0, rect.top() + (height - 20.0) * 0.5),
        Vec2::new(20.0, 20.0),
    );
    paint_icon(painter, icon_rect, ink, anim_t);

    painter.text(
        egui::Pos2::new(icon_rect.right() + 7.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        ink,
    );

    resp
}

fn show_scan_progress_banner(ui: &mut Ui, progress: &ScanProgress, tr: &Strings) {
    Frame::new()
        .fill(Color32::from_rgb(28, 40, 62))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(76, 124, 196)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&progress.label)
                        .size(12.5)
                        .strong()
                        .color(Color32::from_rgb(236, 242, 252)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let counter = match progress.total {
                        Some(total) if total > 0 => format!("{} / {}", progress.processed, total),
                        Some(_) => tr.scan_zero_files.to_owned(),
                        None => format!("{} {}", progress.discovered, tr.scan_found_suffix),
                    };
                    ui.label(
                        RichText::new(counter)
                            .font(FontId::monospace(11.5))
                            .color(Color32::from_rgb(245, 186, 78)),
                    );
                });
            });

            if let Some(total) = progress.total
                && total > 0
            {
                ui.add_space(4.0);
                let frac = (progress.processed as f32 / total as f32).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_height(6.0)
                        .fill(Color32::from_rgb(86, 158, 242)),
                );
            }

            if !progress.current_file.is_empty() {
                ui.add_space(3.0);
                ui.label(
                    RichText::new(&progress.current_file)
                        .size(10.5)
                        .color(Color32::from_rgb(154, 174, 204)),
                );
            }
        });
}

fn show_empty_library(ui: &mut Ui, height: f32, tr: &Strings, actions: &mut Vec<LibraryAction>) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), height),
        Layout::centered_and_justified(egui::Direction::TopDown),
        |ui| {
            Frame::new()
                .fill(Color32::from_rgb(24, 28, 38))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 58, 76)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(28))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("FERRIWALK")
                                .font(FontId::monospace(26.0))
                                .strong()
                                .color(Color32::from_rgb(106, 152, 218)),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr.empty_shelf_title)
                                .size(16.0)
                                .strong()
                                .color(Color32::from_rgb(232, 238, 248)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr.empty_shelf_body)
                                .size(12.5)
                                .color(Color32::from_rgb(154, 168, 190)),
                        );
                        ui.add_space(16.0);
                        if ui
                            .button(RichText::new(tr.empty_shelf_btn).size(13.5).strong())
                            .clicked()
                        {
                            actions.push(LibraryAction::AddFolder);
                        }
                    });
                });
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn show_active_tracklist(
    ui: &mut Ui,
    tr: &Strings,
    album_idx: usize,
    album: &Album,
    is_loaded_album: bool,
    active_track_idx: usize,
    is_playing: bool,
    visible: bool,
    actions: &mut Vec<LibraryAction>,
) {
    ui.horizontal(|ui| {
        let (chev_rect, chev_resp) = ui.allocate_exact_size(Vec2::new(20.0, 18.0), Sense::click());
        let chev_resp = chev_resp.on_hover_cursor(CursorIcon::PointingHand);
        let chev_t = hover_anim_t(
            ui.ctx(),
            ui.scope_id().with("tracklist_chev_anim"),
            chev_resp.hovered(),
            0.55,
        );
        if chev_resp.hovered() {
            ui.painter().rect_filled(
                chev_rect,
                CornerRadius::same(4),
                Color32::from_rgb(46, 56, 74),
            );
        }
        paint_chevron_icon(
            ui.painter(),
            chev_rect.shrink(1.5),
            !visible,
            Color32::from_rgb(206, 218, 238),
            chev_t,
        );
        if chev_resp
            .on_hover_text(if visible {
                tr.tracklist_hide_tip
            } else {
                tr.tracklist_show_tip
            })
            .clicked()
        {
            actions.push(LibraryAction::ToggleTracklist);
        }
        ui.label(
            RichText::new(format!(
                "{} {} — {}",
                tr.tracklist_prefix, album.title, album.artist
            ))
            .font(FontId::monospace(11.5))
            .color(Color32::from_rgb(192, 208, 232))
            .strong(),
        );
        if !is_loaded_album {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button(tr.tracklist_load_btn).clicked() {
                    actions.push(LibraryAction::LoadAlbum(album_idx));
                }
            });
        }
    });
    if !visible {
        return;
    }
    ui.add_space(4.0);

    ScrollArea::vertical()
        .id_salt("active_tracklist_scroll")
        .max_height(150.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (idx, track) in album.tracks.iter().enumerate() {
                let is_current = is_loaded_album && idx == active_track_idx;
                let bg = if is_current {
                    Color32::from_rgb(38, 56, 86)
                } else if idx % 2 == 0 {
                    Color32::from_rgb(22, 26, 35)
                } else {
                    Color32::from_rgb(26, 30, 40)
                };

                let frame_resp = Frame::new()
                    .fill(bg)
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let prefix = if is_current && is_playing {
                                ">>".to_owned()
                            } else {
                                format!("{:02}", track.track_number.unwrap_or((idx + 1) as u32))
                            };
                            ui.label(RichText::new(prefix).font(FontId::monospace(11.5)).color(
                                if is_current {
                                    Color32::from_rgb(245, 174, 58)
                                } else {
                                    Color32::from_rgb(126, 140, 162)
                                },
                            ));
                            ui.add_space(6.0);
                            ui.label(RichText::new(&track.title).size(12.5).color(if is_current {
                                Color32::from_rgb(246, 248, 252)
                            } else {
                                Color32::from_rgb(206, 214, 226)
                            }));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format_time(track.duration_secs))
                                        .font(FontId::monospace(11.0))
                                        .color(Color32::from_rgb(138, 150, 170)),
                                );
                            });
                        });
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);

                if frame_resp.clicked() {
                    actions.push(LibraryAction::SelectTrack(album_idx, idx));
                }
            }
        });
}
