//! Resolve public artist portraits and keep bounded, local thumbnails.
use crate::artist_profiles::{self, Profile};
use reqwest::blocking::{Client, Response};
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::LazyLock,
    time::Duration,
};
use url::Url;

#[derive(Clone, Deserialize, Serialize)]
pub struct Portrait {
    pub path: PathBuf,
    pub source: String,
}

#[derive(Deserialize)]
struct DeezerArtist {
    id: u64,
    name: String,
    picture_medium: Option<String>,
    picture_big: Option<String>,
    picture_small: Option<String>,
    #[serde(default)]
    nb_fan: u64,
}

#[derive(Deserialize)]
struct DeezerSearch {
    data: Vec<DeezerArtist>,
}

pub fn key(name: &str, alias: &str, profile: Option<&Profile>) -> u64 {
    let mut hash = DefaultHasher::new();
    (name, alias, profile.map(|profile| profile.id.as_str())).hash(&mut hash);
    hash.finish()
}

pub fn fetch(cache: &Path, name: &str, alias: &str, profile: Option<&Profile>) -> Option<Portrait> {
    let key = key(name, alias, profile);
    let receipt = cache.join(format!("{key:016x}.json"));
    let output = cache.join(format!("{key:016x}.png"));
    if output.is_file() {
        if let Some(source) = std::fs::read(&receipt)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<String>(&bytes).ok())
        {
            return Some(Portrait {
                path: output,
                source,
            });
        }
    }
    static CLIENT: LazyLock<Option<Client>> = LazyLock::new(|| {
        Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent("Wallfy/0.3.0 (desktop music player; public artist thumbnails)")
            .build()
            .ok()
    });
    let client = CLIENT.as_ref()?;
    let resolved = if let Some(profile) = profile {
        linked_portrait(client, profile)
    } else {
        deezer_search(client, name)
            .or_else(|| {
                if alias != name {
                    deezer_search(client, alias)
                } else {
                    None
                }
            })
            .or_else(|| {
                let mut candidates = artist_profiles::search(name)
                    .ok()?
                    .into_iter()
                    .filter(|profile| same_name(&profile.name, name));
                let profile = candidates.next()?;
                if candidates.next().is_some() {
                    return None;
                }
                linked_portrait(client, &profile)
            })
    }?;
    let (image, source) = resolved;
    std::fs::create_dir_all(cache).ok()?;
    let temp = output.with_extension(format!("{}.tmp", std::process::id()));
    let image = if image.width() > 320 || image.height() > 320 {
        image.thumbnail(320, 320)
    } else {
        image
    };
    image
        .save_with_format(&temp, image::ImageFormat::Png)
        .ok()?;
    std::fs::rename(&temp, &output).ok()?;
    if let Ok(bytes) = serde_json::to_vec(&source) {
        let _ = std::fs::write(receipt, bytes);
    }
    Some(Portrait {
        path: output,
        source,
    })
}

fn same_name(first: &str, second: &str) -> bool {
    first
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        == second
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
}

fn deezer_search(client: &Client, name: &str) -> Option<(image::DynamicImage, String)> {
    let response = client
        .get("https://api.deezer.com/search/artist")
        .query(&[("q", name), ("limit", "12")])
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    let artists = response.json::<DeezerSearch>().ok()?.data;
    let artist = artists
        .iter()
        .filter(|artist| same_name(&artist.name, name))
        .max_by_key(|artist| artist.nb_fan)?;
    deezer_image(client, artist)
}

fn deezer_image(client: &Client, artist: &DeezerArtist) -> Option<(image::DynamicImage, String)> {
    let images = [
        &artist.picture_medium,
        &artist.picture_big,
        &artist.picture_small,
    ];
    let urls = images
        .into_iter()
        .filter_map(Option::as_deref)
        .filter_map(|picture| Url::parse(picture).ok())
        .filter(|url| {
            // Empty Deezer artwork uses an all-zero image identifier.
            matches!(
                url.host_str(),
                Some("cdn-images.dzcdn.net" | "cdns-images.dzcdn.net")
            ) && !url.path().contains("/00000000000000000000000000000000/")
        });
    for url in urls.filter(|url| url.scheme() == "https") {
        let Ok(response) = client.get(url).send() else {
            continue;
        };
        // This provider rejected the image. Use the next provider instead of
        // requesting more resolutions of the same picture.
        if matches!(response.status().as_u16(), 401 | 403 | 429) {
            break;
        }
        if let Some(image) = response.error_for_status().ok().and_then(decode_response) {
            return Some((
                image,
                format!("https://www.deezer.com/artist/{}", artist.id),
            ));
        }
    }
    None
}

fn linked_portrait(client: &Client, profile: &Profile) -> Option<(image::DynamicImage, String)> {
    if profile.id.len() != 36
        || !profile
            .id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    {
        return None;
    }
    let artist = artist_profiles::request(
        client
            .get(format!(
                "https://musicbrainz.org/ws/2/artist/{}",
                profile.id
            ))
            .query(&[("fmt", "json"), ("inc", "url-rels")]),
    )
    .ok()?
    .json::<serde_json::Value>()
    .ok()?;
    let links: Vec<_> = artist["relations"]
        .as_array()?
        .iter()
        .filter_map(|relation| Url::parse(relation["url"]["resource"].as_str()?).ok())
        .collect();
    for url in &links {
        if matches!(url.host_str(), Some("www.deezer.com" | "deezer.com")) {
            if let Some(id) = url
                .path_segments()
                .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
                .and_then(|id| id.parse::<u64>().ok())
            {
                if let Some(picture) = client
                    .get(format!("https://api.deezer.com/artist/{id}"))
                    .send()
                    .ok()
                    .and_then(|response| response.json::<DeezerArtist>().ok())
                    .and_then(|artist| deezer_image(client, &artist))
                {
                    return Some(picture);
                }
            }
        }
    }
    let item = links
        .iter()
        .filter(|url| matches!(url.host_str(), Some("www.wikidata.org" | "wikidata.org")))
        .filter_map(|url| url.path_segments()?.rfind(|segment| !segment.is_empty()))
        .find(|id| {
            id.strip_prefix('Q')
                .is_some_and(|digits| digits.parse::<u64>().is_ok())
        })?;
    let data = client
        .get(format!(
            "https://www.wikidata.org/wiki/Special:EntityData/{item}.json"
        ))
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json::<serde_json::Value>()
        .ok()?;
    let filename = data["entities"][item]["claims"]["P18"]
        .as_array()?
        .iter()
        .find_map(|claim| claim["mainsnak"]["datavalue"]["value"].as_str())?;
    let mut url = Url::parse("https://commons.wikimedia.org/wiki/Special:FilePath/").ok()?;
    url.path_segments_mut().ok()?.pop_if_empty().push(filename);
    url.query_pairs_mut().append_pair("width", "330");
    let response = client.get(url).send().ok()?.error_for_status().ok()?;
    let image = decode_response(response)?;
    let mut source = Url::parse("https://commons.wikimedia.org/wiki/").ok()?;
    source
        .path_segments_mut()
        .ok()?
        .pop_if_empty()
        .push(&format!("File:{filename}"));
    Some((image, source.into()))
}

fn decode_response(response: Response) -> Option<image::DynamicImage> {
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let mut bytes = Vec::new();
    response.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}
