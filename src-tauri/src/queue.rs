//! Play order, independent of the audio device so it can be tested directly.
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Default)]
pub struct Queue {
    pub current: Option<PathBuf>,
    pub upcoming: VecDeque<PathBuf>,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// The collection the user started playing from; refills shuffle/repeat cycles.
    pool: Vec<PathBuf>,
    history: Vec<PathBuf>,
}

fn shuffled(pool: &[PathBuf], avoid_first: Option<&PathBuf>) -> VecDeque<PathBuf> {
    let mut tracks = pool.to_vec();
    tracks.shuffle(&mut rand::rng());
    if tracks.len() > 1 && tracks.first() == avoid_first {
        tracks.swap(0, 1);
    }
    tracks.into()
}

impl Queue {
    fn after(&self, path: &PathBuf) -> VecDeque<PathBuf> {
        self.pool
            .iter()
            .position(|p| p == path)
            .map(|i| self.pool[i + 1..].iter().cloned().collect())
            .unwrap_or_default()
    }

    fn set_current(&mut self, path: PathBuf, remember: bool) {
        if remember {
            if let Some(old) = self.current.take() {
                if old != path {
                    self.history.push(old);
                    if self.history.len() > 500 {
                        self.history.remove(0);
                    }
                }
            }
        }
        self.current = Some(path);
    }

    /// Start `path` from a collection; the rest of the collection follows.
    pub fn start(&mut self, path: PathBuf, pool: Vec<PathBuf>) {
        self.pool = pool;
        self.upcoming = if self.shuffle {
            let rest: Vec<_> = self.pool.iter().filter(|p| **p != path).cloned().collect();
            shuffled(&rest, None)
        } else {
            self.after(&path)
        };
        self.set_current(path, true);
    }

    /// Add files opened from outside the library: the first plays, the rest are queued.
    pub fn open(&mut self, paths: Vec<PathBuf>) -> Option<PathBuf> {
        let first = paths.first()?.clone();
        self.pool = paths.clone();
        self.upcoming = paths.into_iter().skip(1).collect();
        self.set_current(first.clone(), true);
        Some(first)
    }

    /// Fill a new cycle when shuffle or repeat-all need one.
    fn refill(&mut self) {
        if self.upcoming.is_empty() && !self.pool.is_empty() {
            if self.shuffle {
                self.upcoming = shuffled(&self.pool, self.current.as_ref());
            } else if self.repeat == Repeat::All {
                self.upcoming = self.pool.iter().cloned().collect();
            }
        }
    }

    /// What plays when the current track ends on its own.
    pub fn natural_next(&mut self) -> Option<PathBuf> {
        if self.repeat == Repeat::One {
            return self.current.clone();
        }
        self.refill();
        self.upcoming.front().cloned()
    }

    /// Commit the transition predicted by `natural_next`.
    pub fn commit_natural(&mut self) -> Option<PathBuf> {
        if self.repeat == Repeat::One {
            return self.current.clone();
        }
        self.skip()
    }

    /// The Next button: always moves forward, even with repeat-one.
    pub fn skip(&mut self) -> Option<PathBuf> {
        self.refill();
        let path = self.upcoming.pop_front()?;
        self.set_current(path.clone(), true);
        Some(path)
    }

    pub fn previous(&mut self) -> Option<PathBuf> {
        let path = self.history.pop()?;
        if let Some(current) = self.current.take() {
            self.upcoming.push_front(current);
        }
        self.current = Some(path.clone());
        Some(path)
    }

    pub fn toggle_shuffle(&mut self, pool: Option<Vec<PathBuf>>) {
        self.shuffle = !self.shuffle;
        if let Some(pool) = pool.filter(|p| !p.is_empty()) {
            self.pool = pool;
        }
        if self.shuffle {
            let rest: Vec<_> = self
                .pool
                .iter()
                .filter(|p| Some(*p) != self.current.as_ref())
                .cloned()
                .collect();
            self.upcoming = shuffled(&rest, None);
        } else if let Some(current) = self.current.clone() {
            self.upcoming = self.after(&current);
        }
    }

    pub fn cycle_repeat(&mut self) {
        self.repeat = match self.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
    }

    pub fn enqueue(&mut self, path: PathBuf, next: bool) {
        if next {
            self.upcoming.push_front(path);
        } else {
            self.upcoming.push_back(path);
        }
    }

    pub fn remove(&mut self, index: usize) {
        self.upcoming.remove(index);
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from < self.upcoming.len() && to < self.upcoming.len() {
            if let Some(path) = self.upcoming.remove(from) {
                self.upcoming.insert(to, path);
            }
        }
    }

    pub fn take_queued(&mut self, index: usize) -> Option<PathBuf> {
        let path = self.upcoming.remove(index)?;
        self.set_current(path.clone(), true);
        Some(path)
    }

    pub fn can_next(&self) -> bool {
        !self.upcoming.is_empty() || self.shuffle || self.repeat != Repeat::Off
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn songs(n: usize) -> Vec<PathBuf> {
        (0..n).map(|i| PathBuf::from(format!("/m/{i}.flac"))).collect()
    }

    #[test]
    fn plays_the_rest_of_the_collection_in_order() {
        let mut q = Queue::default();
        q.start(songs(4)[1].clone(), songs(4));
        assert_eq!(q.natural_next(), Some(songs(4)[2].clone()));
        assert_eq!(q.commit_natural(), Some(songs(4)[2].clone()));
        assert_eq!(q.skip(), Some(songs(4)[3].clone()));
        assert_eq!(q.natural_next(), None);
        assert_eq!(q.previous(), Some(songs(4)[2].clone()));
        assert_eq!(q.upcoming.front(), Some(&songs(4)[3]));
    }

    #[test]
    fn shuffle_visits_every_song_once_per_cycle() {
        let mut q = Queue { shuffle: true, ..Default::default() };
        let all = songs(30);
        q.start(all[0].clone(), all.clone());
        let mut seen = HashSet::from([all[0].clone()]);
        while let Some(p) = q.upcoming.front().cloned() {
            q.skip();
            assert!(seen.insert(p), "repeated within a cycle");
        }
        assert_eq!(seen.len(), 30);
        let last = q.current.clone();
        let next = q.natural_next().unwrap();
        assert_ne!(Some(next), last, "a new cycle must not repeat the last song");
    }

    #[test]
    fn repeat_modes_and_manual_queue() {
        let mut q = Queue::default();
        let all = songs(3);
        q.start(all[2].clone(), all.clone());
        q.cycle_repeat(); // all
        assert_eq!(q.natural_next(), Some(all[0].clone()));
        q.cycle_repeat(); // one
        assert_eq!(q.natural_next(), Some(all[2].clone()));
        assert_eq!(q.commit_natural(), Some(all[2].clone()));
        assert_eq!(q.skip(), Some(all[0].clone()), "Next leaves repeat-one");
        q.enqueue(PathBuf::from("/x.mp3"), true);
        q.enqueue(PathBuf::from("/y.mp3"), false);
        assert_eq!(q.upcoming.front(), Some(&PathBuf::from("/x.mp3")));
        q.reorder(0, q.upcoming.len() - 1);
        assert_eq!(q.upcoming.back(), Some(&PathBuf::from("/x.mp3")));
        assert_eq!(q.take_queued(0), Some(all[1].clone()));
    }
}
