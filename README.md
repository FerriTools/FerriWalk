# FerriWalk

**FerriWalk** is a native Rust, Walkman-inspired MP3/audio player where every album in your library is represented as a physical cassette tape inside a translucent acrylic jewel case (and single tracks as bare cassettes).

- Repository: <https://github.com/FerriTools/FerriWalk>
- License: [MIT](LICENSE)

## Features

- **Tactile Walkman Deck (60 FPS GPU-rendered via `egui`)**:
  - Mechanical push-buttons (`REW`, `PLAY`, `FF`, `PAUSE`, `STOP`, `EJECT`) with animated depression.
  - Physical cassette swap choreography (open acrylic door → eject → insert new tape → close).
  - Rotating toothed sprocket reels with dynamic magnetic tape spool transfer from left to right.
  - 6 classic hardware skins (**TPS-L2 Blue**, **Sports Yellow**, **DD9 Stealth Black**, **WM-20 Silver**, **WM-2 Crimson**, **Y2K Translucent**).
  - Borderless floating **Transparent Mini Walkman** mode (hide library + collapse lower panel with compact track/time HUD overlaid on the cassette).
- **Cassette Library Rack**:
  - Multi-track albums appear inside transparent Norelco jewel cases with cover art; single tracks appear as bare cassettes.
  - 1 click inspects a tape's tracklist without interrupting playback; double-click loads and plays it.
  - Live search and filters by **artist**, **year**, **format** (Albums / Singles), and **sort order**.
  - 8 customizable cassette shell themes persisted per album.
- **Real-Time 5-Band Graphic Equalizer & DSP**:
  - Lock-free stereo 5-band biquad peaking EQ (`60 Hz`, `230 Hz`, `910 Hz`, `3.6 kHz`, `14 kHz`, `±12 dB`), 7 classic presets, real `MEGA BASS` low-end boost, soft saturation, and stereo LED VU meter.
- **Offline-First SQLite Storage (`~/.config/ferriwalk/library.db`)**:
  - Background folder/file scanning with live progress bar (never freezes the UI).
  - Pre-compressed `256×256` cover art thumbnails cached inside SQLite so startup never touches slow external drives or `rclone` / OneDrive mounts.
- **Linux Desktop Integration**:
  - Native StatusNotifierItem **System Tray** (`ksni`) with playback controls and near-0% CPU when minimized.
  - Automatic Wayland `.desktop` & icon installation (`app_id = "ferriwalk"`).
- **Multilingual UI**:
  - Live switching between **English (`EN`)**, **Castellano (`ES`)**, and **Català (`CA`)**.
  - Built-in **About** dialog with MIT license and third-party crate license credits.

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `Space` | Play / Pause |
| `←` / `→` | Previous / Next track |
| `L` | Show / Hide cassette library |

## Building from Source

### System Dependencies (Linux)

On Debian / Ubuntu:

```bash
sudo apt install libasound2-dev libdbus-1-dev libgtk-3-dev pkg-config
```

### Build & Run

```bash
git clone https://github.com/FerriTools/FerriWalk.git
cd FerriWalk
cargo run --release
```

### macOS Notes

- **Prebuilt releases** are provided for **Apple Silicon (`aarch64-apple-darwin`)** (macOS 11.0+). Because releases are ad-hoc signed rather than notarized with an Apple Developer certificate, macOS Gatekeeper may quarantine downloaded `.zip` archives. Remove the quarantine attribute before opening:

  ```bash
  xattr -cr FerriWalk.app
  ```

- **Intel Macs (`x86_64-apple-darwin`)** are not built by GitHub Actions releases, but you can build FerriWalk locally from source on an Intel Mac (or cross-compile from Apple Silicon with the `x86_64-apple-darwin` target):

  ```bash
  rustup target add x86_64-apple-darwin
  MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --release --target x86_64-apple-darwin
  ```

  The compiled binary will be at `target/x86_64-apple-darwin/release/ferriwalk`.

## Project Structure

```text
src/
├── main.rs            # Window & viewport entry point
├── audio.rs           # rodio playback, 5-band biquad EQ DSP & stereo VU meter
├── db.rs              # Embedded SQLite persistence & cover blob cache
├── i18n.rs            # English, Spanish & Catalan translations + license credits
├── icon.rs            # Procedural RGBA/ARGB app icon & Wayland .desktop setup
├── library.rs         # Background recursive scanner & lofty tag reader
├── models.rs          # Album, Track, CassetteStyle, WalkmanSkin, EqPreset
├── tray.rs            # Linux StatusNotifierItem System Tray service
└── ui/
    ├── mod.rs         # Main app state, animations & window controls
    ├── walkman.rs     # Themed Walkman chassis, LCD, VU meter & 5-band EQ UI
    ├── cassette.rs    # Cassette tape & acrylic jewel case vector renderer
    ├── library_view.rs# Cassette rack, search, filters & tracklist drawer
    ├── icons.rs       # AnimateIcons-inspired 24x24 hover-animated vector icons
    └── about.rs       # About dialog with license & dependency credits
landing/
└── index.html         # Multilingual promotional landing page (EN / ES / CA)
```

## License

Licensed under the [MIT License](LICENSE).
