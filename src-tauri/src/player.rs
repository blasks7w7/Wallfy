//! Audio engine: one thread owns the output device and a rodio `Player`.
//! Decoding is in-process (symphonia), so seeking and volume changes never restart
//! playback, and the next track is preloaded for gapless transitions.
use crate::queue::{Queue, Repeat};
use rodio::{decoder::DecoderError, source::SeekError, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use serde::Serialize;
use std::{
    fs::File,
    io::BufReader,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

/// Start preloading this many seconds before the current track ends.
const PRELOAD_SECONDS: f64 = 8.0;

pub enum Command {
    Play(PathBuf, Vec<PathBuf>),
    Open(Vec<PathBuf>),
    Toggle,
    Resume,
    Pause,
    Stop,
    Next,
    Previous,
    Seek(f64),
    SeekBy(f64),
    Volume(f64),
    Shuffle(Option<Vec<PathBuf>>),
    SetShuffle(bool, Option<Vec<PathBuf>>),
    Repeat(Option<Repeat>),
    Enqueue(Vec<PathBuf>, bool),
    Remove(usize),
    Reorder(usize, usize),
    PlayQueued(usize),
    Queue(mpsc::Sender<Vec<PathBuf>>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    /// Library key of the current track.
    pub current: Option<String>,
    pub playing: bool,
    pub paused: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub can_next: bool,
    pub queue_version: u64,
}

impl Snapshot {
    fn same_state(&self, other: &Self) -> bool {
        Self { position: 0.0, ..self.clone() } == Self { position: 0.0, ..other.clone() }
    }
}

pub enum Update {
    State(Snapshot),
    TrackStarted(PathBuf),
    Error(String),
}

#[derive(Clone)]
pub struct Handle {
    tx: mpsc::Sender<Command>,
}

impl Handle {
    pub fn send(&self, command: Command) {
        let _ = self.tx.send(command);
    }
    pub fn queue(&self) -> Vec<PathBuf> {
        let (tx, rx) = mpsc::channel();
        self.send(Command::Queue(tx));
        rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default()
    }
}

pub fn spawn(volume: f64, report: impl Fn(Update) + Send + 'static) -> Handle {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("wallfy-audio".into())
        .spawn(move || {
            let mut engine = Engine {
                device: None,
                player: None,
                queue: Queue::default(),
                volume: volume.clamp(0.0, 1.0),
                duration: 0.0,
                loaded: 0,
                preload: None,
                preload_failed: None,
                queue_version: 0,
                last: Snapshot::default(),
                last_sent: Instant::now(),
                report: Box::new(report),
            };
            loop {
                match rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(command) => engine.handle(command),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
                // Apply every queued command before publishing.
                while let Ok(command) = rx.try_recv() {
                    engine.handle(command);
                }
                engine.tick();
                engine.publish();
            }
        })
        .expect("audio thread");
    Handle { tx }
}

struct Preload {
    path: PathBuf,
    duration: f64,
    cancel: Arc<AtomicBool>,
}

struct Engine {
    device: Option<MixerDeviceSink>,
    player: Option<Player>,
    queue: Queue,
    volume: f64,
    duration: f64,
    /// Sources appended to the current `Player` that have not finished.
    loaded: usize,
    preload: Option<Preload>,
    preload_failed: Option<PathBuf>,
    queue_version: u64,
    last: Snapshot,
    last_sent: Instant,
    report: Box<dyn Fn(Update) + Send>,
}

type AnySource = Box<dyn Source + Send>;

fn decode(path: &PathBuf) -> Result<(AnySource, f64), String> {
    let decoder: AnySource = if crate::opus::is_opus(path) {
        Box::new(crate::opus::OpusSource::open(path).map_err(|e| format!("{}: {e}", path.display()))?)
    } else {
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Box::new(Decoder::<BufReader<File>>::try_from(file).map_err(|e: DecoderError| format!("{}: {e}", path.display()))?)
    };
    let decoder: AnySource = Box::new(crate::spectrum::Tap::new(decoder));
    let duration = decoder
        .total_duration()
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    Ok((decoder, duration))
}

/// Perceptual volume curve: the slider feels linear to the ear.
fn gain(volume: f64) -> f32 {
    (volume * volume) as f32
}

impl Engine {
    fn device(&mut self) -> Result<&MixerDeviceSink, String> {
        if self.device.is_none() {
            let mut device = DeviceSinkBuilder::open_default_sink()
                .map_err(|e| format!("No se pudo abrir el dispositivo de audio: {e}"))?;
            device.log_on_drop(false);
            self.device = Some(device);
        }
        Ok(self.device.as_ref().unwrap())
    }

    fn changed_queue(&mut self) {
        self.queue_version += 1;
        // A preloaded track that is no longer next must never be heard.
        if let Some(preload) = &self.preload {
            if self.queue.natural_next().as_ref() != Some(&preload.path) {
                preload.cancel.store(true, Ordering::SeqCst);
                self.preload = None;
            }
        }
        self.preload_failed = None;
    }

    /// Start `path` from the beginning (or `offset`) on a fresh player.
    fn start(&mut self, path: PathBuf, offset: f64) {
        let mut candidate = Some(path);
        // Skip unreadable files instead of stopping, but never loop forever.
        for _ in 0..64 {
            let Some(path) = candidate.take() else { break };
            match self.load(&path, offset) {
                Ok(()) => {
                    (self.report)(Update::TrackStarted(path));
                    return;
                }
                Err(error) => {
                    (self.report)(Update::Error(error));
                    if self.player.is_none() && self.device.is_none() {
                        break; // No device: retrying other files won't help.
                    }
                    candidate = self.queue.skip();
                }
            }
        }
        self.player = None;
        self.loaded = 0;
    }

    fn load(&mut self, path: &PathBuf, offset: f64) -> Result<(), String> {
        let (mut decoder, duration) = decode(path)?;
        if offset > 0.0 {
            let _ = decoder.try_seek(Duration::from_secs_f64(offset));
        }
        let volume = gain(self.volume);
        let player = Player::connect_new(self.device()?.mixer());
        player.set_volume(volume);
        player.append(decoder);
        self.player = Some(player); // Dropping the old player stops it.
        self.loaded = 1;
        self.duration = duration;
        self.preload = None;
        self.preload_failed = None;
        Ok(())
    }

    fn position(&self) -> f64 {
        self.player
            .as_ref()
            .map(|p| p.get_pos().as_secs_f64())
            .unwrap_or(0.0)
    }

    fn seek(&mut self, seconds: f64) {
        let seconds = if self.duration > 0.0 {
            seconds.clamp(0.0, (self.duration - 0.05).max(0.0))
        } else {
            seconds.max(0.0)
        };
        let Some(player) = &self.player else {
            if let Some(path) = self.queue.current.clone() {
                self.start(path, seconds);
                self.pause();
            }
            return;
        };
        if let Err(error) = player.try_seek(Duration::from_secs_f64(seconds)) {
            // Some streams cannot seek in place; reopen at the position instead.
            if !matches!(error, SeekError::NotSupported { .. }) {
                (self.report)(Update::Error(error.to_string()));
            }
            let paused = player.is_paused();
            if let Some(path) = self.queue.current.clone() {
                self.start(path, seconds);
                if paused {
                    self.pause();
                }
            }
        }
        // A seek away from the end invalidates nothing; one past the preload
        // threshold is handled by `tick`.
    }

    fn pause(&mut self) {
        if let Some(player) = &self.player {
            player.pause();
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Play(path, pool) => {
                self.queue.start(path.clone(), pool);
                self.queue_version += 1;
                self.start(path, 0.0);
            }
            Command::Open(paths) => {
                if let Some(first) = self.queue.open(paths) {
                    self.queue_version += 1;
                    self.start(first, 0.0);
                }
            }
            Command::Toggle => match &self.player {
                Some(player) if player.is_paused() => player.play(),
                Some(player) => player.pause(),
                None => {
                    if let Some(path) = self.queue.current.clone() {
                        self.start(path, 0.0);
                    }
                }
            },
            Command::Resume => match &self.player {
                Some(player) => player.play(),
                None => {
                    if let Some(path) = self.queue.current.clone() {
                        self.start(path, 0.0);
                    }
                }
            },
            Command::Pause => self.pause(),
            Command::Stop => {
                self.player = None;
                self.loaded = 0;
                self.preload = None;
            }
            Command::Next => {
                self.queue_version += 1;
                match self.queue.skip() {
                    Some(path) => self.start(path, 0.0),
                    None => {
                        self.player = None;
                        self.loaded = 0;
                    }
                }
            }
            Command::Previous => {
                if self.position() > 3.0 {
                    self.seek(0.0);
                } else if let Some(path) = self.queue.previous() {
                    self.queue_version += 1;
                    self.start(path, 0.0);
                } else {
                    self.seek(0.0);
                }
            }
            Command::Seek(seconds) => self.seek(seconds),
            Command::SeekBy(delta) => self.seek(self.position() + delta),
            Command::Volume(volume) => {
                self.volume = volume.clamp(0.0, 1.0);
                if let Some(player) = &self.player {
                    player.set_volume(gain(self.volume));
                }
            }
            Command::Shuffle(pool) => {
                self.queue.toggle_shuffle(pool);
                self.changed_queue();
            }
            Command::SetShuffle(value, pool) => {
                if value != self.queue.shuffle {
                    self.queue.toggle_shuffle(pool);
                    self.changed_queue();
                }
            }
            Command::Repeat(mode) => {
                match mode {
                    Some(mode) => self.queue.repeat = mode,
                    None => self.queue.cycle_repeat(),
                }
                self.changed_queue();
            }
            Command::Enqueue(paths, next) => {
                let paths: Vec<_> = if next { paths.into_iter().rev().collect() } else { paths };
                for path in paths {
                    self.queue.enqueue(path, next);
                }
                self.changed_queue();
            }
            Command::Remove(index) => {
                self.queue.remove(index);
                self.changed_queue();
            }
            Command::Reorder(from, to) => {
                self.queue.reorder(from, to);
                self.changed_queue();
            }
            Command::PlayQueued(index) => {
                if let Some(path) = self.queue.take_queued(index) {
                    self.queue_version += 1;
                    self.start(path, 0.0);
                }
            }
            Command::Queue(reply) => {
                let _ = reply.send(self.queue.upcoming.iter().cloned().collect());
            }
        }
    }

    fn tick(&mut self) {
        let Some(player) = &self.player else { return };
        let remaining = player.len();
        if remaining < self.loaded {
            if remaining > 0 && self.preload.is_some() {
                // The preloaded track took over without a gap.
                let preload = self.preload.take().unwrap();
                self.queue.commit_natural();
                self.queue_version += 1;
                self.duration = preload.duration;
                self.loaded = remaining;
                (self.report)(Update::TrackStarted(preload.path));
            } else if remaining == 0 {
                // Ended without a usable preload (none, cancelled or failed).
                self.loaded = 0;
                match self.queue.commit_natural() {
                    Some(path) => {
                        self.queue_version += 1;
                        self.start(path, 0.0);
                    }
                    None => {
                        self.player = None;
                        self.queue_version += 1;
                    }
                }
                return;
            } else {
                // A cancelled preload is finishing; wait for it to end.
                self.loaded = remaining;
            }
        }
        let should_preload = self.loaded == 1
            && self.preload.is_none()
            && self.duration > 0.0
            && self.position() >= self.duration - PRELOAD_SECONDS;
        if should_preload {
            let Some(next) = self.queue.natural_next() else { return };
            if self.preload_failed.as_ref() == Some(&next) {
                return;
            }
            match decode(&next) {
                Ok((decoder, duration)) => {
                    let cancel = Arc::new(AtomicBool::new(false));
                    self.player.as_ref().unwrap().append(Cancellable {
                        inner: decoder,
                        cancel: cancel.clone(),
                    });
                    self.loaded = 2;
                    self.preload = Some(Preload { path: next, duration, cancel });
                }
                // Let the natural end skip it with an error message.
                Err(_) => self.preload_failed = Some(next),
            }
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            current: self.queue.current.as_deref().map(crate::library::key),
            playing: self.player.is_some(),
            paused: self.player.as_ref().is_some_and(|p| p.is_paused()),
            position: self.position(),
            duration: self.duration,
            volume: self.volume,
            shuffle: self.queue.shuffle,
            repeat: self.queue.repeat,
            can_next: self.queue.can_next(),
            queue_version: self.queue_version,
        }
    }

    fn publish(&mut self) {
        let snapshot = self.snapshot();
        let moving = snapshot.playing && !snapshot.paused;
        if !snapshot.same_state(&self.last)
            || (moving && self.last_sent.elapsed() >= Duration::from_millis(500))
        {
            self.last = snapshot.clone();
            self.last_sent = Instant::now();
            (self.report)(Update::State(snapshot));
        }
    }
}

/// A source that ends immediately once cancelled. Used for preloaded tracks that
/// the user replaced before they started.
struct Cancellable<S> {
    inner: S,
    cancel: Arc<AtomicBool>,
}

impl<S: Source> Iterator for Cancellable<S> {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<Self::Item> {
        if self.cancel.load(Ordering::Relaxed) {
            None
        } else {
            self.inner.next()
        }
    }
}

impl<S: Source> Source for Cancellable<S> {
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
        self.inner.try_seek(pos)
    }
}
