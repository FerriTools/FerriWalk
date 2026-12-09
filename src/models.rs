use std::collections::HashMap;
use std::path::PathBuf;

use egui::Color32;
use serde::{Deserialize, Serialize};

/// Classic Walkman 5-band graphic equalizer presets (60Hz, 230Hz, 910Hz, 3.6kHz, 14kHz).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    Flat,
    Rock,
    Pop,
    Jazz,
    Bass,
    Vocal,
    Electronic,
}

impl EqPreset {
    pub const ALL: [Self; 7] = [
        Self::Flat,
        Self::Rock,
        Self::Pop,
        Self::Jazz,
        Self::Bass,
        Self::Vocal,
        Self::Electronic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "FLAT",
            Self::Rock => "ROCK",
            Self::Pop => "POP",
            Self::Jazz => "JAZZ",
            Self::Bass => "BASS",
            Self::Vocal => "VOCAL",
            Self::Electronic => "ELECTRO",
        }
    }

    pub fn gains_db(self) -> [f32; 5] {
        match self {
            Self::Flat => [0.0, 0.0, 0.0, 0.0, 0.0],
            Self::Rock => [5.0, 3.0, -1.5, 3.5, 5.5],
            Self::Pop => [-1.0, 2.5, 5.0, 3.0, -1.0],
            Self::Jazz => [3.5, 2.0, 0.0, 2.5, 4.0],
            Self::Bass => [7.5, 4.5, 0.0, 1.0, 2.0],
            Self::Vocal => [-3.0, -1.0, 5.0, 4.5, 1.0],
            Self::Electronic => [6.0, 3.0, -2.0, 4.5, 6.5],
        }
    }

    /// Returns the matching preset if the current bands are close to one.
    pub fn match_gains(bands: [f32; 5]) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| {
            preset
                .gains_db()
                .iter()
                .zip(bands)
                .all(|(a, b)| (a - b).abs() < 0.25)
        })
    }
}

/// Visual hardware skin for the Walkman player chassis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WalkmanSkin {
    #[default]
    ClassicBlue,
    SportsYellow,
    StealthBlack,
    SilverChrome,
    CrimsonRed,
    CyberClear,
}

/// Complete hardware color theme for a Walkman skin.
#[derive(Debug, Clone, Copy)]
pub struct WalkmanPalette {
    pub body: Color32,
    pub side_strip: Color32,
    pub sheen: Color32,
    pub border_outer: Color32,
    pub border_inner: Color32,
    pub brand_text: Color32,
    pub sub_text: Color32,
    pub button_base: Color32,
    pub button_play: Color32,
    pub button_eject: Color32,
    pub button_text: Color32,
    pub bay_frame: Color32,
    pub bay_border: Color32,
    pub lcd_bg: Color32,
    pub lcd_ink: Color32,
    pub lcd_border: Color32,
    pub bass_active: Color32,
    pub bass_idle: Color32,
    pub bass_border: Color32,
    pub vol_fill: Color32,
    pub model_code: &'static str,
}

impl WalkmanSkin {
    pub const ALL: [Self; 6] = [
        Self::ClassicBlue,
        Self::SportsYellow,
        Self::StealthBlack,
        Self::SilverChrome,
        Self::CrimsonRed,
        Self::CyberClear,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::ClassicBlue => "TPS-L2 Azul",
            Self::SportsYellow => "Sports Amarillo",
            Self::StealthBlack => "DD9 Negro Pro",
            Self::SilverChrome => "WM-20 Plata",
            Self::CrimsonRed => "WM-2 Rojo",
            Self::CyberClear => "Y2K Translúcido",
        }
    }

    pub fn as_db_key(self) -> &'static str {
        match self {
            Self::ClassicBlue => "classic_blue",
            Self::SportsYellow => "sports_yellow",
            Self::StealthBlack => "stealth_black",
            Self::SilverChrome => "silver_chrome",
            Self::CrimsonRed => "crimson_red",
            Self::CyberClear => "cyber_clear",
        }
    }

    pub fn from_db_key(key: &str) -> Option<Self> {
        match key {
            "classic_blue" => Some(Self::ClassicBlue),
            "sports_yellow" => Some(Self::SportsYellow),
            "stealth_black" => Some(Self::StealthBlack),
            "silver_chrome" => Some(Self::SilverChrome),
            "crimson_red" => Some(Self::CrimsonRed),
            "cyber_clear" => Some(Self::CyberClear),
            _ => None,
        }
    }

    pub fn palette(self) -> WalkmanPalette {
        match self {
            Self::ClassicBlue => WalkmanPalette {
                body: Color32::from_rgb(30, 62, 114),
                side_strip: Color32::from_rgb(168, 178, 192),
                sheen: Color32::from_rgba_unmultiplied(120, 165, 230, 26),
                border_outer: Color32::from_rgb(92, 134, 196),
                border_inner: Color32::from_rgb(18, 36, 68),
                brand_text: Color32::from_rgb(236, 242, 250),
                sub_text: Color32::from_rgb(168, 196, 232),
                button_base: Color32::from_rgb(184, 192, 204),
                button_play: Color32::from_rgb(206, 214, 224),
                button_eject: Color32::from_rgb(228, 114, 48),
                button_text: Color32::from_rgb(24, 28, 36),
                bay_frame: Color32::from_rgb(16, 28, 52),
                bay_border: Color32::from_rgb(112, 148, 198),
                lcd_bg: Color32::from_rgb(132, 158, 128),
                lcd_ink: Color32::from_rgb(22, 36, 24),
                lcd_border: Color32::from_rgb(64, 86, 66),
                bass_active: Color32::from_rgb(242, 114, 34),
                bass_idle: Color32::from_rgb(176, 82, 28),
                bass_border: Color32::from_rgb(255, 206, 134),
                vol_fill: Color32::from_rgb(92, 168, 242),
                model_code: "TPS-RS",
            },
            Self::SportsYellow => WalkmanPalette {
                body: Color32::from_rgb(228, 182, 26),
                side_strip: Color32::from_rgb(44, 46, 52),
                sheen: Color32::from_rgba_unmultiplied(255, 242, 175, 42),
                border_outer: Color32::from_rgb(250, 214, 78),
                border_inner: Color32::from_rgb(134, 102, 12),
                brand_text: Color32::from_rgb(24, 26, 30),
                sub_text: Color32::from_rgb(56, 52, 34),
                button_base: Color32::from_rgb(56, 60, 68),
                button_play: Color32::from_rgb(226, 76, 44),
                button_eject: Color32::from_rgb(46, 50, 58),
                button_text: Color32::from_rgb(242, 244, 248),
                bay_frame: Color32::from_rgb(36, 38, 44),
                bay_border: Color32::from_rgb(92, 96, 106),
                lcd_bg: Color32::from_rgb(154, 172, 144),
                lcd_ink: Color32::from_rgb(20, 28, 20),
                lcd_border: Color32::from_rgb(76, 88, 70),
                bass_active: Color32::from_rgb(218, 56, 42),
                bass_idle: Color32::from_rgb(64, 66, 74),
                bass_border: Color32::from_rgb(255, 178, 146),
                vol_fill: Color32::from_rgb(44, 48, 56),
                model_code: "WM-SPORT",
            },
            Self::StealthBlack => WalkmanPalette {
                body: Color32::from_rgb(28, 30, 36),
                side_strip: Color32::from_rgb(54, 58, 66),
                sheen: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                border_outer: Color32::from_rgb(84, 90, 102),
                border_inner: Color32::from_rgb(14, 15, 18),
                brand_text: Color32::from_rgb(232, 198, 126),
                sub_text: Color32::from_rgb(150, 156, 168),
                button_base: Color32::from_rgb(68, 72, 82),
                button_play: Color32::from_rgb(92, 98, 110),
                button_eject: Color32::from_rgb(188, 54, 56),
                button_text: Color32::from_rgb(238, 240, 246),
                bay_frame: Color32::from_rgb(14, 15, 18),
                bay_border: Color32::from_rgb(78, 84, 96),
                lcd_bg: Color32::from_rgb(196, 142, 62),
                lcd_ink: Color32::from_rgb(38, 22, 8),
                lcd_border: Color32::from_rgb(112, 78, 32),
                bass_active: Color32::from_rgb(208, 46, 56),
                bass_idle: Color32::from_rgb(64, 34, 38),
                bass_border: Color32::from_rgb(246, 142, 148),
                vol_fill: Color32::from_rgb(232, 182, 86),
                model_code: "WM-DD9",
            },
            Self::SilverChrome => WalkmanPalette {
                body: Color32::from_rgb(174, 182, 194),
                side_strip: Color32::from_rgb(92, 100, 114),
                sheen: Color32::from_rgba_unmultiplied(255, 255, 255, 65),
                border_outer: Color32::from_rgb(228, 234, 242),
                border_inner: Color32::from_rgb(104, 112, 126),
                brand_text: Color32::from_rgb(24, 30, 42),
                sub_text: Color32::from_rgb(64, 74, 92),
                button_base: Color32::from_rgb(206, 212, 222),
                button_play: Color32::from_rgb(64, 134, 216),
                button_eject: Color32::from_rgb(218, 92, 48),
                button_text: Color32::from_rgb(22, 26, 34),
                bay_frame: Color32::from_rgb(42, 48, 58),
                bay_border: Color32::from_rgb(122, 132, 148),
                lcd_bg: Color32::from_rgb(138, 174, 194),
                lcd_ink: Color32::from_rgb(14, 30, 46),
                lcd_border: Color32::from_rgb(76, 106, 126),
                bass_active: Color32::from_rgb(42, 124, 218),
                bass_idle: Color32::from_rgb(78, 92, 112),
                bass_border: Color32::from_rgb(168, 212, 252),
                vol_fill: Color32::from_rgb(46, 126, 214),
                model_code: "WM-20",
            },
            Self::CrimsonRed => WalkmanPalette {
                body: Color32::from_rgb(154, 28, 42),
                side_strip: Color32::from_rgb(196, 202, 212),
                sheen: Color32::from_rgba_unmultiplied(255, 165, 175, 32),
                border_outer: Color32::from_rgb(216, 86, 100),
                border_inner: Color32::from_rgb(92, 14, 24),
                brand_text: Color32::from_rgb(248, 242, 238),
                sub_text: Color32::from_rgb(236, 186, 192),
                button_base: Color32::from_rgb(204, 208, 216),
                button_play: Color32::from_rgb(232, 236, 242),
                button_eject: Color32::from_rgb(44, 46, 54),
                button_text: Color32::from_rgb(26, 22, 26),
                bay_frame: Color32::from_rgb(42, 14, 20),
                bay_border: Color32::from_rgb(204, 118, 128),
                lcd_bg: Color32::from_rgb(144, 168, 142),
                lcd_ink: Color32::from_rgb(20, 34, 24),
                lcd_border: Color32::from_rgb(76, 94, 74),
                bass_active: Color32::from_rgb(238, 168, 42),
                bass_idle: Color32::from_rgb(96, 26, 34),
                bass_border: Color32::from_rgb(255, 224, 148),
                vol_fill: Color32::from_rgb(242, 186, 78),
                model_code: "WM-2R",
            },
            Self::CyberClear => WalkmanPalette {
                body: Color32::from_rgb(48, 34, 88),
                side_strip: Color32::from_rgb(36, 172, 196),
                sheen: Color32::from_rgba_unmultiplied(156, 232, 255, 36),
                border_outer: Color32::from_rgb(104, 212, 236),
                border_inner: Color32::from_rgb(26, 18, 52),
                brand_text: Color32::from_rgb(234, 248, 255),
                sub_text: Color32::from_rgb(154, 218, 236),
                button_base: Color32::from_rgb(82, 68, 134),
                button_play: Color32::from_rgb(52, 196, 222),
                button_eject: Color32::from_rgb(232, 74, 152),
                button_text: Color32::from_rgb(246, 248, 255),
                bay_frame: Color32::from_rgb(22, 16, 44),
                bay_border: Color32::from_rgb(122, 186, 232),
                lcd_bg: Color32::from_rgb(88, 198, 214),
                lcd_ink: Color32::from_rgb(14, 26, 42),
                lcd_border: Color32::from_rgb(46, 128, 148),
                bass_active: Color32::from_rgb(236, 68, 156),
                bass_idle: Color32::from_rgb(92, 38, 86),
                bass_border: Color32::from_rgb(255, 168, 214),
                vol_fill: Color32::from_rgb(236, 86, 168),
                model_code: "WM-Y2K",
            },
        }
    }
}

/// Visual shell theme for a cassette tape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CassetteStyle {
    ClassicBlack,
    CobaltBlue,
    ChromeSilver,
    SunsetOrange,
    EmeraldClear,
    VintageCream,
    RubyRed,
    SynthPurple,
}

/// Palette defining the visual appearance of a cassette shell and its paper label.
#[derive(Debug, Clone, Copy)]
pub struct CassettePalette {
    pub shell: Color32,
    pub shell_border: Color32,
    pub shell_inner: Color32,
    pub label_bg: Color32,
    pub stripe_primary: Color32,
    pub stripe_secondary: Color32,
    pub label_text: Color32,
    pub tape_label_code: &'static str,
    pub translucent: bool,
}

impl CassetteStyle {
    /// All available cassette styles for cycling and selection.
    pub const ALL: [Self; 8] = [
        Self::ClassicBlack,
        Self::CobaltBlue,
        Self::ChromeSilver,
        Self::SunsetOrange,
        Self::EmeraldClear,
        Self::VintageCream,
        Self::RubyRed,
        Self::SynthPurple,
    ];

    /// Deterministic style selection from an album identifier so each album gets a distinctive tape.
    pub fn from_seed(seed: &str) -> Self {
        let hash = seed.bytes().fold(5381_u64, |acc, b| {
            acc.wrapping_mul(33).wrapping_add(u64::from(b))
        });
        Self::ALL[(hash as usize) % Self::ALL.len()]
    }

    /// Cycle to the next style in the palette list.
    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// Stable string key for persisting in SQLite.
    pub fn as_db_key(self) -> &'static str {
        match self {
            Self::ClassicBlack => "classic_black",
            Self::CobaltBlue => "cobalt_blue",
            Self::ChromeSilver => "chrome_silver",
            Self::SunsetOrange => "sunset_orange",
            Self::EmeraldClear => "emerald_clear",
            Self::VintageCream => "vintage_cream",
            Self::RubyRed => "ruby_red",
            Self::SynthPurple => "synth_purple",
        }
    }

    /// Parses a persisted SQLite key back into a `CassetteStyle`.
    pub fn from_db_key(key: &str) -> Option<Self> {
        match key {
            "classic_black" => Some(Self::ClassicBlack),
            "cobalt_blue" => Some(Self::CobaltBlue),
            "chrome_silver" => Some(Self::ChromeSilver),
            "sunset_orange" => Some(Self::SunsetOrange),
            "emerald_clear" => Some(Self::EmeraldClear),
            "vintage_cream" => Some(Self::VintageCream),
            "ruby_red" => Some(Self::RubyRed),
            "synth_purple" => Some(Self::SynthPurple),
            _ => None,
        }
    }

    /// Human-readable Spanish name for the style.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::ClassicBlack => "Negro Clásico",
            Self::CobaltBlue => "Azul Cobalto",
            Self::ChromeSilver => "Cromo Metálico",
            Self::SunsetOrange => "Naranja Retro",
            Self::EmeraldClear => "Esmeralda",
            Self::VintageCream => "Crema Vintage",
            Self::RubyRed => "Rubí",
            Self::SynthPurple => "Violeta Synth",
        }
    }

    /// Returns the color palette for rendering this cassette.
    pub fn palette(self) -> CassettePalette {
        match self {
            Self::ClassicBlack => CassettePalette {
                shell: Color32::from_rgb(34, 36, 42),
                shell_border: Color32::from_rgb(66, 70, 80),
                shell_inner: Color32::from_rgb(22, 23, 27),
                label_bg: Color32::from_rgb(238, 231, 214),
                stripe_primary: Color32::from_rgb(224, 92, 42),
                stripe_secondary: Color32::from_rgb(240, 166, 56),
                label_text: Color32::from_rgb(30, 28, 26),
                tape_label_code: "HF-90",
                translucent: false,
            },
            Self::CobaltBlue => CassettePalette {
                shell: Color32::from_rgb(28, 62, 118),
                shell_border: Color32::from_rgb(76, 124, 196),
                shell_inner: Color32::from_rgb(18, 40, 78),
                label_bg: Color32::from_rgb(240, 244, 248),
                stripe_primary: Color32::from_rgb(30, 130, 215),
                stripe_secondary: Color32::from_rgb(16, 42, 86),
                label_text: Color32::from_rgb(20, 28, 42),
                tape_label_code: "XLII-90",
                translucent: true,
            },
            Self::ChromeSilver => CassettePalette {
                shell: Color32::from_rgb(112, 118, 128),
                shell_border: Color32::from_rgb(176, 184, 196),
                shell_inner: Color32::from_rgb(72, 76, 84),
                label_bg: Color32::from_rgb(28, 32, 38),
                stripe_primary: Color32::from_rgb(68, 196, 224),
                stripe_secondary: Color32::from_rgb(198, 206, 218),
                label_text: Color32::from_rgb(238, 242, 248),
                tape_label_code: "UX-S60",
                translucent: false,
            },
            Self::SunsetOrange => CassettePalette {
                shell: Color32::from_rgb(198, 86, 32),
                shell_border: Color32::from_rgb(242, 146, 86),
                shell_inner: Color32::from_rgb(138, 54, 18),
                label_bg: Color32::from_rgb(248, 238, 216),
                stripe_primary: Color32::from_rgb(214, 54, 46),
                stripe_secondary: Color32::from_rgb(242, 186, 56),
                label_text: Color32::from_rgb(40, 22, 14),
                tape_label_code: "FE-60",
                translucent: true,
            },
            Self::EmeraldClear => CassettePalette {
                shell: Color32::from_rgb(26, 108, 78),
                shell_border: Color32::from_rgb(72, 178, 134),
                shell_inner: Color32::from_rgb(16, 68, 48),
                label_bg: Color32::from_rgb(236, 245, 236),
                stripe_primary: Color32::from_rgb(36, 162, 108),
                stripe_secondary: Color32::from_rgb(218, 176, 64),
                label_text: Color32::from_rgb(18, 42, 32),
                tape_label_code: "CR-90",
                translucent: true,
            },
            Self::VintageCream => CassettePalette {
                shell: Color32::from_rgb(214, 204, 182),
                shell_border: Color32::from_rgb(242, 236, 220),
                shell_inner: Color32::from_rgb(168, 158, 138),
                label_bg: Color32::from_rgb(46, 36, 34),
                stripe_primary: Color32::from_rgb(186, 56, 62),
                stripe_secondary: Color32::from_rgb(218, 176, 84),
                label_text: Color32::from_rgb(244, 238, 226),
                tape_label_code: "LN-60",
                translucent: false,
            },
            Self::RubyRed => CassettePalette {
                shell: Color32::from_rgb(142, 28, 44),
                shell_border: Color32::from_rgb(206, 74, 92),
                shell_inner: Color32::from_rgb(92, 16, 28),
                label_bg: Color32::from_rgb(246, 236, 232),
                stripe_primary: Color32::from_rgb(188, 34, 54),
                stripe_secondary: Color32::from_rgb(38, 38, 44),
                label_text: Color32::from_rgb(34, 18, 22),
                tape_label_code: "MA-90",
                translucent: true,
            },
            Self::SynthPurple => CassettePalette {
                shell: Color32::from_rgb(84, 42, 128),
                shell_border: Color32::from_rgb(154, 98, 212),
                shell_inner: Color32::from_rgb(52, 24, 84),
                label_bg: Color32::from_rgb(24, 20, 36),
                stripe_primary: Color32::from_rgb(236, 72, 154),
                stripe_secondary: Color32::from_rgb(56, 212, 234),
                label_text: Color32::from_rgb(242, 238, 252),
                tape_label_code: "SA-X90",
                translucent: true,
            },
        }
    }
}

/// A single audio track belonging to an album (cassette).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub duration_secs: f32,
}

/// An album represented visually as a physical cassette tape.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    pub tracks: Vec<Track>,
    pub cover_path: Option<PathBuf>,
    pub style: CassetteStyle,
}

impl Album {
    /// Total duration of all tracks on this cassette in seconds.
    pub fn total_duration_secs(&self) -> f32 {
        self.tracks.iter().map(|t| t.duration_secs).sum()
    }

    /// Formats the total duration as a tape length code like "46 MIN" or "C-60".
    pub fn duration_badge(&self) -> String {
        let mins = (self.total_duration_secs() / 60.0).ceil() as u32;
        if mins == 0 {
            self.style.palette().tape_label_code.to_owned()
        } else {
            format!("C-{mins}")
        }
    }
}

/// Persistent user library state saved to disk.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct LibraryData {
    pub scanned_folders: Vec<PathBuf>,
    pub loose_files: Vec<PathBuf>,
    pub albums: Vec<Album>,
    pub style_overrides: HashMap<String, CassetteStyle>,
    /// Pre-resized cover art thumbnails cached in SQLite so startup never touches external drives.
    #[serde(skip)]
    pub cover_blobs: HashMap<String, Vec<u8>>,
}

/// Formats seconds as `MM:SS`.
pub fn format_time(seconds: f32) -> String {
    let total = seconds.max(0.0).floor() as u32;
    let mins = total / 60;
    let secs = total % 60;
    format!("{mins:02}:{secs:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_time_should_pad_minutes_and_seconds() {
        assert_eq!(format_time(65.9), "01:05");
    }

    #[test]
    fn format_time_should_clamp_negative_values_to_zero() {
        assert_eq!(format_time(-12.0), "00:00");
    }

    #[test]
    fn cassette_style_from_seed_should_be_deterministic() {
        let first = CassetteStyle::from_seed("daft punk::discovery");
        let second = CassetteStyle::from_seed("daft punk::discovery");
        assert_eq!(first, second);
    }

    #[test]
    fn cassette_style_next_should_wrap_around_all_styles() {
        let mut current = CassetteStyle::ALL[0];
        for _ in 0..CassetteStyle::ALL.len() {
            current = current.next();
        }
        assert_eq!(current, CassetteStyle::ALL[0]);
    }

    #[test]
    fn album_duration_badge_should_round_up_minutes() {
        let album = Album {
            id: "test".to_owned(),
            title: "Discovery".to_owned(),
            artist: "Daft Punk".to_owned(),
            year: Some(2001),
            tracks: vec![
                Track {
                    path: PathBuf::from("01.mp3"),
                    title: "One More Time".to_owned(),
                    artist: "Daft Punk".to_owned(),
                    album: "Discovery".to_owned(),
                    track_number: Some(1),
                    disc_number: Some(1),
                    duration_secs: 320.0,
                },
                Track {
                    path: PathBuf::from("02.mp3"),
                    title: "Aerodynamic".to_owned(),
                    artist: "Daft Punk".to_owned(),
                    album: "Discovery".to_owned(),
                    track_number: Some(2),
                    disc_number: Some(1),
                    duration_secs: 212.0,
                },
            ],
            cover_path: None,
            style: CassetteStyle::CobaltBlue,
        };
        assert_eq!(album.duration_badge(), "C-9");
    }
}
