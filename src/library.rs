use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use egui::Context;
use image::ImageFormat;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use walkdir::WalkDir;

use crate::db;
use crate::models::{Album, CassetteStyle, LibraryData, Track};

const SUPPORTED_EXTENSIONS: [&str; 5] = ["mp3", "flac", "ogg", "wav", "m4a"];
const COVER_FILENAMES: [&str; 6] = [
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "folder.jpg",
    "folder.png",
    "front.jpg",
];

/// Live status snapshot reported by the background library scanner.
#[derive(Debug, Clone)]
pub struct ScanProgress {
    pub label: String,
    pub discovered: usize,
    pub processed: usize,
    pub total: Option<usize>,
    pub current_file: String,
}

/// Messages sent from the background scanner thread to the UI thread.
pub enum ScanEvent {
    Progress(ScanProgress),
    Finished {
        library: LibraryData,
        track_count: usize,
        db_warning: Option<String>,
    },
}

/// Returns true if the given path has a supported audio file extension.
pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_EXTENSIONS.contains(&lower.as_str())
        })
}

/// Spawns a background thread that walks all registered folders, reads ID3/audio tags,
/// persists the rebuilt library to SQLite, and streams progress updates without blocking the UI.
pub fn spawn_library_scan(
    mut data: LibraryData,
    label: String,
    ctx: Context,
) -> Receiver<ScanEvent> {
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || {
        let mut last_emit = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .unwrap_or_else(Instant::now);

        let emit_progress = |progress: ScanProgress, last: &mut Instant, force: bool| {
            if force || last.elapsed() >= Duration::from_millis(50) {
                let _ = tx.send(ScanEvent::Progress(progress));
                ctx.request_repaint();
                *last = Instant::now();
            }
        };

        emit_progress(
            ScanProgress {
                label: label.clone(),
                discovered: 0,
                processed: 0,
                total: None,
                current_file: "Buscando archivos de audio...".to_owned(),
            },
            &mut last_emit,
            true,
        );

        let mut audio_files: Vec<PathBuf> = Vec::new();
        for folder in &data.scanned_folders {
            if !folder.exists() {
                continue;
            }
            for entry in WalkDir::new(folder)
                .follow_links(true)
                .into_iter()
                .flatten()
            {
                if entry.file_type().is_file() && is_audio_file(entry.path()) {
                    let path = entry.into_path();
                    let file_name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_owned();
                    audio_files.push(path);

                    emit_progress(
                        ScanProgress {
                            label: label.clone(),
                            discovered: audio_files.len(),
                            processed: 0,
                            total: None,
                            current_file: file_name,
                        },
                        &mut last_emit,
                        false,
                    );
                }
            }
        }

        for file in &data.loose_files {
            if file.exists() && is_audio_file(file) && !audio_files.contains(file) {
                audio_files.push(file.clone());
            }
        }

        audio_files.sort();
        audio_files.dedup();

        let total = audio_files.len();
        let mut grouped: BTreeMap<String, AlbumBuilder> = BTreeMap::new();

        for (idx, path) in audio_files.iter().enumerate() {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned();

            emit_progress(
                ScanProgress {
                    label: label.clone(),
                    discovered: total,
                    processed: idx + 1,
                    total: Some(total),
                    current_file: file_name,
                },
                &mut last_emit,
                idx == 0 || idx + 1 == total,
            );

            let (track, year) = read_track_metadata(path);
            let key = format!(
                "{}::{}",
                track.artist.to_ascii_lowercase(),
                track.album.to_ascii_lowercase()
            );

            let entry = grouped.entry(key.clone()).or_insert_with(|| {
                let cover_path = path.parent().and_then(find_folder_cover);
                let style = data
                    .style_overrides
                    .get(&key)
                    .copied()
                    .unwrap_or_else(|| CassetteStyle::from_seed(&key));
                AlbumBuilder {
                    id: key,
                    title: track.album.clone(),
                    artist: track.artist.clone(),
                    year,
                    tracks: Vec::new(),
                    cover_path,
                    style,
                }
            });

            if entry.year.is_none() {
                entry.year = year;
            }
            entry.tracks.push(track);
        }

        let mut albums: Vec<Album> = grouped
            .into_values()
            .map(|mut builder| {
                builder.tracks.sort_by(|a, b| {
                    a.disc_number
                        .unwrap_or(1)
                        .cmp(&b.disc_number.unwrap_or(1))
                        .then_with(|| {
                            a.track_number
                                .unwrap_or(u32::MAX)
                                .cmp(&b.track_number.unwrap_or(u32::MAX))
                        })
                        .then_with(|| a.title.cmp(&b.title))
                });
                Album {
                    id: builder.id,
                    title: builder.title,
                    artist: builder.artist,
                    year: builder.year,
                    tracks: builder.tracks,
                    cover_path: builder.cover_path,
                    style: builder.style,
                }
            })
            .collect();

        albums.sort_by(|a, b| {
            a.artist
                .to_ascii_lowercase()
                .cmp(&b.artist.to_ascii_lowercase())
                .then_with(|| {
                    a.title
                        .to_ascii_lowercase()
                        .cmp(&b.title.to_ascii_lowercase())
                })
        });

        data.albums = albums;

        // Extract and compress 256x256 JPEG cover thumbnails in the background thread
        // so future app startups load everything from SQLite without touching external/rclone mounts.
        let mut new_covers: HashMap<String, Vec<u8>> = HashMap::new();
        for album in &data.albums {
            if let Some(existing) = data.cover_blobs.get(&album.id) {
                new_covers.insert(album.id.clone(), existing.clone());
                continue;
            }
            if let Some(raw_bytes) = load_album_cover_bytes(album)
                && let Some(thumb_jpeg) = compress_cover_thumbnail(&raw_bytes)
            {
                new_covers.insert(album.id.clone(), thumb_jpeg);
            }
        }
        data.cover_blobs = new_covers;

        emit_progress(
            ScanProgress {
                label: "Guardando librería en SQLite...".to_owned(),
                discovered: total,
                processed: total,
                total: Some(total),
                current_file: String::new(),
            },
            &mut last_emit,
            true,
        );

        let db_warning = db::save_library(&data)
            .err()
            .map(|e| format!("No se pudo guardar en SQLite: {e}"));

        let _ = tx.send(ScanEvent::Finished {
            library: data,
            track_count: total,
            db_warning,
        });
        ctx.request_repaint();
    });

    rx
}

/// Compresses raw cover art bytes into a small 256x256 JPEG thumbnail for SQLite caching.
fn compress_cover_thumbnail(raw_bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(raw_bytes).ok()?;
    let thumb = img.thumbnail(256, 256).to_rgb8();
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(thumb)
        .write_to(&mut out, ImageFormat::Jpeg)
        .ok()?;
    Some(out.into_inner())
}

/// Extracts album cover image bytes either from a folder image or embedded ID3/Vorbis tags.
fn load_album_cover_bytes(album: &Album) -> Option<Vec<u8>> {
    if let Some(cover_path) = &album.cover_path
        && let Ok(bytes) = fs::read(cover_path)
    {
        return Some(bytes);
    }

    let first_track = album.tracks.first()?;
    let tagged_file = Probe::open(&first_track.path).ok()?.read().ok()?;
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())?;
    let pic = tag.pictures().first()?;
    Some(pic.data().to_vec())
}

struct AlbumBuilder {
    id: String,
    title: String,
    artist: String,
    year: Option<u32>,
    tracks: Vec<Track>,
    cover_path: Option<PathBuf>,
    style: CassetteStyle,
}

fn find_folder_cover(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if COVER_FILENAMES.contains(&name.as_str()) {
            return Some(entry.path());
        }
    }
    None
}

fn read_track_metadata(path: &Path) -> (Track, Option<u32>) {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Pista desconocida")
        .to_owned();

    let fallback_album = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Mixtape")
        .to_owned();

    let Ok(probe) = Probe::open(path) else {
        return (
            Track {
                path: path.to_path_buf(),
                title: fallback_title,
                artist: "Artista desconocido".to_owned(),
                album: fallback_album,
                track_number: None,
                disc_number: None,
                duration_secs: 0.0,
            },
            None,
        );
    };

    let Ok(tagged_file) = probe.read() else {
        return (
            Track {
                path: path.to_path_buf(),
                title: fallback_title,
                artist: "Artista desconocido".to_owned(),
                album: fallback_album,
                track_number: None,
                disc_number: None,
                duration_secs: 0.0,
            },
            None,
        );
    };

    let duration_secs = tagged_file.properties().duration().as_secs_f32();
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());

    let title = tag
        .and_then(|t| t.title().map(|s| s.into_owned()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_title);

    let artist = tag
        .and_then(|t| t.artist().map(|s| s.into_owned()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Artista desconocido".to_owned());

    let album = tag
        .and_then(|t| t.album().map(|s| s.into_owned()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_album);

    let track_number = tag.and_then(Accessor::track);
    let disc_number = tag.and_then(Accessor::disk);
    let year = tag.and_then(Accessor::date).map(|d| u32::from(d.year));

    (
        Track {
            path: path.to_path_buf(),
            title,
            artist,
            album,
            track_number,
            disc_number,
            duration_secs,
        },
        year,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_audio_file_should_accept_uppercase_mp3() {
        assert!(is_audio_file(Path::new("/music/track01.MP3")));
    }

    #[test]
    fn is_audio_file_should_reject_non_audio_extensions() {
        assert!(!is_audio_file(Path::new("/music/cover.jpg")));
    }
}
