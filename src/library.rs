//! Scanning runs off the UI thread. Metadata is cached by path, size and modification time.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    time::UNIX_EPOCH,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub cover: Option<PathBuf>,
    #[serde(default)]
    pub has_embedded_cover: Option<bool>,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub album_artist: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub number: u32,
    #[serde(default)]
    pub bpm: Option<f64>,
}

pub fn key(path: &Path) -> String {
    // Stable, lossless IDs, even for Unix filenames that are not UTF-8.
    path.as_os_str()
        .as_encoded_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn audio_file(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        ["flac", "mp3", "m4a", "opus"]
            .iter()
            .any(|ext| s.eq_ignore_ascii_case(ext))
    })
}

pub fn collect(folder: &Path) -> io::Result<(Vec<PathBuf>, Vec<String>)> {
    let mut pending = vec![folder.to_path_buf()];
    let mut songs = Vec::new();
    let mut warnings = Vec::new();
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if dir == folder => return Err(error),
            Err(error) => {
                warnings.push(format!("{}: {error}", dir.display()));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    warnings.push(e.to_string());
                    continue;
                }
            };
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => pending.push(entry.path()),
                Ok(kind) if kind.is_file() && audio_file(&entry.path()) => songs.push(entry.path()),
                Err(e) => warnings.push(e.to_string()),
                _ => {} // Do not follow symlinks: avoid cycles and escaping the selected library.
            }
        }
    }
    songs.sort();
    Ok((songs, warnings))
}

pub fn read_track(path: &Path) -> Track {
    let output = crate::platform::command("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:format_tags=title,artist,artists,album,album_artist,albumartist,date,track,bpm,TBPM:stream=codec_type:stream_tags=title,artist,artists,album,album_artist,albumartist,date,track,bpm,TBPM",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let data = output
        .ok()
        .and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok())
        .unwrap_or_default();
    let tag = |name: &str| -> Option<String> {
        let read = |tags: &serde_json::Value| -> Option<String> {
            tags.as_object()?
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))?
                .1
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
        };
        read(&data["format"]["tags"]).or_else(|| {
            data["streams"]
                .as_array()?
                .iter()
                .find_map(|stream| read(&stream["tags"]))
        })
    };
    let title = tag("title").unwrap_or_else(|| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    });
    let cover = path.parent().and_then(|dir| {
        [
            "cover.jpg",
            "cover.png",
            "folder.jpg",
            "folder.png",
            "front.jpg",
        ]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_file())
    });
    let artist = tag("artist").unwrap_or_else(|| "Artista desconocido".into());
    let artists = split_artists(&tag("artists").unwrap_or_else(|| artist.clone()));
    let album_artist = tag("album_artist")
        .or_else(|| tag("albumartist"))
        .unwrap_or_else(|| artists.first().cloned().unwrap_or_else(|| artist.clone()));
    Track {
        artists,
        album_artist,
        year: tag("date").unwrap_or_default().chars().take(4).collect(),
        number: tag("track")
            .and_then(|s| s.split('/').next()?.parse().ok())
            .unwrap_or(0),
        bpm: tag("bpm")
            .or_else(|| tag("TBPM"))
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite() && (20.0..=400.0).contains(v)),
        path: path.to_path_buf(),
        title,
        artist,
        album: tag("album").unwrap_or_else(|| "Sin álbum".into()),
        duration: data["format"]["duration"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0),
        cover,
        has_embedded_cover: data["format"].is_object().then(|| {
            data["streams"]
                .as_array()
                .is_some_and(|streams| streams.iter().any(|stream| stream["codec_type"] == "video"))
        }),
    }
}

#[derive(Serialize, Deserialize)]
struct CachedTrack {
    modified: u64,
    size: u64,
    track: Track,
}

pub enum ScanEvent {
    Progress(usize, usize),
    Complete(Vec<Track>, Vec<String>),
    Failed(String),
}

pub struct Scan {
    pub receiver: Receiver<ScanEvent>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Scan {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn scan(folder: PathBuf, cache_dir: PathBuf, repaint: impl Fn() + Send + 'static) -> Scan {
    let (sender, receiver) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancelled = cancel.clone();
    std::thread::spawn(move || {
        let (paths, warnings) = match collect(&folder) {
            Ok(result) => result,
            Err(error) => {
                let _ = sender.send(ScanEvent::Failed(error.to_string()));
                repaint();
                return;
            }
        };
        let cache_file = cache_dir.join("biblioteca-v2.json");
        let old: BTreeMap<String, CachedTrack> = fs::read(&cache_file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut new = BTreeMap::new();
        let mut tracks = Vec::new();
        let total = paths.len();
        let mut last_progress = std::time::Instant::now();
        for (index, path) in paths.into_iter().enumerate() {
            if cancelled.load(Ordering::Relaxed) {
                return;
            }
            let metadata = fs::metadata(&path).ok();
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = metadata
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            let id = key(&path);
            let track = match old
                .get(&id)
                .filter(|c| c.modified == modified && c.size == size)
            {
                Some(cached) => cached.track.clone(),
                None => read_track(&path),
            };
            new.insert(
                id,
                CachedTrack {
                    modified,
                    size,
                    track: track.clone(),
                },
            );
            tracks.push(track);
            if last_progress.elapsed() >= std::time::Duration::from_millis(80) {
                let _ = sender.send(ScanEvent::Progress(index + 1, total));
                repaint();
                last_progress = std::time::Instant::now();
            }
        }
        if cancelled.load(Ordering::Relaxed) {
            return;
        }
        tracks.sort_by_key(|t| t.title.to_lowercase());
        // Cache failures do not make an otherwise readable music library unavailable.
        if let Ok(bytes) = serde_json::to_vec(&new) {
            let _ = fs::create_dir_all(&cache_dir);
            let _ = fs::write(cache_file, bytes);
        }
        let _ = sender.send(ScanEvent::Complete(tracks, warnings));
        repaint();
    });
    Scan { receiver, cancel }
}

pub fn lyrics(path: &Path) -> Option<String> {
    ["lrc", "txt"]
        .into_iter()
        .find_map(|ext| fs::read_to_string(path.with_extension(ext)).ok())
}

/// Prefer the explicit ARTISTS tag. Ambiguous names can be corrected in Wallfy without editing files.
pub fn split_artists(value: &str) -> Vec<String> {
    if let Ok(list) = serde_json::from_str::<Vec<String>>(value) {
        return dedup_artists(list);
    }
    static SEPARATORS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)\s*(?:;|\x00|\\|\n| feat\.? | featuring | ft\.? | & | / | × )\s*")
            .unwrap()
    });
    let mut parts: Vec<String> = SEPARATORS.split(value).map(str::to_string).collect();
    if parts.len() == 1 && value.matches(", ").count() >= 2 {
        parts = value.split(", ").map(str::to_string).collect();
    }
    dedup_artists(parts)
}
fn dedup_artists(values: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();
    for value in values {
        let name = value.trim();
        if !name.is_empty() && !result.iter().any(|v: &String| v.eq_ignore_ascii_case(name)) {
            result.push(name.into());
        }
    }
    result
}
