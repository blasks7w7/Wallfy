//! Tempo estimation runs on a worker. Aubio is optional.
use serde::{Deserialize, Serialize};
use std::{
    ffi::{c_char, c_void},
    path::Path,
    process::Stdio,
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Tempo {
    pub bpm: f64,
    pub offset: f64,
    pub confidence: f64,
}

pub fn detect(path: &Path) -> Result<Tempo, String> {
    let output = crate::platform::command("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args([
            "-t", "90", "-vn", "-ac", "1", "-ar", "22050", "-f", "f32le", "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("No se pudo analizar el audio".into());
    }
    let samples: Vec<f32> = output
        .stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    detect_samples(&samples)
}

#[repr(C)]
struct Fvec {
    length: u32,
    data: *mut f32,
}
pub fn detect_samples(samples: &[f32]) -> Result<Tempo, String> {
    if let Some(pulse) = regular_pulse(samples) {
        return Ok(pulse);
    }
    aubio_tempo(samples).or_else(|_| {
        onset_tempo(samples).ok_or_else(|| {
            "No se encontró un pulso estable. Marca el ritmo o ajusta el BPM.".into()
        })
    })
}

fn aubio_tempo(samples: &[f32]) -> Result<Tempo, String> {
    // All pointers stay on this worker, and are destroyed before the library is unloaded.
    unsafe {
        #[cfg(unix)]
        let library = libloading::Library::new("libaubio.so.5")
            .or_else(|_| libloading::Library::new("libaubio.so"));
        #[cfg(windows)]
        let library = libloading::Library::new("libaubio-5.dll")
            .or_else(|_| libloading::Library::new("aubio.dll"));
        let library = library.map_err(|_| {
            "Instala aubio para detectar BPM o introduce el tempo manualmente.".to_string()
        })?;
        let new: libloading::Symbol<
            unsafe extern "C" fn(*const c_char, u32, u32, u32) -> *mut c_void,
        > = library
            .get(b"new_aubio_tempo\0")
            .map_err(|e| e.to_string())?;
        let delete: libloading::Symbol<unsafe extern "C" fn(*mut c_void)> = library
            .get(b"del_aubio_tempo\0")
            .map_err(|e| e.to_string())?;
        let run: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *const Fvec, *mut Fvec)> =
            library
                .get(b"aubio_tempo_do\0")
                .map_err(|e| e.to_string())?;
        let bpm: libloading::Symbol<unsafe extern "C" fn(*mut c_void) -> f32> = library
            .get(b"aubio_tempo_get_bpm\0")
            .map_err(|e| e.to_string())?;
        let last: libloading::Symbol<unsafe extern "C" fn(*mut c_void) -> f32> = library
            .get(b"aubio_tempo_get_last_s\0")
            .map_err(|e| e.to_string())?;
        let confidence: libloading::Symbol<unsafe extern "C" fn(*mut c_void) -> f32> = library
            .get(b"aubio_tempo_get_confidence\0")
            .map_err(|e| e.to_string())?;
        let tracker = new(c"default".as_ptr(), 1024, 512, 22050);
        if tracker.is_null() {
            return Err("No se pudo crear el detector de tempo".into());
        }
        let mut candidates = Vec::new();
        let mut input = [0.0f32; 512];
        let mut beat = [0.0f32];
        for chunk in samples.chunks(512) {
            input.fill(0.0);
            input[..chunk.len()].copy_from_slice(chunk);
            let input_vec = Fvec {
                length: 512,
                data: input.as_mut_ptr(),
            };
            let mut output_vec = Fvec {
                length: 1,
                data: beat.as_mut_ptr(),
            };
            run(tracker, &input_vec, &mut output_vec);
            let candidate = bpm(tracker) as f64;
            let certainty = confidence(tracker) as f64;
            if (35.0..=260.0).contains(&candidate) && certainty.is_finite() && beat[0] > 0.0 {
                candidates.push(Tempo {
                    bpm: candidate,
                    offset: (last(tracker) as f64).rem_euclid(60.0 / candidate),
                    confidence: certainty.max(0.15),
                });
            }
        }
        delete(tracker);
        // Choose the tempo supported by the most beats instead of a single peak confidence.
        let best = candidates
            .iter()
            .max_by(|a, b| {
                let support = |candidate: &Tempo| {
                    candidates
                        .iter()
                        .filter(|beat| (beat.bpm - candidate.bpm).abs() < candidate.bpm * 0.04)
                        .map(|beat| beat.confidence.min(2.0))
                        .sum::<f64>()
                };
                support(a).total_cmp(&support(b))
            })
            .copied();
        if let Some(best) = best.filter(|_| candidates.len() >= 5) {
            Ok(best)
        } else {
            Err("No se encontró un pulso estable; puedes ajustar el BPM manualmente.".into())
        }
    }
}

fn onset_tempo(samples: &[f32]) -> Option<Tempo> {
    const HOP: usize = 220;
    const STEP: f64 = HOP as f64 / 22050.0;
    let mut previous = 0.0_f64;
    let mut envelope = Vec::new();
    for frame in samples.as_chunks::<HOP>().0 {
        let rms = (frame
            .iter()
            .map(|sample| f64::from(*sample).powi(2))
            .sum::<f64>()
            / HOP as f64)
            .sqrt();
        let level = (1.0 + 40.0 * rms).ln();
        envelope.push((level - previous).max(0.0));
        previous = level;
    }
    if envelope.len() < 800 {
        return None;
    }
    let score = |lag| {
        let (mut dot, mut first, mut second) = (0.0, 0.0, 0.0);
        for (a, b) in envelope.iter().zip(envelope.iter().skip(lag)) {
            dot += a * b;
            first += a * a;
            second += b * b;
        }
        dot / (first * second).sqrt().max(1e-9)
    };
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
    let offset = phase
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?
        .0 as f64
        * STEP;
    Some(Tempo {
        bpm: 60.0 / (lag as f64 * STEP),
        offset,
        confidence,
    })
}

/// A very regular percussive envelope resolves the common half-tempo ambiguity.
/// Irregular music stays with Aubio instead of forcing an octave correction.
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
    let mut onsets = Vec::new();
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
    let intervals: Vec<f64> = onsets
        .windows(2)
        .map(|p| (p[1] - p[0]) as f64 * hop as f64 / 22050.0)
        .collect();
    let mut sorted = intervals.clone();
    sorted.sort_by(f64::total_cmp);
    let period = sorted[sorted.len() / 2];
    let bpm = 60.0 / period;
    if !(70.0..=180.0).contains(&bpm)
        || intervals
            .iter()
            .filter(|dt| (**dt - period).abs() < period * 0.06)
            .count()
            * 100
            < intervals.len() * 85
    {
        return None;
    }
    Some(Tempo {
        bpm,
        offset: (onsets[0] as f64 * hop as f64 / 22050.0).rem_euclid(period),
        confidence: 1.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_a_regular_120_bpm_pulse() {
        let samples: Vec<f32> = (0..22050 * 24)
            .map(|i| {
                let beat = (i % 11025) as f32 / 22050.0;
                if beat < 0.035 {
                    (beat * std::f32::consts::TAU * 1000.0).sin() * (-beat * 90.0).exp()
                } else {
                    0.0
                }
            })
            .collect();
        let detected = detect_samples(&samples).expect("Aubio is needed for this integration test");
        assert!((detected.bpm - 120.0).abs() < 4.0, "{detected:?}");
        assert!((0.0..60.0 / detected.bpm).contains(&detected.offset));
    }
}
