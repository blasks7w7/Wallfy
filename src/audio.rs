//! Playback stays separate from the UI. ffplay owns decoding and the audio device.
use rand::seq::SliceRandom;
use std::{
    collections::VecDeque,
    io,
    path::PathBuf,
    process::{Child, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

pub struct Audio {
    child: Option<Child>,
    pub current: Option<PathBuf>,
    pub paused: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub volume: f64,
    pub queue: VecDeque<PathBuf>,
    pool: Vec<PathBuf>,
    history: Vec<PathBuf>,
    started: Option<Instant>,
    elapsed: Duration,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            child: None,
            current: None,
            paused: false,
            shuffle: false,
            repeat: Repeat::Off,
            volume: 0.8,
            queue: VecDeque::new(),
            pool: Vec::new(),
            history: Vec::new(),
            started: None,
            elapsed: Duration::ZERO,
        }
    }
}

pub fn shuffled(pool: &[PathBuf], last: Option<&PathBuf>) -> VecDeque<PathBuf> {
    let mut tracks = pool.to_vec();
    tracks.shuffle(&mut rand::rng());
    if tracks.len() > 1 && tracks.first() == last {
        tracks.swap(0, 1);
    }
    tracks.into()
}

impl Audio {
    pub fn active(&self) -> bool {
        self.child.is_some() || self.paused
    }
    pub fn position(&self) -> f64 {
        (self.elapsed + self.started.map(|s| s.elapsed()).unwrap_or_default()).as_secs_f64()
    }
    fn stop_process(&mut self) {
        if let Some(mut child) = self.child.take() {
            // SIGKILL also terminates stopped children; always reap the process.
            let _ = child.kill();
            let _ = child.wait();
        }
        self.started = None;
        self.elapsed = Duration::ZERO;
        self.paused = false;
    }
    pub fn stop(&mut self) {
        self.stop_process();
        self.queue.clear();
    }
    fn spawn(&mut self, path: PathBuf, offset: f64, remember: bool) -> io::Result<()> {
        self.stop_process();
        let child = crate::platform::command("ffplay")
            .args([
                "-nodisp",
                "-autoexit",
                "-loglevel",
                "error",
                "-volume",
                &((self.volume * 100.0).round() as u32).to_string(),
                "-ss",
                &offset.to_string(),
                "-i",
            ])
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()?;
        if remember {
            if let Some(old) = &self.current {
                if old != &path {
                    self.history.push(old.clone());
                }
            }
        }
        self.current = Some(path);
        self.child = Some(child);
        self.started = Some(Instant::now());
        self.elapsed = Duration::from_secs_f64(offset.max(0.0));
        Ok(())
    }
    pub fn play(&mut self, path: PathBuf, pool: Vec<PathBuf>) -> io::Result<()> {
        self.pool = pool;
        self.queue = if self.shuffle {
            shuffled(
                &self
                    .pool
                    .iter()
                    .filter(|p| **p != path)
                    .cloned()
                    .collect::<Vec<_>>(),
                None,
            )
        } else {
            self.pool
                .iter()
                .position(|p| p == &path)
                .map(|i| self.pool.iter().skip(i + 1).cloned().collect())
                .unwrap_or_default()
        };
        self.spawn(path, 0.0, true)
    }
    pub fn toggle_shuffle(&mut self, pool: Vec<PathBuf>) -> io::Result<()> {
        self.shuffle = !self.shuffle;
        self.pool = pool;
        if self.shuffle {
            self.queue = shuffled(
                &self
                    .pool
                    .iter()
                    .filter(|p| Some(*p) != self.current.as_ref())
                    .cloned()
                    .collect::<Vec<_>>(),
                None,
            );
            if !self.active() {
                self.queue = shuffled(&self.pool, self.current.as_ref());
                self.next_track()?;
            }
        } else {
            self.queue = self
                .current
                .as_ref()
                .and_then(|p| self.pool.iter().position(|s| s == p))
                .map(|i| self.pool.iter().skip(i + 1).cloned().collect())
                .unwrap_or_default();
        }
        Ok(())
    }
    pub fn next_track(&mut self) -> io::Result<()> {
        if self.queue.is_empty() && (self.shuffle || self.repeat == Repeat::All) {
            self.queue = if self.shuffle {
                shuffled(&self.pool, self.current.as_ref())
            } else {
                self.pool.iter().cloned().collect()
            };
        }
        if let Some(path) = self.queue.pop_front() {
            self.spawn(path, 0.0, true)?;
        } else {
            self.stop_process();
        }
        Ok(())
    }
    pub fn previous(&mut self) -> io::Result<()> {
        if let Some(path) = self.history.pop() {
            if let Some(current) = &self.current {
                self.queue.push_front(current.clone());
            }
            self.spawn(path, 0.0, false)?;
        } else if let Some(path) = self.current.clone() {
            self.spawn(path, 0.0, false)?;
        }
        Ok(())
    }
    #[cfg(unix)]
    pub fn toggle_pause(&mut self) -> io::Result<()> {
        if let Some(child) = &self.child {
            let signal = if self.paused {
                libc::SIGCONT
            } else {
                libc::SIGSTOP
            };
            if unsafe { libc::kill(child.id() as i32, signal) } != 0 {
                return Err(io::Error::last_os_error());
            }
            if self.paused {
                self.started = Some(Instant::now());
            } else if let Some(started) = self.started.take() {
                self.elapsed += started.elapsed();
            }
            self.paused = !self.paused;
        } else if let Some(path) = self.current.clone() {
            self.spawn(path, 0.0, false)?;
        }
        Ok(())
    }
    #[cfg(windows)]
    pub fn toggle_pause(&mut self) -> io::Result<()> {
        if self.child.is_some() {
            let elapsed = self.position();
            self.stop_process();
            self.elapsed = Duration::from_secs_f64(elapsed);
            self.paused = true;
        } else if let Some(path) = self.current.clone() {
            let offset = if self.paused { self.position() } else { 0.0 };
            self.spawn(path, offset, false)?;
        }
        Ok(())
    }

    pub fn seek(&mut self, seconds: f64) -> io::Result<()> {
        #[cfg(windows)]
        if self.paused {
            self.elapsed = Duration::from_secs_f64(seconds.max(0.0));
            return Ok(());
        }
        if let Some(path) = self.current.clone() {
            let paused = self.paused;
            self.spawn(path, seconds.max(0.0), false)?;
            if paused {
                self.toggle_pause()?;
            }
        }
        Ok(())
    }
    pub fn set_volume(&mut self, volume: f64) -> io::Result<()> {
        self.volume = volume.clamp(0.0, 1.0);
        if self.active() {
            self.seek(self.position())?;
        }
        Ok(())
    }
    pub fn play_queued(&mut self, index: usize) -> io::Result<()> {
        if index >= self.queue.len() {
            return Ok(());
        }
        let path = self.queue.remove(index).unwrap();
        self.spawn(path, 0.0, true)
    }
    pub fn reorder_queue(&mut self, from: usize, to: usize) {
        if from >= self.queue.len() || to >= self.queue.len() {
            return;
        }
        if let Some(path) = self.queue.remove(from) {
            self.queue.insert(to, path);
        }
    }
    pub fn enqueue(&mut self, path: PathBuf, next: bool) {
        if next {
            self.queue.push_front(path);
        } else {
            self.queue.push_back(path);
        }
    }
    pub fn cycle_repeat(&mut self) {
        self.repeat = match self.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
    }

    pub fn tick(&mut self) -> io::Result<()> {
        if let Some(child) = &mut self.child {
            if let Some(status) = child.try_wait()? {
                self.child = None;
                self.started = None;
                self.paused = false;
                if status.success() {
                    if self.repeat == Repeat::One {
                        if let Some(path) = self.current.clone() {
                            self.spawn(path, 0.0, false)?;
                        }
                    } else {
                        self.next_track()?;
                    }
                } else {
                    self.queue.clear();
                    return Err(io::Error::other("No se pudo reproducir el archivo. Revisa el audio o el formato; FFmpeg muestra el detalle en el terminal."));
                }
            }
        }
        Ok(())
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop_process();
    }
}
