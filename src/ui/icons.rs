use std::f32::consts::PI;
use std::time::Duration;

use egui::{
    Color32, Context, CornerRadius, Id, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};

/// Tracks a one-shot hover-triggered animation phase in `0.0..=1.0`, matching AnimateIcons'
/// `onMouseEnter` -> play keyframes -> return to `normal` behavior without spinning CPU when idle.
pub fn hover_anim_t(ctx: &Context, id: Id, hovered: bool, duration_secs: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let (prev_hovered, start_time) = ctx.data_mut(|d| {
        let state = d.get_temp_mut_or(id.with("anim_icon_state"), (false, -10.0_f64));
        if hovered && !state.0 {
            state.1 = now;
        }
        state.0 = hovered;
        *state
    });
    let _ = prev_hovered;

    let elapsed = (now - start_time) as f32;
    if elapsed >= 0.0 && elapsed < duration_secs {
        ctx.request_repaint_after(Duration::from_millis(16));
        (elapsed / duration_secs).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Maps 24x24 SVG coordinates into `rect` with optional translation, rotation, and scale.
#[derive(Clone, Copy)]
struct ViewBox {
    origin: Pos2,
    scale: f32,
    stroke_w: f32,
}

impl ViewBox {
    fn from_rect(rect: Rect) -> Self {
        let side = rect.width().min(rect.height());
        let origin = Pos2::new(rect.center().x - side * 0.5, rect.center().y - side * 0.5);
        let scale = side / 24.0;
        Self {
            origin,
            scale,
            stroke_w: (2.0 * scale).clamp(1.3, 2.6),
        }
    }

    fn pt(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            self.origin.x + x * self.scale,
            self.origin.y + y * self.scale,
        )
    }

    fn pt_xf(&self, x: f32, y: f32, xf: Transform24) -> Pos2 {
        let (tx, ty) = xf.apply(x, y);
        self.pt(tx, ty)
    }

    fn r(&self, radius: f32) -> f32 {
        radius * self.scale
    }
}

/// 2D transform in 24x24 SVG viewBox coordinates (scale + rotate around pivot + translate).
#[derive(Clone, Copy)]
struct Transform24 {
    ox: f32,
    oy: f32,
    dx: f32,
    dy: f32,
    rot_deg: f32,
    sx: f32,
    sy: f32,
}

impl Transform24 {
    fn identity() -> Self {
        Self {
            ox: 12.0,
            oy: 12.0,
            dx: 0.0,
            dy: 0.0,
            rot_deg: 0.0,
            sx: 1.0,
            sy: 1.0,
        }
    }

    fn apply(self, x: f32, y: f32) -> (f32, f32) {
        let lx = (x - self.ox) * self.sx;
        let ly = (y - self.oy) * self.sy;
        let rad = self.rot_deg * (PI / 180.0);
        let (sin_a, cos_a) = rad.sin_cos();
        let rx = lx * cos_a - ly * sin_a;
        let ry = lx * sin_a + ly * cos_a;
        (self.ox + rx + self.dx, self.oy + ry + self.dy)
    }
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Evaluates a piecewise keyframe curve `&[(time, value)]` with smooth ease-in-out segments.
fn keyframes(frames: &[(f32, f32)], t: f32) -> f32 {
    if t <= 0.0 || frames.is_empty() {
        return frames.first().map_or(0.0, |f| f.1);
    }
    for win in frames.windows(2) {
        let (t0, v0) = win[0];
        let (t1, v1) = win[1];
        if t <= t1 {
            let local = if (t1 - t0).abs() < 1e-5 {
                1.0
            } else {
                ease_in_out((t - t0) / (t1 - t0))
            };
            return v0 + (v1 - v0) * local;
        }
    }
    frames.last().map_or(0.0, |f| f.1)
}

fn draw_polyline(
    painter: &Painter,
    vb: ViewBox,
    pts: &[(f32, f32)],
    xf: Transform24,
    stroke: Stroke,
    closed: bool,
) {
    let mapped: Vec<Pos2> = pts.iter().map(|&(x, y)| vb.pt_xf(x, y, xf)).collect();
    if closed {
        painter.add(Shape::closed_line(mapped, stroke));
    } else {
        painter.add(Shape::line(mapped, stroke));
    }
}

/// AnimateIcons `lu-x`: rotates 0 -> 90 deg with scale pulse [1, 1.2, 1].
pub fn paint_close_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let rot = keyframes(&[(0.0, 0.0), (1.0, 90.0)], anim_t);
    let scale = keyframes(&[(0.0, 1.0), (0.5, 1.2), (1.0, 1.0)], anim_t);
    let xf = Transform24 {
        rot_deg: rot,
        sx: scale,
        sy: scale,
        ..Transform24::identity()
    };
    let stroke = Stroke::new(vb.stroke_w, color);
    painter.line_segment([vb.pt_xf(18.0, 6.0, xf), vb.pt_xf(6.0, 18.0, xf)], stroke);
    painter.line_segment([vb.pt_xf(6.0, 6.0, xf), vb.pt_xf(18.0, 18.0, xf)], stroke);
}

/// AnimateIcons `lu-minus`: rotates 0 -> 180 deg with scale dip [1, 0.7, 1].
pub fn paint_minimize_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let rot = keyframes(&[(0.0, 0.0), (1.0, 180.0)], anim_t);
    let scale = keyframes(&[(0.0, 1.0), (0.5, 0.7), (1.0, 1.0)], anim_t);
    let xf = Transform24 {
        rot_deg: rot,
        sx: scale,
        sy: scale,
        ..Transform24::identity()
    };
    let stroke = Stroke::new(vb.stroke_w, color);
    painter.line_segment([vb.pt_xf(5.0, 12.0, xf), vb.pt_xf(19.0, 12.0, xf)], stroke);
}

/// AnimateIcons `lu-maximize-2` (or inward arrows when already maximized):
/// opposite arrows nudge outward [0, 1.5, -0.3, 0].
pub fn paint_maximize_icon(
    painter: &Painter,
    rect: Rect,
    is_maximized: bool,
    color: Color32,
    anim_t: f32,
) {
    let vb = ViewBox::from_rect(rect);
    let nudge = keyframes(&[(0.0, 0.0), (0.35, 1.5), (0.7, -0.3), (1.0, 0.0)], anim_t);
    let stroke = Stroke::new(vb.stroke_w, color);

    if is_maximized {
        // Minimize-2 inward corner arrows
        let tr = Transform24 {
            dx: -nudge,
            dy: nudge,
            ..Transform24::identity()
        };
        let bl = Transform24 {
            dx: nudge,
            dy: -nudge,
            ..Transform24::identity()
        };
        draw_polyline(
            painter,
            vb,
            &[(14.0, 4.0), (14.0, 10.0), (20.0, 10.0)],
            tr,
            stroke,
            false,
        );
        painter.line_segment([vb.pt_xf(21.0, 3.0, tr), vb.pt_xf(14.0, 10.0, tr)], stroke);
        draw_polyline(
            painter,
            vb,
            &[(4.0, 14.0), (10.0, 14.0), (10.0, 20.0)],
            bl,
            stroke,
            false,
        );
        painter.line_segment([vb.pt_xf(3.0, 21.0, bl), vb.pt_xf(10.0, 14.0, bl)], stroke);
    } else {
        // Exact AnimateIcons `lu-maximize-2`
        let tr = Transform24 {
            dx: nudge,
            dy: -nudge,
            ..Transform24::identity()
        };
        let bl = Transform24 {
            dx: -nudge,
            dy: nudge,
            ..Transform24::identity()
        };
        draw_polyline(
            painter,
            vb,
            &[(15.0, 3.0), (21.0, 3.0), (21.0, 9.0)],
            tr,
            stroke,
            false,
        );
        painter.line_segment([vb.pt_xf(21.0, 3.0, tr), vb.pt_xf(14.0, 10.0, tr)], stroke);
        draw_polyline(
            painter,
            vb,
            &[(9.0, 21.0), (3.0, 21.0), (3.0, 15.0)],
            bl,
            stroke,
            false,
        );
        painter.line_segment([vb.pt_xf(3.0, 21.0, bl), vb.pt_xf(10.0, 14.0, bl)], stroke);
    }
}

/// AnimateIcons `lu-chevron-up` / `lu-chevron-down`: vertical nudge [0, ±2.5, ∓0.625, 0].
pub fn paint_chevron_icon(painter: &Painter, rect: Rect, up: bool, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let sign = if up { -1.0 } else { 1.0 };
    let dy = keyframes(
        &[
            (0.0, 0.0),
            (0.4, 2.5 * sign),
            (0.75, -0.625 * sign),
            (1.0, 0.0),
        ],
        anim_t,
    );
    let xf = Transform24 {
        dy,
        ..Transform24::identity()
    };
    let stroke = Stroke::new(vb.stroke_w, color);
    if up {
        draw_polyline(
            painter,
            vb,
            &[(18.0, 15.0), (12.0, 9.0), (6.0, 15.0)],
            xf,
            stroke,
            false,
        );
    } else {
        draw_polyline(
            painter,
            vb,
            &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)],
            xf,
            stroke,
            false,
        );
    }
}

/// AnimateIcons `lu-palette`: palette rocks [-10, 8, -4, 0] deg while paint dots pop sequentially.
pub fn paint_palette_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let rot = keyframes(
        &[
            (0.0, 0.0),
            (0.25, -10.0),
            (0.5, 8.0),
            (0.75, -4.0),
            (1.0, 0.0),
        ],
        anim_t,
    );
    let xf = Transform24 {
        rot_deg: rot,
        ..Transform24::identity()
    };
    let stroke = Stroke::new((vb.stroke_w * 0.92).max(1.2), color);

    // Classic Lucide palette silhouette approximated smoothly in 24x24 viewBox
    let outline: [(f32, f32); 14] = [
        (12.0, 2.0),
        (16.5, 2.8),
        (20.2, 5.8),
        (22.0, 10.5),
        (21.2, 13.8),
        (18.5, 16.0),
        (14.5, 16.0),
        (13.2, 17.5),
        (13.8, 20.0),
        (12.0, 22.0),
        (7.5, 21.0),
        (3.8, 17.8),
        (2.0, 12.5),
        (3.8, 6.2),
    ];
    draw_polyline(painter, vb, &outline, xf, stroke, true);

    let dots = [
        (6.8, 12.5, Color32::from_rgb(242, 114, 52)),
        (8.8, 7.8, Color32::from_rgb(245, 206, 66)),
        (13.8, 6.8, Color32::from_rgb(76, 186, 242)),
        (17.5, 10.5, Color32::from_rgb(226, 94, 166)),
    ];
    for (i, (dx, dy, dot_color)) in dots.into_iter().enumerate() {
        let local_t = if anim_t > 0.0 {
            ((anim_t - (i as f32) * 0.1) / 0.5).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let scale = keyframes(&[(0.0, 1.0), (0.2, 0.2), (0.6, 1.75), (1.0, 1.0)], local_t);
        painter.circle_filled(vb.pt_xf(dx, dy, xf), vb.r(1.35 * scale), dot_color);
    }
}

/// AnimateIcons `lu-search`: organic lens exploration x:[0,2,-2,1,0], y:[0,-1,2,-1,0], rot:[0,6,-6,4,0].
pub fn paint_search_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let dx = keyframes(
        &[
            (0.0, 0.0),
            (0.25, 2.0),
            (0.5, -2.0),
            (0.75, 1.0),
            (1.0, 0.0),
        ],
        anim_t,
    );
    let dy = keyframes(
        &[
            (0.0, 0.0),
            (0.25, -1.0),
            (0.5, 2.0),
            (0.75, -1.0),
            (1.0, 0.0),
        ],
        anim_t,
    );
    let rot = keyframes(
        &[
            (0.0, 0.0),
            (0.25, 6.0),
            (0.5, -6.0),
            (0.75, 4.0),
            (1.0, 0.0),
        ],
        anim_t,
    );
    let xf = Transform24 {
        dx,
        dy,
        rot_deg: rot,
        ..Transform24::identity()
    };
    let stroke = Stroke::new(vb.stroke_w, color);
    painter.circle_stroke(vb.pt_xf(11.0, 11.0, xf), vb.r(7.2), stroke);
    painter.line_segment(
        [vb.pt_xf(16.2, 16.2, xf), vb.pt_xf(21.0, 21.0, xf)],
        Stroke::new(vb.stroke_w * 1.1, color),
    );
}

/// Mini cassette + animated arrow icon for toggling the library panel.
pub fn paint_library_toggle_icon(
    painter: &Painter,
    rect: Rect,
    library_visible: bool,
    color: Color32,
    anim_t: f32,
) {
    let c = rect.center();
    let dir = if library_visible { -1.0 } else { 1.0 };
    let arrow_nudge = keyframes(
        &[(0.0, 0.0), (0.4, 2.2 * dir), (0.75, -0.5 * dir), (1.0, 0.0)],
        anim_t,
    );

    let tape = Rect::from_center_size(c + Vec2::new(-5.5, 0.0), Vec2::new(15.0, 10.5));
    painter.rect_stroke(
        tape,
        CornerRadius::same(2),
        Stroke::new(1.3_f32, color),
        StrokeKind::Inside,
    );
    painter.circle_filled(tape.center() + Vec2::new(-3.2, 0.0), 1.6, color);
    painter.circle_filled(tape.center() + Vec2::new(3.2, 0.0), 1.6, color);

    let ax = c.x + 8.5 + arrow_nudge;
    let pts = if library_visible {
        vec![
            Pos2::new(ax - 3.0, c.y),
            Pos2::new(ax + 2.5, c.y - 3.6),
            Pos2::new(ax + 2.5, c.y + 3.6),
        ]
    } else {
        vec![
            Pos2::new(ax + 3.0, c.y),
            Pos2::new(ax - 2.5, c.y - 3.6),
            Pos2::new(ax - 2.5, c.y + 3.6),
        ]
    };
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// AnimateIcons `hu-folder-add`: folder bounces y:[0,-1.5,0.5,0], plus spins 0->90 deg & pulses [1,1.3,1].
pub fn paint_folder_plus_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let dy = keyframes(&[(0.0, 0.0), (0.35, -1.5), (0.7, 0.5), (1.0, 0.0)], anim_t);
    let folder_xf = Transform24 {
        dy,
        ..Transform24::identity()
    };
    let stroke = Stroke::new(vb.stroke_w, color);

    // Folder outline leaving clean room at bottom-right for the animated `+`
    let folder_pts: [(f32, f32); 8] = [
        (12.5, 20.0),
        (4.0, 20.0),
        (2.5, 18.5),
        (2.5, 5.0),
        (4.0, 3.5),
        (9.5, 3.5),
        (11.5, 6.5),
        (20.0, 6.5),
    ];
    draw_polyline(painter, vb, &folder_pts, folder_xf, stroke, false);
    painter.line_segment(
        [
            vb.pt_xf(20.0, 6.5, folder_xf),
            vb.pt_xf(21.5, 8.0, folder_xf),
        ],
        stroke,
    );
    painter.line_segment(
        [
            vb.pt_xf(21.5, 8.0, folder_xf),
            vb.pt_xf(21.5, 11.5, folder_xf),
        ],
        stroke,
    );

    // Animated `+` centered at (18, 17)
    let plus_rot = keyframes(&[(0.0, 0.0), (0.85, 90.0), (1.0, 90.0)], anim_t);
    let plus_scale = keyframes(&[(0.0, 1.0), (0.45, 1.3), (0.85, 1.0), (1.0, 1.0)], anim_t);
    let plus_xf = Transform24 {
        ox: 18.0,
        oy: 17.0,
        rot_deg: plus_rot,
        sx: plus_scale,
        sy: plus_scale,
        ..Transform24::identity()
    };
    painter.line_segment(
        [vb.pt_xf(18.0, 13.5, plus_xf), vb.pt_xf(18.0, 20.5, plus_xf)],
        stroke,
    );
    painter.line_segment(
        [vb.pt_xf(14.5, 17.0, plus_xf), vb.pt_xf(21.5, 17.0, plus_xf)],
        stroke,
    );
}

/// AnimateIcons `lu-music`: note rocks [-6, 0, 5, 0] deg & bounces while note heads pulse to the beat.
pub fn paint_music_note_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let rot = keyframes(
        &[
            (0.0, 0.0),
            (0.25, -6.0),
            (0.5, 0.0),
            (0.75, 5.0),
            (1.0, 0.0),
        ],
        anim_t,
    );
    let dy = keyframes(
        &[
            (0.0, 0.0),
            (0.25, -2.0),
            (0.5, 0.0),
            (0.75, -1.2),
            (1.0, 0.0),
        ],
        anim_t,
    );
    let xf = Transform24 {
        dy,
        rot_deg: rot,
        ..Transform24::identity()
    };
    let stroke = Stroke::new(vb.stroke_w, color);

    // Exact Lucide `lu-music` path: M9 18V5l12-2v13
    draw_polyline(
        painter,
        vb,
        &[(9.0, 18.0), (9.0, 5.0), (21.0, 3.0), (21.0, 16.0)],
        xf,
        stroke,
        false,
    );

    let s0 = keyframes(&[(0.0, 1.0), (0.25, 1.25), (0.5, 1.0), (1.0, 1.0)], anim_t);
    let s1 = keyframes(&[(0.0, 1.0), (0.5, 1.0), (0.75, 1.25), (1.0, 1.0)], anim_t);
    painter.circle_stroke(vb.pt_xf(6.0, 18.0, xf), vb.r(2.8 * s0), stroke);
    painter.circle_stroke(vb.pt_xf(18.0, 16.0, xf), vb.r(2.8 * s1), stroke);
}

/// AnimateIcons `lu-refresh-cw`: rotates 0 -> 180 deg with scale dip [1, 0.92, 1].
pub fn paint_refresh_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let rot = keyframes(&[(0.0, 0.0), (1.0, 180.0)], anim_t);
    let scale = keyframes(&[(0.0, 1.0), (0.5, 0.92), (1.0, 1.0)], anim_t);
    let xf = Transform24 {
        rot_deg: rot,
        sx: scale,
        sy: scale,
        ..Transform24::identity()
    };
    let stroke = Stroke::new(vb.stroke_w, color);

    // Upper arc from 180 deg to -28 deg + top-right arrowhead
    let arc = |start_deg: f32, end_deg: f32| -> Vec<(f32, f32)> {
        let steps = 10;
        (0..=steps)
            .map(|i| {
                let deg = start_deg + (end_deg - start_deg) * (i as f32 / steps as f32);
                let rad = deg * (PI / 180.0);
                (12.0 + 8.5 * rad.cos(), 12.0 + 8.5 * rad.sin())
            })
            .collect()
    };

    draw_polyline(painter, vb, &arc(180.0, 330.0), xf, stroke, false);
    draw_polyline(
        painter,
        vb,
        &[(20.5, 3.5), (20.5, 8.2), (15.8, 8.2)],
        xf,
        stroke,
        false,
    );

    // Lower arc from 0 deg to 150 deg + bottom-left arrowhead
    draw_polyline(painter, vb, &arc(0.0, 150.0), xf, stroke, false);
    draw_polyline(
        painter,
        vb,
        &[(3.5, 20.5), (3.5, 15.8), (8.2, 15.8)],
        xf,
        stroke,
        false,
    );
}

/// AnimateIcons `lu-trash-2`: lid swings open -24 deg at (3,6), inner bars drop & fade, bin squashes.
pub fn paint_trash_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let stroke = Stroke::new(vb.stroke_w, color);

    // Bin body with subtle squash at [0.55..0.75..1.0]
    let bin_dy = keyframes(&[(0.0, 0.0), (0.55, 0.0), (0.75, 1.0), (1.0, 0.0)], anim_t);
    let bin_sy = keyframes(&[(0.0, 1.0), (0.55, 1.0), (0.75, 0.94), (1.0, 1.0)], anim_t);
    let bin_xf = Transform24 {
        ox: 12.0,
        oy: 21.0,
        dy: bin_dy,
        sy: bin_sy,
        ..Transform24::identity()
    };
    draw_polyline(
        painter,
        vb,
        &[
            (19.0, 6.0),
            (19.0, 19.5),
            (17.5, 21.0),
            (6.5, 21.0),
            (5.0, 19.5),
            (5.0, 6.0),
        ],
        bin_xf,
        stroke,
        false,
    );

    // Inner vertical bars dropping & fading out while lid is open
    let bar_dy = keyframes(&[(0.0, 0.0), (0.35, 4.0), (0.6, 4.0), (1.0, 0.0)], anim_t);
    let bar_alpha = keyframes(&[(0.0, 1.0), (0.35, 0.15), (0.6, 0.15), (1.0, 1.0)], anim_t);
    let bar_xf = Transform24 {
        dy: bar_dy,
        ..Transform24::identity()
    };
    let bar_stroke = Stroke::new(vb.stroke_w, color.gamma_multiply(bar_alpha));
    painter.line_segment(
        [vb.pt_xf(10.0, 11.0, bar_xf), vb.pt_xf(10.0, 17.0, bar_xf)],
        bar_stroke,
    );
    painter.line_segment(
        [vb.pt_xf(14.0, 11.0, bar_xf), vb.pt_xf(14.0, 17.0, bar_xf)],
        bar_stroke,
    );

    // Lid swinging open around hinge (3, 6)
    let lid_rot = keyframes(
        &[(0.0, 0.0), (0.2, -24.0), (0.55, -24.0), (1.0, 0.0)],
        anim_t,
    );
    let lid_xf = Transform24 {
        ox: 3.0,
        oy: 6.0,
        rot_deg: lid_rot,
        ..Transform24::identity()
    };
    painter.line_segment(
        [vb.pt_xf(3.0, 6.0, lid_xf), vb.pt_xf(21.0, 6.0, lid_xf)],
        stroke,
    );
    draw_polyline(
        painter,
        vb,
        &[
            (8.0, 6.0),
            (8.0, 3.5),
            (9.5, 2.5),
            (14.5, 2.5),
            (16.0, 3.5),
            (16.0, 6.0),
        ],
        lid_xf,
        stroke,
        false,
    );
}

/// AnimateIcons `hu-sliders-vertical`: 3 vertical fader bars gliding with staggered phase.
pub fn paint_eq_icon(painter: &Painter, rect: Rect, color: Color32, anim_t: f32) {
    let vb = ViewBox::from_rect(rect);
    let stroke = Stroke::new(vb.stroke_w, color);

    let lanes: [(f32, f32, f32, f32); 3] = [
        (5.0, 14.0, -3.5, 0.0),
        (12.0, 8.5, 4.0, 0.12),
        (19.0, 12.5, -3.5, 0.24),
    ];

    for (x, base_y, travel, delay) in lanes {
        let local_t = if anim_t > 0.0 {
            ((anim_t - delay) / (1.0 - delay)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ky = base_y + keyframes(&[(0.0, 0.0), (0.5, travel), (1.0, 0.0)], local_t);
        // Upper stem
        if ky > 6.0 {
            painter.line_segment([vb.pt(x, 4.0), vb.pt(x, ky - 2.0)], stroke);
        }
        // Lower stem
        if ky < 18.0 {
            painter.line_segment([vb.pt(x, ky + 2.0), vb.pt(x, 20.0)], stroke);
        }
        // Horizontal fader cap
        painter.line_segment([vb.pt(x - 2.6, ky), vb.pt(x + 2.6, ky)], stroke);
    }
}

/// Transport symbols ported from AnimateIcons (`lu-rewind`, `lu-play`, `lu-fast-forward`, `lu-pause`, Stop, Eject).
#[derive(Debug, Clone, Copy)]
pub enum TransportGlyph {
    Rew,
    Play,
    Ff,
    Pause,
    Stop,
    Eject,
}

pub fn paint_transport_glyph(
    painter: &Painter,
    center: Pos2,
    size: f32,
    glyph: TransportGlyph,
    color: Color32,
    anim_t: f32,
) {
    let rect = Rect::from_center_size(center, Vec2::splat(size * 1.45));
    let vb = ViewBox::from_rect(rect);
    let stroke = Stroke::new((vb.stroke_w * 1.1).clamp(1.3, 2.2), color);

    match glyph {
        TransportGlyph::Play => {
            // AnimateIcons `lu-play`: x:[0, 3, -0.6, 0], scale:[1, 1.1, 1, 1]
            let dx = keyframes(&[(0.0, 0.0), (0.4, 2.8), (0.75, -0.6), (1.0, 0.0)], anim_t);
            let sc = keyframes(&[(0.0, 1.0), (0.4, 1.12), (0.75, 1.0), (1.0, 1.0)], anim_t);
            let xf = Transform24 {
                dx,
                sx: sc,
                sy: sc,
                ..Transform24::identity()
            };
            let pts = vec![
                vb.pt_xf(6.0, 4.0, xf),
                vb.pt_xf(20.0, 12.0, xf),
                vb.pt_xf(6.0, 20.0, xf),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        TransportGlyph::Pause => {
            // AnimateIcons `lu-pause`: staggered bar scaleY [1, 0.55, 1]
            let s0 = keyframes(&[(0.0, 1.0), (0.4, 0.55), (0.8, 1.0), (1.0, 1.0)], anim_t);
            let s1 = keyframes(&[(0.0, 1.0), (0.2, 1.0), (0.6, 0.55), (1.0, 1.0)], anim_t);
            for (x_center, sy) in [(7.5_f32, s0), (16.5_f32, s1)] {
                let half_h = 8.0 * sy;
                let r = Rect::from_min_max(
                    vb.pt(x_center - 2.3, 12.0 - half_h),
                    vb.pt(x_center + 2.3, 12.0 + half_h),
                );
                painter.rect_filled(r, CornerRadius::same(1), color);
            }
        }
        TransportGlyph::Stop => {
            let sc = keyframes(&[(0.0, 1.0), (0.4, 0.84), (0.75, 1.06), (1.0, 1.0)], anim_t);
            let half = 7.0 * sc;
            let r = Rect::from_min_max(
                vb.pt(12.0 - half, 12.0 - half),
                vb.pt(12.0 + half, 12.0 + half),
            );
            painter.rect_filled(r, CornerRadius::same(2), color);
        }
        TransportGlyph::Rew => {
            // AnimateIcons `lu-rewind`: staggered wedge kick left [0, -2.0, 0.5, 0]
            for (i, base_x) in [(0, 12.0_f32), (1, 21.5_f32)] {
                let local_t = if anim_t > 0.0 {
                    ((anim_t - i as f32 * 0.12) / 0.88).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dx = keyframes(&[(0.0, 0.0), (0.35, -2.0), (0.7, 0.5), (1.0, 0.0)], local_t);
                let xf = Transform24 {
                    dx,
                    ..Transform24::identity()
                };
                let pts = vec![
                    vb.pt_xf(base_x - 8.5, 12.0, xf),
                    vb.pt_xf(base_x, 5.0, xf),
                    vb.pt_xf(base_x, 19.0, xf),
                ];
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            }
        }
        TransportGlyph::Ff => {
            // AnimateIcons `lu-fast-forward`: staggered wedge kick right [0, 2.0, -0.5, 0]
            for (i, base_x) in [(0, 12.0_f32), (1, 2.5_f32)] {
                let local_t = if anim_t > 0.0 {
                    ((anim_t - i as f32 * 0.12) / 0.88).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dx = keyframes(&[(0.0, 0.0), (0.35, 2.0), (0.7, -0.5), (1.0, 0.0)], local_t);
                let xf = Transform24 {
                    dx,
                    ..Transform24::identity()
                };
                let pts = vec![
                    vb.pt_xf(base_x + 8.5, 12.0, xf),
                    vb.pt_xf(base_x, 5.0, xf),
                    vb.pt_xf(base_x, 19.0, xf),
                ];
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            }
        }
        TransportGlyph::Eject => {
            // Upward eject pop on hover
            let dy = keyframes(&[(0.0, 0.0), (0.4, -2.6), (0.75, 0.4), (1.0, 0.0)], anim_t);
            let xf = Transform24 {
                dy,
                ..Transform24::identity()
            };
            let tri = vec![
                vb.pt_xf(12.0, 4.5, xf),
                vb.pt_xf(20.0, 14.0, xf),
                vb.pt_xf(4.0, 14.0, xf),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
            let bar = Rect::from_min_max(vb.pt(4.5, 17.5), vb.pt(19.5, 20.5));
            painter.rect_filled(bar, CornerRadius::same(1), color);
            let _ = stroke;
        }
    }
}
