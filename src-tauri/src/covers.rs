//! `cover://localhost/<kind>/<key>?s=<size>` — artwork for every entity, with user
//! overrides first, then embedded art, then (optionally) online catalogs.
//!
//! Kinds: `t/<track id>`, `al/<hex album␀artist>`, `ar/<hex artist>`, `pl/<index>`,
//! `f/<hex path>` (an image imported into Wallfy's own folder).
use crate::{art, library, App};
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn unhex(text: &str) -> Option<String> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let bytes = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    String::from_utf8(bytes).ok()
}

enum Source {
    /// Encoded image bytes that may be resized.
    Image(Vec<u8>),
    /// A file served as-is (animated GIFs, SVG icons).
    Raw(PathBuf),
}

fn raw_format(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["gif", "svg"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn from_file(path: &Path) -> Option<Source> {
    if raw_format(path) {
        return path.is_file().then(|| Source::Raw(path.to_path_buf()));
    }
    std::fs::read(path).ok().map(Source::Image)
}

pub struct Response {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// Local file for this image, for the desktop's media controls.
    pub file: Option<PathBuf>,
}

pub fn resolve(app: &tauri::AppHandle, route: &str, size: u32) -> Option<Response> {
    let state = app.state::<App>();
    let (kind, key) = route.trim_start_matches('/').split_once('/')?;
    let size = size.clamp(32, 1200);
    let (source, version) = {
        let core = state.core.lock().unwrap();
        let config = &core.config;
        let override_cover = |k: &str| config.overrides.get(k).and_then(|o| o.cover.clone());
        match kind {
            "t" => {
                let track = core.by_id.get(key).map(|&i| core.tracks[i].clone())?;
                let custom = override_cover(&format!("track:{key}"));
                let version = custom.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                drop(core);
                let source = match custom {
                    Some(path) => from_file(&path),
                    None => library::cover_bytes(&track.path).map(Source::Image),
                };
                (source?, version)
            }
            "al" => {
                let name = unhex(key)?;
                let (album, artist) = name.split_once('\u{0}')?;
                let custom = override_cover(&format!("album:{name}"));
                let version = custom.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                let track = core
                    .tracks
                    .iter()
                    .filter(|t| t.cover)
                    .map(|t| library::effective(t, config))
                    .find(|t| t.album == album && t.album_artist == artist)
                    .map(|t| t.path);
                let online = config.online_art;
                let (album, artist) = (album.to_string(), artist.to_string());
                drop(core);
                let source = match custom {
                    Some(path) => from_file(&path),
                    None => track
                        .and_then(|p| library::cover_bytes(&p))
                        .map(Source::Image)
                        .or_else(|| online.then(|| art::album(&state.dir, &album, &artist)).flatten().and_then(|p| from_file(&p))),
                };
                (source?, version)
            }
            "ar" => {
                let name = unhex(key)?;
                let custom = override_cover(&format!("artist:{name}"));
                let version = custom.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                let fallback = core
                    .tracks
                    .iter()
                    .filter(|t| t.cover)
                    .map(|t| library::effective(t, config))
                    .find(|t| t.artists.iter().any(|a| a == &name))
                    .map(|t| t.path);
                let online = config.online_art;
                drop(core);
                let source = match custom {
                    Some(path) => from_file(&path),
                    None => online
                        .then(|| art::artist(&state.dir, &name))
                        .flatten()
                        .and_then(|p| from_file(&p))
                        .or_else(|| fallback.and_then(|p| library::cover_bytes(&p)).map(Source::Image)),
                };
                (source?, format!("{version}{online}"))
            }
            "pl" => {
                let index: usize = key.parse().ok()?;
                let playlist = config.playlists.get(index)?;
                let custom = playlist.cover.clone();
                let version = custom.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                let first = playlist
                    .tracks
                    .iter()
                    .find(|p| core.by_id.get(&library::key(p)).is_some_and(|&i| core.tracks[i].cover))
                    .cloned();
                drop(core);
                let source = match custom {
                    Some(path) => from_file(&path),
                    None => first.and_then(|p| library::cover_bytes(&p)).map(Source::Image),
                };
                (source?, version)
            }
            "f" => {
                drop(core);
                let path = PathBuf::from(unhex(key)?);
                let base = state.dir.join("imagenes").canonicalize().ok()?;
                let path = path.canonicalize().ok()?;
                if !path.starts_with(&base) {
                    return None;
                }
                // Imported icons and sprite sheets keep their format and transparency.
                (path.is_file().then(|| Source::Raw(path))?, String::new())
            }
            _ => return None,
        }
    };
    match source {
        Source::Raw(path) => Some(Response {
            mime: crate::themes::mime(&path),
            bytes: std::fs::read(&path).ok()?,
            file: Some(path),
        }),
        Source::Image(bytes) => {
            let cache = state
                .dir
                .join("caratulas-v3")
                .join(format!("{:016x}-{size}.jpg", art::fnv(&format!("{route}|{version}"))));
            if let Ok(bytes) = std::fs::read(&cache) {
                return Some(Response { bytes, mime: "image/jpeg", file: Some(cache) });
            }
            let image = image::load_from_memory(&bytes).ok()?.thumbnail(size, size).into_rgb8();
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 86)
                .encode_image(&image)
                .ok()?;
            let _ = std::fs::create_dir_all(cache.parent()?);
            let file = std::fs::write(&cache, &out).ok().map(|_| cache);
            Some(Response { bytes: out, mime: "image/jpeg", file })
        }
    }
}
