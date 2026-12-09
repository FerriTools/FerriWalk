use std::time::Duration;

use animateicons_egui::{Icon, compiled_icon, paint_compiled_icon};
use egui::{Color32, Context, Id, Painter, Rect};

/// Tracks a one-shot hover-triggered animation elapsed time (in seconds) for `animateicons-egui`.
/// Returns `(active, elapsed_secs)` and only requests repaints while the icon is animating.
pub fn hover_anim(ctx: &Context, id: Id, hovered: bool, icon: Icon) -> (bool, f32) {
    let total_dur = compiled_icon(icon).map_or(0.6, |c| c.total_duration);
    let now = ctx.input(|i| i.time);
    let start_time = ctx.data_mut(|d| {
        let state = d.get_temp_mut_or(id.with("ai_state"), (false, -10.0_f64));
        if hovered && !state.0 {
            state.1 = now;
        }
        state.0 = hovered;
        state.1
    });

    let elapsed = (now - start_time) as f32;
    if elapsed >= 0.0 && elapsed < total_dur {
        ctx.request_repaint_after(Duration::from_millis(16));
        (true, elapsed)
    } else {
        (false, 0.0)
    }
}

/// Paints an `animateicons-egui` vector icon into `rect`, playing its hover animation when hovered.
pub fn paint_animated_icon(
    ctx: &Context,
    painter: &Painter,
    id: Id,
    rect: Rect,
    icon: Icon,
    color: Color32,
    hovered: bool,
) {
    let Some(compiled) = compiled_icon(icon) else {
        return;
    };
    let (active, elapsed) = hover_anim(ctx, id, hovered, icon);
    paint_compiled_icon(painter, rect, &compiled, active, elapsed, 1.0, color, 1.0);
}

/// Transport symbols backed by `animateicons-egui`.
#[derive(Debug, Clone, Copy)]
pub enum TransportGlyph {
    Rew,
    Play,
    Ff,
    Pause,
    Stop,
    Eject,
}

impl TransportGlyph {
    pub fn icon(self) -> Icon {
        match self {
            Self::Rew => Icon::LuRewind,
            Self::Play => Icon::LuPlay,
            Self::Ff => Icon::LuFastForward,
            Self::Pause => Icon::LuPause,
            Self::Stop => Icon::LuSquare,
            Self::Eject => Icon::LuArrowUpFromLine,
        }
    }
}

pub fn paint_transport_glyph(
    ctx: &Context,
    painter: &Painter,
    id: Id,
    rect: Rect,
    glyph: TransportGlyph,
    color: Color32,
    hovered: bool,
) {
    paint_animated_icon(ctx, painter, id, rect, glyph.icon(), color, hovered);
}
