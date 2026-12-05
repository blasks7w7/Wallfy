//! Editable layout and library preferences. JSON is intentionally human-readable.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Placement {
    pub fn sanitize(&mut self) {
        for value in [&mut self.x, &mut self.y, &mut self.w, &mut self.h] {
            if !value.is_finite() {
                *value = 0.0;
            }
        }
        self.w = self.w.clamp(0.06, 1.0);
        self.h = self.h.clamp(0.2, 1.0);
        self.x = self.x.clamp(0.0, 1.0 - self.w);
        self.y = self.y.clamp(0.0, 1.0 - self.h);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutMode {
    #[default]
    Ordered,
    Free,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgressStyle {
    Bars,
    #[default]
    Line,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    Es,
    En,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameStyle {
    #[default]
    Simple,
    Aero,
    Media,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decoration {
    pub id: String,
    pub section: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    /// Relative position inside its section; None follows the responsive default.
    pub position: Option<[f32; 2]>,
    pub size: Option<[f32; 2]>,
    pub image: Option<PathBuf>,
    pub label: Option<String>,
    pub subtitle: Option<String>,
    pub text_size: Option<f32>,
    pub frame_image: Option<PathBuf>,
    pub frame: Option<bool>,
    pub border_width: Option<f32>,
    pub border_color: Option<[u8; 3]>,
    pub radius: Option<f32>,
    pub frame_style: Option<FrameStyle>,
    /// Normalized source slices: left, top, right, bottom. Only borders are painted.
    pub frame_insets: Option<[f32; 4]>,
    pub sync_bpm: Option<bool>,
    pub beats_per_loop: Option<f32>,
    pub frame_thickness: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub folder: Option<PathBuf>,
    pub sections: BTreeMap<String, Placement>,
    pub elements: BTreeMap<String, Element>,
    pub playlists: Vec<Playlist>,
    pub accent: [u8; 3],
    pub frames: bool,
    pub frame_color: [u8; 3],
    pub frame_width: f32,
    pub frame_image: Option<PathBuf>,
    pub dock: crate::layout::Dock,
    pub layout_mode: LayoutMode,
    pub ordered: BTreeMap<String, Vec<String>>,
    pub decorations: Vec<Decoration>,
    pub language: Language,
    pub background: [u8; 3],
    pub panel: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    pub theme: String,
    pub progress: ProgressStyle,
    pub frame_style: FrameStyle,
    pub frame_insets: [f32; 4],
    pub frame_thickness: f32,
    pub sync_bpm: bool,
    pub beats_per_loop: f32,
    pub bpm_overrides: BTreeMap<String, f64>,
    pub artist_profiles: BTreeMap<String, crate::artist_profiles::Profile>,
    pub artist_names: BTreeMap<String, String>,
    pub artist_credits: BTreeMap<String, Vec<String>>,
    pub liked: Vec<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub volume: f64,
    pub online_lyrics: bool,
    pub fonts: Vec<PathBuf>,
    pub sort: u8,
    pub ui_scale: u16,
    pub romaji: bool,
    pub lyric_routes: BTreeMap<String, u64>,
    pub hidden: std::collections::BTreeSet<String>,
    pub labels: BTreeMap<String, String>,
    pub profiles: BTreeMap<String, serde_json::Value>,
    pub card_width: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 2,
            folder: None,
            sections: BTreeMap::new(),
            elements: BTreeMap::new(),
            playlists: Vec::new(),
            accent: [184, 163, 246],
            frames: true,
            frame_color: [111, 93, 153],
            frame_width: 1.5,
            frame_image: None,
            dock: crate::layout::Dock::default(),
            layout_mode: LayoutMode::Ordered,
            ordered: BTreeMap::new(),
            decorations: Vec::new(),
            language: Language::Es,
            background: [14, 14, 18],
            panel: [22, 22, 28],
            text: [239, 236, 245],
            muted: [141, 137, 155],
            theme: "Obsidian".into(),
            progress: ProgressStyle::Line,
            frame_style: FrameStyle::Simple,
            frame_insets: [0.12, 0.20, 0.12, 0.12],
            frame_thickness: 8.0,
            sync_bpm: true,
            beats_per_loop: 4.0,
            bpm_overrides: BTreeMap::new(),
            artist_profiles: BTreeMap::new(),
            artist_names: BTreeMap::new(),
            artist_credits: BTreeMap::new(),
            liked: Vec::new(),
            recent: Vec::new(),
            volume: 0.8,
            online_lyrics: true,
            fonts: Vec::new(),
            sort: 0,
            ui_scale: 100,
            romaji: false,
            lyric_routes: BTreeMap::new(),
            hidden: Default::default(),
            labels: BTreeMap::new(),
            profiles: BTreeMap::new(),
            card_width: 150.0,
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
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "No hay directorio de configuración",
            )
        })
}

impl Config {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let mut file = dir.join("interfaz.json");
        // The first Wallfy launch imports the previous app without modifying its files.
        let old_dir = dir.parent().unwrap_or(dir).join("reproductor");
        if !file.exists() && dir.file_name().is_some_and(|n| n == "wallfy") {
            file = old_dir.join("interfaz.json");
        }
        if file.exists() {
            let mut config: Self = serde_json::from_slice(&fs::read(file)?)?;
            for placement in config.sections.values_mut() {
                placement.sanitize();
            }
            config.frame_width = config.frame_width.clamp(0.0, 12.0);
            config.card_width = config.card_width.clamp(96.0, 360.0);
            config.frame_thickness = config.frame_thickness.clamp(2.0, 24.0);
            config.volume = config.volume.clamp(0.0, 1.0);
            config.beats_per_loop = config.beats_per_loop.clamp(0.25, 32.0);
            if !config.dock.valid() {
                config.dock = crate::layout::Dock::default();
            }
            for required in ["navigation", "library", "player"] {
                if !config.dock.panes().iter().any(|p| p == required)
                    && !config.sections.contains_key(required)
                {
                    config.dock = crate::layout::Dock::default();
                    break;
                }
            }
            for element in config.elements.values_mut() {
                if let Some(pos) = &mut element.position {
                    pos[0] = pos[0].clamp(0.0, 1.0);
                    pos[1] = pos[1].clamp(0.0, 1.0);
                }
                if let Some(size) = &mut element.size {
                    size[0] = size[0].clamp(20.0, 1200.0);
                    size[1] = size[1].clamp(20.0, 1200.0);
                }
            }
            return Ok(config);
        }
        // Import the original player's folder without discarding non-UTF-8 paths.
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let mut config = Self::default();
            if let Ok(bytes) = fs::read(dir.join("carpeta")).or_else(|error| {
                if dir.file_name().is_some_and(|n| n == "wallfy") {
                    fs::read(old_dir.join("carpeta"))
                } else {
                    Err(error)
                }
            }) {
                config.folder = Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)));
            }
            Ok(config)
        }
        #[cfg(windows)]
        Ok(Self::default())
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join("interfaz.json.tmp");
        // Write, flush, then rename: an interrupted write cannot truncate the saved design.
        let bytes = serde_json::to_vec_pretty(self)?;
        use io::Write;
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(tmp, dir.join("interfaz.json"))
    }
}
