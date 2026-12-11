//! Tempo (BPM) estimation for animations that follow the beat. Ported from Wallfy 1's
//! analysis: a strict detector for very regular pulses, then onset autocorrelation.
//! Audio is decoded in-process (no ffmpeg); only the first 90 seconds are read.
use serde::{Deserialize, Serialize};
use std::path::Path;

const RATE: f64 = 22_050.0;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Tempo {
    pub bpm: f64,
    /// Seconds from the start to the first beat.
    pub offset: f64,
    pub confidence: f64,
}

/// Mono samples at 22.05 kHz from the first 90 s of `path`.
fn samples(path: &Path) -> Result<Vec<f32>, String> {
    use rodio::Source;
    let source: Box<dyn Source + Send> = if crate::opus::is_opus(path) {
        Box::new(crate::opus::OpusSource::open(path)?)
    } else {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        Box::new(rodio::Decoder::try_from(file).map_err(|e| e.to_string())?)
    };
    let channels = source.channels().get() as usize;
    let rate = source.sample_rate().get() as f64;
    let step = rate / RATE;
    let limit = (rate * 90.0) as usize * channels;
    let mut out = Vec::with_capacity((RATE * 90.0) as usize);
    let (mut sum, mut count, mut frame, mut next) = (0.0f32, 0usize, 0usize, 0.0f64);
    let mut mono = 0.0f32;
    for (i, sample) in source.take(limit).enumerate() {
        mono += sample;
        if (i + 1) % channels != 0 {
            continue;
        }
        sum += mono / channels as f32;
        mono = 0.0;
        count += 1;
        frame += 1;
        // Average the frames that fall into each output sample (simple decimation).
        if frame as f64 >= next {
            out.push(sum / count as f32);
            sum = 0.0;
            count = 0;
            next += step;
        }
    }
    if out.len() < (RATE * 8.0) as usize {
        return Err("La canción es demasiado corta para estimar el tempo.".into());
    }
    Ok(out)
}

pub fn detect(path: &Path) -> Result<Tempo, String> {
    let samples = samples(path)?;
    regular_pulse(&samples)
        .or_else(|| onset_tempo(&samples))
        .ok_or_else(|| "No se encontró un pulso estable. Marca el ritmo o ajusta el BPM a mano.".into())
}

fn onset_tempo(samples: &[f32]) -> Option<Tempo> {
    const HOP: usize = 220;
    const STEP: f64 = HOP as f64 / RATE;
    let mut previous = 0.0_f64;
    let mut envelope = Vec::new();
    for frame in samples.chunks_exact(HOP) {
        let rms = (frame.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / HOP as f64).sqrt();
        let level = (1.0 + 40.0 * rms).ln();
        envelope.push((level - previous).max(0.0));
        previous = level;
    }
    if envelope.len() < 800 {
        return None;
    }
    let score = |lag: usize| {
        let (mut dot, mut first, mut second) = (0.0, 0.0, 0.0);
        for (a, b) in envelope.iter().zip(envelope.iter().skip(lag)) {
            dot += a * b;
            first += a * a;
            second += b * b;
        }
        dot / (first * second).sqrt().max(1e-9)
    };
    // 33…90 hops ≈ 66…180 BPM; the double-lag term favours the true beat.
    let (lag, confidence) = (33..=90)
        .map(|lag| (lag, score(lag) * 0.75 + score(lag * 2) * 0.25))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if confidence < 0.20 {
        return None;
    }
    let mut phase = vec![0.0; lag];
    for (index, onset) in envelope.into_iter().enumerate() {
        phase[index % lag] += onset;
    }
    let offset = phase.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?.0 as f64 * STEP;
    Some(Tempo { bpm: 60.0 / (lag as f64 * STEP), offset, confidence })
}

/// A very regular percussive envelope resolves the common half-tempo ambiguity.
fn regular_pulse(samples: &[f32]) -> Option<Tempo> {
    let hop = 220;
    let energy: Vec<f64> = samples
        .chunks(hop)
        .map(|chunk| chunk.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / chunk.len() as f64)
        .collect();
    let peak = energy.iter().copied().fold(0.0_f64, f64::max);
    if peak < 1e-8 {
        return None;
    }
    let mut onsets: Vec<usize> = Vec::new();
    for i in 1..energy.len().saturating_sub(1) {
        if energy[i] > peak * 0.25
            && energy[i] >= energy[i - 1]
            && energy[i] > energy[i + 1]
            && onsets.last().is_none_or(|last| i - last >= 20)
        {
            onsets.push(i);
        }
    }
    if onsets.len() < 12 {
        return None;
    }
    let intervals: Vec<f64> = onsets.windows(2).map(|p| (p[1] - p[0]) as f64 * hop as f64 / RATE).collect();
    let mut sorted = intervals.clone();
    sorted.sort_by(f64::total_cmp);
    let period = sorted[sorted.len() / 2];
    let bpm = 60.0 / period;
    let steady = intervals.iter().filter(|dt| (**dt - period).abs() < period * 0.06).count();
    if !(70.0..=180.0).contains(&bpm) || steady * 100 < intervals.len() * 85 {
        return None;
    }
    Some(Tempo { bpm, offset: (onsets[0] as f64 * hop as f64 / RATE).rem_euclid(period), confidence: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_a_regular_120_bpm_pulse() {
        let samples: Vec<f32> = (0..22_050 * 24)
            .map(|i| {
                let beat = (i % 11_025) as f32 / 22_050.0;
                if beat < 0.035 { (beat * std::f32::consts::TAU * 1000.0).sin() * (-beat * 90.0).exp() } else { 0.0 }
            })
            .collect();
        let tempo = regular_pulse(&samples).or_else(|| onset_tempo(&samples)).unwrap();
        assert!((tempo.bpm - 120.0).abs() < 4.0, "{tempo:?}");
    }
}
