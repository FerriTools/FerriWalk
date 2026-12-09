use std::f32::consts::TAU;

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureId, Vec2,
};

use crate::models::{Album, CassetteStyle};

/// Parameters controlling how a cassette is rendered (static in library or animated in deck).
pub struct CassetteRenderParams<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub badge: &'a str,
    pub style: CassetteStyle,
    pub cover_texture: Option<TextureId>,
    /// Playback progress in `0.0..=1.0` controlling left/right magnetic tape spool radii.
    pub tape_progress: f32,
    /// Rotation angle in radians for the left sprocket reel.
    pub left_reel_angle: f32,
    /// Rotation angle in radians for the right sprocket reel.
    pub right_reel_angle: f32,
    /// Hover lift/glow factor in `0.0..=1.0`.
    pub highlight: f32,
    /// Whether this cassette is currently loaded in the Walkman deck.
    pub is_loaded: bool,
    /// Compact mode hides tiny details when drawn small.
    pub compact: bool,
}

impl<'a> CassetteRenderParams<'a> {
    pub fn from_album(
        album: &'a Album,
        badge: &'a str,
        cover_texture: Option<TextureId>,
        tape_progress: f32,
        left_reel_angle: f32,
        right_reel_angle: f32,
    ) -> Self {
        Self {
            title: &album.title,
            artist: &album.artist,
            badge,
            style: album.style,
            cover_texture,
            tape_progress,
            left_reel_angle,
            right_reel_angle,
            highlight: 0.0,
            is_loaded: false,
            compact: false,
        }
    }
}

/// Draws a detailed skeuomorphic compact cassette within `rect`.
pub fn paint_cassette(painter: &Painter, rect: Rect, params: &CassetteRenderParams<'_>) {
    let palette = params.style.palette();
    let w = rect.width();
    let h = rect.height();
    let rounding = (w * 0.032).clamp(4.0, 12.0);

    // 1. Drop shadow
    let shadow_offset = Vec2::new(w * 0.015, h * (0.035 + params.highlight * 0.025));
    let shadow_rect = rect.translate(shadow_offset);
    painter.rect_filled(
        shadow_rect,
        CornerRadius::same(rounding as u8),
        Color32::from_black_alpha(110),
    );

    // 2. Main cassette shell
    let shell_color = if params.highlight > 0.01 {
        lerp_color(palette.shell, palette.shell_border, params.highlight * 0.25)
    } else {
        palette.shell
    };
    painter.rect_filled(rect, CornerRadius::same(rounding as u8), shell_color);

    // Subtle inner translucent depth & ribs
    let inner_rect = rect.shrink2(Vec2::new(w * 0.025, h * 0.04));
    painter.rect_filled(
        inner_rect,
        CornerRadius::same((rounding * 0.7) as u8),
        palette
            .shell_inner
            .gamma_multiply(if palette.translucent { 0.75 } else { 0.55 }),
    );

    // Metallic/plastic top-left bevel highlight
    painter.rect_stroke(
        rect,
        CornerRadius::same(rounding as u8),
        Stroke::new(
            if params.is_loaded { 2.0 } else { 1.2_f32 },
            if params.is_loaded {
                Color32::from_rgb(245, 168, 58)
            } else {
                palette.shell_border
            },
        ),
        StrokeKind::Inside,
    );

    // 3. Paper label area (upper ~66% of the cassette)
    let label_rect = Rect::from_min_max(
        Pos2::new(rect.left() + w * 0.06, rect.top() + h * 0.08),
        Pos2::new(rect.right() - w * 0.06, rect.top() + h * 0.72),
    );
    let label_rounding = (w * 0.018).clamp(2.0, 6.0) as u8;
    painter.rect_filled(
        label_rect,
        CornerRadius::same(label_rounding),
        palette.label_bg,
    );

    // Retro dual horizontal stripes across the lower-middle of the label
    let stripe_top = label_rect.top() + label_rect.height() * 0.44;
    let stripe_h1 = (label_rect.height() * 0.11).max(2.5);
    let stripe_h2 = (label_rect.height() * 0.06).max(1.5);
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(label_rect.left(), stripe_top),
            Vec2::new(label_rect.width(), stripe_h1),
        ),
        CornerRadius::ZERO,
        palette.stripe_primary,
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(label_rect.left(), stripe_top + stripe_h1),
            Vec2::new(label_rect.width(), stripe_h2),
        ),
        CornerRadius::ZERO,
        palette.stripe_secondary,
    );

    // Subtle ruled writing lines in upper label area
    // Cover art thumbnail on the left side of the label (if available) or Side "A" badge
    let badge_size = (label_rect.height() * 0.34).clamp(14.0, 42.0);
    let left_anchor = Pos2::new(label_rect.left() + w * 0.025, label_rect.top() + h * 0.035);
    let badge_right_x = if let Some(tex_id) = params.cover_texture {
        let cover_rect = Rect::from_min_size(left_anchor, Vec2::splat(badge_size));
        painter.image(
            tex_id,
            cover_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(
            cover_rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, palette.label_text.gamma_multiply(0.35)),
            StrokeKind::Inside,
        );
        cover_rect.right()
    } else {
        let side_box = Rect::from_min_size(
            left_anchor,
            Vec2::new((w * 0.068).clamp(16.0, 24.0), (h * 0.115).clamp(15.0, 22.0)),
        );
        painter.rect_filled(side_box, CornerRadius::same(2), palette.label_text);
        painter.text(
            side_box.center(),
            Align2::CENTER_CENTER,
            "A",
            FontId::monospace((side_box.height() * 0.72).clamp(9.0, 14.0)),
            palette.label_bg,
        );
        side_box.right()
    };

    // Text and ruled lines start cleanly to the right of the Side "A" badge / cover art
    let text_left_x = badge_right_x + (w * 0.032).clamp(7.0, 12.0);
    let rule_color = palette.label_text.gamma_multiply(0.18);
    let rule1_y = label_rect.top() + label_rect.height() * 0.21;
    let rule2_y = label_rect.top() + label_rect.height() * 0.37;
    let right_badge_reserve = (w * 0.16).clamp(34.0, 56.0);
    painter.line_segment(
        [
            Pos2::new(text_left_x, rule1_y),
            Pos2::new(label_rect.right() - right_badge_reserve, rule1_y),
        ],
        Stroke::new(0.8_f32, rule_color),
    );
    painter.line_segment(
        [
            Pos2::new(text_left_x, rule2_y),
            Pos2::new(label_rect.right() - label_rect.width() * 0.04, rule2_y),
        ],
        Stroke::new(0.8_f32, rule_color),
    );

    // Top-right tape duration / type badge (e.g. "C-48" or "HF-90")
    let badge_font = FontId::monospace((h * 0.068).clamp(8.5, 13.0));
    painter.text(
        Pos2::new(label_rect.right() - w * 0.025, label_rect.top() + h * 0.045),
        Align2::RIGHT_TOP,
        params.badge,
        badge_font,
        palette.stripe_primary,
    );

    // Album title & artist text on the label
    let title_font_size = (h * 0.086).clamp(10.0, 15.5);
    let artist_font_size = (h * 0.068).clamp(8.5, 12.5);
    let avail_title_w = (label_rect.right() - right_badge_reserve - text_left_x - 4.0).max(40.0);
    let avail_artist_w = (label_rect.right() - label_rect.width() * 0.04 - text_left_x).max(50.0);
    let max_chars_title = (avail_title_w / (title_font_size * 0.58)).max(6.0) as usize;
    let max_chars_artist = (avail_artist_w / (artist_font_size * 0.58)).max(8.0) as usize;

    let display_title = truncate_str(params.title, max_chars_title);
    let display_artist = truncate_str(params.artist, max_chars_artist);

    painter.text(
        Pos2::new(text_left_x, label_rect.top() + label_rect.height() * 0.05),
        Align2::LEFT_TOP,
        display_title,
        FontId::proportional(title_font_size),
        palette.label_text,
    );

    painter.text(
        Pos2::new(text_left_x, label_rect.top() + label_rect.height() * 0.23),
        Align2::LEFT_TOP,
        display_artist,
        FontId::proportional(artist_font_size),
        palette.label_text.gamma_multiply(0.76),
    );

    // 4. Central Magnetic Tape Window & Reels
    let window_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + h * 0.50),
        Vec2::new(w * 0.62, h * 0.25),
    );
    let win_rounding = (h * 0.045).clamp(4.0, 10.0) as u8;

    // Dark casing cutout surrounding the window
    painter.rect_filled(
        window_rect.expand(2.5),
        CornerRadius::same(win_rounding),
        palette.shell_inner,
    );
    painter.rect_filled(
        window_rect,
        CornerRadius::same(win_rounding.saturating_sub(1)),
        Color32::from_rgb(16, 15, 18),
    );

    // Clip reels & wound magnetic tape inside the tape window
    let clipped = painter.with_clip_rect(window_rect);
    let left_reel_center = Pos2::new(rect.center().x - w * 0.185, window_rect.center().y);
    let right_reel_center = Pos2::new(rect.center().x + w * 0.185, window_rect.center().y);

    let hub_radius = (h * 0.088).clamp(8.0, 24.0);
    let min_tape_r = hub_radius * 1.18;
    let max_tape_r = hub_radius * 2.55;
    let progress = params.tape_progress.clamp(0.0, 1.0);
    let left_tape_r = lerp(max_tape_r, min_tape_r, progress);
    let right_tape_r = lerp(min_tape_r, max_tape_r, progress);

    // Draw wound magnetic tape packs (dark brown ferric oxide look)
    paint_tape_spool(&clipped, left_reel_center, left_tape_r);
    paint_tape_spool(&clipped, right_reel_center, right_tape_r);

    // Subtle central window bridge/scale ticks
    let bridge_rect = Rect::from_center_size(
        window_rect.center(),
        Vec2::new(window_rect.width() * 0.30, window_rect.height() * 0.86),
    );
    clipped.rect_filled(
        bridge_rect,
        CornerRadius::same(3),
        Color32::from_rgba_unmultiplied(12, 12, 16, 175),
    );
    if !params.compact {
        let tick_y = bridge_rect.bottom() - 4.0;
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let x = lerp(bridge_rect.left() + 6.0, bridge_rect.right() - 6.0, t);
            let tick_h = if i % 2 == 0 { 5.0 } else { 3.0 };
            clipped.line_segment(
                [Pos2::new(x, tick_y), Pos2::new(x, tick_y - tick_h)],
                Stroke::new(1.0_f32, Color32::from_white_alpha(120)),
            );
        }
    }

    // Draw spinning toothed sprocket hubs on top
    paint_sprocket_reel(
        &clipped,
        left_reel_center,
        hub_radius,
        params.left_reel_angle,
    );
    paint_sprocket_reel(
        &clipped,
        right_reel_center,
        hub_radius,
        params.right_reel_angle,
    );

    // Glass glare across the tape window
    clipped.line_segment(
        [
            Pos2::new(window_rect.left() + w * 0.04, window_rect.top() + 2.0),
            Pos2::new(window_rect.left() + w * 0.14, window_rect.bottom() - 2.0),
        ],
        Stroke::new((w * 0.015).max(2.0), Color32::from_white_alpha(20)),
    );

    // Window outer border
    painter.rect_stroke(
        window_rect,
        CornerRadius::same(win_rounding.saturating_sub(1)),
        Stroke::new(1.0_f32, palette.shell_border.gamma_multiply(0.65)),
        StrokeKind::Inside,
    );

    // 5. Bottom trapezoidal magnetic head housing (iconic cassette silhouette)
    let trap_top_y = rect.bottom() - h * 0.21;
    let trap_bot_y = rect.bottom() - h * 0.015;
    let trap_points = vec![
        Pos2::new(rect.left() + w * 0.18, trap_bot_y),
        Pos2::new(rect.left() + w * 0.22, trap_top_y),
        Pos2::new(rect.right() - w * 0.22, trap_top_y),
        Pos2::new(rect.right() - w * 0.18, trap_bot_y),
    ];
    painter.add(Shape::convex_polygon(
        trap_points,
        palette.shell.gamma_multiply(0.86),
        Stroke::new(1.0_f32, palette.shell_border.gamma_multiply(0.7)),
    ));

    // Capstan & alignment holes inside the trapezoid
    let hole_y = lerp(trap_top_y, trap_bot_y, 0.58);
    let hole_r = (h * 0.032).clamp(2.2, 5.5);
    let hole_color = Color32::from_rgb(14, 14, 18);
    let hole_rim = Stroke::new(0.8_f32, palette.shell_border.gamma_multiply(0.55));
    for offset in [-0.20_f32, 0.20] {
        let c = Pos2::new(rect.center().x + w * offset, hole_y);
        painter.circle_filled(c, hole_r, hole_color);
        painter.circle_stroke(c, hole_r, hole_rim);
    }
    for offset in [-0.09_f32, 0.09] {
        let c = Pos2::new(rect.center().x + w * offset, hole_y + hole_r * 0.2);
        painter.rect_filled(
            Rect::from_center_size(c, Vec2::new(hole_r * 1.5, hole_r * 1.3)),
            CornerRadius::same(1),
            hole_color,
        );
    }

    // 6. Corner Phillips screws
    if !params.compact {
        let screw_r = (w * 0.013).clamp(2.0, 4.2);
        let inset_x = w * 0.042;
        let inset_y = h * 0.062;
        let screws = [
            Pos2::new(rect.left() + inset_x, rect.top() + inset_y),
            Pos2::new(rect.right() - inset_x, rect.top() + inset_y),
            Pos2::new(rect.left() + inset_x, rect.bottom() - inset_y),
            Pos2::new(rect.right() - inset_x, rect.bottom() - inset_y),
            Pos2::new(
                rect.center().x,
                trap_top_y + (trap_bot_y - trap_top_y) * 0.30,
            ),
        ];
        for center in screws {
            paint_screw(painter, center, screw_r);
        }
    }
}

/// Draws a transparent acrylic Norelco cassette jewel case with J-card for multi-track albums.
/// When `is_loaded` is true, the cassette inside is shown as removed (currently in the Walkman).
pub fn paint_cassette_case(
    painter: &Painter,
    rect: Rect,
    album: &Album,
    cover_texture: Option<TextureId>,
    highlight: f32,
    is_loaded: bool,
) {
    let palette = album.style.palette();
    let w = rect.width();
    let h = rect.height();
    let rounding = (w * 0.028).clamp(4.0, 9.0);

    // 1. Drop shadow beneath the jewel case
    let shadow_offset = Vec2::new(w * 0.018, h * (0.04 + highlight * 0.03));
    painter.rect_filled(
        rect.translate(shadow_offset),
        CornerRadius::same(rounding as u8),
        Color32::from_black_alpha(125),
    );

    // 2. Outer translucent acrylic case body
    let case_bg = Color32::from_rgba_unmultiplied(215, 228, 245, 34);
    painter.rect_filled(rect, CornerRadius::same(rounding as u8), case_bg);

    // Inner recessed tray
    let inner = rect.shrink2(Vec2::new(4.5, 4.5));
    painter.rect_filled(
        inner,
        CornerRadius::same((rounding * 0.55) as u8),
        Color32::from_rgb(18, 20, 26),
    );

    // 3. Left clear plastic hinge spine (classic cassette case ribs)
    let spine_w = (w * 0.095).clamp(18.0, 28.0);
    let spine_rect =
        Rect::from_min_max(inner.min, Pos2::new(inner.left() + spine_w, inner.bottom()));
    painter.rect_filled(
        spine_rect,
        CornerRadius {
            nw: 3,
            sw: 3,
            ne: 0,
            se: 0,
        },
        palette.shell,
    );
    // Accent stripe running down the spine
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(spine_rect.right() - 4.0, spine_rect.top()),
            Pos2::new(spine_rect.right(), spine_rect.bottom()),
        ),
        CornerRadius::ZERO,
        palette.stripe_primary,
    );
    // Plastic grip notches on the hinge
    let mut ny = spine_rect.top() + 8.0;
    while ny < spine_rect.bottom() - 8.0 {
        painter.line_segment(
            [
                Pos2::new(spine_rect.left() + 3.0, ny),
                Pos2::new(spine_rect.left() + 9.0, ny),
            ],
            Stroke::new(1.0_f32, Color32::from_white_alpha(65)),
        );
        ny += 6.0;
    }

    // 4. Right side peek: either the cassette shell resting inside or the empty spindle pins!
    let peek_w = (w * 0.09).clamp(16.0, 26.0);
    let jcard_rect = Rect::from_min_max(
        Pos2::new(spine_rect.right() + 1.5, inner.top()),
        Pos2::new(inner.right() - peek_w, inner.bottom()),
    );
    let peek_rect = Rect::from_min_max(
        Pos2::new(jcard_rect.right() + 1.5, inner.top() + 2.0),
        Pos2::new(inner.right() - 1.0, inner.bottom() - 2.0),
    );

    if is_loaded {
        // Case is empty because the tape is currently inside the Walkman!
        painter.rect_filled(
            peek_rect,
            CornerRadius::same(2),
            Color32::from_rgb(14, 16, 20),
        );
        // Two tiny empty plastic retention pins
        for frac in [0.30_f32, 0.70] {
            let pin = Pos2::new(
                peek_rect.center().x,
                lerp(peek_rect.top(), peek_rect.bottom(), frac),
            );
            painter.circle_stroke(
                pin,
                4.0,
                Stroke::new(1.0_f32, Color32::from_white_alpha(55)),
            );
        }
    } else {
        // Cassette edge peeking out inside the acrylic case (slides slightly on hover)
        let tape_peek = peek_rect.translate(Vec2::new(highlight * 2.5, 0.0));
        painter.rect_filled(tape_peek, CornerRadius::same(2), palette.shell);
        painter.rect_stroke(
            tape_peek,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, palette.shell_border),
            StrokeKind::Inside,
        );
        // Tiny hint of the cassette label edge
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(tape_peek.left() + 2.0, tape_peek.top() + 10.0),
                Pos2::new(tape_peek.left() + 5.0, tape_peek.bottom() - 10.0),
            ),
            CornerRadius::ZERO,
            palette.stripe_secondary,
        );
    }

    // 5. J-Card Paper Cover Insert
    painter.rect_filled(jcard_rect, CornerRadius::same(2), palette.label_bg);

    // Top retro header stripe on J-card
    let top_stripe_h = (jcard_rect.height() * 0.13).clamp(14.0, 22.0);
    painter.rect_filled(
        Rect::from_min_size(jcard_rect.min, Vec2::new(jcard_rect.width(), top_stripe_h)),
        CornerRadius::ZERO,
        palette.stripe_primary,
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(jcard_rect.left(), jcard_rect.top() + top_stripe_h),
            Vec2::new(jcard_rect.width(), 3.0),
        ),
        CornerRadius::ZERO,
        palette.stripe_secondary,
    );

    // J-Card top header micro-text ("ALBUM CASSETTE" + badge)
    painter.text(
        Pos2::new(
            jcard_rect.left() + 7.0,
            jcard_rect.top() + top_stripe_h * 0.5,
        ),
        Align2::LEFT_CENTER,
        "STEREO ALBUM",
        FontId::monospace(8.5),
        Color32::from_rgb(252, 248, 242),
    );
    painter.text(
        Pos2::new(
            jcard_rect.right() - 7.0,
            jcard_rect.top() + top_stripe_h * 0.5,
        ),
        Align2::RIGHT_CENTER,
        album.duration_badge(),
        FontId::monospace(8.5),
        Color32::from_rgb(252, 248, 242),
    );

    // J-Card body: Large Cover Art + Album Title/Artist/Metadata
    let body_top = jcard_rect.top() + top_stripe_h + 9.0;
    let body_h = (jcard_rect.bottom() - body_top - 8.0).max(20.0);

    let text_left = if let Some(tex_id) = cover_texture {
        let art_size = body_h.min(jcard_rect.width() * 0.48);
        let art_rect = Rect::from_min_size(
            Pos2::new(
                jcard_rect.left() + 8.0,
                body_top + (body_h - art_size) * 0.5,
            ),
            Vec2::splat(art_size),
        );
        painter.image(
            tex_id,
            art_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(
            art_rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, palette.label_text.gamma_multiply(0.35)),
            StrokeKind::Inside,
        );
        art_rect.right() + 9.0
    } else {
        // Stylized mini cassette emblem on the J-card when no cover art is embedded
        let emblem_w = (jcard_rect.width() * 0.28).clamp(36.0, 54.0);
        let emblem_h = emblem_w * 0.66;
        let emblem_rect = Rect::from_min_size(
            Pos2::new(
                jcard_rect.left() + 8.0,
                body_top + (body_h - emblem_h) * 0.5,
            ),
            Vec2::new(emblem_w, emblem_h),
        );
        painter.rect_filled(emblem_rect, CornerRadius::same(3), palette.shell);
        painter.rect_stroke(
            emblem_rect,
            CornerRadius::same(3),
            Stroke::new(1.0_f32, palette.shell_border),
            StrokeKind::Inside,
        );
        let r = (emblem_h * 0.19).max(4.0);
        for dx in [-0.24_f32, 0.24] {
            let c = Pos2::new(
                emblem_rect.center().x + emblem_w * dx,
                emblem_rect.center().y,
            );
            painter.circle_filled(c, r, palette.label_bg);
            painter.circle_filled(c, r * 0.45, Color32::from_rgb(20, 22, 28));
        }
        emblem_rect.right() + 9.0
    };

    let avail_text_w = (jcard_rect.right() - text_left - 6.0).max(32.0);
    let title_size = (h * 0.088).clamp(11.0, 14.5);
    let artist_size = (h * 0.068).clamp(9.5, 12.0);
    let max_title_chars = (avail_text_w / (title_size * 0.56)).max(7.0) as usize;
    let max_artist_chars = (avail_text_w / (artist_size * 0.56)).max(8.0) as usize;

    painter.text(
        Pos2::new(text_left, body_top + 4.0),
        Align2::LEFT_TOP,
        truncate_str(&album.title, max_title_chars),
        FontId::proportional(title_size),
        palette.label_text,
    );
    painter.text(
        Pos2::new(text_left, body_top + 4.0 + title_size + 5.0),
        Align2::LEFT_TOP,
        truncate_str(&album.artist, max_artist_chars),
        FontId::proportional(artist_size),
        palette.label_text.gamma_multiply(0.75),
    );

    // Subtle track count & year pill at bottom of J-card
    let year_part = album.year.map(|y| format!("{y} · ")).unwrap_or_default();
    let info_text = format!("{year_part}{} pistas", album.tracks.len());
    painter.text(
        Pos2::new(text_left, jcard_rect.bottom() - 10.0),
        Align2::LEFT_BOTTOM,
        info_text,
        FontId::monospace(9.0),
        palette.stripe_primary,
    );

    // 6. Diagonal clear acrylic case reflection & specular outer bevel
    let glare_points = vec![
        Pos2::new(rect.left() + w * 0.14, rect.top() + 2.0),
        Pos2::new(rect.left() + w * 0.30, rect.top() + 2.0),
        Pos2::new(rect.left() + w * 0.12, rect.bottom() - 2.0),
        Pos2::new(rect.left() + w * 0.04, rect.bottom() - 2.0),
    ];
    painter.add(Shape::convex_polygon(
        glare_points,
        Color32::from_rgba_unmultiplied(255, 255, 255, (20.0 + highlight * 18.0) as u8),
        Stroke::NONE,
    ));

    // Outer acrylic case border (golden glow when loaded, bright specular when hovered)
    let border_color = if is_loaded {
        Color32::from_rgb(245, 168, 58)
    } else if highlight > 0.05 {
        Color32::from_rgba_unmultiplied(220, 236, 255, 190)
    } else {
        Color32::from_rgba_unmultiplied(195, 214, 238, 115)
    };
    painter.rect_stroke(
        rect,
        CornerRadius::same(rounding as u8),
        Stroke::new(if is_loaded { 2.0_f32 } else { 1.3_f32 }, border_color),
        StrokeKind::Inside,
    );
}

fn paint_tape_spool(painter: &Painter, center: Pos2, radius: f32) {
    // Dark brown ferric magnetic tape body
    painter.circle_filled(center, radius, Color32::from_rgb(44, 28, 22));
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.0_f32, Color32::from_rgb(76, 50, 38)),
    );
    // Subtle concentric sheen rings
    if radius > 16.0 {
        painter.circle_stroke(
            center,
            radius * 0.82,
            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(120, 82, 64, 65)),
        );
        painter.circle_stroke(
            center,
            radius * 0.64,
            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(90, 58, 44, 55)),
        );
    }
}

fn paint_sprocket_reel(painter: &Painter, center: Pos2, radius: f32, angle: f32) {
    // Outer white plastic hub flange
    painter.circle_filled(center, radius, Color32::from_rgb(232, 230, 224));
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.2_f32, Color32::from_rgb(160, 158, 152)),
    );

    // Inner dark spindle hole
    let inner_r = radius * 0.64;
    painter.circle_filled(center, inner_r, Color32::from_rgb(20, 20, 24));

    // 6 rotating drive teeth pointing inward
    let tooth_count = 6;
    for i in 0..tooth_count {
        let theta = angle + (i as f32) * (TAU / tooth_count as f32);
        let dir = Vec2::new(theta.cos(), theta.sin());
        let p_outer = center + dir * (inner_r + 0.5);
        let p_inner = center + dir * (inner_r * 0.42);
        painter.line_segment(
            [p_outer, p_inner],
            Stroke::new(
                (radius * 0.19).clamp(1.6, 3.6),
                Color32::from_rgb(236, 234, 228),
            ),
        );
    }

    // Tiny spoke dots on the white flange so rotation is super crisp and readable
    for i in 0..3 {
        let theta = angle + (i as f32) * (TAU / 3.0) + 0.5;
        let p = center + Vec2::new(theta.cos(), theta.sin()) * (radius * 0.82);
        painter.circle_filled(
            p,
            (radius * 0.09).max(1.2),
            Color32::from_rgb(120, 120, 126),
        );
    }
}

fn paint_screw(painter: &Painter, center: Pos2, radius: f32) {
    painter.circle_filled(center, radius, Color32::from_rgb(78, 82, 90));
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(0.7_f32, Color32::from_rgb(30, 32, 36)),
    );
    let d = radius * 0.55;
    let slot = Stroke::new(0.8_f32, Color32::from_rgb(24, 26, 30));
    painter.line_segment(
        [center - Vec2::new(d, 0.0), center + Vec2::new(d, 0.0)],
        slot,
    );
    painter.line_segment(
        [center - Vec2::new(0.0, d), center + Vec2::new(0.0, d)],
        slot,
    );
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |c1: u8, c2: u8| -> u8 {
        (f32::from(c1) + (f32::from(c2) - f32::from(c1)) * t).round() as u8
    };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_owned()
    } else if max_chars <= 1 {
        "…".to_owned()
    } else {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}
