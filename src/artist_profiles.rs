//! Public artist records, selected by the user when names are ambiguous.
use serde::{Deserialize, Serialize};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub disambiguation: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    artists: Vec<Profile>,
}

pub fn search(name: &str) -> Result<Vec<Profile>, String> {
    let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("Wallfy/0.3.0 (local desktop music player)")
        .build()
        .map_err(|error| error.to_string())?;
    // Unqualified terms match artist names, aliases and sort names.
    let query = format!(r#""{escaped}""#);
    let response = request(client.get("https://musicbrainz.org/ws/2/artist/").query(&[
        ("query", query.as_str()),
        ("fmt", "json"),
        ("limit", "8"),
    ]))?;
    response
        .json::<Search>()
        .map(|result| result.artists)
        .map_err(|error| error.to_string())
}

pub(crate) fn request(
    request: reqwest::blocking::RequestBuilder,
) -> Result<reqwest::blocking::Response, String> {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().map_err(|error| error.to_string())?;
    if let Some(time) = *last {
        std::thread::sleep(Duration::from_millis(1100).saturating_sub(time.elapsed()));
    }
    *last = Some(Instant::now());
    let mut response = request
        .try_clone()
        .ok_or("MusicBrainz request could not be cloned")?
        .send()
        .map_err(|error| error.to_string())?;
    if matches!(response.status().as_u16(), 429 | 503) {
        let wait = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok())
            .unwrap_or(2_u64);
        if wait <= 5 {
            std::thread::sleep(Duration::from_secs(wait.max(2)));
            *last = Some(Instant::now());
            response = request.send().map_err(|error| error.to_string())?;
        }
    }
    response
        .error_for_status()
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_profiles_with_missing_or_null_details() {
        let response: Search = serde_json::from_str(
            r#"{"artists":[{"id":"first","name":"Artist","type":null},
                {"id":"second","name":"Artist","country":"JP","disambiguation":"Band","type":"Group"}]}"#,
        )
        .unwrap();
        assert_eq!(response.artists.len(), 2);
        assert!(response.artists[0].kind.is_none());
        assert_eq!(response.artists[1].country.as_deref(), Some("JP"));
    }
}
