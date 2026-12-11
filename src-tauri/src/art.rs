//! Artist portraits and missing album covers from public catalogs (Deezer, iTunes Search).
//! Results are stored locally; misses are remembered for a week.
use crate::net;
use std::{
    path::{Path, PathBuf},
    sync::{Condvar, LazyLock, Mutex},
    time::{Duration, SystemTime},
};
use url::Url;

const RETRY_MISSES: Duration = Duration::from_secs(7 * 24 * 3600);
const MAX_CONCURRENT: usize = 3;

pub fn fnv(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for b in text.bytes() {
        hash = (hash ^ b as u64).wrapping_mul(0x100000001b3);
    }
    hash
}

fn same(a: &str, b: &str) -> bool {
    let clean = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    clean(a) == clean(b)
}

/// Album names often differ only by edition suffixes: "X (Deluxe)" ≈ "X".
fn same_album(a: &str, b: &str) -> bool {
    let base = |s: &str| {
        let s = s.to_lowercase();
        let cut = s.find(['(', '[']).unwrap_or(s.len());
        s[..cut].split_whitespace().collect::<Vec<_>>().join(" ")
    };
    same(a, b) || base(a) == base(b)
}

struct Slots {
    used: Mutex<usize>,
    freed: Condvar,
}
static SLOTS: LazyLock<Slots> = LazyLock::new(|| Slots { used: Mutex::new(0), freed: Condvar::new() });

fn with_slot<T>(work: impl FnOnce() -> T) -> T {
    let mut used = SLOTS.used.lock().unwrap();
    while *used >= MAX_CONCURRENT {
        used = SLOTS.freed.wait(used).unwrap();
    }
    *used += 1;
    drop(used);
    let result = work();
    *SLOTS.used.lock().unwrap() -= 1;
    SLOTS.freed.notify_one();
    result
}

fn cached(dir: &Path, kind: &str, key: &str, fetch: impl FnOnce() -> Option<Vec<u8>>) -> Option<PathBuf> {
    let base = dir.join("arte").join(format!("{kind}-{:016x}", fnv(key)));
    let image = base.with_extension("jpg");
    if image.is_file() {
        return Some(image);
    }
    let miss = base.with_extension("none");
    let recent_miss = std::fs::metadata(&miss)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < RETRY_MISSES);
    if recent_miss {
        return None;
    }
    // Another request may have finished while this one waited for a slot.
    let result = with_slot(|| if image.is_file() { None } else { fetch() });
    if image.is_file() {
        return Some(image);
    }
    std::fs::create_dir_all(image.parent()?).ok()?;
    match result.and_then(|bytes| image::load_from_memory(&bytes).ok()) {
        Some(picture) => {
            let picture = if picture.width() > 600 || picture.height() > 600 {
                picture.thumbnail(600, 600)
            } else {
                picture
            };
            let tmp = base.with_extension("tmp");
            picture.into_rgb8().save_with_format(&tmp, image::ImageFormat::Jpeg).ok()?;
            std::fs::rename(&tmp, &image).ok()?;
            let _ = std::fs::remove_file(&miss);
            Some(image)
        }
        None => {
            let _ = std::fs::write(&miss, b"");
            None
        }
    }
}

fn deezer_image(url: Option<&str>) -> Option<Vec<u8>> {
    let url = Url::parse(url?).ok()?;
    // Deezer uses an all-zero identifier for missing artwork.
    let real = url.scheme() == "https"
        && matches!(url.host_str(), Some("cdn-images.dzcdn.net" | "cdns-images.dzcdn.net" | "e-cdns-images.dzcdn.net"))
        && !url.path().contains("/00000000000000000000000000000000/");
    if !real {
        return None;
    }
    net::bytes(net::client()?.get(url), 4 << 20)
}

pub fn artist(dir: &Path, name: &str) -> Option<PathBuf> {
    if name.trim().is_empty() || name == crate::library::UNKNOWN_ARTIST {
        return None;
    }
    cached(dir, "artist", &name.to_lowercase(), || {
        let client = net::client()?;
        let found = net::json(client.get("https://api.deezer.com/search/artist").query(&[("q", name), ("limit", "10")]))?;
        let best = found["data"]
            .as_array()?
            .iter()
            .filter(|a| a["name"].as_str().is_some_and(|n| same(n, name)))
            .max_by_key(|a| a["nb_fan"].as_u64().unwrap_or(0))?;
        deezer_image(best["picture_xl"].as_str().or(best["picture_big"].as_str()))
    })
}

pub fn album(dir: &Path, album: &str, artist: &str) -> Option<PathBuf> {
    if album == crate::library::UNKNOWN_ALBUM || album.trim().is_empty() {
        return None;
    }
    let key = format!("{}\u{0}{}", album.to_lowercase(), artist.to_lowercase());
    cached(dir, "album", &key, || {
        let client = net::client()?;
        let query = format!("artist:\"{artist}\" album:\"{album}\"");
        let deezer = net::json(client.get("https://api.deezer.com/search/album").query(&[("q", query.as_str()), ("limit", "10")]))
            .and_then(|found| {
                let best = found["data"].as_array()?.iter().find(|a| {
                    a["title"].as_str().is_some_and(|t| same_album(t, album))
                        && a["artist"]["name"].as_str().is_some_and(|n| same(n, artist))
                })?;
                deezer_image(best["cover_xl"].as_str().or(best["cover_big"].as_str()))
            });
        deezer.or_else(|| {
            let term = format!("{artist} {album}");
            let found = net::json(client.get("https://itunes.apple.com/search").query(&[
                ("term", term.as_str()),
                ("entity", "album"),
                ("limit", "10"),
            ]))?;
            let best = found["results"].as_array()?.iter().find(|a| {
                a["collectionName"].as_str().is_some_and(|t| same_album(t, album))
                    && a["artistName"].as_str().is_some_and(|n| same(n, artist))
            })?;
            let small = best["artworkUrl100"].as_str()?;
            let url = Url::parse(&small.replace("100x100bb", "600x600bb")).ok()?;
            if url.scheme() != "https" || !url.host_str()?.ends_with(".mzstatic.com") {
                return None;
            }
            net::bytes(client.get(url), 4 << 20)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn album_names_match_editions() {
        assert!(same_album("Fearless (Taylor's Version)", "Fearless"));
        assert!(same_album("  The  Album ", "the album"));
        assert!(!same_album("Abbey Road", "Let It Be"));
    }
}
