//! MPRIS exposes Wallfy to media keys and desktop shells (including Caelestia).
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub enum Command {
    PlayPause,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    Seek(f64),
    Position(String, f64),
    Volume(f64),
    Shuffle(bool),
    Repeat(String),
    Open(PathBuf),
    OpenFiles(Vec<PathBuf>),
    Raise,
    Quit,
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub playing: bool,
    pub paused: bool,
    pub position: f64,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub duration: f64,
    pub path: Option<PathBuf>,
    pub cover: Option<PathBuf>,
    pub can_next: bool,
}
impl Snapshot {
    pub fn id(&self) -> String {
        let mut hash = 0u64;
        for b in self
            .path
            .as_ref()
            .map(|p| crate::library::key(p))
            .unwrap_or_default()
            .bytes()
        {
            hash = hash.wrapping_mul(31).wrapping_add(b as u64);
        }
        format!("/org/mpris/MediaPlayer2/track/t{hash:x}")
    }
}

#[cfg(unix)]
mod mpris {
    use super::*;
    use std::{
        collections::HashMap,
        sync::{mpsc, Arc, Mutex},
    };
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
    const PATH: &str = "/org/mpris/MediaPlayer2";
    impl Snapshot {
        fn status(&self) -> &str {
            if !self.playing {
                "Stopped"
            } else if self.paused {
                "Paused"
            } else {
                "Playing"
            }
        }
        fn metadata(&self) -> HashMap<String, OwnedValue> {
            let mut map = HashMap::new();
            let object = OwnedObjectPath::try_from(self.id()).unwrap();
            map.insert(
                "mpris:trackid".into(),
                Value::from(object).try_to_owned().unwrap(),
            );
            map.insert(
                "mpris:length".into(),
                OwnedValue::from((self.duration * 1_000_000.0) as i64),
            );
            for (key, value) in [
                ("xesam:title", self.title.clone()),
                ("xesam:album", self.album.clone()),
            ] {
                map.insert(key.into(), Value::from(value).try_to_owned().unwrap());
            }
            map.insert(
                "xesam:artist".into(),
                Value::from(self.artists.clone()).try_to_owned().unwrap(),
            );
            for (key, path) in [("xesam:url", &self.path), ("mpris:artUrl", &self.cover)] {
                if let Some(path) = path {
                    if let Ok(url) = url::Url::from_file_path(path) {
                        map.insert(
                            key.into(),
                            Value::from(url.to_string()).try_to_owned().unwrap(),
                        );
                    }
                }
            }
            map
        }
    }
    #[derive(Clone)]
    struct Service {
        state: Arc<Mutex<Snapshot>>,
        tx: mpsc::Sender<Command>,
        ctx: eframe::egui::Context,
    }
    impl Service {
        fn send(&self, cmd: Command) {
            let _ = self.tx.send(cmd);
            self.ctx.request_repaint();
        }
    }
    struct Root(Service);
    #[zbus::interface(name = "org.mpris.MediaPlayer2")]
    impl Root {
        fn raise(&self) {
            self.0.send(Command::Raise);
        }
        fn quit(&self) {
            self.0.send(Command::Quit);
        }
        #[zbus(property)]
        fn can_quit(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_raise(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn has_track_list(&self) -> bool {
            false
        }
        #[zbus(property)]
        fn identity(&self) -> &str {
            "Wallfy"
        }
        #[zbus(property)]
        fn desktop_entry(&self) -> &str {
            "wallfy"
        }
        #[zbus(property)]
        fn supported_uri_schemes(&self) -> Vec<&str> {
            vec!["file"]
        }
        #[zbus(property)]
        fn supported_mime_types(&self) -> Vec<&str> {
            vec![
                "audio/flac",
                "audio/mpeg",
                "audio/mp4",
                "audio/ogg",
                "audio/opus",
            ]
        }
    }
    #[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
    impl Service {
        #[zbus(signal)]
        async fn seeked(
            emitter: &zbus::object_server::SignalEmitter<'_>,
            position: i64,
        ) -> zbus::Result<()>;
        fn play_pause(&self) {
            self.send(Command::PlayPause);
        }
        fn play(&self) {
            self.send(Command::Play);
        }
        fn pause(&self) {
            self.send(Command::Pause);
        }
        fn stop(&self) {
            self.send(Command::Stop);
        }
        fn next(&self) {
            self.send(Command::Next);
        }
        fn previous(&self) {
            self.send(Command::Previous);
        }
        fn seek(&self, offset: i64) {
            self.send(Command::Seek(offset as f64 / 1_000_000.0));
        }
        fn set_position(&self, track_id: OwnedObjectPath, position: i64) {
            self.send(Command::Position(
                track_id.to_string(),
                position as f64 / 1_000_000.0,
            ));
        }
        fn open_uri(&self, uri: &str) -> zbus::fdo::Result<()> {
            let path = url::Url::parse(uri)
                .ok()
                .and_then(|u| u.to_file_path().ok())
                .ok_or_else(|| {
                    zbus::fdo::Error::InvalidArgs("Only local files are supported".into())
                })?;
            self.send(Command::Open(path));
            Ok(())
        }
        #[zbus(property)]
        fn playback_status(&self) -> String {
            self.state.lock().unwrap().status().into()
        }
        #[zbus(property)]
        fn loop_status(&self) -> String {
            let s = self.state.lock().unwrap();
            if s.repeat.is_empty() {
                "None".into()
            } else {
                s.repeat.clone()
            }
        }
        #[zbus(property)]
        fn set_loop_status(&self, value: &str) -> zbus::fdo::Result<()> {
            if !["None", "Track", "Playlist"].contains(&value) {
                return Err(zbus::fdo::Error::InvalidArgs("Unknown repeat mode".into()));
            }
            self.send(Command::Repeat(value.into()));
            Ok(())
        }
        #[zbus(property)]
        fn rate(&self) -> f64 {
            1.0
        }
        #[zbus(property)]
        fn set_rate(&self, value: f64) -> zbus::fdo::Result<()> {
            if value != 1.0 {
                return Err(zbus::fdo::Error::NotSupported(
                    "Only normal speed is supported".into(),
                ));
            }
            Ok(())
        }
        #[zbus(property)]
        fn shuffle(&self) -> bool {
            self.state.lock().unwrap().shuffle
        }
        #[zbus(property)]
        fn set_shuffle(&self, value: bool) {
            self.send(Command::Shuffle(value));
        }
        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, OwnedValue> {
            self.state.lock().unwrap().metadata()
        }
        #[zbus(property)]
        fn volume(&self) -> f64 {
            self.state.lock().unwrap().volume
        }
        #[zbus(property)]
        fn set_volume(&self, value: f64) {
            if value.is_finite() {
                self.send(Command::Volume(value.clamp(0.0, 1.0)));
            }
        }
        #[zbus(property(emits_changed_signal = "false"))]
        fn position(&self) -> i64 {
            (self.state.lock().unwrap().position * 1_000_000.0) as i64
        }
        #[zbus(property)]
        fn minimum_rate(&self) -> f64 {
            1.0
        }
        #[zbus(property)]
        fn maximum_rate(&self) -> f64 {
            1.0
        }
        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            self.state.lock().unwrap().can_next
        }
        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            self.state.lock().unwrap().path.is_some()
        }
        #[zbus(property)]
        fn can_play(&self) -> bool {
            self.state.lock().unwrap().path.is_some()
        }
        #[zbus(property)]
        fn can_pause(&self) -> bool {
            self.state.lock().unwrap().playing
        }
        #[zbus(property)]
        fn can_seek(&self) -> bool {
            self.state.lock().unwrap().path.is_some()
        }
        #[zbus(property)]
        fn can_control(&self) -> bool {
            true
        }
    }
    struct Library(Service);
    #[zbus::interface(name = "org.wallfy.Library")]
    impl Library {
        fn open_files(&self, uris: Vec<String>) {
            let paths = uris
                .iter()
                .filter_map(|uri| url::Url::parse(uri).ok()?.to_file_path().ok())
                .collect();
            self.0.send(Command::OpenFiles(paths));
        }
    }
    pub struct Bridge {
        connection: zbus::blocking::Connection,
        state: Arc<Mutex<Snapshot>>,
        pub receiver: mpsc::Receiver<Command>,
    }
    impl Bridge {
        pub fn start(ctx: eframe::egui::Context) -> Result<Self, zbus::Error> {
            let (tx, receiver) = mpsc::channel();
            let state = Arc::new(Mutex::new(Snapshot::default()));
            let service = Service {
                state: state.clone(),
                tx,
                ctx,
            };
            let connection = zbus::blocking::connection::Builder::session()?
                .name("org.mpris.MediaPlayer2.wallfy")?
                .serve_at(PATH, Root(service.clone()))?
                .serve_at(PATH, Library(service.clone()))?
                .serve_at(PATH, service)?
                .build()?;
            Ok(Self {
                connection,
                state,
                receiver,
            })
        }
        pub fn publish(&self, snapshot: Snapshot) {
            let mut old = self.state.lock().unwrap();
            let changed = old.path != snapshot.path
                || old.status() != snapshot.status()
                || old.volume != snapshot.volume
                || old.shuffle != snapshot.shuffle
                || old.repeat != snapshot.repeat
                || old.cover != snapshot.cover
                || old.artists != snapshot.artists
                || old.title != snapshot.title
                || old.can_next != snapshot.can_next;
            *old = snapshot;
            if !changed {
                return;
            }
            let mut properties: HashMap<String, OwnedValue> = HashMap::new();
            properties.insert(
                "PlaybackStatus".into(),
                Value::from(old.status().to_string())
                    .try_to_owned()
                    .unwrap(),
            );
            properties.insert(
                "Metadata".into(),
                Value::from(old.metadata()).try_to_owned().unwrap(),
            );
            properties.insert("Volume".into(), OwnedValue::from(old.volume));
            properties.insert("Shuffle".into(), OwnedValue::from(old.shuffle));
            properties.insert(
                "LoopStatus".into(),
                Value::from(
                    if old.repeat.is_empty() {
                        "None"
                    } else {
                        &old.repeat
                    }
                    .to_string(),
                )
                .try_to_owned()
                .unwrap(),
            );
            properties.insert("CanGoNext".into(), OwnedValue::from(old.can_next));
            properties.insert("CanGoPrevious".into(), OwnedValue::from(old.path.is_some()));
            properties.insert("CanPlay".into(), OwnedValue::from(old.path.is_some()));
            properties.insert("CanPause".into(), OwnedValue::from(old.playing));
            properties.insert("CanSeek".into(), OwnedValue::from(old.path.is_some()));
            drop(old);
            let _ = self.connection.emit_signal(
                None::<&str>,
                PATH,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(
                    "org.mpris.MediaPlayer2.Player",
                    properties,
                    Vec::<String>::new(),
                ),
            );
        }
        pub fn seeked(&self, position: f64) {
            let _ = self.connection.emit_signal(
                None::<&str>,
                PATH,
                "org.mpris.MediaPlayer2.Player",
                "Seeked",
                &((position * 1_000_000.0) as i64,),
            );
        }
    }

    /// Reuse the running player for launcher/file-manager activation.
    pub fn forward(paths: &[PathBuf]) -> bool {
        let Ok(connection) = zbus::blocking::Connection::session() else {
            return false;
        };
        let Ok(root) = zbus::blocking::Proxy::new(
            &connection,
            "org.mpris.MediaPlayer2.wallfy",
            PATH,
            "org.mpris.MediaPlayer2",
        ) else {
            return false;
        };
        if root.call::<_, _, ()>("Raise", &()).is_err() {
            return false;
        }
        if paths.is_empty() {
            return true;
        }
        let uris: Vec<String> = paths
            .iter()
            .filter_map(|path| url::Url::from_file_path(path).ok().map(|u| u.to_string()))
            .collect();
        zbus::blocking::Proxy::new(
            &connection,
            "org.mpris.MediaPlayer2.wallfy",
            PATH,
            "org.wallfy.Library",
        )
        .and_then(|proxy| proxy.call::<_, _, ()>("OpenFiles", &(uris,)))
        .is_ok()
    }
}

#[cfg(unix)]
pub use mpris::{forward, Bridge};

#[cfg(windows)]
pub struct Bridge {
    pub receiver: std::sync::mpsc::Receiver<Command>,
}

#[cfg(windows)]
impl Bridge {
    pub fn publish(&self, _: Snapshot) {}
    pub fn seeked(&self, _: f64) {}
}

#[cfg(windows)]
pub fn forward(_: &[PathBuf]) -> bool {
    false
}
