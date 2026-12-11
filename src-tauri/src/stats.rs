//! Listening statistics: time listened per track and per hour, play counts and history.
//! Stored locally in `estadisticas.json`; nothing leaves the computer.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const HISTORY: usize = 5000;
/// A play counts after this long, or after half of a short track.
const PLAY_SECONDS: f64 = 30.0;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct TrackStat {
    pub seconds: f64,
    pub plays: u32,
    /// Unix seconds of the last counted play.
    pub last: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Play {
    pub id: String,
    pub at: u64,
    pub seconds: f64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub tracks: BTreeMap<String, TrackStat>,
    /// Unix hour → seconds listened (the interface groups hours into local days).
    pub hours: BTreeMap<u64, f64>,
    pub history: VecDeque<Play>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Running listening session, fed by every player update.
pub struct Recorder {
    pub stats: Stats,
    current: Option<(String, f64)>,
    listened: f64,
    counted: bool,
    last: Option<Instant>,
    dirty: bool,
    saved: Instant,
}

impl Recorder {
    pub fn load(dir: &Path) -> Self {
        let stats = std::fs::read(dir.join("estadisticas.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self { stats, current: None, listened: 0.0, counted: false, last: None, dirty: false, saved: Instant::now() }
    }

    fn count(&mut self) {
        if let Some((id, _)) = &self.current {
            if !self.counted && self.listened > 0.5 {
                let at = now();
                let entry = self.stats.tracks.entry(id.clone()).or_default();
                entry.plays += 1;
                entry.last = at;
                self.stats.history.push_back(Play { id: id.clone(), at, seconds: self.listened });
                while self.stats.history.len() > HISTORY {
                    self.stats.history.pop_front();
                }
                self.counted = true;
                self.dirty = true;
            }
        }
    }

    /// `current`: track id and duration; `playing`: audio is advancing.
    pub fn update(&mut self, current: Option<(String, f64)>, playing: bool) {
        let instant = Instant::now();
        let same = self.current.as_ref().map(|c| &c.0) == current.as_ref().map(|c| &c.0);
        if playing && same {
            if let (Some(last), Some((id, duration))) = (self.last, &self.current) {
                // Updates arrive about twice a second; ignore long gaps (sleep, stalls).
                let dt = instant.duration_since(last).min(Duration::from_secs(2)).as_secs_f64();
                self.listened += dt;
                self.stats.tracks.entry(id.clone()).or_default().seconds += dt;
                *self.stats.hours.entry(now() / 3600).or_default() += dt;
                self.dirty = true;
                let threshold = if *duration > 0.0 { PLAY_SECONDS.min(duration / 2.0) } else { PLAY_SECONDS };
                if self.listened >= threshold {
                    self.count();
                }
            }
        }
        if !same {
            self.current = current;
            self.listened = 0.0;
            self.counted = false;
        }
        self.last = playing.then_some(instant);
    }

    /// The same track started again (repeat-one): a new play can be counted.
    pub fn restart(&mut self) {
        self.listened = 0.0;
        self.counted = false;
    }

    pub fn save_if_needed(&mut self, dir: &Path, force: bool) {
        if !self.dirty || (!force && self.saved.elapsed() < Duration::from_secs(20)) {
            return;
        }
        if let Ok(bytes) = serde_json::to_vec(&self.stats) {
            let tmp = dir.join("estadisticas.json.tmp");
            if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, dir.join("estadisticas.json")).is_ok() {
                self.dirty = false;
                self.saved = Instant::now();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_time_and_plays() {
        let mut r = Recorder::load(Path::new("/nonexistent"));
        let song = Some(("a".to_string(), 40.0));
        r.update(song.clone(), true);
        r.last = Some(Instant::now() - Duration::from_millis(1500));
        r.update(song.clone(), true);
        assert!((r.stats.tracks["a"].seconds - 1.5).abs() < 0.1);
        assert_eq!(r.stats.tracks["a"].plays, 0);
        r.listened = 25.0;
        r.last = Some(Instant::now() - Duration::from_millis(500));
        r.update(song.clone(), true);
        assert_eq!(r.stats.tracks["a"].plays, 1, "half of a 40 s track counts");
        r.update(song, true);
        assert_eq!(r.stats.tracks["a"].plays, 1, "counted once");
        assert_eq!(r.stats.history.len(), 1);
    }
}
