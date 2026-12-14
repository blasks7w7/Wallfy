//! Preferences. Wallfy 2 keeps its own file and imports Wallfy 1's on first launch
//! without modifying it.
use crate::queue::Repeat;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

const FILE: &str = "wallfy2.json";
const V1_FILE: &str = "interfaz.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<PathBuf>,
    pub cover: Option<PathBuf>,
}

/// User changes to how a track, album or artist is shown. Files are never modified.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Override {
    pub title: Option<String>,
    pub cover: Option<PathBuf>,
    pub artists: Option<Vec<String>>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<String>,
    pub number: Option<u32>,
}

pub const LYRIC_SOURCES: [&str; 4] = ["local", "lrcred", "lrclib", "netease"];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub folder: Option<PathBuf>,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub language: String,
    pub theme: String,
    pub color_scheme: String,
    pub sort: u8,
    pub liked: Vec<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub playlists: Vec<Playlist>,
    pub artist_names: BTreeMap<String, String>,
    /// Track key → corrected artist credits.
    pub artist_credits: BTreeMap<String, Vec<String>>,
    pub online_lyrics: bool,
    pub lyric_routes: BTreeMap<String, u64>,
    /// Lyric providers in priority order; missing ones are disabled.
    pub lyric_sources: Vec<String>,
    /// Download artist portraits and missing album covers.
    pub online_art: bool,
    /// Keys: `track:<id>`, `album:<album>\u{0}<artist>`, `artist:<name>`.
    pub overrides: BTreeMap<String, Override>,
    /// Layout, custom icons and texts. Owned by the interface (see `src/design.ts`).
    pub design: serde_json::Value,
    /// Themes whose theme.js the user accepted, with the hash of the accepted file.
    pub trusted_scripts: BTreeMap<String, String>,
    /// Interface preferences (lyrics display, visualizer, panels). Owned by the interface.
    pub ui: serde_json::Value,
    /// Track key → manual BPM.
    pub bpm_overrides: BTreeMap<String, f64>,
    pub equalizer: crate::dsp::Equalizer,
    pub mix: crate::player::Mix,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 3,
            folder: None,
            volume: 0.8,
            shuffle: false,
            repeat: Repeat::Off,
            language: "en".into(),
            theme: "Wallfy".into(),
            color_scheme: String::new(),
            sort: 0,
            liked: vec![],
            recent: vec![],
            playlists: vec![],
            artist_names: BTreeMap::new(),
            artist_credits: BTreeMap::new(),
            online_lyrics: true,
            lyric_routes: BTreeMap::new(),
            lyric_sources: LYRIC_SOURCES.iter().map(|s| s.to_string()).collect(),
            online_art: true,
            overrides: BTreeMap::new(),
            design: serde_json::Value::Object(Default::default()),
            trusted_scripts: BTreeMap::new(),
            ui: serde_json::Value::Object(Default::default()),
            bpm_overrides: BTreeMap::new(),
            equalizer: Default::default(),
            mix: Default::default(),
        }
    }
}

#[cfg(windows)]
pub fn directory() -> io::Result<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("Wallfy"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No se encontró AppData"))
}

#[cfg(unix)]
pub fn directory() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(path.join("wallfy"));
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".config/wallfy"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No hay directorio de configuración"))
}

/// Fields shared with Wallfy 1's `interfaz.json`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct V1 {
    folder: Option<PathBuf>,
    volume: Option<f64>,
    language: Option<String>,
    sort: Option<u8>,
    liked: Vec<PathBuf>,
    recent: Vec<PathBuf>,
    playlists: Vec<Playlist>,
    artist_names: BTreeMap<String, String>,
    artist_credits: BTreeMap<String, Vec<String>>,
    online_lyrics: Option<bool>,
    lyric_routes: BTreeMap<String, u64>,
    bpm_overrides: BTreeMap<String, f64>,
}

impl Config {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let file = dir.join(FILE);
        if file.exists() {
            let mut config: Self = serde_json::from_slice(&fs::read(file)?)?;
            config.volume = config.volume.clamp(0.0, 1.0);
            return Ok(config);
        }
        let mut config = Self::default();
        if let Ok(bytes) = fs::read(dir.join(V1_FILE)) {
            let old: V1 = serde_json::from_slice(&bytes).unwrap_or_default();
            config.folder = old.folder;
            config.volume = old.volume.unwrap_or(config.volume).clamp(0.0, 1.0);
            // Wallfy 1 always saved Spanish as its default; Wallfy 2 starts in English.
            let _ = old.language;
            config.sort = old.sort.unwrap_or(0) % 4;
            config.liked = old.liked;
            config.recent = old.recent;
            config.playlists = old.playlists;
            config.artist_names = old.artist_names;
            config.artist_credits = old.artist_credits;
            config.online_lyrics = old.online_lyrics.unwrap_or(true);
            config.lyric_routes = old.lyric_routes;
            config.bpm_overrides = old.bpm_overrides;
        }
        Ok(config)
    }

    /// Write, flush, then rename: an interrupted save cannot truncate the file.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        use io::Write;
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.sync_all()?;
        fs::rename(tmp, dir.join(FILE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_wallfy_1_without_touching_it() {
        let dir = std::env::temp_dir().join(format!("wallfy2-config-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let v1 = r#"{"folder":"/música","volume":0.5,"language":"En","liked":["/música/a.flac"],
            "playlists":[{"name":"Mix","tracks":["/música/b.mp3"]}],"dock":{"Pane":"library"}}"#;
        fs::write(dir.join(V1_FILE), v1).unwrap();
        let config = Config::load(&dir).unwrap();
        assert_eq!(config.folder.as_deref(), Some(Path::new("/música")));
        assert_eq!(config.language, "en", "English is the default");
        assert_eq!(config.playlists[0].tracks.len(), 1);
        config.save(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join(V1_FILE)).unwrap(), v1);
        assert!(Config::load(&dir).unwrap().liked.len() == 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
