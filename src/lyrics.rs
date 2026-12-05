//! Local lyrics take priority. Remote requests use LRCLIB, are cached, and never upload audio.
use crate::library::Track;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{LazyLock, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lyrics {
    pub text: String,
    pub source: String,
    pub instrumental: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub seconds: f64,
    pub text: String,
}
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut offset = 0.0;
    for line in text.lines() {
        if let Some(value) = line
            .strip_prefix("[offset:")
            .and_then(|s| s.strip_suffix(']'))
        {
            offset = value.parse::<f64>().unwrap_or(0.0) / 1000.0;
            continue;
        }
        let mut rest = line;
        let mut times = Vec::new();
        while let Some(value) = rest.strip_prefix('[') {
            let Some((stamp, tail)) = value.split_once(']') else {
                break;
            };
            rest = tail;
            if let Some((minutes, seconds)) = stamp.split_once(':') {
                if let (Ok(m), Ok(s)) = (minutes.parse::<f64>(), seconds.parse::<f64>()) {
                    if m.is_finite() && s.is_finite() && m >= 0.0 && (0.0..60.0).contains(&s) {
                        times.push(m * 60.0 + s);
                    }
                }
            }
        }
        for seconds in times {
            lines.push(Line {
                seconds,
                text: rest.trim().into(),
            });
        }
    }
    for line in &mut lines {
        line.seconds = (line.seconds + offset).max(0.0);
    }
    lines.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    lines
}
fn cache_key(track: &Track) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for b in format!(
        "{}|{}|{}|{}",
        track.title,
        track.artist,
        track.album,
        track.duration.round()
    )
    .bytes()
    {
        hash = (hash ^ b as u64).wrapping_mul(0x100000001b3);
    }
    format!("{hash:x}.json")
}
#[derive(Serialize, Deserialize)]
struct Cached {
    at: u64,
    result: Option<Lyrics>,
}
static NEXT_REQUEST: LazyLock<Mutex<std::time::Instant>> =
    LazyLock::new(|| Mutex::new(std::time::Instant::now()));
pub fn fetch(
    track: &Track,
    cache: &Path,
    online: bool,
    route: Option<u64>,
) -> Result<Lyrics, String> {
    if let Some(text) = route
        .is_none()
        .then(|| crate::library::lyrics(&track.path))
        .flatten()
    {
        return Ok(Lyrics {
            text,
            source: "Local".into(),
            instrumental: false,
        });
    }
    let path = cache
        .join("letras")
        .join(route.map_or_else(|| cache_key(track), |id| format!("lrclib-{id}.json")));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(cached) = serde_json::from_slice::<Cached>(&bytes) {
            if let Some(lyrics) = cached.result {
                return Ok(lyrics);
            }
            if now.saturating_sub(cached.at) < 86400 {
                return Err("No se encontró letra para esta canción.".into());
            }
        }
    }
    if !online {
        return Err("No hay letra local. La búsqueda en internet está desactivada.".into());
    }
    let mut params = vec![
        ("track_name", track.title.clone()),
        (
            "artist_name",
            track
                .artists
                .first()
                .cloned()
                .unwrap_or_else(|| track.artist.clone()),
        ),
    ];
    if !track.album.is_empty() && track.album != "Sin álbum" {
        params.push(("album_name", track.album.clone()));
    }
    if (1.0..=3600.0).contains(&track.duration) {
        params.push(("duration", track.duration.round().to_string()));
    }
    let endpoint = route.map_or_else(|| "get".into(), |id| format!("get/{id}"));
    let response = request(&endpoint, if route.is_some() { &[] } else { &params })?;
    let status = response.status();
    let result = if status.as_u16() == 404 {
        None
    } else {
        if !status.is_success() {
            return Err(format!("LRCLIB respondió {status}"));
        }
        let value: serde_json::Value = response.json().map_err(|e| e.to_string())?;
        let text = value["syncedLyrics"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| value["plainLyrics"].as_str())
            .unwrap_or_default()
            .to_string();
        Some(Lyrics {
            text,
            source: "LRCLIB · lrclib.net".into(),
            instrumental: value["instrumental"].as_bool().unwrap_or(false),
        })
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(data) = serde_json::to_vec(&Cached {
        at: now,
        result: result.clone(),
    }) {
        let _ = std::fs::write(path, data);
    }
    result.ok_or_else(|| "No se encontró letra para esta canción.".into())
}

fn request(
    endpoint: &str,
    params: &[(&str, String)],
) -> Result<reqwest::blocking::Response, String> {
    // A shared deadline also protects against fast track switching and HTTP 429 retries.
    let mut next = NEXT_REQUEST.lock().map_err(|e| e.to_string())?;
    let wait = next.saturating_duration_since(std::time::Instant::now());
    if wait > Duration::from_millis(500) {
        return Err("Espera unos segundos antes de volver a buscar la letra.".into());
    }
    std::thread::sleep(wait);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("Wallfy/0.3.0 (local desktop music player)")
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(format!("https://lrclib.net/api/{endpoint}"))
        .query(params)
        .send()
        .map_err(|e| format!("LRCLIB: {e}"))?;
    *next = std::time::Instant::now() + Duration::from_millis(500);
    let status = response.status();
    if status.as_u16() == 429 || status.as_u16() == 503 {
        let seconds = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(60);
        *next = std::time::Instant::now() + Duration::from_secs(seconds + 1);
        return Err(format!("LRCLIB pide esperar {} segundos.", seconds + 1));
    }
    drop(next);
    Ok(response)
}

/// Accept public track pages and direct API record links from LRCLIB.
pub fn link_id(input: &str) -> Option<u64> {
    let url = url::Url::parse(input.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !matches!(url.host_str()?, "lrclib.net" | "www.lrclib.net")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let path = url.path().trim_end_matches('/');
    let id: u64 = path
        .strip_prefix("/tracks/")
        .or_else(|| path.strip_prefix("/api/get/"))?
        .parse()
        .ok()?;
    (id > 0).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_lrclib_track_links() {
        assert_eq!(
            link_id(" https://lrclib.net/tracks/3396226?from=share "),
            Some(3396226)
        );
        assert_eq!(link_id("https://www.lrclib.net/api/get/42"), Some(42));
        assert_eq!(link_id("https://lrclib.net.evil.example/tracks/42"), None);
        assert_eq!(link_id("https://lrclib.net/search/42"), None);
        assert_eq!(link_id("https://lrclib.net/tracks/0"), None);
    }

    #[test]
    fn lrc_handles_multiple_timestamps_metadata_and_offset() {
        let lines =
            parse_lrc("[ar:test]\n[offset:100]\n[00:01.25][00:04.500]歌詞\n[99:x]bad\n[00:02]Hola");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "歌詞");
        assert!((lines[0].seconds - 1.35).abs() < 0.001);
        assert!((lines[2].seconds - 4.6).abs() < 0.001);
    }
}
