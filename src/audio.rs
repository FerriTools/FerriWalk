use std::f32::consts::TAU;
use std::fs::File;
use std::io::BufReader;
use std::num::NonZero;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use thiserror::Error;

/// Center frequencies (Hz) for the classic 5-band Walkman graphic equalizer.
pub const EQ_BAND_FREQS: [f32; 5] = [60.0, 230.0, 910.0, 3600.0, 14000.0];
/// Short labels displayed below each vertical EQ fader.
pub const EQ_BAND_LABELS: [&str; 5] = ["60", "230", "910", "3.6k", "14k"];
/// Minimum and maximum gain per band in decibels.
pub const EQ_MIN_DB: f32 = -12.0;
pub const EQ_MAX_DB: f32 = 12.0;

/// Errors that can occur during audio initialization or playback.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("no se pudo inicializar el dispositivo de audio: {0}")]
    OutputInit(String),
    #[error("no se pudo abrir el archivo de audio: {0}")]
    FileOpen(#[from] std::io::Error),
    #[error("formato de audio no soportado o dañado: {0}")]
    Decode(String),
    #[error("no se pudo buscar la posición solicitada: {0}")]
    Seek(String),
}

/// Shared lock-free stereo VU meter levels updated from the audio thread.
#[derive(Debug, Default)]
pub struct AudioLevels {
    left_bits: AtomicU32,
    right_bits: AtomicU32,
}

impl AudioLevels {
    pub fn store(&self, left: f32, right: f32) {
        self.left_bits
            .store(left.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.right_bits
            .store(right.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn load(&self) -> (f32, f32) {
        let l = f32::from_bits(self.left_bits.load(Ordering::Relaxed));
        let r = f32::from_bits(self.right_bits.load(Ordering::Relaxed));
        (l, r)
    }

    pub fn clear(&self) {
        self.store(0.0, 0.0);
    }
}

/// Shared lock-free 5-band graphic equalizer parameters read by the audio thread.
#[derive(Debug)]
pub struct SharedEqParams {
    bands_db: [AtomicU32; 5],
    mega_bass: AtomicBool,
    version: AtomicU32,
}

impl Default for SharedEqParams {
    fn default() -> Self {
        Self {
            bands_db: [
                AtomicU32::new(0.0_f32.to_bits()),
                AtomicU32::new(0.0_f32.to_bits()),
                AtomicU32::new(0.0_f32.to_bits()),
                AtomicU32::new(0.0_f32.to_bits()),
                AtomicU32::new(0.0_f32.to_bits()),
            ],
            mega_bass: AtomicBool::new(false),
            version: AtomicU32::new(1),
        }
    }
}

impl SharedEqParams {
    pub fn set_band(&self, index: usize, db: f32) {
        if let Some(slot) = self.bands_db.get(index) {
            let clamped = db.clamp(EQ_MIN_DB, EQ_MAX_DB);
            slot.store(clamped.to_bits(), Ordering::Relaxed);
            self.version.fetch_add(1, Ordering::Release);
        }
    }

    pub fn set_all_bands(&self, gains: [f32; 5]) {
        for (slot, db) in self.bands_db.iter().zip(gains) {
            let clamped = db.clamp(EQ_MIN_DB, EQ_MAX_DB);
            slot.store(clamped.to_bits(), Ordering::Relaxed);
        }
        self.version.fetch_add(1, Ordering::Release);
    }

    pub fn bands(&self) -> [f32; 5] {
        std::array::from_fn(|i| f32::from_bits(self.bands_db[i].load(Ordering::Relaxed)))
    }

    pub fn set_mega_bass(&self, enabled: bool) {
        self.mega_bass.store(enabled, Ordering::Relaxed);
        self.version.fetch_add(1, Ordering::Release);
    }

    pub fn mega_bass(&self) -> bool {
        self.mega_bass.load(Ordering::Relaxed)
    }

    fn version(&self) -> u32 {
        self.version.load(Ordering::Acquire)
    }
}

/// Direct Form II Transposed biquad peaking filter (one per band per channel).
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Updates coefficients using the Audio EQ Cookbook peaking EQ formula while keeping state.
    fn set_peaking(&mut self, sample_rate: f32, freq: f32, q: f32, gain_db: f32) {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }

        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = TAU * (freq / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Wraps a `rodio::Source` to apply the 5-band graphic EQ + MEGA BASS and compute live VU levels.
struct ProcessedSource<S> {
    inner: S,
    levels: Arc<AudioLevels>,
    eq_params: Arc<SharedEqParams>,
    eq_version: u32,
    sample_rate: f32,
    channels: u16,
    channel_cursor: u16,
    // Up to 2 independent stereo channels x 5 biquad bands
    filters: [[Biquad; 5]; 2],
    acc_left: f32,
    acc_right: f32,
    frame_count: u32,
}

impl<S> ProcessedSource<S>
where
    S: Source<Item = f32>,
{
    fn new(inner: S, levels: Arc<AudioLevels>, eq_params: Arc<SharedEqParams>) -> Self {
        let channels = inner.channels().get().max(1);
        let sample_rate = inner.sample_rate().get().max(8000) as f32;
        let mut source = Self {
            inner,
            levels,
            eq_params,
            eq_version: 0,
            sample_rate,
            channels,
            channel_cursor: 0,
            filters: [[Biquad::identity(); 5]; 2],
            acc_left: 0.0,
            acc_right: 0.0,
            frame_count: 0,
        };
        source.sync_filters();
        source
    }

    fn sync_filters(&mut self) {
        let version = self.eq_params.version();
        if version == self.eq_version {
            return;
        }
        self.eq_version = version;

        let mut gains = self.eq_params.bands();
        if self.eq_params.mega_bass() {
            gains[0] = (gains[0] + 5.5).clamp(EQ_MIN_DB, EQ_MAX_DB + 4.0);
            gains[1] = (gains[1] + 2.5).clamp(EQ_MIN_DB, EQ_MAX_DB + 2.0);
        }

        const BAND_Q: f32 = 1.15;
        for band_idx in 0..5 {
            let freq = EQ_BAND_FREQS[band_idx];
            let gain = gains[band_idx];
            self.filters[0][band_idx].set_peaking(self.sample_rate, freq, BAND_Q, gain);
            self.filters[1][band_idx].set_peaking(self.sample_rate, freq, BAND_Q, gain);
        }
    }
}

impl<S> Iterator for ProcessedSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let raw = self.inner.next()?;

        if self.channel_cursor == 0 {
            self.sync_filters();
        }

        let ch_idx = usize::from(self.channel_cursor).min(1);
        let mut sample = raw;
        for band in &mut self.filters[ch_idx] {
            sample = band.process(sample);
        }
        // Soft analog-tape-style saturation to prevent harsh digital clipping at high EQ boosts.
        if sample.abs() > 0.92 {
            sample = sample.tanh();
        }

        let sq = sample * sample;
        if self.channels == 1 {
            self.acc_left += sq;
            self.acc_right += sq;
            self.frame_count += 1;
        } else {
            if self.channel_cursor == 0 {
                self.acc_left += sq;
            } else if self.channel_cursor == 1 {
                self.acc_right += sq;
            }
            self.channel_cursor += 1;
            if self.channel_cursor >= self.channels {
                self.channel_cursor = 0;
                self.frame_count += 1;
            }
        }

        if self.frame_count >= 256 {
            let denom = self.frame_count as f32;
            let rms_l = (self.acc_left / denom).sqrt() * 2.2;
            let rms_r = (self.acc_right / denom).sqrt() * 2.2;
            self.levels.store(rms_l, rms_r);
            self.acc_left = 0.0;
            self.acc_right = 0.0;
            self.frame_count = 0;
        }

        Some(sample)
    }
}

impl<S> Source for ProcessedSource<S>
where
    S: Source<Item = f32>,
{
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> NonZero<u16> {
        self.inner.channels()
    }

    fn sample_rate(&self) -> NonZero<u32> {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)
    }
}

/// High-level playback engine for the Walkman with real-time 5-band EQ and VU metering.
pub struct AudioEngine {
    device_sink: MixerDeviceSink,
    player: Option<Player>,
    levels: Arc<AudioLevels>,
    eq_params: Arc<SharedEqParams>,
    volume: f32,
    current_duration: Option<Duration>,
    is_loaded: bool,
}

impl AudioEngine {
    /// Initializes the default system audio output stream.
    pub fn try_new(initial_eq_bands: [f32; 5]) -> Result<Self, AudioError> {
        let device_sink = DeviceSinkBuilder::open_default_sink()
            .map_err(|e| AudioError::OutputInit(e.to_string()))?;
        let eq_params = Arc::new(SharedEqParams::default());
        eq_params.set_all_bands(initial_eq_bands);

        Ok(Self {
            device_sink,
            player: None,
            levels: Arc::new(AudioLevels::default()),
            eq_params,
            volume: 0.78,
            current_duration: None,
            is_loaded: false,
        })
    }

    /// Loads and starts playing an audio file from the beginning.
    pub fn play_file(&mut self, path: &Path) -> Result<(), AudioError> {
        self.stop();

        let file = File::open(path)?;
        let decoder =
            Decoder::new(BufReader::new(file)).map_err(|e| AudioError::Decode(e.to_string()))?;
        self.current_duration = decoder.total_duration();

        let player = Player::connect_new(self.device_sink.mixer());
        player.set_volume(self.volume);

        let processed = ProcessedSource::new(
            decoder,
            Arc::clone(&self.levels),
            Arc::clone(&self.eq_params),
        );
        player.append(processed);
        player.play();

        self.player = Some(player);
        self.is_loaded = true;
        Ok(())
    }

    pub fn pause(&mut self) {
        if let Some(player) = &self.player {
            player.pause();
        }
        self.levels.clear();
    }

    pub fn resume(&mut self) {
        if let Some(player) = &self.player {
            player.play();
        }
    }

    pub fn stop(&mut self) {
        if let Some(player) = self.player.take() {
            player.stop();
        }
        self.levels.clear();
        self.is_loaded = false;
    }

    pub fn seek(&mut self, seconds: f32) -> Result<(), AudioError> {
        let Some(player) = &self.player else {
            return Ok(());
        };
        let target = Duration::from_secs_f32(seconds.max(0.0));
        player
            .try_seek(target)
            .map_err(|e| AudioError::Seek(format!("{e:?}")))
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(player) = &self.player {
            player.set_volume(self.volume);
        }
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Toggles the classic Walkman "MEGA BASS" real low-end shelving boost.
    pub fn set_mega_bass(&mut self, enabled: bool) {
        self.eq_params.set_mega_bass(enabled);
    }

    pub fn mega_bass(&self) -> bool {
        self.eq_params.mega_bass()
    }

    /// Sets a single EQ band gain in decibels (`-12.0..=+12.0`).
    pub fn set_eq_band(&mut self, index: usize, db: f32) {
        self.eq_params.set_band(index, db);
    }

    /// Sets all 5 EQ band gains in decibels.
    pub fn set_eq_bands(&mut self, gains: [f32; 5]) {
        self.eq_params.set_all_bands(gains);
    }

    pub fn is_playing(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| !p.is_paused() && !p.empty())
    }

    pub fn is_paused(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| p.is_paused() && !p.empty())
    }

    pub fn has_finished(&self) -> bool {
        self.is_loaded && self.player.as_ref().is_some_and(Player::empty)
    }

    pub fn position_secs(&self) -> f32 {
        self.player
            .as_ref()
            .map_or(0.0, |p| p.get_pos().as_secs_f32())
    }

    pub fn duration_secs(&self) -> Option<f32> {
        self.current_duration.map(|d| d.as_secs_f32())
    }

    pub fn levels(&self) -> (f32, f32) {
        if self.is_playing() {
            self.levels.load()
        } else {
            (0.0, 0.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biquad_identity_should_pass_signal_unchanged() {
        let mut filter = Biquad::identity();
        assert!((filter.process(0.42) - 0.42).abs() < 1e-6);
    }

    #[test]
    fn biquad_peaking_boost_should_stay_finite_and_amplify_center_freq() {
        let mut filter = Biquad::identity();
        let sr = 44100.0;
        let freq = 1000.0;
        filter.set_peaking(sr, freq, 1.15, 6.0);

        let mut max_out = 0.0_f32;
        for n in 0..4000 {
            let x = (TAU * freq * (n as f32) / sr).sin() * 0.5;
            let y = filter.process(x);
            assert!(y.is_finite());
            if n > 1000 {
                max_out = max_out.max(y.abs());
            }
        }
        // +6 dB roughly doubles amplitude (0.5 -> ~1.0)
        assert!(max_out > 0.85);
    }
}
