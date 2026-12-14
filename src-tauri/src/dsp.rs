//! Audio effects applied inside the engine: a 10-band graphic equalizer with preamp.
//! Settings live in a global so every decoded track (and a crossfading pair) shares
//! them; each source picks up changes within a few milliseconds without locking.
use rodio::{source::SeekError, Source};
use serde::{Deserialize, Serialize};
use std::{
    f64::consts::PI,
    sync::{
        atomic::{AtomicU64, Ordering},
        LazyLock, Mutex,
    },
    time::Duration,
};

/// Band centers in Hz (ISO octave bands).
pub const BANDS: [f64; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// Gain limit for bands and preamp, in dB.
pub const MAX_DB: f32 = 12.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equalizer {
    pub enabled: bool,
    pub preamp: f32,
    pub bands: [f32; 10],
}

impl Default for Equalizer {
    fn default() -> Self {
        Self { enabled: false, preamp: 0.0, bands: [0.0; 10] }
    }
}

impl Equalizer {
    pub fn sanitized(mut self) -> Self {
        let clamp = |v: f32| if v.is_finite() { v.clamp(-MAX_DB, MAX_DB) } else { 0.0 };
        self.preamp = clamp(self.preamp);
        for band in &mut self.bands {
            *band = clamp(*band);
        }
        self
    }
    fn is_flat(&self) -> bool {
        !self.enabled || (self.preamp == 0.0 && self.bands.iter().all(|&b| b == 0.0))
    }
}

static SETTINGS: LazyLock<Mutex<Equalizer>> = LazyLock::new(|| Mutex::new(Equalizer::default()));
static GENERATION: AtomicU64 = AtomicU64::new(1);

pub fn set_equalizer(settings: Equalizer) {
    *SETTINGS.lock().unwrap() = settings.sanitized();
    GENERATION.fetch_add(1, Ordering::Release);
}

/// Biquad coefficients, normalized by a0 (RBJ audio EQ cookbook).
#[derive(Clone, Copy, Default)]
struct Coefficients {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

#[derive(Clone, Copy)]
enum Shape {
    LowShelf,
    Peak,
    HighShelf,
}

fn coefficients(shape: Shape, frequency: f64, gain_db: f64, rate: f64) -> Coefficients {
    let a = 10f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * frequency / rate;
    let (sin, cos) = w0.sin_cos();
    // One-octave bandwidth for peaks; shelf slope S = 1.
    let q = std::f64::consts::SQRT_2;
    let alpha = sin / (2.0 * q);
    let (b0, b1, b2, a0, a1, a2) = match shape {
        Shape::Peak => (1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a),
        Shape::LowShelf | Shape::HighShelf => {
            let shelf_alpha = sin / 2.0 * std::f64::consts::SQRT_2;
            let root = 2.0 * a.sqrt() * shelf_alpha;
            if matches!(shape, Shape::LowShelf) {
                (
                    a * ((a + 1.0) - (a - 1.0) * cos + root),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - root),
                    (a + 1.0) + (a - 1.0) * cos + root,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - root,
                )
            } else {
                (
                    a * ((a + 1.0) + (a - 1.0) * cos + root),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - root),
                    (a + 1.0) - (a - 1.0) * cos + root,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - root,
                )
            }
        }
    };
    Coefficients { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
}

/// Active filters for one sample rate.
#[derive(Default)]
struct Design {
    filters: Vec<Coefficients>,
    preamp: f32,
    bypass: bool,
}

fn design(settings: &Equalizer, rate: u32) -> Design {
    if settings.is_flat() {
        return Design { bypass: true, preamp: 1.0, ..Default::default() };
    }
    let rate = rate as f64;
    let filters = BANDS
        .iter()
        .zip(settings.bands)
        .enumerate()
        // Bands near Nyquist cannot be realized at this rate.
        .filter(|&(_, (&frequency, gain))| gain != 0.0 && frequency < rate * 0.45)
        .map(|(index, (&frequency, gain))| {
            let shape = match index {
                0 => Shape::LowShelf,
                9 => Shape::HighShelf,
                _ => Shape::Peak,
            };
            coefficients(shape, frequency, gain as f64, rate)
        })
        .collect();
    Design { filters, preamp: 10f32.powf(settings.preamp / 20.0), bypass: false }
}

/// Wraps a source with the global equalizer.
pub struct Equalized<S> {
    inner: S,
    generation: u64,
    channels: usize,
    rate: u32,
    design: Design,
    /// Per channel and filter: x1, x2, y1, y2.
    state: Vec<[f64; 4]>,
    channel: usize,
    /// Samples until the next settings check.
    countdown: u32,
}

impl<S: Source> Equalized<S> {
    pub fn new(inner: S) -> Self {
        let mut source = Self {
            channels: inner.channels().get() as usize,
            rate: inner.sample_rate().get(),
            inner,
            generation: 0,
            design: Design { bypass: true, preamp: 1.0, ..Default::default() },
            state: vec![],
            channel: 0,
            countdown: 0,
        };
        source.refresh(true);
        source
    }

    fn refresh(&mut self, force: bool) {
        let generation = GENERATION.load(Ordering::Acquire);
        let channels = self.inner.channels().get() as usize;
        let rate = self.inner.sample_rate().get();
        let format_changed = channels != self.channels || rate != self.rate;
        if !force && !format_changed && generation == self.generation {
            return;
        }
        // Never wait on the audio thread: try again shortly if the UI holds the lock.
        let Ok(settings) = SETTINGS.try_lock() else { return };
        self.design = design(&settings, rate);
        drop(settings);
        self.generation = generation;
        self.channels = channels.max(1);
        self.rate = rate;
        let needed = self.channels * self.design.filters.len();
        if format_changed || self.state.len() != needed {
            self.state = vec![[0.0; 4]; needed];
        }
    }
}

impl<S: Source> Iterator for Equalized<S> {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<Self::Item> {
        if self.channel == 0 {
            if self.countdown == 0 {
                self.refresh(false);
                self.countdown = 1024;
            }
            self.countdown -= 1;
        }
        let sample = self.inner.next()?;
        let channel = self.channel;
        self.channel = (self.channel + 1) % self.channels;
        if self.design.bypass {
            return Some(sample);
        }
        let filters = self.design.filters.len();
        let mut value = (sample * self.design.preamp) as f64;
        for (index, c) in self.design.filters.iter().enumerate() {
            let s = &mut self.state[channel * filters + index];
            let out = c.b0 * value + c.b1 * s[0] + c.b2 * s[1] - c.a1 * s[2] - c.a2 * s[3];
            s[1] = s[0];
            s[0] = value;
            s[3] = s[2];
            s[2] = out;
            value = out;
        }
        Some(soft_clip(value as f32))
    }
}

/// Transparent below 0.9; bends peaks above it instead of wrapping or hard clipping.
fn soft_clip(x: f32) -> f32 {
    const KNEE: f32 = 0.9;
    let magnitude = x.abs();
    if magnitude <= KNEE {
        return x;
    }
    let over = (magnitude - KNEE) / (1.0 - KNEE);
    (KNEE + (1.0 - KNEE) * over.tanh()).copysign(x)
}

impl<S: Source> Source for Equalized<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.state.fill([0.0; 4]);
        self.channel = 0;
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steady-state gain of one biquad at `frequency`.
    fn response(c: &Coefficients, frequency: f64, rate: f64) -> f64 {
        let w = 2.0 * PI * frequency / rate;
        let (z1r, z1i) = (w.cos(), -w.sin());
        let (z2r, z2i) = ((2.0 * w).cos(), -(2.0 * w).sin());
        let num = ((c.b0 + c.b1 * z1r + c.b2 * z2r).powi(2) + (c.b1 * z1i + c.b2 * z2i).powi(2)).sqrt();
        let den = ((1.0 + c.a1 * z1r + c.a2 * z2r).powi(2) + (c.a1 * z1i + c.a2 * z2i).powi(2)).sqrt();
        20.0 * (num / den).log10()
    }

    #[test]
    fn bands_hit_their_gain() {
        let rate = 48_000.0;
        let peak = coefficients(Shape::Peak, 1000.0, 6.0, rate);
        assert!((response(&peak, 1000.0, rate) - 6.0).abs() < 0.01);
        assert!(response(&peak, 100.0, rate).abs() < 0.5);
        let low = coefficients(Shape::LowShelf, 31.0, -9.0, rate);
        assert!((response(&low, 5.0, rate) + 9.0).abs() < 0.3);
        assert!(response(&low, 2000.0, rate).abs() < 0.1);
        let high = coefficients(Shape::HighShelf, 16000.0, 4.0, rate);
        assert!((response(&high, 22000.0, rate) - 4.0).abs() < 1.0);
        assert!(response(&high, 1000.0, rate).abs() < 0.1);
    }

    #[test]
    fn flat_settings_bypass_and_clip_is_bounded() {
        assert!(design(&Equalizer { enabled: true, ..Default::default() }, 44_100).bypass);
        let boosted = Equalizer { enabled: true, preamp: 3.0, bands: [12.0; 10] };
        let d = design(&boosted.sanitized(), 22_050);
        assert!(!d.bypass);
        assert_eq!(d.filters.len(), 9, "16 kHz is above Nyquist at 22.05 kHz");
        for x in [-4.0f32, -1.0, -0.5, 0.0, 0.95, 3.0] {
            assert!(soft_clip(x).abs() <= 1.0);
        }
        assert_eq!(soft_clip(0.5), 0.5);
    }
}
