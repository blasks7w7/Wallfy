//! Real-time spectrum for the visualizer. A `Tap` copies decoded audio (mono) into a
//! ring buffer without blocking the audio thread; `bands` runs an FFT on demand.
use rodio::{source::SeekError, Source};
use std::{
    sync::{LazyLock, Mutex},
    time::Duration,
};

const RING: usize = 8192;
const FFT: usize = 2048;

struct Ring {
    samples: Vec<f32>,
    write: usize,
    rate: u32,
}

static ANALYZER: LazyLock<Mutex<Ring>> =
    LazyLock::new(|| Mutex::new(Ring { samples: vec![0.0; RING], write: 0, rate: 44_100 }));

pub struct Tap<S> {
    inner: S,
    channels: u16,
    rate: u32,
    sum: f32,
    count: u16,
    pending: Vec<f32>,
}

impl<S: Source> Tap<S> {
    pub fn new(inner: S) -> Self {
        Self {
            channels: inner.channels().get(),
            rate: inner.sample_rate().get(),
            inner,
            sum: 0.0,
            count: 0,
            pending: Vec::with_capacity(512),
        }
    }
    fn flush(&mut self) {
        // Never wait on the lock from the audio thread: drop this block if busy.
        if let Ok(mut ring) = ANALYZER.try_lock() {
            ring.rate = self.rate;
            for &sample in &self.pending {
                let at = ring.write;
                ring.samples[at] = sample;
                ring.write = (at + 1) % RING;
            }
        }
        self.pending.clear();
    }
}

impl<S: Source> Iterator for Tap<S> {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        self.sum += sample;
        self.count += 1;
        if self.count >= self.channels.max(1) {
            self.pending.push(self.sum / self.count as f32);
            self.sum = 0.0;
            self.count = 0;
            if self.pending.len() >= 512 {
                self.flush();
            }
        }
        Some(sample)
    }
}

impl<S: Source> Source for Tap<S> {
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
        self.channels = self.inner.channels().get();
        self.rate = self.inner.sample_rate().get();
        self.inner.try_seek(pos)
    }
}

/// In-place radix-2 FFT.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

/// `count` log-spaced bands from 40 Hz to 16 kHz, each 0…1.
pub fn bands(count: usize) -> Vec<f32> {
    let count = count.clamp(4, 256);
    let (mut re, rate) = {
        let ring = ANALYZER.lock().unwrap();
        let start = (ring.write + RING - FFT) % RING;
        ((0..FFT).map(|i| ring.samples[(start + i) % RING]).collect::<Vec<f32>>(), ring.rate)
    };
    for (i, sample) in re.iter_mut().enumerate() {
        let window = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT - 1) as f32).cos();
        *sample *= window;
    }
    let mut im = vec![0.0; FFT];
    fft(&mut re, &mut im);
    let bin_hz = rate as f32 / FFT as f32;
    let (low, high) = (40.0f32, 16_000.0f32.min(rate as f32 / 2.0));
    (0..count)
        .map(|b| {
            let f0 = low * (high / low).powf(b as f32 / count as f32);
            let f1 = low * (high / low).powf((b + 1) as f32 / count as f32);
            let (i0, i1) = ((f0 / bin_hz) as usize, ((f1 / bin_hz) as usize).max((f0 / bin_hz) as usize + 1));
            let peak = (i0..i1.min(FFT / 2))
                .map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt())
                .fold(0.0f32, f32::max);
            // Magnitude in dB mapped to 0…1 (−70 dB → 0, 0 dB → 1), with a gentle
            // treble lift so high bands are visible.
            let db = 20.0 * (peak / (FFT as f32 / 4.0)).max(1e-7).log10() + 3.0 * (b as f32 / count as f32) * 4.0;
            ((db + 70.0) / 70.0).clamp(0.0, 1.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tone_peaks_in_its_band() {
        {
            let mut ring = ANALYZER.lock().unwrap();
            ring.rate = 44_100;
            for i in 0..RING {
                ring.samples[i] = (i as f32 * 2.0 * std::f32::consts::PI * 1000.0 / 44_100.0).sin() * 0.8;
            }
            ring.write = 0;
        }
        let bands = bands(32);
        let loudest = bands.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        // 1 kHz sits ln(25)/ln(400) ≈ 54% of the way from 40 Hz to 16 kHz: band 17 of 32.
        assert!((16..=18).contains(&loudest), "loudest band {loudest}: {bands:?}");
    }
}
