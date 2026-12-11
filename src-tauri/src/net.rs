//! Shared HTTP client. Requests carry a generic user agent and no personal data.
use reqwest::blocking::{Client, RequestBuilder};
use std::{
    collections::HashMap,
    io::Read,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

pub const USER_AGENT: &str = "Wallfy/2.0 (local desktop music player)";

static CLIENT: LazyLock<Option<Client>> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(USER_AGENT)
        .build()
        .ok()
});

pub fn client() -> Option<&'static Client> {
    CLIENT.as_ref()
}

/// Space requests to services with published rate limits (MusicBrainz: 1/s).
pub fn pace(host: &str, gap: Duration) {
    static LAST: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
    let wait = {
        let mut last = LAST.lock().unwrap();
        let now = Instant::now();
        let next = last.get(host).map_or(now, |t| (*t + gap).max(now));
        last.insert(host.into(), next);
        next - now
    };
    std::thread::sleep(wait);
}

pub fn json(request: RequestBuilder) -> Option<serde_json::Value> {
    let response = request.send().ok()?.error_for_status().ok()?;
    let bytes = limited(response, 4 << 20)?;
    serde_json::from_slice(&bytes).ok()
}

pub fn text(request: RequestBuilder) -> Option<String> {
    let response = request.send().ok()?;
    if !response.status().is_success() {
        return None;
    }
    String::from_utf8(limited(response, 4 << 20)?).ok()
}

pub fn bytes(request: RequestBuilder, max: u64) -> Option<Vec<u8>> {
    let response = request.send().ok()?.error_for_status().ok()?;
    limited(response, max)
}

fn limited(response: reqwest::blocking::Response, max: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    response.take(max + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= max).then_some(data)
}
