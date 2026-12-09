#[cfg(target_os = "linux")]
use std::env;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[cfg(target_os = "linux")]
use directories::BaseDirs;
use egui::IconData;
#[cfg(target_os = "linux")]
use image::{ImageBuffer, Rgba};

pub const APP_ID: &str = "ferriwalk";

/// Generates an RGBA pixel buffer of the WALK-RS Walkman icon at `size x size`.
pub fn render_walkman_rgba(size: u32) -> Vec<u8> {
    let mut pixels = vec![0_u8; (size * size * 4) as usize];
    let s = size as f32;

    let set_px = |buf: &mut [u8], x: u32, y: u32, r: u8, g: u8, b: u8, a: u8| {
        if x < size && y < size {
            let idx = ((y * size + x) * 4) as usize;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = a;
        }
    };

    for y in 0..size {
        for x in 0..size {
            let nx = (x as f32 + 0.5) / s;
            let ny = (y as f32 + 0.5) / s;

            // Top mechanical buttons protruding above body
            if (0.18..0.82).contains(&nx) && (0.04..0.14).contains(&ny) {
                // Gaps between 4 visible buttons
                let in_gap = (0.33..0.36).contains(&nx)
                    || (0.50..0.53).contains(&nx)
                    || (0.67..0.70).contains(&nx);
                if !in_gap {
                    if nx > 0.70 {
                        set_px(&mut pixels, x, y, 228, 114, 48, 255); // Orange eject
                    } else {
                        set_px(&mut pixels, x, y, 200, 208, 220, 255); // Silver keys
                    }
                }
                continue;
            }

            // Rounded rectangle Walkman chassis: x in [0.10, 0.90], y in [0.12, 0.94]
            if !in_rounded_rect(nx, ny, 0.10, 0.12, 0.90, 0.94, 0.09) {
                continue;
            }

            // Outer metallic bevel border
            let is_border = !in_rounded_rect(nx, ny, 0.125, 0.145, 0.875, 0.915, 0.07);
            if is_border {
                set_px(&mut pixels, x, y, 112, 154, 214, 255);
                continue;
            }

            // Left silver anodized strip (classic TPS-L2 look)
            if nx < 0.21 {
                set_px(&mut pixels, x, y, 172, 182, 196, 255);
                continue;
            }

            // Main metallic cobalt blue chassis
            set_px(&mut pixels, x, y, 30, 62, 114, 255);

            // Cassette window bay: x in [0.25, 0.83], y in [0.22, 0.62]
            if in_rounded_rect(nx, ny, 0.25, 0.22, 0.83, 0.62, 0.04) {
                // Dark bay interior
                set_px(&mut pixels, x, y, 18, 20, 28, 255);

                // Cassette paper label upper band
                if (0.28..0.80).contains(&nx) && (0.25..0.38).contains(&ny) {
                    if ny > 0.34 {
                        set_px(&mut pixels, x, y, 228, 96, 42, 255); // Retro orange stripe
                    } else {
                        set_px(&mut pixels, x, y, 240, 232, 214, 255); // Cream label
                    }
                }

                // Twin cassette reels
                for cx in [0.41_f32, 0.67] {
                    let cy = 0.49_f32;
                    let dist = ((nx - cx).powi(2) + (ny - cy).powi(2)).sqrt();
                    if dist < 0.085 {
                        if dist < 0.032 {
                            set_px(&mut pixels, x, y, 18, 20, 26, 255); // Spindle hole
                        } else if dist < 0.058 {
                            set_px(&mut pixels, x, y, 234, 232, 226, 255); // White hub
                        } else {
                            set_px(&mut pixels, x, y, 64, 42, 32, 255); // Magnetic tape
                        }
                    }
                }
                continue;
            }

            // Backlit retro LCD screen: x in [0.25, 0.83], y in [0.67, 0.78]
            if in_rounded_rect(nx, ny, 0.25, 0.67, 0.83, 0.78, 0.025) {
                set_px(&mut pixels, x, y, 134, 166, 130, 255);
                continue;
            }

            // Iconic orange MEGA BASS button: x in [0.25, 0.48], y in [0.82, 0.89]
            if in_rounded_rect(nx, ny, 0.25, 0.82, 0.48, 0.89, 0.025) {
                set_px(&mut pixels, x, y, 242, 114, 34, 255);
                continue;
            }

            // Volume bar on bottom right
            if in_rounded_rect(nx, ny, 0.54, 0.84, 0.83, 0.87, 0.015) {
                if nx < 0.72 {
                    set_px(&mut pixels, x, y, 92, 168, 242, 255);
                } else {
                    set_px(&mut pixels, x, y, 16, 28, 48, 255);
                }
            }
        }
    }

    pixels
}

/// Returns the `egui::IconData` passed to `eframe::NativeOptions`.
pub fn window_icon() -> IconData {
    let size = 64;
    IconData {
        rgba: render_walkman_rgba(size),
        width: size,
        height: size,
    }
}

/// Returns a `ksni::Icon` (ARGB32 big-endian) for the Linux System Tray.
#[cfg(target_os = "linux")]
pub fn tray_icon() -> ksni::Icon {
    let size = 32;
    let rgba = render_walkman_rgba(size);
    let mut argb = Vec::with_capacity(rgba.len());
    let (chunks, _) = rgba.as_chunks::<4>();
    for &[r, g, b, a] in chunks {
        argb.extend_from_slice(&[a, r, g, b]);
    }
    ksni::Icon {
        width: size as i32,
        height: size as i32,
        data: argb,
    }
}

/// Installs the PNG app icon and `.desktop` entry in `~/.local/share/` so Wayland compositors
/// resolve `app_id = "ferriwalk"` to our Walkman icon instead of the default Wayland logo.
#[cfg(target_os = "linux")]
pub fn ensure_wayland_desktop_entry() {
    let Some(base) = BaseDirs::new() else {
        return;
    };
    let data_local = base.data_local_dir();

    // 1. Write 128x128 PNG icon into hicolor icon theme
    let icon_dir = data_local.join("icons/hicolor/128x128/apps");
    let icon_path = icon_dir.join(format!("{APP_ID}.png"));
    if fs::create_dir_all(&icon_dir).is_ok() {
        let size = 128;
        let rgba = render_walkman_rgba(size);
        if let Some(img) = ImageBuffer::<Rgba<u8>, _>::from_raw(size, size, rgba) {
            let _ = img.save(&icon_path);
        }
    }

    // 2. Write .desktop file matching our Wayland app_id ("ferriwalk")
    let apps_dir = data_local.join("applications");
    let desktop_path = apps_dir.join(format!("{APP_ID}.desktop"));
    let exe_path: PathBuf = env::current_exe().unwrap_or_else(|_| PathBuf::from(APP_ID));
    let desktop_contents = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=FerriWalk\n\
         Comment=Walkman-inspired MP3 player with a cassette tape library\n\
         Exec={}\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=AudioVideo;Audio;Player;\n\
         StartupWMClass={APP_ID}\n",
        exe_path.display(),
        icon_path.display(),
    );
    if fs::create_dir_all(&apps_dir).is_ok() {
        let _ = fs::write(desktop_path, desktop_contents);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn ensure_wayland_desktop_entry() {}

fn in_rounded_rect(x: f32, y: f32, left: f32, top: f32, right: f32, bottom: f32, r: f32) -> bool {
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    let cx = if x < left + r {
        left + r
    } else if x > right - r {
        right - r
    } else {
        return true;
    };
    let cy = if y < top + r {
        top + r
    } else if y > bottom - r {
        bottom - r
    } else {
        return true;
    };
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}
