use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, TextureId, Ui, Vec2,
};

use crate::audio::{EQ_BAND_LABELS, EQ_MAX_DB, EQ_MIN_DB};
use crate::i18n::Language;
use crate::models::{Album, EqPreset, WalkmanPalette, WalkmanSkin, format_time};
use crate::ui::cassette::{CassetteRenderParams, paint_cassette};
use crate::ui::icons::{
    TransportGlyph, hover_anim_t, paint_chevron_icon, paint_close_icon, paint_eq_icon,
    paint_library_toggle_icon, paint_minimize_icon, paint_palette_icon, paint_transport_glyph,
};

/// Actions emitted by interacting with the Walkman hardware controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WalkmanAction {
    Play,
    Pause,
    Stop,
    PrevTrack,
    NextTrack,
    Eject,
    Seek(f32),
    SetVolume(f32),
    ToggleMegaBass,
    ToggleEq,
    SetEqBand(usize, f32),
    ApplyEqPreset(EqPreset),
    ToggleShuffle,
    ToggleRepeat,
    CycleSkin,
    ToggleLibrary,
    ToggleBottom,
    MinimizeToTray,
    CloseApp,
    DragWindow,
}

/// Snapshot of Walkman visual and playback state needed for rendering.
pub struct WalkmanViewState<'a> {
    pub lang: Language,
    pub skin: WalkmanSkin,
    pub library_visible: bool,
    pub bottom_visible: bool,
    pub eq_visible: bool,
    pub eq_bands: [f32; 5],
    pub album: Option<&'a Album>,
    pub cover_texture: Option<TextureId>,
    pub track_index: usize,
    pub track_title: &'a str,
    pub track_artist: &'a str,
    pub position_secs: f32,
    pub duration_secs: f32,
    pub album_progress: f32,
    pub is_playing: bool,
    pub is_paused: bool,
    pub volume: f32,
    pub mega_bass: bool,
    pub shuffle: bool,
    pub repeat: bool,
    /// `0.0` = closed, `1.0` = open.
    pub door_open: f32,
    /// `0.0` = ejected out of bay, `1.0` = seated inside bay.
    pub cassette_seated: f32,
    pub left_reel_angle: f32,
    pub right_reel_angle: f32,
    pub vu_left: f32,
    pub vu_right: f32,
    pub marquee_time: f32,
    /// Transient press animation for transport buttons.
    pub ff_flash: f32,
    pub rew_flash: f32,
}

/// Renders the complete themed Walkman hardware unit.
pub fn show_walkman(ui: &mut Ui, state: &WalkmanViewState<'_>) -> Vec<WalkmanAction> {
    let mut actions = Vec::new();
    let palette = state.skin.palette();

    let desired_width = ui.available_width().clamp(340.0, 440.0);
    let show_eq = state.bottom_visible && state.eq_visible;
    let desired_height = if !state.bottom_visible {
        378.0
    } else if show_eq {
        754.0
    } else {
        610.0
    };
    let (outer_rect, _) =
        ui.allocate_exact_size(Vec2::new(desired_width, desired_height), Sense::hover());

    // Top mechanical push-button deck (protrudes slightly above the main body)
    let buttons_area = Rect::from_min_max(
        Pos2::new(outer_rect.left() + 26.0, outer_rect.top() + 2.0),
        Pos2::new(outer_rect.right() - 26.0, outer_rect.top() + 48.0),
    );

    // Main metallic Walkman body
    let body_rect = Rect::from_min_max(
        Pos2::new(outer_rect.left() + 8.0, outer_rect.top() + 40.0),
        Pos2::new(outer_rect.right() - 8.0, outer_rect.bottom() - 8.0),
    );

    // 1. Paint mechanical top transport buttons behind the top bezel
    paint_transport_buttons(ui, buttons_area, state, &palette, &mut actions);

    // 2. Paint Walkman themed chassis
    paint_chassis(ui.painter(), body_rect, &palette);

    // 3. Top header branding + drag handle + status LED + Skin, Bottom, Library & Window buttons
    let header_rect = Rect::from_min_max(
        Pos2::new(body_rect.left() + 20.0, body_rect.top() + 14.0),
        Pos2::new(body_rect.right() - 20.0, body_rect.top() + 62.0),
    );
    paint_header(ui, header_rect, state, &palette, &mut actions);

    // 4. Cassette bay + animated cassette + acrylic door window (+ compact HUD overlay when LCD is hidden)
    let bay_w = body_rect.width() - 46.0;
    let bay_h = bay_w / 1.50;
    let bay_rect = Rect::from_min_size(
        Pos2::new(body_rect.left() + 23.0, header_rect.bottom() + 10.0),
        Vec2::new(bay_w, bay_h),
    );
    paint_cassette_bay(ui, bay_rect, state, &palette, &mut actions);

    if state.bottom_visible {
        // 5. Backlit Retro LCD Display + Scrubber
        let lcd_rect = Rect::from_min_size(
            Pos2::new(body_rect.left() + 23.0, bay_rect.bottom() + 18.0),
            Vec2::new(bay_w, 112.0),
        );
        paint_lcd_panel(ui, lcd_rect, state, &palette, &mut actions);

        // 6. Stereo LED VU Meter
        let vu_rect = Rect::from_min_size(
            Pos2::new(body_rect.left() + 23.0, lcd_rect.bottom() + 14.0),
            Vec2::new(bay_w, 34.0),
        );
        paint_vu_meter(
            ui.painter(),
            vu_rect,
            &palette,
            state.vu_left,
            state.vu_right,
        );

        // 7. Bottom Tactile Controls: MEGA BASS + EQ toggle + Knurled Volume Slider
        let controls_rect = Rect::from_min_size(
            Pos2::new(body_rect.left() + 23.0, vu_rect.bottom() + 14.0),
            Vec2::new(bay_w, 42.0),
        );
        paint_bottom_controls(ui, controls_rect, state, &palette, &mut actions);

        // 8. Expandable 5-Band Graphic Equalizer Panel
        if show_eq {
            let eq_rect = Rect::from_min_max(
                Pos2::new(body_rect.left() + 23.0, controls_rect.bottom() + 12.0),
                Pos2::new(body_rect.right() - 23.0, body_rect.bottom() - 16.0),
            );
            paint_equalizer_panel(ui, eq_rect, state, &palette, &mut actions);
        }
    }

    actions
}

fn paint_transport_buttons(
    ui: &mut Ui,
    area: Rect,
    state: &WalkmanViewState<'_>,
    palette: &WalkmanPalette,
    actions: &mut Vec<WalkmanAction>,
) {
    let specs: [(TransportGlyph, &str, bool, f32, WalkmanAction, Color32); 6] = [
        (
            TransportGlyph::Rew,
            "REW",
            state.rew_flash > 0.05,
            state.rew_flash,
            WalkmanAction::PrevTrack,
            palette.button_base,
        ),
        (
            TransportGlyph::Play,
            "PLAY",
            state.is_playing,
            if state.is_playing { 1.0 } else { 0.0 },
            WalkmanAction::Play,
            palette.button_play,
        ),
        (
            TransportGlyph::Ff,
            "FF",
            state.ff_flash > 0.05,
            state.ff_flash,
            WalkmanAction::NextTrack,
            palette.button_base,
        ),
        (
            TransportGlyph::Pause,
            "PAUSE",
            state.is_paused,
            if state.is_paused { 1.0 } else { 0.0 },
            WalkmanAction::Pause,
            palette.button_base,
        ),
        (
            TransportGlyph::Stop,
            "STOP",
            !state.is_playing && !state.is_paused,
            0.0,
            WalkmanAction::Stop,
            darken(palette.button_base, 10),
        ),
        (
            TransportGlyph::Eject,
            "EJECT",
            state.door_open > 0.5,
            state.door_open,
            WalkmanAction::Eject,
            palette.button_eject,
        ),
    ];

    let gap = 5.0;
    let count = specs.len() as f32;
    let btn_w = (area.width() - gap * (count - 1.0)) / count;

    for (i, (glyph, label, active, depress, action, base_color)) in specs.into_iter().enumerate() {
        let x = area.left() + (i as f32) * (btn_w + gap);
        let hit_rect =
            Rect::from_min_size(Pos2::new(x, area.top()), Vec2::new(btn_w, area.height()));
        let response = ui
            .interact(
                hit_rect,
                ui.scope_id().with(("transport", i)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);

        let press_offset = if response.is_pointer_button_down_on() {
            9.0
        } else {
            depress.clamp(0.0, 1.0) * 6.5
        };

        let draw_rect = Rect::from_min_max(
            Pos2::new(hit_rect.left(), hit_rect.top() + press_offset),
            Pos2::new(hit_rect.right(), hit_rect.bottom() + 4.0),
        );

        let painter = ui.painter();
        let fill = if response.hovered() {
            brighten(base_color, 18)
        } else if active {
            darken(base_color, 14)
        } else {
            base_color
        };

        painter.rect_filled(draw_rect, CornerRadius::same(5), fill);
        // Top metallic specular edge
        painter.line_segment(
            [
                Pos2::new(draw_rect.left() + 3.0, draw_rect.top() + 1.5),
                Pos2::new(draw_rect.right() - 3.0, draw_rect.top() + 1.5),
            ],
            Stroke::new(1.5_f32, Color32::from_white_alpha(140)),
        );
        painter.rect_stroke(
            draw_rect,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, Color32::from_black_alpha(120)),
            StrokeKind::Inside,
        );

        let text_color = if is_dark(fill) {
            Color32::from_rgb(242, 244, 248)
        } else {
            palette.button_text
        };
        let anim_t = hover_anim_t(
            ui.ctx(),
            ui.scope_id().with(("transport_anim", i)),
            response.hovered(),
            0.55,
        );
        paint_transport_glyph(
            painter,
            Pos2::new(draw_rect.center().x, draw_rect.top() + 13.0),
            9.5,
            glyph,
            text_color,
            anim_t,
        );
        painter.text(
            Pos2::new(draw_rect.center().x, draw_rect.top() + 27.0),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(8.5),
            text_color.gamma_multiply(0.85),
        );

        if response.clicked() {
            actions.push(action);
        }
    }
}

fn paint_chassis(painter: &Painter, rect: Rect, palette: &WalkmanPalette) {
    // Deep drop shadow behind Walkman
    painter.rect_filled(
        rect.translate(Vec2::new(6.0, 10.0)),
        CornerRadius::same(20),
        Color32::from_black_alpha(140),
    );

    // Main Walkman body
    painter.rect_filled(rect, CornerRadius::same(18), palette.body);

    // Left signature side strip
    let side_strip = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top()),
        Pos2::new(rect.left() + 16.0, rect.bottom()),
    );
    painter.rect_filled(
        side_strip,
        CornerRadius {
            nw: 18,
            sw: 18,
            ne: 0,
            se: 0,
        },
        palette.side_strip,
    );

    // Subtle metallic sheen along top half
    let sheen_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 16.0, rect.top() + 2.0),
        Pos2::new(rect.right() - 2.0, rect.top() + rect.height() * 0.22),
    );
    painter.rect_filled(
        sheen_rect,
        CornerRadius {
            nw: 0,
            ne: 16,
            sw: 0,
            se: 0,
        },
        palette.sheen,
    );

    // Subtle horizontal brushed-aluminum micro-lines
    let mut y = rect.top() + 12.0;
    while y < rect.bottom() - 12.0 {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 18.0, y),
                Pos2::new(rect.right() - 4.0, y),
            ],
            Stroke::new(0.6_f32, Color32::from_white_alpha(10)),
        );
        y += 6.0;
    }

    // Divider line between side trim and shell
    painter.line_segment(
        [
            Pos2::new(rect.left() + 16.0, rect.top() + 2.0),
            Pos2::new(rect.left() + 16.0, rect.bottom() - 2.0),
        ],
        Stroke::new(1.2_f32, palette.border_inner),
    );

    // Outer metallic bevel border
    painter.rect_stroke(
        rect,
        CornerRadius::same(18),
        Stroke::new(2.0_f32, palette.border_outer),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(2.0),
        CornerRadius::same(16),
        Stroke::new(1.0_f32, palette.border_inner),
        StrokeKind::Inside,
    );
}

fn paint_header(
    ui: &mut Ui,
    rect: Rect,
    state: &WalkmanViewState<'_>,
    palette: &WalkmanPalette,
    actions: &mut Vec<WalkmanAction>,
) {
    let tr = state.lang.tr();
    // Left half of the header acts as a borderless window drag handle
    let drag_rect = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.left() + rect.width() * 0.45, rect.bottom() - 4.0),
    );
    let drag_resp = ui
        .interact(
            drag_rect,
            ui.scope_id().with("walkman_drag_header"),
            Sense::drag(),
        )
        .on_hover_cursor(CursorIcon::Grab)
        .on_hover_text(tr.walkman_drag_tip);
    if drag_resp.drag_started() {
        actions.push(WalkmanAction::DragWindow);
    }

    // Brand silkscreen
    {
        let painter = ui.painter();
        painter.text(
            Pos2::new(rect.left() + 8.0, rect.top() + 1.0),
            Align2::LEFT_TOP,
            "FERRIWALK",
            FontId::monospace(18.0),
            palette.brand_text,
        );
        painter.text(
            Pos2::new(rect.left() + 9.0, rect.top() + 24.0),
            Align2::LEFT_TOP,
            format!("STEREO • {}", palette.model_code),
            FontId::monospace(8.5),
            palette.sub_text,
        );
    }

    // Right side mini hardware controls (laid out right-to-left) with crisp vector icons
    #[derive(Clone, Copy)]
    enum HeaderIcon {
        Close,
        Minimize,
        Library,
        Chevron,
        Palette,
    }

    let mut cursor_x = rect.right() - 2.0;
    let btn_y = rect.top() + 3.0;
    let btn_h = 22.0;

    let mut mini_buttons: Vec<(Rect, HeaderIcon, String, WalkmanAction, bool)> = Vec::new();

    // When library is hidden, show Close and Minimize-to-Tray directly on the Walkman
    if !state.library_visible {
        cursor_x -= 24.0;
        mini_buttons.push((
            Rect::from_min_size(Pos2::new(cursor_x, btn_y), Vec2::new(24.0, btn_h)),
            HeaderIcon::Close,
            tr.walkman_close_tip.to_owned(),
            WalkmanAction::CloseApp,
            true,
        ));
        cursor_x -= 28.0;
        mini_buttons.push((
            Rect::from_min_size(Pos2::new(cursor_x, btn_y), Vec2::new(24.0, btn_h)),
            HeaderIcon::Minimize,
            tr.walkman_minimize_tip.to_owned(),
            WalkmanAction::MinimizeToTray,
            false,
        ));
        cursor_x -= 6.0;
    }

    // Library toggle button
    let lib_w = 34.0;
    cursor_x -= lib_w;
    mini_buttons.push((
        Rect::from_min_size(Pos2::new(cursor_x, btn_y), Vec2::new(lib_w, btn_h)),
        HeaderIcon::Library,
        if state.library_visible {
            tr.walkman_hide_lib_tip.to_owned()
        } else {
            tr.walkman_show_lib_tip.to_owned()
        },
        WalkmanAction::ToggleLibrary,
        false,
    ));

    // Bottom section collapse toggle (hides LCD + VU meter + MEGA BASS + Volume)
    cursor_x -= 28.0;
    mini_buttons.push((
        Rect::from_min_size(Pos2::new(cursor_x, btn_y), Vec2::new(24.0, btn_h)),
        HeaderIcon::Chevron,
        if state.bottom_visible {
            tr.walkman_hide_bottom_tip.to_owned()
        } else {
            tr.walkman_show_bottom_tip.to_owned()
        },
        WalkmanAction::ToggleBottom,
        false,
    ));

    // Walkman skin switcher
    cursor_x -= 28.0;
    mini_buttons.push((
        Rect::from_min_size(Pos2::new(cursor_x, btn_y), Vec2::new(24.0, btn_h)),
        HeaderIcon::Palette,
        format!("{} ({})", tr.walkman_skin_tip, state.skin.display_name()),
        WalkmanAction::CycleSkin,
        false,
    ));

    let icon_color = Color32::from_rgb(242, 246, 252);
    for (idx, (btn_rect, icon, tooltip, action, is_close)) in mini_buttons.into_iter().enumerate() {
        let resp = ui
            .interact(
                btn_rect,
                ui.scope_id().with(("walkman_hdr_btn", idx)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tooltip);
        let painter = ui.painter();
        let bg = if resp.hovered() {
            if is_close {
                Color32::from_rgb(206, 54, 62)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 125)
            }
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 72)
        };
        painter.rect_filled(btn_rect, CornerRadius::same(5), bg);
        painter.rect_stroke(
            btn_rect,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, palette.border_outer.gamma_multiply(0.65)),
            StrokeKind::Inside,
        );
        let anim_t = hover_anim_t(
            ui.ctx(),
            ui.scope_id().with(("walkman_hdr_anim", idx)),
            resp.hovered(),
            0.6,
        );
        let icon_rect = btn_rect.shrink(3.0);
        match icon {
            HeaderIcon::Close => paint_close_icon(painter, icon_rect, icon_color, anim_t),
            HeaderIcon::Minimize => paint_minimize_icon(painter, icon_rect, icon_color, anim_t),
            HeaderIcon::Library => {
                paint_library_toggle_icon(
                    painter,
                    btn_rect,
                    state.library_visible,
                    icon_color,
                    anim_t,
                );
            }
            HeaderIcon::Chevron => {
                paint_chevron_icon(painter, icon_rect, state.bottom_visible, icon_color, anim_t);
            }
            HeaderIcon::Palette => paint_palette_icon(painter, icon_rect, icon_color, anim_t),
        }
        if resp.clicked() {
            actions.push(action);
        }
    }

    let painter = ui.painter();
    // OPR / BATT LED neatly aligned below the mini-buttons
    let led_center = Pos2::new(rect.right() - 8.0, rect.top() + 36.0);
    let led_on = state.is_playing || state.is_paused;
    let led_color = if state.is_playing {
        Color32::from_rgb(255, 76, 52)
    } else if state.is_paused {
        Color32::from_rgb(245, 178, 52)
    } else {
        Color32::from_rgb(72, 34, 34)
    };

    if led_on {
        painter.circle_filled(
            led_center,
            8.0,
            Color32::from_rgba_unmultiplied(led_color.r(), led_color.g(), led_color.b(), 70),
        );
    }
    painter.circle_filled(led_center, 3.8, led_color);
    painter.circle_stroke(
        led_center,
        4.1,
        Stroke::new(1.0_f32, Color32::from_rgb(24, 32, 48)),
    );
    painter.text(
        Pos2::new(led_center.x - 10.0, led_center.y),
        Align2::RIGHT_CENTER,
        "OPR / BATT",
        FontId::monospace(8.0),
        palette.sub_text,
    );

    // Decorative accent line below header
    painter.line_segment(
        [
            Pos2::new(rect.left() + 6.0, rect.bottom() - 2.0),
            Pos2::new(rect.right() - 4.0, rect.bottom() - 2.0),
        ],
        Stroke::new(1.0_f32, palette.border_outer.gamma_multiply(0.45)),
    );
}

fn paint_cassette_bay(
    ui: &mut Ui,
    bay_rect: Rect,
    state: &WalkmanViewState<'_>,
    palette: &WalkmanPalette,
    actions: &mut Vec<WalkmanAction>,
) {
    let painter = ui.painter();

    // Recessed metallic frame around the cassette door
    let frame_rect = bay_rect.expand(4.0);
    painter.rect_filled(frame_rect, CornerRadius::same(12), palette.bay_frame);
    painter.rect_stroke(
        frame_rect,
        CornerRadius::same(12),
        Stroke::new(1.5_f32, palette.bay_border),
        StrokeKind::Inside,
    );

    // Dark mechanical tape bay interior (visible behind the cassette or when ejected)
    painter.rect_filled(
        bay_rect,
        CornerRadius::same(9),
        Color32::from_rgb(14, 16, 22),
    );
    paint_bay_mechanism(painter, bay_rect);

    // Clip cassette animation inside the bay + slight upward travel when ejecting
    let clip_rect = Rect::from_min_max(
        Pos2::new(bay_rect.left() - 6.0, bay_rect.top() - 24.0),
        Pos2::new(bay_rect.right() + 6.0, bay_rect.bottom() + 4.0),
    );
    let bay_painter = painter.with_clip_rect(clip_rect);

    if let Some(album) = state.album {
        let inset_rect = bay_rect.shrink2(Vec2::new(10.0, 10.0));
        let slide_y = -(1.0 - state.cassette_seated) * (bay_rect.height() * 0.85);
        let door_lift = -state.door_open * 10.0;
        let cassette_rect = inset_rect.translate(Vec2::new(0.0, slide_y + door_lift));

        let badge = album.duration_badge();
        let params = CassetteRenderParams::from_album(
            album,
            &badge,
            state.cover_texture,
            state.album_progress,
            state.left_reel_angle,
            state.right_reel_angle,
        );
        paint_cassette(&bay_painter, cassette_rect, &params);
    } else {
        let tr = state.lang.tr();
        painter.text(
            bay_rect.center() + Vec2::new(0.0, -8.0),
            Align2::CENTER_CENTER,
            tr.walkman_no_cassette,
            FontId::monospace(14.0),
            Color32::from_rgb(110, 128, 154),
        );
        painter.text(
            bay_rect.center() + Vec2::new(0.0, 12.0),
            Align2::CENTER_CENTER,
            if state.library_visible {
                tr.walkman_pick_from_lib
            } else {
                tr.walkman_open_lib_hint
            },
            FontId::proportional(11.5),
            Color32::from_rgb(92, 108, 134),
        );
    }

    // Translucent acrylic Walkman door glass overlay
    let door_offset_y = -state.door_open * 20.0;
    let door_shrink_y = state.door_open * 14.0;
    let door_rect = Rect::from_min_max(
        Pos2::new(bay_rect.left(), bay_rect.top() + door_offset_y),
        Pos2::new(
            bay_rect.right(),
            bay_rect.bottom() + door_offset_y - door_shrink_y,
        ),
    );
    let glass_alpha = ((1.0 - state.door_open * 0.45) * 30.0) as u8;
    painter.rect_filled(
        door_rect,
        CornerRadius::same(9),
        Color32::from_rgba_unmultiplied(190, 215, 245, glass_alpha),
    );

    // Diagonal acrylic glass reflection streaks
    let glare_alpha = ((1.0 - state.door_open * 0.6) * 26.0) as u8;
    let glare_points = vec![
        Pos2::new(door_rect.left() + 24.0, door_rect.top() + 2.0),
        Pos2::new(door_rect.left() + 66.0, door_rect.top() + 2.0),
        Pos2::new(door_rect.left() + 22.0, door_rect.bottom() - 2.0),
        Pos2::new(door_rect.left() + 6.0, door_rect.bottom() - 2.0),
    ];
    painter.add(Shape::convex_polygon(
        glare_points,
        Color32::from_rgba_unmultiplied(255, 255, 255, glare_alpha),
        Stroke::NONE,
    ));

    painter.rect_stroke(
        door_rect,
        CornerRadius::same(9),
        Stroke::new(
            1.4_f32,
            Color32::from_rgba_unmultiplied(
                196,
                218,
                245,
                if state.door_open > 0.1 { 180 } else { 90 },
            ),
        ),
        StrokeKind::Inside,
    );

    if state.door_open > 0.25 {
        painter.text(
            Pos2::new(door_rect.right() - 10.0, door_rect.top() + 8.0),
            Align2::RIGHT_TOP,
            "DOOR OPEN",
            FontId::monospace(9.0),
            Color32::from_rgb(245, 168, 58),
        );
    }

    // Compact overlay on top of the cassette glass when the bottom LCD is hidden:
    // shows current track title (marquee) + elapsed/total time + thin seekable progress strip!
    if !state.bottom_visible && state.album.is_some() {
        let hud_h = 38.0;
        let hud_rect = Rect::from_min_max(
            Pos2::new(door_rect.left() + 6.0, door_rect.bottom() - hud_h - 6.0),
            Pos2::new(door_rect.right() - 6.0, door_rect.bottom() - 6.0),
        );
        painter.rect_filled(
            hud_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(12, 16, 24, 212),
        );
        painter.rect_stroke(
            hud_rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, palette.lcd_bg.gamma_multiply(0.7)),
            StrokeKind::Inside,
        );

        let time_str = format!(
            "{} / {}",
            format_time(state.position_secs),
            format_time(state.duration_secs)
        );
        let time_x = hud_rect.right() - 8.0;
        painter.text(
            Pos2::new(time_x, hud_rect.top() + 11.0),
            Align2::RIGHT_CENTER,
            &time_str,
            FontId::monospace(10.5),
            palette.lcd_bg,
        );

        // Marquee track title on the left of the HUD
        let title_clip = Rect::from_min_max(
            Pos2::new(hud_rect.left() + 8.0, hud_rect.top() + 2.0),
            Pos2::new(hud_rect.right() - 96.0, hud_rect.top() + 21.0),
        );
        let title_painter = painter.with_clip_rect(title_clip);
        let display_title = if state.track_title.is_empty() {
            state.lang.tr().walkman_no_track
        } else {
            state.track_title
        };
        let approx_w = display_title.chars().count() as f32 * 7.2;
        let scroll_x = if approx_w > title_clip.width() {
            let cycle = approx_w + 48.0;
            let offset = (state.marquee_time * 30.0) % cycle;
            title_clip.left() - offset
        } else {
            title_clip.left()
        };
        title_painter.text(
            Pos2::new(scroll_x, title_clip.center().y),
            Align2::LEFT_CENTER,
            display_title,
            FontId::monospace(11.5),
            Color32::from_rgb(240, 246, 252),
        );
        if approx_w > title_clip.width() {
            title_painter.text(
                Pos2::new(scroll_x + approx_w + 48.0, title_clip.center().y),
                Align2::LEFT_CENTER,
                display_title,
                FontId::monospace(11.5),
                Color32::from_rgb(240, 246, 252),
            );
        }

        // Interactive progress bar along the bottom of the compact HUD
        let bar_rect = Rect::from_min_max(
            Pos2::new(hud_rect.left() + 8.0, hud_rect.bottom() - 10.0),
            Pos2::new(hud_rect.right() - 8.0, hud_rect.bottom() - 5.0),
        );
        let progress = if state.duration_secs > 0.01 {
            (state.position_secs / state.duration_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        painter.rect_filled(
            bar_rect,
            CornerRadius::same(2),
            Color32::from_rgb(38, 46, 60),
        );
        painter.rect_filled(
            Rect::from_min_max(
                bar_rect.min,
                Pos2::new(
                    bar_rect.left() + bar_rect.width() * progress,
                    bar_rect.max.y,
                ),
            ),
            CornerRadius::same(2),
            palette.lcd_bg,
        );

        let seek_resp = ui
            .interact(
                bar_rect.expand(5.0),
                ui.scope_id().with("compact_hud_seek"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if (seek_resp.clicked() || seek_resp.dragged())
            && state.duration_secs > 0.1
            && let Some(pos) = seek_resp.interact_pointer_pos()
        {
            let frac = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
            actions.push(WalkmanAction::Seek(frac * state.duration_secs));
        }
    }

    let bay_click_rect = if !state.bottom_visible && state.album.is_some() {
        Rect::from_min_max(
            bay_rect.min,
            Pos2::new(bay_rect.right(), bay_rect.bottom() - 48.0),
        )
    } else {
        bay_rect
    };
    let resp = ui
        .interact(
            bay_click_rect,
            ui.scope_id().with("cassette_bay"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        if state.door_open > 0.5 {
            actions.push(WalkmanAction::Eject);
        } else if state.is_playing {
            actions.push(WalkmanAction::Pause);
        } else if state.album.is_some() {
            actions.push(WalkmanAction::Play);
        }
    }
}

fn paint_bay_mechanism(painter: &Painter, bay_rect: Rect) {
    let left_spindle = Pos2::new(
        bay_rect.center().x - bay_rect.width() * 0.18,
        bay_rect.center().y,
    );
    let right_spindle = Pos2::new(
        bay_rect.center().x + bay_rect.width() * 0.18,
        bay_rect.center().y,
    );
    for center in [left_spindle, right_spindle] {
        painter.circle_filled(center, 18.0, Color32::from_rgb(24, 28, 36));
        painter.circle_stroke(
            center,
            18.0,
            Stroke::new(1.0_f32, Color32::from_rgb(44, 52, 66)),
        );
        painter.circle_filled(center, 6.0, Color32::from_rgb(86, 94, 108));
    }

    let head_rect = Rect::from_center_size(
        Pos2::new(bay_rect.center().x, bay_rect.bottom() - 16.0),
        Vec2::new(42.0, 14.0),
    );
    painter.rect_filled(
        head_rect,
        CornerRadius::same(3),
        Color32::from_rgb(56, 62, 74),
    );
    painter.rect_stroke(
        head_rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, Color32::from_rgb(94, 102, 118)),
        StrokeKind::Inside,
    );
}

fn paint_lcd_panel(
    ui: &mut Ui,
    rect: Rect,
    state: &WalkmanViewState<'_>,
    palette: &WalkmanPalette,
    actions: &mut Vec<WalkmanAction>,
) {
    let painter = ui.painter();

    painter.rect_filled(rect.expand(3.0), CornerRadius::same(8), palette.bay_frame);
    let lcd_bg = palette.lcd_bg;
    let lcd_ink = palette.lcd_ink;
    let lcd_ink_dim = Color32::from_rgba_unmultiplied(lcd_ink.r(), lcd_ink.g(), lcd_ink.b(), 90);

    painter.rect_filled(rect, CornerRadius::same(6), lcd_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.5_f32, palette.lcd_border),
        StrokeKind::Inside,
    );

    let status_text = if state.door_open > 0.5 {
        "EJECT"
    } else if state.is_playing {
        "PLAY"
    } else if state.is_paused {
        "PAUSE"
    } else {
        "STOP"
    };

    painter.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 8.0),
        Align2::LEFT_TOP,
        status_text,
        FontId::monospace(11.5),
        lcd_ink,
    );

    let track_total = state.album.map_or(0, |a| a.tracks.len());
    let track_counter = if track_total > 0 {
        format!("TRK {:02}/{:02}", state.track_index + 1, track_total)
    } else {
        "TRK --/--".to_owned()
    };
    painter.text(
        Pos2::new(rect.center().x - 10.0, rect.top() + 8.0),
        Align2::CENTER_TOP,
        track_counter,
        FontId::monospace(11.5),
        lcd_ink,
    );

    let rpt_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 40.0, rect.top() + 6.0),
        Vec2::new(32.0, 16.0),
    );
    let shf_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 78.0, rect.top() + 6.0),
        Vec2::new(34.0, 16.0),
    );

    for (badge_rect, label, enabled, action, id_tag) in [
        (
            shf_rect,
            "SHF",
            state.shuffle,
            WalkmanAction::ToggleShuffle,
            "shf",
        ),
        (
            rpt_rect,
            "RPT",
            state.repeat,
            WalkmanAction::ToggleRepeat,
            "rpt",
        ),
    ] {
        let resp = ui
            .interact(badge_rect, ui.scope_id().with(id_tag), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if enabled {
            painter.rect_filled(badge_rect, CornerRadius::same(2), lcd_ink);
        } else {
            painter.rect_stroke(
                badge_rect,
                CornerRadius::same(2),
                Stroke::new(0.8_f32, lcd_ink_dim),
                StrokeKind::Inside,
            );
        }
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(9.5),
            if enabled { lcd_bg } else { lcd_ink_dim },
        );
        if resp.clicked() {
            actions.push(action);
        }
    }

    let marquee_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top() + 28.0),
        Pos2::new(rect.right() - 10.0, rect.top() + 64.0),
    );
    let marquee_painter = painter.with_clip_rect(marquee_rect);

    let full_title = if state.track_title.is_empty() {
        state.lang.tr().walkman_insert_tape.to_owned()
    } else {
        state.track_title.to_owned()
    };

    let title_font = FontId::monospace(14.0);
    let approx_width = full_title.chars().count() as f32 * 8.6;
    let scroll_x = if approx_width > marquee_rect.width() {
        let cycle = approx_width + 64.0;
        let offset = (state.marquee_time * 34.0) % cycle;
        marquee_rect.left() - offset
    } else {
        marquee_rect.left()
    };

    marquee_painter.text(
        Pos2::new(scroll_x, marquee_rect.top() + 2.0),
        Align2::LEFT_TOP,
        &full_title,
        title_font.clone(),
        lcd_ink,
    );
    if approx_width > marquee_rect.width() {
        marquee_painter.text(
            Pos2::new(scroll_x + approx_width + 64.0, marquee_rect.top() + 2.0),
            Align2::LEFT_TOP,
            &full_title,
            title_font,
            lcd_ink,
        );
    }

    if !state.track_artist.is_empty() {
        marquee_painter.text(
            Pos2::new(marquee_rect.left(), marquee_rect.top() + 21.0),
            Align2::LEFT_TOP,
            state.track_artist,
            FontId::monospace(10.5),
            lcd_ink.gamma_multiply(0.8),
        );
    }

    let bar_y = rect.bottom() - 24.0;
    painter.text(
        Pos2::new(rect.left() + 10.0, bar_y),
        Align2::LEFT_CENTER,
        format_time(state.position_secs),
        FontId::monospace(11.0),
        lcd_ink,
    );
    painter.text(
        Pos2::new(rect.right() - 10.0, bar_y),
        Align2::RIGHT_CENTER,
        format_time(state.duration_secs),
        FontId::monospace(11.0),
        lcd_ink,
    );

    let bar_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 56.0, bar_y - 6.0),
        Pos2::new(rect.right() - 56.0, bar_y + 6.0),
    );
    let bar_resp = ui
        .interact(
            bar_rect.expand(4.0),
            ui.scope_id().with("lcd_seek"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);

    let segments = 24;
    let progress = if state.duration_secs > 0.01 {
        (state.position_secs / state.duration_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled_segments = (progress * segments as f32).round() as usize;
    let seg_gap = 2.0;
    let seg_w = (bar_rect.width() - seg_gap * (segments - 1) as f32) / segments as f32;
    for i in 0..segments {
        let sx = bar_rect.left() + (i as f32) * (seg_w + seg_gap);
        let seg_rect =
            Rect::from_min_size(Pos2::new(sx, bar_rect.top() + 1.0), Vec2::new(seg_w, 10.0));
        painter.rect_filled(
            seg_rect,
            CornerRadius::same(1),
            if i < filled_segments {
                lcd_ink
            } else {
                lcd_ink_dim.gamma_multiply(0.45)
            },
        );
    }

    if (bar_resp.clicked() || bar_resp.dragged())
        && state.duration_secs > 0.1
        && let Some(pos) = bar_resp.interact_pointer_pos()
    {
        let frac = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
        actions.push(WalkmanAction::Seek(frac * state.duration_secs));
    }
}

fn paint_vu_meter(painter: &Painter, rect: Rect, palette: &WalkmanPalette, left: f32, right: f32) {
    painter.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(16, 20, 28));
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, palette.bay_border.gamma_multiply(0.75)),
        StrokeKind::Inside,
    );

    let segments = 18;
    for (row_idx, (label, level)) in [("L", left), ("R", right)].into_iter().enumerate() {
        let y = rect.top() + 6.0 + (row_idx as f32) * 13.0;
        painter.text(
            Pos2::new(rect.left() + 9.0, y + 4.5),
            Align2::LEFT_CENTER,
            label,
            FontId::monospace(9.5),
            Color32::from_rgb(166, 184, 212),
        );

        let bar_left = rect.left() + 24.0;
        let bar_right = rect.right() - 10.0;
        let gap = 2.5;
        let seg_w = (bar_right - bar_left - gap * (segments - 1) as f32) / segments as f32;
        let active_count = (level.clamp(0.0, 1.0) * segments as f32).round() as usize;

        for i in 0..segments {
            let sx = bar_left + (i as f32) * (seg_w + gap);
            let seg_rect = Rect::from_min_size(Pos2::new(sx, y), Vec2::new(seg_w, 8.5));
            let lit = i < active_count;
            let color = if i >= segments - 3 {
                if lit {
                    Color32::from_rgb(245, 68, 56)
                } else {
                    Color32::from_rgb(56, 24, 26)
                }
            } else if i >= segments - 6 {
                if lit {
                    Color32::from_rgb(248, 186, 48)
                } else {
                    Color32::from_rgb(58, 48, 22)
                }
            } else if lit {
                Color32::from_rgb(64, 218, 126)
            } else {
                Color32::from_rgb(22, 46, 36)
            };
            painter.rect_filled(seg_rect, CornerRadius::same(1), color);
        }
    }
}

fn paint_bottom_controls(
    ui: &mut Ui,
    rect: Rect,
    state: &WalkmanViewState<'_>,
    palette: &WalkmanPalette,
    actions: &mut Vec<WalkmanAction>,
) {
    // Left: MEGA BASS button
    let bass_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.top() + 4.0),
        Vec2::new(96.0, 34.0),
    );
    let bass_resp = ui
        .interact(bass_rect, ui.scope_id().with("mega_bass"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    {
        let painter = ui.painter();
        let bass_color = if state.mega_bass {
            palette.bass_active
        } else if bass_resp.hovered() {
            brighten(palette.bass_idle, 20)
        } else {
            palette.bass_idle
        };
        painter.rect_filled(bass_rect, CornerRadius::same(7), bass_color);
        painter.rect_stroke(
            bass_rect,
            CornerRadius::same(7),
            Stroke::new(
                if state.mega_bass { 1.8_f32 } else { 1.0_f32 },
                if state.mega_bass {
                    palette.bass_border
                } else {
                    Color32::from_black_alpha(120)
                },
            ),
            StrokeKind::Inside,
        );
        painter.text(
            bass_rect.center(),
            Align2::CENTER_CENTER,
            if state.mega_bass {
                "MEGA BASS"
            } else {
                "BASS OFF"
            },
            FontId::monospace(10.0),
            Color32::from_rgb(252, 246, 236),
        );
    }
    if bass_resp.clicked() {
        actions.push(WalkmanAction::ToggleMegaBass);
    }

    // Middle: 5-Band EQ drawer toggle button
    let eq_rect = Rect::from_min_size(
        Pos2::new(bass_rect.right() + 8.0, rect.top() + 4.0),
        Vec2::new(56.0, 34.0),
    );
    let eq_resp = ui
        .interact(eq_rect, ui.scope_id().with("toggle_eq"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(state.lang.tr().walkman_eq_tip);
    {
        let painter = ui.painter();
        let eq_modified = state.eq_bands.iter().any(|&db| db.abs() > 0.25);
        let eq_bg = if state.eq_visible {
            palette.vol_fill
        } else if eq_resp.hovered() {
            brighten(palette.bay_frame, 28)
        } else {
            palette.bay_frame
        };
        painter.rect_filled(eq_rect, CornerRadius::same(7), eq_bg);
        painter.rect_stroke(
            eq_rect,
            CornerRadius::same(7),
            Stroke::new(
                if state.eq_visible || eq_modified {
                    1.5_f32
                } else {
                    1.0_f32
                },
                if state.eq_visible || eq_modified {
                    palette.border_outer
                } else {
                    Color32::from_black_alpha(120)
                },
            ),
            StrokeKind::Inside,
        );
        let eq_ink = if is_dark(eq_bg) {
            Color32::from_rgb(242, 246, 252)
        } else {
            Color32::from_rgb(20, 24, 32)
        };
        let icon_box = Rect::from_min_size(
            Pos2::new(eq_rect.left() + 6.0, eq_rect.top() + 7.0),
            Vec2::new(18.0, 20.0),
        );
        let eq_anim = hover_anim_t(
            ui.ctx(),
            ui.scope_id().with("toggle_eq_anim"),
            eq_resp.hovered(),
            0.75,
        );
        paint_eq_icon(painter, icon_box, eq_ink, eq_anim);
        painter.text(
            Pos2::new(icon_box.right() + 4.0, eq_rect.center().y),
            Align2::LEFT_CENTER,
            "EQ",
            FontId::monospace(10.5),
            eq_ink,
        );
    }
    if eq_resp.clicked() {
        actions.push(WalkmanAction::ToggleEq);
    }

    // Right: Tactile metallic volume slider (0..10)
    let vol_area = Rect::from_min_max(
        Pos2::new(eq_rect.right() + 12.0, rect.top() + 2.0),
        Pos2::new(rect.right(), rect.top() + 40.0),
    );
    let painter = ui.painter();
    painter.text(
        Pos2::new(vol_area.left(), vol_area.top()),
        Align2::LEFT_TOP,
        format!("VOL {:02}", (state.volume * 10.0).round() as u32),
        FontId::monospace(10.0),
        palette.sub_text,
    );

    let track_rect = Rect::from_min_max(
        Pos2::new(vol_area.left(), vol_area.top() + 20.0),
        Pos2::new(vol_area.right(), vol_area.top() + 28.0),
    );
    let vol_resp = ui
        .interact(
            track_rect.expand(8.0),
            ui.scope_id().with("walkman_vol"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);

    let painter = ui.painter();
    painter.rect_filled(track_rect, CornerRadius::same(4), palette.bay_frame);
    let knob_x = track_rect.left() + state.volume.clamp(0.0, 1.0) * track_rect.width();
    painter.rect_filled(
        Rect::from_min_max(track_rect.min, Pos2::new(knob_x, track_rect.max.y)),
        CornerRadius::same(4),
        palette.vol_fill,
    );

    let knob_rect = Rect::from_center_size(
        Pos2::new(knob_x, track_rect.center().y),
        Vec2::new(16.0, 20.0),
    );
    painter.rect_filled(
        knob_rect,
        CornerRadius::same(3),
        Color32::from_rgb(204, 212, 224),
    );
    painter.rect_stroke(
        knob_rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, Color32::from_rgb(44, 54, 72)),
        StrokeKind::Inside,
    );
    for dx in [-3.0_f32, 0.0, 3.0] {
        painter.line_segment(
            [
                Pos2::new(knob_rect.center().x + dx, knob_rect.top() + 4.0),
                Pos2::new(knob_rect.center().x + dx, knob_rect.bottom() - 4.0),
            ],
            Stroke::new(1.0_f32, Color32::from_rgb(94, 104, 122)),
        );
    }

    if (vol_resp.clicked() || vol_resp.dragged())
        && let Some(pos) = vol_resp.interact_pointer_pos()
    {
        let v = ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
        actions.push(WalkmanAction::SetVolume(v));
    }
}

fn paint_equalizer_panel(
    ui: &mut Ui,
    rect: Rect,
    state: &WalkmanViewState<'_>,
    palette: &WalkmanPalette,
    actions: &mut Vec<WalkmanAction>,
) {
    // Recessed dark equalizer housing
    {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(14, 18, 26));
        painter.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.2_f32, palette.bay_border.gamma_multiply(0.8)),
            StrokeKind::Inside,
        );
    }

    // Top row: Preset pills (FLAT, ROCK, POP, JAZZ, BASS, VOCAL, ELECTRO)
    let active_preset = EqPreset::match_gains(state.eq_bands);
    let preset_row = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + 7.0),
        Pos2::new(rect.right() - 8.0, rect.top() + 26.0),
    );
    let preset_gap = 4.0;
    let preset_count = EqPreset::ALL.len() as f32;
    let pill_w = (preset_row.width() - preset_gap * (preset_count - 1.0)) / preset_count;

    for (idx, preset) in EqPreset::ALL.into_iter().enumerate() {
        let px = preset_row.left() + (idx as f32) * (pill_w + preset_gap);
        let pill_rect = Rect::from_min_size(
            Pos2::new(px, preset_row.top()),
            Vec2::new(pill_w, preset_row.height()),
        );
        let resp = ui
            .interact(
                pill_rect,
                ui.scope_id().with(("eq_preset", idx)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let is_selected = active_preset == Some(preset);

        let painter = ui.painter();
        let bg = if is_selected {
            palette.vol_fill
        } else if resp.hovered() {
            Color32::from_rgb(44, 54, 72)
        } else {
            Color32::from_rgb(24, 30, 42)
        };
        painter.rect_filled(pill_rect, CornerRadius::same(4), bg);
        painter.text(
            pill_rect.center(),
            Align2::CENTER_CENTER,
            preset.label(),
            FontId::monospace(8.0),
            if is_selected && !is_dark(bg) {
                Color32::from_rgb(18, 22, 30)
            } else {
                Color32::from_rgb(228, 236, 248)
            },
        );

        if resp.clicked() {
            actions.push(WalkmanAction::ApplyEqPreset(preset));
        }
    }

    // Bottom section: 5 vertical mechanical faders with +12 / 0 / -12 dB scale
    let faders_top = preset_row.bottom() + 18.0;
    let faders_bottom = rect.bottom() - 20.0;
    let faders_mid = (faders_top + faders_bottom) * 0.5;

    // Left scale markers (+12, 0, -12)
    {
        let painter = ui.painter();
        let scale_x = rect.left() + 26.0;
        let scale_color = Color32::from_rgb(122, 138, 162);
        for (y, text) in [
            (faders_top, "+12"),
            (faders_mid, "0"),
            (faders_bottom, "-12"),
        ] {
            painter.text(
                Pos2::new(scale_x, y),
                Align2::RIGHT_CENTER,
                text,
                FontId::monospace(8.0),
                scale_color,
            );
        }
        // Subtle 0 dB center reference dashed line across all 5 bands
        painter.line_segment(
            [
                Pos2::new(scale_x + 8.0, faders_mid),
                Pos2::new(rect.right() - 12.0, faders_mid),
            ],
            Stroke::new(0.8_f32, Color32::from_white_alpha(26)),
        );
    }

    let left_pad = rect.left() + 40.0;
    let right_pad = rect.right() - 14.0;
    let col_w = (right_pad - left_pad) / 5.0;

    for band_idx in 0..5 {
        let cx = left_pad + (band_idx as f32 + 0.5) * col_w;
        let db = state.eq_bands[band_idx].clamp(EQ_MIN_DB, EQ_MAX_DB);
        let norm = (db - EQ_MIN_DB) / (EQ_MAX_DB - EQ_MIN_DB); // 0.0 = -12dB, 1.0 = +12dB
        let knob_y = faders_bottom - norm * (faders_bottom - faders_top);

        let hit_rect = Rect::from_min_max(
            Pos2::new(cx - col_w * 0.42, faders_top - 8.0),
            Pos2::new(cx + col_w * 0.42, faders_bottom + 8.0),
        );
        let resp = ui
            .interact(
                hit_rect,
                ui.scope_id().with(("eq_band", band_idx)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(state.lang.tr().walkman_eq_band_tip);

        let painter = ui.painter();

        // Live dB value above fader
        let db_text = if db.abs() < 0.4 {
            "0".to_owned()
        } else if db > 0.0 {
            format!("+{:.0}", db)
        } else {
            format!("{:.0}", db)
        };
        painter.text(
            Pos2::new(cx, faders_top - 10.0),
            Align2::CENTER_CENTER,
            db_text,
            FontId::monospace(8.5),
            if db.abs() > 0.4 {
                palette.vol_fill
            } else {
                Color32::from_rgb(138, 152, 174)
            },
        );

        // Recessed vertical track slot
        let track = Rect::from_min_max(
            Pos2::new(cx - 2.5, faders_top),
            Pos2::new(cx + 2.5, faders_bottom),
        );
        painter.rect_filled(track, CornerRadius::same(2), Color32::from_rgb(28, 34, 46));

        // Colored fill from 0 dB center line to knob position
        let fill_top = knob_y.min(faders_mid);
        let fill_bot = knob_y.max(faders_mid);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(cx - 2.0, fill_top), Pos2::new(cx + 2.0, fill_bot)),
            CornerRadius::same(1),
            palette.vol_fill,
        );

        // Metallic fader cap
        let cap = Rect::from_center_size(Pos2::new(cx, knob_y), Vec2::new(22.0, 10.0));
        let cap_fill = if resp.hovered() || resp.dragged() {
            Color32::from_rgb(232, 238, 248)
        } else {
            Color32::from_rgb(196, 204, 218)
        };
        painter.rect_filled(cap, CornerRadius::same(2), cap_fill);
        painter.rect_stroke(
            cap,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, Color32::from_rgb(36, 44, 58)),
            StrokeKind::Inside,
        );
        // Center indicator notch on fader cap
        painter.line_segment(
            [
                Pos2::new(cap.left() + 4.0, cap.center().y),
                Pos2::new(cap.right() - 4.0, cap.center().y),
            ],
            Stroke::new(1.2_f32, Color32::from_rgb(52, 62, 78)),
        );

        // Frequency label below fader
        painter.text(
            Pos2::new(cx, faders_bottom + 11.0),
            Align2::CENTER_CENTER,
            EQ_BAND_LABELS[band_idx],
            FontId::monospace(8.5),
            Color32::from_rgb(168, 184, 210),
        );

        if resp.double_clicked() {
            actions.push(WalkmanAction::SetEqBand(band_idx, 0.0));
        } else if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let frac = ((faders_bottom - pos.y) / (faders_bottom - faders_top)).clamp(0.0, 1.0);
            let new_db = (EQ_MIN_DB + frac * (EQ_MAX_DB - EQ_MIN_DB)).round();
            actions.push(WalkmanAction::SetEqBand(band_idx, new_db));
        }
    }
}

fn is_dark(c: Color32) -> bool {
    let luma = 0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b());
    luma < 120.0
}

fn brighten(c: Color32, delta: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r().saturating_add(delta),
        c.g().saturating_add(delta),
        c.b().saturating_add(delta),
        c.a(),
    )
}

fn darken(c: Color32, delta: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r().saturating_sub(delta),
        c.g().saturating_sub(delta),
        c.b().saturating_sub(delta),
        c.a(),
    )
}
