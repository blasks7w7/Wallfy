//! Library scanning. Tags are read in-process with lofty (no ffprobe processes);
//! metadata is cached by path, size and modification time.
use lofty::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant, UNIX_EPOCH},
};

pub const UNKNOWN_ARTIST: &str = "Artista desconocido";
pub const UNKNOWN_ALBUM: &str = "Sin álbum";
const EXTENSIONS: [&str; 7] = ["flac", "mp3", "m4a", "opus", "ogg", "wav", "aac"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    /// Lossless hex key of the path; stable ID shared with Wallfy 1.
    pub id: String,
    #[serde(skip)]
    pub path: PathBuf,
    pub file: String,
    pub title: String,
    pub artist: String,
    pub artists: Vec<String>,
    pub album: String,
    pub album_artist: String,
    pub year: String,
    pub number: u32,
    pub disc: u32,
    pub duration: f64,
    pub bpm: Option<f64>,
    pub cover: bool,
    #[serde(default)]
    pub isrc: Option<String>,
    /// Original tag values when the user edited this track in Wallfy (never cached).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<Box<Original>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Original {
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub album_artist: String,
    pub year: String,
    pub number: u32,
}

/// The track as the user sees it: corrected credits and edited details applied.
pub fn effective(track: &Track, config: &crate::config::Config) -> Track {
    let mut out = track.clone();
    let credits = config.artist_credits.get(&track.id);
    let edit = config.overrides.get(&format!("track:{}", track.id));
    if credits.is_none() && edit.is_none_or(|o| o.title.is_none() && o.artists.is_none() && o.album.is_none() && o.album_artist.is_none() && o.year.is_none() && o.number.is_none()) {
        return out;
    }
    out.original = Some(Box::new(Original {
        title: track.title.clone(),
        artists: track.artists.clone(),
        album: track.album.clone(),
        album_artist: track.album_artist.clone(),
        year: track.year.clone(),
        number: track.number,
    }));
    if let Some(credits) = credits {
        out.artists = credits.clone();
    }
    if let Some(edit) = edit {
        if let Some(v) = &edit.title { out.title = v.clone(); }
        if let Some(v) = &edit.artists { out.artists = v.clone(); }
        if let Some(v) = &edit.album { out.album = v.clone(); }
        if let Some(v) = &edit.album_artist { out.album_artist = v.clone(); }
        if let Some(v) = &edit.year { out.year = v.clone(); }
        if let Some(v) = edit.number { out.number = v; }
    }
    if out.artists.is_empty() {
        out.artists = vec![UNKNOWN_ARTIST.into()];
    }
    out.artist = out.artists.join(", ");
    out
}

/// Cache entry. `path` is stored as bytes so non-UTF-8 names survive.
#[derive(Serialize, Deserialize)]
struct Cached {
    modified: u64,
    size: u64,
    track: Track,
}

pub fn key(path: &Path) -> String {
    path.as_os_str()
        .as_encoded_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn path_from_key(key: &str) -> Option<PathBuf> {
    if !key.len().is_multiple_of(2) {
        return None;
    }
    let bytes = (0..key.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(key.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    // SAFETY: keys are produced by `key` from `as_encoded_bytes` on this platform.
    Some(PathBuf::from(unsafe {
        std::ffi::OsString::from_encoded_bytes_unchecked(bytes)
    }))
}

pub fn audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| EXTENSIONS.iter().any(|ext| s.eq_ignore_ascii_case(ext)))
}

/// Recursive, does not follow symlinks (avoids loops and escaping the library).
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
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => pending.push(entry.path()),
                Ok(kind) if kind.is_file() && audio_file(&entry.path()) => songs.push(entry.path()),
                Err(e) => warnings.push(e.to_string()),
                _ => {}
            }
        }
    }
    songs.sort();
    Ok((songs, warnings))
}

pub fn sidecar_cover(path: &Path) -> Option<PathBuf> {
    let dir = path.parent()?;
    ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "Cover.jpg", "Folder.jpg"]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_file())
}

pub fn read_track(path: &Path) -> Track {
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let tagged = lofty::read_from_path(path).ok();
    let tag = tagged
        .as_ref()
        .and_then(|t| t.primary_tag().or_else(|| t.first_tag()));
    let text = |value: Option<std::borrow::Cow<'_, str>>| {
        value
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let get = |item: ItemKey| {
        tag.and_then(|t| t.get_string(item))
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let artist = text(tag.and_then(|t| t.artist())).unwrap_or_else(|| UNKNOWN_ARTIST.into());
    let listed: Vec<String> = tag
        .map(|t| t.get_strings(ItemKey::TrackArtists).map(str::to_string).collect())
        .unwrap_or_default();
    let artists = if listed.is_empty() {
        split_artists(&artist)
    } else if listed.len() == 1 {
        split_artists(&listed[0])
    } else {
        dedup_artists(listed)
    };
    let album_artist = get(ItemKey::AlbumArtist)
        .unwrap_or_else(|| artists.first().cloned().unwrap_or_else(|| artist.clone()));
    let duration = tagged
        .as_ref()
        .map(|t| t.properties().duration().as_secs_f64())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);
    let embedded = tag.is_some_and(|t| !t.pictures().is_empty());
    Track {
        id: key(path),
        path: path.to_path_buf(),
        file: file_name,
        title: text(tag.and_then(|t| t.title())).unwrap_or(stem),
        artists,
        album_artist,
        artist,
        album: text(tag.and_then(|t| t.album())).unwrap_or_else(|| UNKNOWN_ALBUM.into()),
        year: tag
            .and_then(|t| t.date())
            .map(|d| d.year.to_string())
            .unwrap_or_default(),
        number: tag.and_then(|t| t.track()).unwrap_or(0),
        disc: tag.and_then(|t| t.disk()).unwrap_or(0),
        duration,
        bpm: get(ItemKey::IntegerBpm)
            .or_else(|| get(ItemKey::Bpm))
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite() && (20.0..=400.0).contains(v)),
        cover: embedded || sidecar_cover(path).is_some(),
        original: None,
        isrc: get(ItemKey::Isrc)
            .map(|s| s.replace('-', "").to_uppercase())
            .filter(|s| valid_isrc(s)),
    }
}

pub fn valid_isrc(code: &str) -> bool {
    let b = code.as_bytes();
    b.len() == 12
        && b[..2].iter().all(u8::is_ascii_uppercase)
        && b[2..5].iter().all(u8::is_ascii_alphanumeric)
        && b[5..].iter().all(u8::is_ascii_digit)
}

/// Lyrics stored in the file's own tags.
pub fn embedded_lyrics(path: &Path) -> Option<String> {
    let tagged = lofty::read_from_path(path).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    tag.get_string(ItemKey::Lyrics)
        .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
}

/// Prefer explicit ARTISTS tags. Known ambiguous names stay intact (`AC/DC` has no spaces
/// around the slash; `Tyler, The Creator` has a single comma).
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
    let mut result: Vec<String> = Vec::new();
    for value in values {
        let name = value.trim();
        if !name.is_empty() && !result.iter().any(|v| v.eq_ignore_ascii_case(name)) {
            result.push(name.into());
        }
    }
    result
}

pub enum ScanEvent {
    Progress(usize, usize),
    Complete(Vec<Track>, Vec<String>),
    Failed(String),
}

/// Scans on a worker thread. Setting `cancel` stops it without delivering results.
pub fn scan(
    folder: PathBuf,
    cache_dir: PathBuf,
    cancel: Arc<AtomicBool>,
    report: impl Fn(ScanEvent) + Send + 'static,
) {
    std::thread::spawn(move || {
        let (paths, warnings) = match collect(&folder) {
            Ok(result) => result,
            Err(error) => return report(ScanEvent::Failed(format!("{}: {error}", folder.display()))),
        };
        let cache_file = cache_dir.join("biblioteca-v4.json");
        let old: BTreeMap<String, Cached> = fs::read(&cache_file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut new = BTreeMap::new();
        let mut tracks = Vec::with_capacity(paths.len());
        let total = paths.len();
        let mut last = Instant::now();
        for (index, path) in paths.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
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
            let track = match old.get(&id).filter(|c| c.modified == modified && c.size == size) {
                Some(cached) => Track {
                    path: path.clone(),
                    ..cached.track.clone()
                },
                None => read_track(&path),
            };
            new.insert(id, Cached { modified, size, track: Track { original: None, ..track.clone() } });
            tracks.push(track);
            if last.elapsed() >= Duration::from_millis(100) {
                report(ScanEvent::Progress(index + 1, total));
                last = Instant::now();
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        tracks.sort_by_cached_key(|t| t.title.to_lowercase());
        if let Ok(bytes) = serde_json::to_vec(&new) {
            let _ = fs::create_dir_all(&cache_dir);
            let tmp = cache_file.with_extension("json.tmp");
            if fs::write(&tmp, bytes).is_ok() {
                let _ = fs::rename(tmp, cache_file);
            }
        }
        report(ScanEvent::Complete(tracks, warnings));
    });
}

/// Embedded picture first (matches the file), then sidecar artwork.
pub fn cover_bytes(path: &Path) -> Option<Vec<u8>> {
    if let Some(bytes) = lofty::read_from_path(path).ok().and_then(|tagged| {
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
        let pictures = tag.pictures();
        pictures
            .iter()
            .find(|p| p.pic_type() == lofty::picture::PictureType::CoverFront)
            .or_else(|| pictures.first())
            .map(|p| p.data().to_vec())
    }) {
        return Some(bytes);
    }
    fs::read(sidecar_cover(path)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        let path = PathBuf::from("/música/日本/a b.flac");
        assert_eq!(path_from_key(&key(&path)), Some(path));
        assert_eq!(path_from_key("zz"), None);
    }

    #[test]
    fn artists_split_without_breaking_known_names() {
        assert_eq!(split_artists("A feat. B & C"), vec!["A", "B", "C"]);
        assert_eq!(split_artists("AC/DC"), vec!["AC/DC"]);
        assert_eq!(split_artists("Tyler, The Creator"), vec!["Tyler, The Creator"]);
        assert_eq!(split_artists("A, B, C"), vec!["A", "B", "C"]);
        assert_eq!(split_artists("Yoasobi FT. ano"), vec!["Yoasobi", "ano"]);
        assert_eq!(split_artists("a; A"), vec!["a"]);
    }

    #[test]
    fn collection_is_case_insensitive() {
        assert!(audio_file(Path::new("x.FLAC")));
        assert!(!audio_file(Path::new("x.txt")));
    }
}
