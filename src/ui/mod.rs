pub mod about;
pub mod cassette;
pub mod icons;
pub mod library_view;
pub mod walkman;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use egui::{
    Color32, ColorImage, Context, Key, TextureHandle, TextureOptions, Vec2, ViewportCommand,
    Visuals,
};
use rand::RngExt;

use crate::audio::AudioEngine;
use crate::db;
use crate::i18n::Language;
use crate::library::{ScanEvent, ScanProgress, is_audio_file, spawn_library_scan};
use crate::models::{Album, LibraryData, WalkmanSkin};
use crate::tray::{TrayCommand, TrayController, TrayState};
use crate::ui::about::show_about_window;
use crate::ui::library_view::{LibraryAction, LibraryFilters, show_library_panel};
use crate::ui::walkman::{WalkmanAction, WalkmanViewState, show_walkman};

/// State machine driving the physical cassette swap animation on the Walkman.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwapStage {
    Idle,
    OpeningDoor {
        next_album: usize,
        start_track: usize,
    },
    EjectingOld {
        next_album: usize,
        start_track: usize,
    },
    InsertingNew {
        next_album: usize,
        start_track: usize,
    },
    ClosingDoor,
}

/// Root eframe application state for FerriWalk.
pub struct WalkmanApp {
    library: LibraryData,
    audio: Option<AudioEngine>,
    tray: TrayController,
    lang: Language,
    about_open: bool,
    skin: WalkmanSkin,
    window_visible: bool,
    library_visible: bool,
    walkman_bottom_visible: bool,
    eq_visible: bool,
    eq_bands: [f32; 5],
    tracklist_visible: bool,
    expanded_width: f32,
    loaded_album: Option<usize>,
    inspected_album: Option<usize>,
    loaded_track: usize,
    shuffle: bool,
    repeat: bool,
    filters: LibraryFilters,
    status_message: Option<String>,

    // Background file picker & library scan channels
    picker_rx: Option<Receiver<Vec<PathBuf>>>,
    scan_rx: Option<Receiver<ScanEvent>>,
    scan_progress: Option<ScanProgress>,

    // Cover art texture cache
    cover_textures: HashMap<String, TextureHandle>,
    cover_attempted: HashSet<String>,

    // 60fps animation state
    door_open: f32,
    door_target: f32,
    cassette_seated: f32,
    swap_stage: SwapStage,
    left_reel_angle: f32,
    right_reel_angle: f32,
    vu_left: f32,
    vu_right: f32,
    marquee_time: f32,
    ff_flash: f32,
    rew_flash: f32,
}

impl WalkmanApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_visuals(&cc.egui_ctx);

        let (library, db_error) = match db::load_library() {
            Ok(data) => (data, None),
            Err(err) => (
                LibraryData::default(),
                Some(format!("Error al abrir SQLite: {err}")),
            ),
        };

        let eq_bands = db::load_eq_bands();
        let (audio, audio_error) = match AudioEngine::try_new(eq_bands) {
            Ok(engine) => (Some(engine), None),
            Err(err) => (None, Some(format!("Audio no disponible: {err}"))),
        };

        let status_message = audio_error.or(db_error);

        let loaded_album = if library.albums.is_empty() {
            None
        } else {
            Some(0)
        };

        let lang = db::load_language();
        let skin = db::load_walkman_skin();
        let tray = TrayController::spawn(cc.egui_ctx.clone(), lang);

        Self {
            library,
            audio,
            tray,
            lang,
            about_open: false,
            skin,
            window_visible: true,
            library_visible: true,
            walkman_bottom_visible: true,
            eq_visible: false,
            eq_bands,
            tracklist_visible: true,
            expanded_width: 1120.0,
            loaded_album,
            inspected_album: loaded_album,
            loaded_track: 0,
            shuffle: false,
            repeat: false,
            filters: LibraryFilters::default(),
            status_message,
            picker_rx: None,
            scan_rx: None,
            scan_progress: None,
            cover_textures: HashMap::new(),
            cover_attempted: HashSet::new(),
            door_open: 0.0,
            door_target: 0.0,
            cassette_seated: if loaded_album.is_some() { 1.0 } else { 0.0 },
            swap_stage: SwapStage::Idle,
            left_reel_angle: 0.0,
            right_reel_angle: 0.4,
            vu_left: 0.0,
            vu_right: 0.0,
            marquee_time: 0.0,
            ff_flash: 0.0,
            rew_flash: 0.0,
        }
    }

    fn current_album(&self) -> Option<&Album> {
        self.loaded_album.and_then(|i| self.library.albums.get(i))
    }

    fn start_cassette_swap(&mut self, next_album: usize, start_track: usize) {
        self.inspected_album = Some(next_album);
        if self.loaded_album == Some(next_album) && self.swap_stage == SwapStage::Idle {
            if self.door_target > 0.5 {
                self.door_target = 0.0;
            }
            self.play_track(next_album, start_track);
            return;
        }
        if let Some(audio) = &mut self.audio {
            audio.stop();
        }
        self.door_target = 1.0;
        self.swap_stage = SwapStage::OpeningDoor {
            next_album,
            start_track,
        };
    }

    fn play_track(&mut self, album_idx: usize, track_idx: usize) {
        let Some(album) = self.library.albums.get(album_idx) else {
            return;
        };
        let Some(track) = album.tracks.get(track_idx) else {
            return;
        };
        let path = track.path.clone();
        let track_name = track.title.clone();

        self.loaded_album = Some(album_idx);
        self.loaded_track = track_idx;
        self.marquee_time = 0.0;
        self.door_target = 0.0;

        // Only verify file availability on demand when the user selects/plays this cassette,
        // avoiding any slow remote/rclone filesystem probes at startup.
        let tr = self.lang.tr();
        if !path.is_file() {
            if let Some(audio) = &mut self.audio {
                audio.stop();
            }
            self.status_message = Some(format!(
                "{} \"{track_name}\" ({}). {}",
                tr.status_missing_file_prefix,
                path.display(),
                tr.status_missing_file_suffix
            ));
            return;
        }

        if let Some(audio) = &mut self.audio {
            match audio.play_file(&path) {
                Ok(()) => self.status_message = None,
                Err(err) => {
                    self.status_message =
                        Some(format!("{} \"{track_name}\": {err}", tr.status_play_error));
                }
            }
        }
    }

    fn next_track(&mut self) {
        let Some(album_idx) = self.loaded_album else {
            return;
        };
        let Some(album) = self.library.albums.get(album_idx) else {
            return;
        };
        if album.tracks.is_empty() {
            return;
        }

        self.ff_flash = 1.0;
        let next_idx = if self.shuffle && album.tracks.len() > 1 {
            let mut rng = rand::rng();
            let mut candidate = rng.random_range(0..album.tracks.len());
            if candidate == self.loaded_track {
                candidate = (candidate + 1) % album.tracks.len();
            }
            candidate
        } else if self.loaded_track + 1 < album.tracks.len() {
            self.loaded_track + 1
        } else if self.repeat {
            0
        } else {
            if let Some(audio) = &mut self.audio {
                audio.stop();
            }
            return;
        };

        self.play_track(album_idx, next_idx);
    }

    fn prev_track(&mut self) {
        let Some(album_idx) = self.loaded_album else {
            return;
        };
        let Some(album) = self.library.albums.get(album_idx) else {
            return;
        };
        if album.tracks.is_empty() {
            return;
        }

        self.rew_flash = 1.0;
        // Classic Walkman behavior: if more than 3 seconds into a track, restart it first.
        let pos = self.audio.as_ref().map_or(0.0, AudioEngine::position_secs);
        if pos > 3.0 {
            self.play_track(album_idx, self.loaded_track);
            return;
        }

        let prev_idx = if self.loaded_track > 0 {
            self.loaded_track - 1
        } else if self.repeat {
            album.tracks.len() - 1
        } else {
            0
        };
        self.play_track(album_idx, prev_idx);
    }

    fn handle_walkman_action(&mut self, action: WalkmanAction, ctx: &Context) {
        match action {
            WalkmanAction::Play => {
                if self.door_target > 0.5 {
                    self.door_target = 0.0;
                }
                if let Some(audio) = &mut self.audio
                    && audio.is_paused()
                {
                    audio.resume();
                    return;
                }
                if let Some(album_idx) = self.loaded_album {
                    self.play_track(album_idx, self.loaded_track);
                }
            }
            WalkmanAction::Pause => {
                if let Some(audio) = &mut self.audio {
                    if audio.is_playing() {
                        audio.pause();
                    } else if audio.is_paused() {
                        audio.resume();
                    }
                }
            }
            WalkmanAction::Stop => {
                if let Some(audio) = &mut self.audio {
                    audio.stop();
                }
            }
            WalkmanAction::PrevTrack => self.prev_track(),
            WalkmanAction::NextTrack => self.next_track(),
            WalkmanAction::Eject => {
                if self.door_target < 0.5 {
                    if let Some(audio) = &mut self.audio {
                        audio.pause();
                    }
                    self.door_target = 1.0;
                } else {
                    self.door_target = 0.0;
                }
            }
            WalkmanAction::Seek(secs) => {
                if let Some(audio) = &mut self.audio {
                    let _ = audio.seek(secs);
                }
            }
            WalkmanAction::SetVolume(vol) => {
                if let Some(audio) = &mut self.audio {
                    audio.set_volume(vol);
                }
            }
            WalkmanAction::ToggleMegaBass => {
                if let Some(audio) = &mut self.audio {
                    let next = !audio.mega_bass();
                    audio.set_mega_bass(next);
                }
            }
            WalkmanAction::ToggleEq => self.toggle_eq(ctx),
            WalkmanAction::SetEqBand(band_idx, db) => {
                if let Some(slot) = self.eq_bands.get_mut(band_idx) {
                    *slot = db;
                    if let Some(audio) = &mut self.audio {
                        audio.set_eq_band(band_idx, db);
                    }
                    let _ = db::save_eq_bands(self.eq_bands);
                }
            }
            WalkmanAction::ApplyEqPreset(preset) => {
                self.eq_bands = preset.gains_db();
                if let Some(audio) = &mut self.audio {
                    audio.set_eq_bands(self.eq_bands);
                }
                let _ = db::save_eq_bands(self.eq_bands);
            }
            WalkmanAction::ToggleShuffle => self.shuffle = !self.shuffle,
            WalkmanAction::ToggleRepeat => self.repeat = !self.repeat,
            WalkmanAction::CycleSkin => {
                self.skin = self.skin.next();
                if let Err(err) = db::save_walkman_skin(self.skin) {
                    self.status_message =
                        Some(format!("No se pudo guardar la skin en SQLite: {err}"));
                }
            }
            WalkmanAction::ToggleLibrary => self.toggle_library(ctx),
            WalkmanAction::ToggleBottom => self.toggle_walkman_bottom(ctx),
            WalkmanAction::MinimizeToTray => self.set_window_visible(false, ctx),
            WalkmanAction::CloseApp => ctx.send_viewport_cmd(ViewportCommand::Close),
            WalkmanAction::DragWindow => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        }
    }

    fn set_window_visible(&mut self, visible: bool, ctx: &Context) {
        self.window_visible = visible;
        let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();

        if visible {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        } else if is_wayland {
            // Wayland xdg-shell ignores set_visible(false); Minimized(true) reliably hides the window.
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
    }

    fn compact_walkman_height(&self) -> f32 {
        if !self.walkman_bottom_visible {
            408.0
        } else if self.eq_visible {
            786.0
        } else {
            642.0
        }
    }

    fn toggle_eq(&mut self, ctx: &Context) {
        self.eq_visible = !self.eq_visible;
        let current_size = ctx.input(|i| {
            i.viewport()
                .inner_rect
                .map_or(Vec2::new(1120.0, 680.0), |r| r.size())
        });
        if !self.library_visible {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                456.0,
                self.compact_walkman_height(),
            )));
        } else if self.eq_visible && current_size.y < 790.0 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(current_size.x, 796.0)));
        }
    }

    fn toggle_walkman_bottom(&mut self, ctx: &Context) {
        self.walkman_bottom_visible = !self.walkman_bottom_visible;
        if !self.library_visible {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                456.0,
                self.compact_walkman_height(),
            )));
        }
    }

    fn toggle_library(&mut self, ctx: &Context) {
        let current_size = ctx.input(|i| {
            i.viewport()
                .inner_rect
                .map_or(Vec2::new(1120.0, 680.0), |r| r.size())
        });

        if self.library_visible {
            if current_size.x > 600.0 {
                self.expanded_width = current_size.x;
            }
            self.library_visible = false;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                456.0,
                self.compact_walkman_height(),
            )));
        } else {
            self.library_visible = true;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                self.expanded_width.max(980.0),
                current_size.y.max(680.0),
            )));
        }
    }

    fn poll_tray_commands(&mut self, ctx: &Context) {
        for cmd in self.tray.poll_commands() {
            match cmd {
                TrayCommand::ToggleVisible => self.set_window_visible(!self.window_visible, ctx),
                TrayCommand::PlayPause => {
                    let is_playing = self.audio.as_ref().is_some_and(AudioEngine::is_playing);
                    if is_playing {
                        self.handle_walkman_action(WalkmanAction::Pause, ctx);
                    } else {
                        self.handle_walkman_action(WalkmanAction::Play, ctx);
                    }
                }
                TrayCommand::PrevTrack => self.prev_track(),
                TrayCommand::NextTrack => self.next_track(),
                TrayCommand::Stop => self.handle_walkman_action(WalkmanAction::Stop, ctx),
                TrayCommand::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
    }

    fn handle_library_action(&mut self, action: LibraryAction, ctx: &Context) {
        let tr = self.lang.tr();
        match action {
            LibraryAction::AddFolder => {
                if self.picker_rx.is_some() || self.scan_rx.is_some() {
                    return;
                }
                let (tx, rx) = mpsc::channel();
                let repaint_ctx = ctx.clone();
                let title = tr.dialog_pick_folder.to_owned();
                thread::spawn(move || {
                    if let Some(folder) = rfd::FileDialog::new().set_title(&title).pick_folder() {
                        let _ = tx.send(vec![folder]);
                        repaint_ctx.request_repaint();
                    }
                });
                self.picker_rx = Some(rx);
            }
            LibraryAction::AddFiles => {
                if self.picker_rx.is_some() || self.scan_rx.is_some() {
                    return;
                }
                let (tx, rx) = mpsc::channel();
                let repaint_ctx = ctx.clone();
                let title = tr.dialog_pick_files.to_owned();
                thread::spawn(move || {
                    if let Some(files) = rfd::FileDialog::new()
                        .set_title(&title)
                        .add_filter("Audio", &["mp3", "flac", "ogg", "wav", "m4a"])
                        .pick_files()
                    {
                        let _ = tx.send(files);
                        repaint_ctx.request_repaint();
                    }
                });
                self.picker_rx = Some(rx);
            }
            LibraryAction::RescanLibrary => {
                self.start_background_scan(tr.scan_rescanning.to_owned(), ctx);
            }
            LibraryAction::ClearLibrary => {
                if let Some(audio) = &mut self.audio {
                    audio.stop();
                }
                self.library = LibraryData::default();
                self.loaded_album = None;
                self.inspected_album = None;
                self.loaded_track = 0;
                self.cassette_seated = 0.0;
                self.cover_textures.clear();
                self.cover_attempted.clear();
                match db::clear_library() {
                    Ok(()) => self.status_message = Some(tr.status_library_cleared.to_owned()),
                    Err(err) => {
                        self.status_message = Some(format!("SQLite: {err}"));
                    }
                }
            }
            LibraryAction::InspectAlbum(idx) => {
                self.inspected_album = Some(idx);
                self.tracklist_visible = true;
            }
            LibraryAction::LoadAlbum(idx) => {
                self.start_cassette_swap(idx, 0);
            }
            LibraryAction::SelectTrack(album_idx, track_idx) => {
                if self.loaded_album == Some(album_idx) {
                    self.play_track(album_idx, track_idx);
                } else {
                    self.start_cassette_swap(album_idx, track_idx);
                }
            }
            LibraryAction::CycleAlbumStyle(idx) => {
                if let Some(album) = self.library.albums.get_mut(idx) {
                    let next_style = album.style.next();
                    album.style = next_style;
                    let album_id = album.id.clone();
                    self.library
                        .style_overrides
                        .insert(album_id.clone(), next_style);
                    if let Err(err) = db::update_album_style(&album_id, next_style) {
                        self.status_message =
                            Some(format!("No se pudo guardar el estilo en SQLite: {err}"));
                    }
                }
            }
            LibraryAction::ToggleTracklist => {
                self.tracklist_visible = !self.tracklist_visible;
            }
            LibraryAction::SetLanguage(new_lang) => {
                self.lang = new_lang;
                let _ = db::save_language(new_lang);
                ctx.send_viewport_cmd(ViewportCommand::Title(new_lang.tr().app_title.to_owned()));
            }
            LibraryAction::OpenAbout => {
                self.about_open = true;
            }
            LibraryAction::MinimizeToTray => self.set_window_visible(false, ctx),
            LibraryAction::ToggleMaximize => {
                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
            }
            LibraryAction::CloseApp => ctx.send_viewport_cmd(ViewportCommand::Close),
            LibraryAction::DragWindow => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        }
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>, ctx: &Context) {
        if self.scan_rx.is_some() {
            return;
        }
        let mut added = false;
        let mut label_target: Option<String> = None;

        let tr = self.lang.tr();
        for path in paths {
            if path.is_dir() {
                if label_target.is_none() {
                    label_target = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|name| format!("{} {name}", tr.scan_loading_folder));
                }
                if !self.library.scanned_folders.contains(&path) {
                    self.library.scanned_folders.push(path);
                    added = true;
                }
            } else if path.is_file()
                && is_audio_file(&path)
                && !self.library.loose_files.contains(&path)
            {
                self.library.loose_files.push(path);
                added = true;
            }
        }

        if added {
            let label = label_target.unwrap_or_else(|| tr.scan_loading_files.to_owned());
            self.start_background_scan(label, ctx);
        }
    }

    fn start_background_scan(&mut self, label: String, ctx: &Context) {
        if self.scan_rx.is_some() {
            return;
        }
        self.scan_progress = Some(ScanProgress {
            label: label.clone(),
            discovered: 0,
            processed: 0,
            total: None,
            current_file: self.lang.tr().scan_starting.to_owned(),
        });
        let snapshot = self.library.clone();
        self.scan_rx = Some(spawn_library_scan(snapshot, label, ctx.clone()));
    }

    fn poll_background_tasks(&mut self, ctx: &Context) {
        // 1. Poll async native file/folder picker
        if let Some(rx) = &self.picker_rx {
            match rx.try_recv() {
                Ok(paths) => {
                    self.picker_rx = None;
                    self.add_paths(paths, ctx);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.picker_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        // 2. Poll background library scanner
        let mut finished: Option<(LibraryData, usize, Option<String>)> = None;
        let mut disconnected = false;

        if let Some(rx) = &self.scan_rx {
            loop {
                match rx.try_recv() {
                    Ok(ScanEvent::Progress(progress)) => {
                        self.scan_progress = Some(progress);
                    }
                    Ok(ScanEvent::Finished {
                        library,
                        track_count,
                        db_warning,
                    }) => {
                        finished = Some((library, track_count, db_warning));
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        if let Some((new_library, track_count, db_warning)) = finished {
            let current_album_id = self.current_album().map(|a| a.id.clone());
            let inspected_album_id = self
                .inspected_album
                .and_then(|i| self.library.albums.get(i))
                .map(|a| a.id.clone());

            self.library = new_library;
            self.cover_attempted.clear();
            self.scan_rx = None;
            self.scan_progress = None;

            // Preserve the currently loaded & inspected cassettes if they still exist after rescan
            if let Some(id) = current_album_id {
                self.loaded_album = self.library.albums.iter().position(|a| a.id == id);
            }
            if let Some(id) = inspected_album_id {
                self.inspected_album = self.library.albums.iter().position(|a| a.id == id);
            }
            if self.loaded_album.is_none() && !self.library.albums.is_empty() {
                self.loaded_album = Some(0);
                self.cassette_seated = 1.0;
            }
            if self.inspected_album.is_none() {
                self.inspected_album = self.loaded_album;
            }

            let tr = self.lang.tr();
            self.status_message = Some(db_warning.unwrap_or_else(|| {
                format!(
                    "{} {} {} ({track_count} {}).",
                    tr.status_saved_prefix,
                    self.library.albums.len(),
                    tr.tapes_word,
                    tr.tracks_word
                )
            }));
        } else if disconnected {
            self.scan_rx = None;
            self.scan_progress = None;
        }
    }

    /// Lazily uploads at most one SQLite-cached cover thumbnail per frame (zero disk/rclone I/O).
    fn load_pending_cover_art(&mut self, ctx: &Context) {
        for (album_id, bytes) in &self.library.cover_blobs {
            if self.cover_attempted.contains(album_id) {
                continue;
            }
            self.cover_attempted.insert(album_id.clone());
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let handle = ctx.load_texture(
                    format!("cover_{album_id}"),
                    color_image,
                    TextureOptions::LINEAR,
                );
                self.cover_textures.insert(album_id.clone(), handle);
            }
            break;
        }
    }

    fn update_animations(&mut self, ctx: &Context) {
        let is_playing = self.audio.as_ref().is_some_and(AudioEngine::is_playing);

        // If the user restored the window directly from the OS dock/panel, sync our flag.
        let viewport_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let viewport_focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        if !self.window_visible && viewport_focused && !viewport_minimized {
            self.window_visible = true;
        }
        let is_hidden = !self.window_visible || viewport_minimized;

        // Auto-advance when current track finishes (works even while minimized to tray!)
        if self.audio.as_ref().is_some_and(AudioEngine::has_finished) {
            self.next_track();
        }

        // When hidden/minimized in the System Tray, skip 60fps UI animations completely
        // to keep CPU near 0%, only waking up twice per second if audio or scanning is active.
        if is_hidden {
            if is_playing || self.scan_rx.is_some() {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
            return;
        }

        let dt = ctx.input(|i| i.stable_dt).min(0.05);

        // Smooth cassette door hinge interpolation
        let door_speed = 6.5;
        self.door_open = move_toward(self.door_open, self.door_target, dt * door_speed);

        // Physical cassette swap choreography
        match self.swap_stage {
            SwapStage::Idle => {}
            SwapStage::OpeningDoor {
                next_album,
                start_track,
            } => {
                if self.door_open >= 0.96 {
                    self.swap_stage = SwapStage::EjectingOld {
                        next_album,
                        start_track,
                    };
                }
            }
            SwapStage::EjectingOld {
                next_album,
                start_track,
            } => {
                self.cassette_seated = move_toward(self.cassette_seated, 0.0, dt * 5.2);
                if self.cassette_seated <= 0.02 {
                    self.loaded_album = Some(next_album);
                    self.loaded_track = start_track;
                    self.swap_stage = SwapStage::InsertingNew {
                        next_album,
                        start_track,
                    };
                }
            }
            SwapStage::InsertingNew {
                next_album,
                start_track,
            } => {
                self.cassette_seated = move_toward(self.cassette_seated, 1.0, dt * 5.2);
                if self.cassette_seated >= 0.98 {
                    self.door_target = 0.0;
                    self.swap_stage = SwapStage::ClosingDoor;
                    self.play_track(next_album, start_track);
                }
            }
            SwapStage::ClosingDoor => {
                if self.door_open <= 0.02 {
                    self.swap_stage = SwapStage::Idle;
                }
            }
        }

        // Spin cassette reels smoothly when playing (or fast-spinning during FF/REW flash)
        let reel_speed: f32 = if self.ff_flash > 0.05 {
            16.0
        } else if self.rew_flash > 0.05 {
            -16.0
        } else if is_playing {
            2.6
        } else {
            0.0
        };

        if reel_speed.abs() > 0.01 {
            // Left and right reels rotate at slightly different angular velocities as tape transfers
            let progress = self.compute_album_progress();
            let left_mult = 0.82 + progress * 0.42;
            let right_mult = 1.24 - progress * 0.42;
            self.left_reel_angle =
                (self.left_reel_angle + dt * reel_speed * left_mult) % std::f32::consts::TAU;
            self.right_reel_angle =
                (self.right_reel_angle + dt * reel_speed * right_mult) % std::f32::consts::TAU;
            self.marquee_time += dt;
        }

        // Decay FF/REW mechanical button flash
        self.ff_flash = (self.ff_flash - dt * 4.5).max(0.0);
        self.rew_flash = (self.rew_flash - dt * 4.5).max(0.0);

        // Smooth VU meter attack/release
        let (target_l, target_r) = self.audio.as_ref().map_or((0.0, 0.0), AudioEngine::levels);
        let smooth = |current: f32, target: f32| -> f32 {
            if target > current {
                current + (target - current) * (dt * 26.0).min(1.0)
            } else {
                current + (target - current) * (dt * 9.0).min(1.0)
            }
        };
        self.vu_left = smooth(self.vu_left, target_l);
        self.vu_right = smooth(self.vu_right, target_r);

        // Keep requesting 60fps repaints whenever anything is animating, scanning, or playing
        let animating = is_playing
            || self.scan_rx.is_some()
            || self.swap_stage != SwapStage::Idle
            || (self.door_open - self.door_target).abs() > 0.005
            || self.vu_left > 0.01
            || self.vu_right > 0.01
            || self.ff_flash > 0.0
            || self.rew_flash > 0.0
            || self.cover_attempted.len() < self.library.cover_blobs.len();

        if animating {
            // Cap repaints to ~60Hz so occluded Wayland surfaces without VSync never spin CPU.
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn compute_album_progress(&self) -> f32 {
        let Some(album) = self.current_album() else {
            return 0.0;
        };
        let total = album.total_duration_secs();
        if total <= 0.01 {
            return 0.0;
        }
        let elapsed_before: f32 = album
            .tracks
            .iter()
            .take(self.loaded_track)
            .map(|t| t.duration_secs)
            .sum();
        let current_pos = self.audio.as_ref().map_or(0.0, AudioEngine::position_secs);
        ((elapsed_before + current_pos) / total).clamp(0.0, 1.0)
    }

    fn handle_shortcuts_and_drops(&mut self, ctx: &Context) {
        // Handle drag-and-drop of music folders or MP3 files
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_paths(dropped, ctx);
        }

        // Ignore keyboard shortcuts while typing in the search bar
        if ctx.egui_wants_keyboard_input() {
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Space)) {
            let is_playing = self.audio.as_ref().is_some_and(AudioEngine::is_playing);
            if is_playing {
                self.handle_walkman_action(WalkmanAction::Pause, ctx);
            } else {
                self.handle_walkman_action(WalkmanAction::Play, ctx);
            }
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            self.next_track();
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
            self.prev_track();
        }
        if ctx.input(|i| i.key_pressed(Key::L)) {
            self.toggle_library(ctx);
        }
    }
}

impl eframe::App for WalkmanApp {
    fn clear_color(&self, _visuals: &Visuals) -> [f32; 4] {
        if self.library_visible {
            Color32::from_rgb(18, 22, 30).to_normalized_gamma_f32()
        } else {
            egui::Rgba::TRANSPARENT.to_array()
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_tray_commands(&ctx);
        self.poll_background_tasks(&ctx);
        if self.window_visible {
            self.load_pending_cover_art(&ctx);
        }
        self.handle_shortcuts_and_drops(&ctx);
        self.update_animations(&ctx);

        let is_playing = self.audio.as_ref().is_some_and(AudioEngine::is_playing);
        let is_paused = self.audio.as_ref().is_some_and(AudioEngine::is_paused);
        let position_secs = self.audio.as_ref().map_or(0.0, AudioEngine::position_secs);
        let volume = self.audio.as_ref().map_or(0.75, AudioEngine::volume);
        let mega_bass = self.audio.as_ref().is_some_and(AudioEngine::mega_bass);
        let album_progress = self.compute_album_progress();

        let (track_title, track_artist, duration_secs) = self
            .loaded_album
            .and_then(|i| self.library.albums.get(i))
            .and_then(|a| a.tracks.get(self.loaded_track))
            .map_or(("", "", 0.0), |t| {
                let dur = self
                    .audio
                    .as_ref()
                    .and_then(AudioEngine::duration_secs)
                    .unwrap_or(t.duration_secs);
                (t.title.as_str(), t.artist.as_str(), dur)
            });

        let track_summary = if track_title.is_empty() {
            self.lang.tr().tray_no_track.to_owned()
        } else if track_artist.is_empty() {
            track_title.to_owned()
        } else {
            format!("{track_title} — {track_artist}")
        };
        self.tray.sync_state(TrayState {
            is_playing,
            window_visible: self.window_visible,
            track_summary,
            language: self.lang,
        });

        let loaded_cover = self
            .loaded_album
            .and_then(|i| self.library.albums.get(i))
            .and_then(|a| self.cover_textures.get(&a.id))
            .map(TextureHandle::id);

        let mut walkman_actions = Vec::new();
        let mut library_actions = Vec::new();

        let view_state = WalkmanViewState {
            lang: self.lang,
            skin: self.skin,
            library_visible: self.library_visible,
            bottom_visible: self.walkman_bottom_visible,
            eq_visible: self.eq_visible,
            eq_bands: self.eq_bands,
            album: self.loaded_album.and_then(|i| self.library.albums.get(i)),
            cover_texture: loaded_cover,
            track_index: self.loaded_track,
            track_title,
            track_artist,
            position_secs,
            duration_secs,
            album_progress,
            is_playing,
            is_paused,
            volume,
            mega_bass,
            shuffle: self.shuffle,
            repeat: self.repeat,
            door_open: self.door_open,
            cassette_seated: self.cassette_seated,
            left_reel_angle: self.left_reel_angle,
            right_reel_angle: self.right_reel_angle,
            vu_left: self.vu_left,
            vu_right: self.vu_right,
            marquee_time: self.marquee_time,
            ff_flash: self.ff_flash,
            rew_flash: self.rew_flash,
        };

        if self.library_visible {
            // Left panel: The Walkman hardware player
            egui::Panel::left("walkman_panel")
                .resizable(false)
                .default_size(430.0)
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgb(16, 19, 26))
                        .inner_margin(egui::Margin::symmetric(18, 16)),
                )
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        walkman_actions = show_walkman(ui, &view_state);
                    });
                });

            // Right panel: The Cassette Library Rack & Active Tracklist
            let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgb(20, 24, 33))
                        .inner_margin(egui::Margin::same(18)),
                )
                .show(ui, |ui| {
                    library_actions = show_library_panel(
                        ui,
                        self.lang,
                        &self.library.albums,
                        self.loaded_album,
                        self.inspected_album,
                        self.loaded_track,
                        is_playing,
                        is_maximized,
                        self.tracklist_visible,
                        &mut self.filters,
                        &self.cover_textures,
                        self.scan_progress.as_ref(),
                        self.status_message.as_deref(),
                    );
                });
        } else {
            // Compact mode: Walkman floating transparently on the desktop!
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(egui::Margin::symmetric(14, 12)),
                )
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        walkman_actions = show_walkman(ui, &view_state);
                    });
                });
        }

        // Render localized "About FerriWalk" modal when open
        show_about_window(&ctx, &mut self.about_open, self.lang);

        for action in walkman_actions {
            self.handle_walkman_action(action, &ctx);
        }
        for action in library_actions {
            self.handle_library_action(action, &ctx);
        }
    }
}

fn configure_visuals(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(18, 22, 30);
    visuals.window_fill = Color32::from_rgb(18, 22, 30);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(36, 44, 60);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(50, 62, 84);
    visuals.widgets.active.bg_fill = Color32::from_rgb(66, 86, 118);
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    ctx.set_visuals(visuals);
}

fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta {
        target
    } else if target > current {
        current + max_delta
    } else {
        current - max_delta
    }
}
