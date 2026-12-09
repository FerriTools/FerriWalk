use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use directories::ProjectDirs;
use rusqlite::{Connection, params};

use crate::i18n::Language;
use crate::models::{Album, CassetteStyle, LibraryData, Track, WalkmanSkin};

const SCHEMA_SQL: &str = "
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS scanned_folders (
    path TEXT PRIMARY KEY NOT NULL
);

CREATE TABLE IF NOT EXISTS loose_files (
    path TEXT PRIMARY KEY NOT NULL
);

CREATE TABLE IF NOT EXISTS style_overrides (
    album_id TEXT PRIMARY KEY NOT NULL,
    style TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS albums (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    year INTEGER,
    cover_path TEXT,
    style TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tracks (
    path TEXT PRIMARY KEY NOT NULL,
    album_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    album TEXT NOT NULL,
    track_number INTEGER,
    disc_number INTEGER,
    duration_secs REAL NOT NULL,
    FOREIGN KEY(album_id) REFERENCES albums(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS album_covers (
    album_id TEXT PRIMARY KEY NOT NULL,
    image_data BLOB NOT NULL,
    FOREIGN KEY(album_id) REFERENCES albums(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tracks_album_id ON tracks(album_id);
";

/// Returns the SQLite database path inside the application's config directory
/// (e.g. `~/.config/ferriwalk/library.db` on Linux).
/// If a legacy `walkman-rs/library.db` exists and the new one doesn't, migrates it automatically.
pub fn database_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("com", "ferritools", "ferriwalk")
        .context("could not determine user config directory")?;
    let config_dir = dirs.config_dir();
    fs::create_dir_all(config_dir)
        .with_context(|| format!("could not create config directory {}", config_dir.display()))?;
    let target = config_dir.join("library.db");
    if !target.exists()
        && let Some(legacy) = ProjectDirs::from("com", "walkmanrs", "walkman-rs")
    {
        let legacy_db = legacy.config_dir().join("library.db");
        if legacy_db.is_file() {
            let _ = fs::copy(&legacy_db, &target);
        }
    }
    Ok(target)
}

/// Opens (or creates) the SQLite database at `path` and ensures all tables exist.
pub fn open_connection(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)
        .with_context(|| format!("no se pudo abrir la base de datos {}", path.display()))?;
    init_schema(&conn)?;
    Ok(conn)
}

fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA_SQL)
        .context("no se pudo inicializar el esquema SQLite")?;
    Ok(())
}

/// Loads the entire persisted library from the default config SQLite database.
pub fn load_library() -> Result<LibraryData> {
    let path = database_path()?;
    let conn = open_connection(&path)?;
    load_library_from_conn(&conn)
}

/// Replaces the persisted library in the default config SQLite database atomically.
pub fn save_library(data: &LibraryData) -> Result<()> {
    let path = database_path()?;
    let mut conn = open_connection(&path)?;
    save_library_to_conn(&mut conn, data)
}

/// Persists a single cassette style override without rewriting the entire library.
pub fn update_album_style(album_id: &str, style: CassetteStyle) -> Result<()> {
    let path = database_path()?;
    let conn = open_connection(&path)?;
    update_album_style_in_conn(&conn, album_id, style)
}

/// Clears all library tables inside the SQLite database.
pub fn clear_library() -> Result<()> {
    let path = database_path()?;
    let mut conn = open_connection(&path)?;
    save_library_to_conn(&mut conn, &LibraryData::default())
}

/// Loads the user's saved Walkman skin preference from SQLite.
pub fn load_walkman_skin() -> WalkmanSkin {
    let Ok(path) = database_path() else {
        return WalkmanSkin::default();
    };
    let Ok(conn) = open_connection(&path) else {
        return WalkmanSkin::default();
    };
    load_walkman_skin_from_conn(&conn)
}

/// Saves the user's chosen Walkman skin to SQLite.
pub fn save_walkman_skin(skin: WalkmanSkin) -> Result<()> {
    let path = database_path()?;
    let conn = open_connection(&path)?;
    save_walkman_skin_in_conn(&conn, skin)
}

pub fn load_walkman_skin_from_conn(conn: &Connection) -> WalkmanSkin {
    let result: rusqlite::Result<String> = conn.query_row(
        "SELECT value FROM app_settings WHERE key = 'walkman_skin'",
        [],
        |row| row.get(0),
    );
    result
        .ok()
        .and_then(|v| WalkmanSkin::from_db_key(&v))
        .unwrap_or_default()
}

pub fn save_walkman_skin_in_conn(conn: &Connection, skin: WalkmanSkin) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO app_settings (key, value) VALUES ('walkman_skin', ?1)",
        params![skin.as_db_key()],
    )?;
    Ok(())
}

/// Loads the persisted 5-band equalizer gains in dB from SQLite.
pub fn load_eq_bands() -> [f32; 5] {
    let Ok(path) = database_path() else {
        return [0.0; 5];
    };
    let Ok(conn) = open_connection(&path) else {
        return [0.0; 5];
    };
    load_eq_bands_from_conn(&conn)
}

/// Saves the 5-band equalizer gains in dB to SQLite.
pub fn save_eq_bands(bands: [f32; 5]) -> Result<()> {
    let path = database_path()?;
    let conn = open_connection(&path)?;
    save_eq_bands_in_conn(&conn, bands)
}

pub fn load_eq_bands_from_conn(conn: &Connection) -> [f32; 5] {
    let result: rusqlite::Result<String> = conn.query_row(
        "SELECT value FROM app_settings WHERE key = 'eq_bands'",
        [],
        |row| row.get(0),
    );
    let Ok(raw) = result else {
        return [0.0; 5];
    };
    let parsed: Vec<f32> = raw
        .split(',')
        .filter_map(|s| s.trim().parse::<f32>().ok())
        .collect();
    if parsed.len() == 5 {
        [parsed[0], parsed[1], parsed[2], parsed[3], parsed[4]]
    } else {
        [0.0; 5]
    }
}

pub fn save_eq_bands_in_conn(conn: &Connection, bands: [f32; 5]) -> Result<()> {
    let encoded = format!(
        "{:.2},{:.2},{:.2},{:.2},{:.2}",
        bands[0], bands[1], bands[2], bands[3], bands[4]
    );
    conn.execute(
        "INSERT OR REPLACE INTO app_settings (key, value) VALUES ('eq_bands', ?1)",
        params![encoded],
    )?;
    Ok(())
}

/// Loads the persisted UI language preference from SQLite.
pub fn load_language() -> Language {
    let Ok(path) = database_path() else {
        return Language::default();
    };
    let Ok(conn) = open_connection(&path) else {
        return Language::default();
    };
    load_language_from_conn(&conn)
}

/// Persists the chosen UI language in SQLite.
pub fn save_language(lang: Language) -> Result<()> {
    let path = database_path()?;
    let conn = open_connection(&path)?;
    save_language_in_conn(&conn, lang)
}

pub fn load_language_from_conn(conn: &Connection) -> Language {
    let result: rusqlite::Result<String> = conn.query_row(
        "SELECT value FROM app_settings WHERE key = 'language'",
        [],
        |row| row.get(0),
    );
    result
        .ok()
        .and_then(|v| Language::from_db_key(&v))
        .unwrap_or_default()
}

pub fn save_language_in_conn(conn: &Connection, lang: Language) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO app_settings (key, value) VALUES ('language', ?1)",
        params![lang.db_key()],
    )?;
    Ok(())
}

pub fn load_library_from_conn(conn: &Connection) -> Result<LibraryData> {
    let mut scanned_folders = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT path FROM scanned_folders ORDER BY path")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for path in rows {
            scanned_folders.push(PathBuf::from(path?));
        }
    }

    let mut loose_files = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT path FROM loose_files ORDER BY path")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for path in rows {
            loose_files.push(PathBuf::from(path?));
        }
    }

    let mut style_overrides = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT album_id, style FROM style_overrides")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for entry in rows {
            let (album_id, style_key) = entry?;
            if let Some(style) = CassetteStyle::from_db_key(&style_key) {
                style_overrides.insert(album_id, style);
            }
        }
    }

    let mut tracks_by_album: HashMap<String, Vec<Track>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT path, album_id, title, artist, album, track_number, disc_number, duration_secs
             FROM tracks
             ORDER BY COALESCE(disc_number, 1), COALESCE(track_number, 2147483647), title",
        )?;
        let rows = stmt.query_map([], |row| {
            let album_id: String = row.get(1)?;
            let track = Track {
                path: PathBuf::from(row.get::<_, String>(0)?),
                title: row.get(2)?,
                artist: row.get(3)?,
                album: row.get(4)?,
                track_number: row.get::<_, Option<u32>>(5)?,
                disc_number: row.get::<_, Option<u32>>(6)?,
                duration_secs: row.get::<_, f64>(7)? as f32,
            };
            Ok((album_id, track))
        })?;
        for entry in rows {
            let (album_id, track) = entry?;
            tracks_by_album.entry(album_id).or_default().push(track);
        }
    }

    let mut albums = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, artist, year, cover_path, style
             FROM albums
             ORDER BY LOWER(artist), LOWER(title)",
        )?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let style_key: String = row.get(5)?;
            let style = CassetteStyle::from_db_key(&style_key)
                .unwrap_or_else(|| CassetteStyle::from_seed(&id));
            let cover_path = row.get::<_, Option<String>>(4)?.map(PathBuf::from);
            Ok(Album {
                id,
                title: row.get(1)?,
                artist: row.get(2)?,
                year: row.get::<_, Option<u32>>(3)?,
                tracks: Vec::new(),
                cover_path,
                style,
            })
        })?;
        for entry in rows {
            let mut album = entry?;
            if let Some(tracks) = tracks_by_album.remove(&album.id) {
                album.tracks = tracks;
            }
            albums.push(album);
        }
    }

    let mut cover_blobs = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT album_id, image_data FROM album_covers")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        })?;
        for entry in rows {
            let (album_id, bytes) = entry?;
            cover_blobs.insert(album_id, bytes);
        }
    }

    Ok(LibraryData {
        scanned_folders,
        loose_files,
        albums,
        style_overrides,
        cover_blobs,
    })
}

pub fn save_library_to_conn(conn: &mut Connection, data: &LibraryData) -> Result<()> {
    let tx = conn.transaction()?;

    tx.execute("DELETE FROM album_covers", [])?;
    tx.execute("DELETE FROM tracks", [])?;
    tx.execute("DELETE FROM albums", [])?;
    tx.execute("DELETE FROM scanned_folders", [])?;
    tx.execute("DELETE FROM loose_files", [])?;
    tx.execute("DELETE FROM style_overrides", [])?;

    {
        let mut stmt = tx.prepare("INSERT OR IGNORE INTO scanned_folders (path) VALUES (?1)")?;
        for folder in &data.scanned_folders {
            stmt.execute(params![folder.to_string_lossy().as_ref()])?;
        }
    }

    {
        let mut stmt = tx.prepare("INSERT OR IGNORE INTO loose_files (path) VALUES (?1)")?;
        for file in &data.loose_files {
            stmt.execute(params![file.to_string_lossy().as_ref()])?;
        }
    }

    {
        let mut stmt =
            tx.prepare("INSERT OR REPLACE INTO style_overrides (album_id, style) VALUES (?1, ?2)")?;
        for (album_id, style) in &data.style_overrides {
            stmt.execute(params![album_id, style.as_db_key()])?;
        }
    }

    {
        let mut album_stmt = tx.prepare(
            "INSERT OR REPLACE INTO albums (id, title, artist, year, cover_path, style)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        let mut track_stmt = tx.prepare(
            "INSERT OR REPLACE INTO tracks
             (path, album_id, title, artist, album, track_number, disc_number, duration_secs)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;

        for album in &data.albums {
            let cover_str = album
                .cover_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned());
            album_stmt.execute(params![
                album.id,
                album.title,
                album.artist,
                album.year,
                cover_str,
                album.style.as_db_key(),
            ])?;

            for track in &album.tracks {
                track_stmt.execute(params![
                    track.path.to_string_lossy().as_ref(),
                    album.id,
                    track.title,
                    track.artist,
                    track.album,
                    track.track_number,
                    track.disc_number,
                    f64::from(track.duration_secs),
                ])?;
            }
        }
    }

    {
        let mut cover_stmt = tx.prepare(
            "INSERT OR REPLACE INTO album_covers (album_id, image_data) VALUES (?1, ?2)",
        )?;
        for (album_id, bytes) in &data.cover_blobs {
            if data.albums.iter().any(|a| a.id == *album_id) {
                cover_stmt.execute(params![album_id, bytes])?;
            }
        }
    }

    tx.commit()?;
    Ok(())
}

pub fn update_album_style_in_conn(
    conn: &Connection,
    album_id: &str,
    style: CassetteStyle,
) -> Result<()> {
    let key = style.as_db_key();
    conn.execute(
        "INSERT OR REPLACE INTO style_overrides (album_id, style) VALUES (?1, ?2)",
        params![album_id, key],
    )?;
    conn.execute(
        "UPDATE albums SET style = ?1 WHERE id = ?2",
        params![key, album_id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_library() -> LibraryData {
        let mut style_overrides = HashMap::new();
        style_overrides.insert(
            "daft punk::discovery".to_owned(),
            CassetteStyle::SynthPurple,
        );

        LibraryData {
            scanned_folders: vec![PathBuf::from("/music/electronic")],
            loose_files: vec![PathBuf::from("/music/single.mp3")],
            albums: vec![Album {
                id: "daft punk::discovery".to_owned(),
                title: "Discovery".to_owned(),
                artist: "Daft Punk".to_owned(),
                year: Some(2001),
                cover_path: Some(PathBuf::from("/music/electronic/cover.jpg")),
                style: CassetteStyle::SynthPurple,
                tracks: vec![Track {
                    path: PathBuf::from("/music/electronic/01.mp3"),
                    title: "One More Time".to_owned(),
                    artist: "Daft Punk".to_owned(),
                    album: "Discovery".to_owned(),
                    track_number: Some(1),
                    disc_number: Some(1),
                    duration_secs: 320.5,
                }],
            }],
            style_overrides,
            cover_blobs: HashMap::new(),
        }
    }

    #[test]
    fn sqlite_roundtrip_should_preserve_albums_and_tracks() {
        let mut conn = Connection::open_in_memory().expect("in-memory sqlite");
        init_schema(&conn).expect("schema init");

        let original = sample_library();
        save_library_to_conn(&mut conn, &original).expect("save");
        let loaded = load_library_from_conn(&conn).expect("load");

        assert_eq!(loaded.albums.len(), 1);
        assert_eq!(loaded.albums[0].title, "Discovery");
        assert_eq!(loaded.albums[0].tracks.len(), 1);
        assert_eq!(loaded.albums[0].style, CassetteStyle::SynthPurple);
        assert_eq!(loaded.scanned_folders, original.scanned_folders);
    }

    #[test]
    fn update_album_style_should_persist_new_style() {
        let mut conn = Connection::open_in_memory().expect("in-memory sqlite");
        init_schema(&conn).expect("schema init");

        let original = sample_library();
        save_library_to_conn(&mut conn, &original).expect("save");
        update_album_style_in_conn(&conn, "daft punk::discovery", CassetteStyle::RubyRed)
            .expect("update style");

        let loaded = load_library_from_conn(&conn).expect("load");
        assert_eq!(loaded.albums[0].style, CassetteStyle::RubyRed);
    }

    #[test]
    fn walkman_skin_should_persist_in_sqlite() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        init_schema(&conn).expect("schema init");

        save_walkman_skin_in_conn(&conn, WalkmanSkin::SportsYellow).expect("save skin");
        assert_eq!(
            load_walkman_skin_from_conn(&conn),
            WalkmanSkin::SportsYellow
        );
    }

    #[test]
    fn eq_bands_should_persist_in_sqlite() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        init_schema(&conn).expect("schema init");

        let gains = [5.0, 2.5, -1.5, 3.0, 6.0];
        save_eq_bands_in_conn(&conn, gains).expect("save eq");
        assert_eq!(load_eq_bands_from_conn(&conn), gains);
    }

    #[test]
    fn language_should_persist_in_sqlite() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        init_schema(&conn).expect("schema init");

        save_language_in_conn(&conn, Language::Ca).expect("save lang");
        assert_eq!(load_language_from_conn(&conn), Language::Ca);
    }
}
