//! Lyrics from several providers, preferring word-synced over line-synced over plain text.
//! Parsing follows lyssna-lyrics' model (AGPL-3.0): lines with optional timed words,
//! background vocals and duet sides. Only metadata is sent to providers, never audio.
use crate::{library::Track, net};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Word {
    /// Milliseconds.
    pub start: f64,
    pub end: f64,
    /// Includes a trailing space when the next word is separate (syllables have none).
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<Word>,
    /// Backing vocals, shown smaller under the main line.
    pub background: bool,
    /// Second singer in a duet, aligned to the other side.
    pub opposite: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Lyrics {
    pub source: String,
    /// "word", "line" or "static".
    pub timing: String,
    pub instrumental: bool,
    pub lines: Vec<Line>,
}

impl Lyrics {
    fn rank(&self) -> u8 {
        match self.timing.as_str() {
            "word" => 3,
            "line" => 2,
            _ => 1,
        }
    }
    fn with_source(mut self, source: &str) -> Self {
        self.source = source.into();
        self
    }
}

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub online: bool,
    pub es: &'static str,
    pub en: &'static str,
}

pub const PROVIDERS: [Provider; 4] = [
    Provider { id: "local", name: "Archivos locales", online: false,
        es: "Archivos .ttml, .lrc o .txt junto a la canción y letras guardadas en sus etiquetas.",
        en: ".ttml, .lrc or .txt files next to the song and lyrics stored in its tags." },
    Provider { id: "lrcred", name: "lrc.red", online: true,
        es: "Letras sincronizadas por palabra. Recibe el código ISRC de la canción.",
        en: "Word-synced lyrics. Receives the song's ISRC code." },
    Provider { id: "lrclib", name: "LRCLIB", online: true,
        es: "Base de datos abierta. Recibe título, artista, álbum y duración.",
        en: "Open database. Receives title, artist, album and length." },
    Provider { id: "netease", name: "NetEase Cloud Music", online: true,
        es: "Gran catálogo, sobre todo asiático. Recibe título y artista.",
        en: "Large catalog, strong in Asian music. Receives title and artist." },
];

// ── Time formats ──────────────────────────────────────────────

/// "1:02.345", "00:01:02.345", "62.345", "62.3s", "1500ms" → milliseconds.
pub fn parse_time(value: &str) -> Option<f64> {
    let value = value.trim();
    if let Some(ms) = value.strip_suffix("ms") {
        return ms.trim().parse().ok();
    }
    let value = value.strip_suffix('s').unwrap_or(value);
    let mut total = 0.0;
    for part in value.split(':') {
        let n: f64 = part.trim().parse().ok()?;
        if !n.is_finite() || n < 0.0 {
            return None;
        }
        total = total * 60.0 + n;
    }
    Some(total * 1000.0)
}

// ── LRC (including enhanced word timing) ──────────────────────

pub fn parse_lrc(text: &str, duration_ms: f64) -> Option<Lyrics> {
    let mut offset = 0.0;
    let mut timed: Vec<Line> = Vec::new();
    let mut plain = Vec::new();
    for raw in text.lines() {
        let raw = raw.trim();
        if raw.starts_with('{') {
            continue; // NetEase credit lines are JSON.
        }
        if let Some(value) = raw.strip_prefix("[offset:").and_then(|s| s.strip_suffix(']')) {
            offset = value.trim().parse::<f64>().unwrap_or(0.0);
            continue;
        }
        let mut rest = raw;
        let mut stamps = Vec::new();
        while let Some(inner) = rest.strip_prefix('[') {
            let Some((stamp, tail)) = inner.split_once(']') else { break };
            match parse_time(stamp) {
                Some(ms) if stamp.contains(':') => stamps.push(ms),
                // Metadata tags such as [ar:Artist].
                _ if stamp.contains(':') => {}
                _ => break,
            }
            rest = tail;
        }
        if stamps.is_empty() {
            if !raw.starts_with('[') {
                plain.push(singer_prefix(raw).0.to_string());
            }
            continue;
        }
        // Lyrics exported from Apple-style TTML mark the singer: "v1:", "v2:", "bg:".
        let (rest, singer) = singer_prefix(rest);
        let mut words = enhanced_words(rest);
        if let Some(first) = words.first_mut() {
            first.text = singer_prefix(&first.text).0.to_string();
        }
        words.retain(|w| !w.text.is_empty());
        let text = if words.is_empty() {
            rest.trim().to_string()
        } else {
            words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string()
        };
        for start in stamps {
            timed.push(Line {
                start,
                end: 0.0,
                text: text.clone(),
                words: words.clone(),
                background: singer == Some("bg"),
                opposite: matches!(singer, Some(v) if v != "v1" && v != "bg"),
            });
        }
    }
    if timed.is_empty() {
        let lines: Vec<Line> = plain
            .into_iter()
            .map(|text| Line { text, ..Default::default() })
            .collect();
        if lines.iter().all(|l| l.text.is_empty()) {
            return None;
        }
        return Some(Lyrics { timing: "static".into(), lines, ..Default::default() });
    }
    // LRC offsets are positive when lyrics should appear earlier.
    for line in &mut timed {
        line.start = (line.start - offset).max(0.0);
        for word in &mut line.words {
            word.start = (word.start - offset).max(0.0);
            word.end = (word.end - offset).max(0.0);
        }
    }
    timed.sort_by(|a, b| a.start.total_cmp(&b.start));
    let total = if duration_ms > 0.0 { duration_ms } else { f64::MAX };
    for i in 0..timed.len() {
        let next = timed.get(i + 1).map_or(total, |l| l.start);
        let line = &mut timed[i];
        line.end = next.max(line.start);
        if let Some(last) = line.words.last_mut() {
            if last.end <= last.start {
                last.end = line.end.min(last.start + 1500.0);
            }
        }
        if line.end == f64::MAX {
            line.end = line.start + 5000.0;
        }
    }
    // Empty timed lines only mark where the previous line ends.
    timed.retain(|line| !line.text.is_empty());
    let word = timed.iter().any(|l| !l.words.is_empty());
    Some(Lyrics { timing: if word { "word" } else { "line" }.into(), lines: timed, ..Default::default() })
}

/// Split a leading singer marker ("v1:", "v2: ", "bg:") from a lyric line.
fn singer_prefix(text: &str) -> (&str, Option<&str>) {
    let trimmed = text.trim_start();
    if let Some((tag, rest)) = trimmed.split_once(':') {
        let tag_ok = tag == "bg" || (tag.len() >= 2 && tag.starts_with('v') && tag[1..].bytes().all(|b| b.is_ascii_digit()));
        if tag_ok {
            return (rest.trim_start(), Some(tag));
        }
    }
    (text, None)
}

/// "<00:01.00>Hello <00:01.50>world" → timed words.
fn enhanced_words(text: &str) -> Vec<Word> {
    if !text.contains('<') {
        return vec![];
    }
    let mut words: Vec<Word> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let Some(close) = rest[start..].find('>') else { break };
        let Some(ms) = parse_time(&rest[start + 1..start + close]) else { break };
        let after = &rest[start + close + 1..];
        let next = after.find('<').unwrap_or(after.len());
        let piece = &after[..next];
        if let Some(prev) = words.last_mut() {
            if prev.end <= prev.start {
                prev.end = ms;
            }
        }
        if !piece.is_empty() {
            words.push(Word { start: ms, end: 0.0, text: piece.to_string() });
        }
        rest = &after[next..];
    }
    words
}

// ── TTML (Apple Music / lyssna format) ────────────────────────

pub fn parse_ttml(xml: &str) -> Option<Lyrics> {
    let document = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions { allow_dtd: false, ..Default::default() },
    )
    .ok()?;
    let attr = |node: roxmltree::Node, name: &str| {
        node.attributes().find(|a| a.name() == name).map(|a| a.value().to_string())
    };
    let root = document.root_element();
    let declared = attr(root, "timing").map(|t| t.to_lowercase());
    let mut first_agent: Option<String> = None;
    let mut lines = Vec::new();
    for p in root.descendants().filter(|n| n.is_element() && n.tag_name().name() == "p") {
        let agent = attr(p, "agent");
        if first_agent.is_none() {
            first_agent = agent.clone();
        }
        let opposite = agent.is_some() && agent != first_agent;
        let start = attr(p, "begin").and_then(|v| parse_time(&v));
        let end = attr(p, "end").and_then(|v| parse_time(&v));
        let mut main = Vec::new();
        let mut background = Vec::new();
        collect_words(p, &mut main, &mut background, false);
        let text_of = |words: &[Word]| words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string();
        let plain: String = p
            .descendants()
            .filter(|n| n.is_text())
            .filter(|n| !n.ancestors().any(|a| attr(a, "role").is_some_and(|r| r.contains("translation") || r.contains("roman"))))
            .map(|n| n.text().unwrap_or(""))
            .collect::<String>();
        let text = if main.is_empty() { plain.split_whitespace().collect::<Vec<_>>().join(" ") } else { text_of(&main) };
        let line_start = start.or(main.first().map(|w| w.start)).unwrap_or(0.0);
        let line_end = end.or(main.last().map(|w| w.end)).unwrap_or(line_start);
        if !text.is_empty() {
            lines.push(Line { start: line_start, end: line_end, text, words: main, background: false, opposite });
        }
        if !background.is_empty() {
            lines.push(Line {
                start: background.first().unwrap().start,
                end: background.last().unwrap().end,
                text: text_of(&background),
                words: background,
                background: true,
                opposite,
            });
        }
    }
    if lines.is_empty() {
        return None;
    }
    let has_words = lines.iter().any(|l| !l.words.is_empty());
    let has_times = lines.iter().any(|l| l.end > 0.0);
    let timing = match declared.as_deref() {
        Some("none") => "static",
        Some("line") => "line",
        _ if has_words => "word",
        _ if has_times => "line",
        _ => "static",
    };
    if timing != "word" {
        for line in &mut lines {
            line.words.clear();
        }
    }
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    Some(Lyrics { timing: timing.into(), lines, ..Default::default() })
}

fn collect_words(node: roxmltree::Node, main: &mut Vec<Word>, background: &mut Vec<Word>, in_background: bool) {
    for child in node.children() {
        if child.is_text() {
            // Whitespace between spans separates words.
            let text = child.text().unwrap_or("");
            let target = if in_background { &mut *background } else { &mut *main };
            if text.chars().any(char::is_whitespace) {
                if let Some(last) = target.last_mut() {
                    if !last.text.ends_with(' ') {
                        last.text.push(' ');
                    }
                }
            }
            continue;
        }
        if !child.is_element() {
            continue;
        }
        let role = child.attributes().find(|a| a.name() == "role").map(|a| a.value());
        if role.is_some_and(|r| r.contains("translation") || r.contains("roman")) {
            continue;
        }
        let bg = in_background || role == Some("x-bg");
        let begin = child.attributes().find(|a| a.name() == "begin").and_then(|a| parse_time(a.value()));
        let end = child.attributes().find(|a| a.name() == "end").and_then(|a| parse_time(a.value()));
        let has_child_spans = child.children().any(|c| c.is_element());
        match (begin, end, has_child_spans) {
            (Some(start), Some(end), false) => {
                let text: String = child.descendants().filter(|n| n.is_text()).map(|n| n.text().unwrap_or("")).collect();
                let text = text.replace(['(', ')'], "").replace('\n', " ");
                if !text.trim().is_empty() {
                    let target = if bg { &mut *background } else { &mut *main };
                    target.push(Word { start, end, text });
                }
            }
            _ => collect_words(child, main, background, bg),
        }
    }
}

// ── Providers ─────────────────────────────────────────────────

fn local(track: &Track) -> Option<Lyrics> {
    let path = &track.path;
    let duration = track.duration * 1000.0;
    if let Some(lyrics) = std::fs::read_to_string(path.with_extension("ttml")).ok().and_then(|x| parse_ttml(&x)) {
        return Some(lyrics.with_source("Archivo .ttml"));
    }
    if let Some(lyrics) = std::fs::read_to_string(path.with_extension("lrc")).ok().and_then(|x| parse_lrc(&x, duration)) {
        return Some(lyrics.with_source("Archivo .lrc"));
    }
    if let Some(lyrics) = crate::library::embedded_lyrics(path).and_then(|x| parse_lrc(&x, duration)) {
        return Some(lyrics.with_source("Etiquetas del archivo"));
    }
    std::fs::read_to_string(path.with_extension("txt"))
        .ok()
        .and_then(|x| parse_lrc(&x, duration))
        .map(|l| l.with_source("Archivo .txt"))
}

fn primary_artist(track: &Track) -> &str {
    track.artists.first().map_or(track.artist.as_str(), String::as_str)
}

/// ISRC from tags, otherwise from a confident MusicBrainz match.
fn isrc(track: &Track) -> Option<String> {
    if let Some(code) = &track.isrc {
        return Some(code.clone());
    }
    deezer_isrc(track).or_else(|| musicbrainz_isrc(track))
}

fn close_length(seconds: f64, track: &Track) -> bool {
    track.duration <= 0.0 || seconds <= 0.0 || (seconds - track.duration).abs() <= 3.0
}

fn deezer_isrc(track: &Track) -> Option<String> {
    let client = net::client()?;
    let escape = |s: &str| s.replace('"', "");
    let query = format!("artist:\"{}\" track:\"{}\"", escape(primary_artist(track)), escape(&track.title));
    let found = net::json(client.get("https://api.deezer.com/search/track").query(&[("q", query.as_str()), ("limit", "10")]))?;
    let title = track.title.to_lowercase();
    let id = found["data"].as_array()?.iter().find(|song| {
        let name = song["title"].as_str().unwrap_or("").to_lowercase();
        (name == title || name.starts_with(&title)) && close_length(song["duration"].as_f64().unwrap_or(0.0), track)
    })?["id"]
        .as_u64()?;
    let details = net::json(client.get(format!("https://api.deezer.com/track/{id}")))?;
    details["isrc"].as_str().map(str::to_uppercase).filter(|c| crate::library::valid_isrc(c))
}

fn musicbrainz_isrc(track: &Track) -> Option<String> {
    let client = net::client()?;
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let query = format!("recording:\"{}\" AND artist:\"{}\"", escape(&track.title), escape(primary_artist(track)));
    // MusicBrainz answers "busy" under load; retry a couple of times politely.
    let found = (0..3).find_map(|attempt| {
        net::pace("musicbrainz.org", Duration::from_millis(1100 + attempt * 1500));
        net::json(client.get("https://musicbrainz.org/ws/2/recording/").query(&[
            ("query", query.as_str()),
            ("fmt", "json"),
            ("limit", "5"),
        ]))
    })?;
    found["recordings"].as_array()?.iter().find_map(|recording| {
        let score = recording["score"].as_u64().unwrap_or(0);
        let length = recording["length"].as_f64().unwrap_or(0.0) / 1000.0;
        if score < 90 || !close_length(length, track) {
            return None;
        }
        recording["isrcs"].as_array()?.iter().filter_map(|c| c.as_str()).find(|c| crate::library::valid_isrc(c)).map(str::to_string)
    })
}

fn lrcred(track: &Track) -> Option<Lyrics> {
    let code = isrc(track)?;
    let xml = net::text(net::client()?.get(format!("https://lrc.red/s/{code}.ttml")))?;
    parse_ttml(&xml).map(|l| l.with_source("lrc.red"))
}

fn lrclib_result(value: &serde_json::Value, duration_ms: f64) -> Option<Lyrics> {
    if value["instrumental"].as_bool() == Some(true) {
        return Some(Lyrics { source: "LRCLIB".into(), timing: "static".into(), instrumental: true, lines: vec![] });
    }
    value["syncedLyrics"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| parse_lrc(s, duration_ms))
        .or_else(|| value["plainLyrics"].as_str().and_then(|s| parse_lrc(s, duration_ms)))
        .map(|l| l.with_source("LRCLIB"))
}

fn lrclib(track: &Track) -> Option<Lyrics> {
    let client = net::client()?;
    let duration = track.duration.round().to_string();
    let mut query = vec![("track_name", track.title.as_str()), ("artist_name", primary_artist(track))];
    if track.album != crate::library::UNKNOWN_ALBUM {
        query.push(("album_name", track.album.as_str()));
    }
    if track.duration > 0.0 {
        query.push(("duration", duration.as_str()));
    }
    let ms = track.duration * 1000.0;
    if let Some(found) = net::json(client.get("https://lrclib.net/api/get").query(&query)).and_then(|v| lrclib_result(&v, ms)) {
        return Some(found);
    }
    let results = net::json(client.get("https://lrclib.net/api/search").query(&[
        ("track_name", track.title.as_str()),
        ("artist_name", primary_artist(track)),
    ]))?;
    results
        .as_array()?
        .iter()
        .filter(|r| track.duration <= 0.0 || r["duration"].as_f64().is_some_and(|d| (d - track.duration).abs() <= 3.0))
        .filter_map(|r| lrclib_result(r, ms))
        .max_by_key(Lyrics::rank)
}

fn netease(track: &Track) -> Option<Lyrics> {
    let client = net::client()?;
    let query = format!("{} {}", track.title, primary_artist(track));
    let found = net::json(client.get("https://music.163.com/api/search/get").query(&[
        ("s", query.as_str()),
        ("type", "1"),
        ("limit", "10"),
    ]))?;
    let title = track.title.to_lowercase();
    let song = found["result"]["songs"].as_array()?.iter().find(|song| {
        let name = song["name"].as_str().unwrap_or("").to_lowercase();
        let length = song["duration"].as_f64().unwrap_or(0.0) / 1000.0;
        (name == title || name.starts_with(&title) || title.starts_with(&name))
            && (track.duration <= 0.0 || (length - track.duration).abs() <= 3.0)
    })?;
    let id = song["id"].as_u64()?.to_string();
    let lyric = net::json(client.get("https://music.163.com/api/song/lyric").query(&[
        ("id", id.as_str()),
        ("lv", "1"),
        ("kv", "1"),
        ("tv", "-1"),
    ]))?;
    if lyric["nolyric"].as_bool() == Some(true) || lyric["pureMusic"].as_bool() == Some(true) {
        return Some(Lyrics { source: "NetEase Cloud Music".into(), timing: "static".into(), instrumental: true, lines: vec![] });
    }
    let mut lyrics = parse_lrc(lyric["lrc"]["lyric"].as_str()?, track.duration * 1000.0)?.with_source("NetEase Cloud Music");
    // NetEase prepends credits ("作词 : …", "Composer: …") as timed lines.
    lyrics.lines.retain(|line| !is_credit(&line.text));
    (!lyrics.lines.is_empty()).then_some(lyrics)
}

fn is_credit(text: &str) -> bool {
    const ROLES: [&str; 22] = [
        "作词", "作曲", "编曲", "制作", "监制", "混音", "母带", "录音", "和声", "吉他", "贝斯", "鼓", "出品", "词", "曲",
        "lyricist", "lyrics by", "composer", "composed by", "producer", "arranger", "written by",
    ];
    let Some((role, _)) = text.split_once([':', '：']) else { return false };
    let role = role.trim().to_lowercase();
    role.chars().count() <= 14 && ROLES.iter().any(|r| role == *r || role.starts_with(r))
}

// ── Selection and cache ───────────────────────────────────────

#[derive(Serialize, Deserialize)]
struct Cached {
    at: u64,
    sources: Vec<String>,
    result: Option<Lyrics>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Best lyrics from `sources`, in priority order. Word-synced lyrics end the search.
pub fn fetch(track: &Track, dir: &Path, sources: &[String], online: bool, refresh: bool) -> Option<Lyrics> {
    let mut best: Option<Lyrics> = None;
    let consider = |best: &mut Option<Lyrics>, found: Lyrics| {
        if best.as_ref().is_none_or(|b| found.rank() > b.rank() || (b.lines.is_empty() && !found.lines.is_empty())) {
            *best = Some(found);
        }
    };
    if sources.iter().any(|s| s == "local") {
        if let Some(found) = local(track) {
            if found.rank() == 3 {
                return Some(found);
            }
            consider(&mut best, found);
        }
    }
    let remote: Vec<&String> = sources.iter().filter(|s| *s != "local").collect();
    if !online || remote.is_empty() {
        return best;
    }
    let key = format!("{}|{}|{}|{}", track.title, primary_artist(track), track.album, track.duration.round());
    let file = dir.join("letras-v2").join(format!("{:016x}.json", crate::art::fnv(&key)));
    let order: Vec<String> = remote.iter().map(|s| s.to_string()).collect();
    if !refresh {
        if let Some(cached) = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Cached>(&b).ok()) {
            let fresh_miss = cached.result.is_none() && now().saturating_sub(cached.at) < 86_400;
            if cached.sources == order && (cached.result.is_some() || fresh_miss) {
                if let Some(found) = cached.result {
                    consider(&mut best, found);
                }
                return best;
            }
        }
    }
    let mut found_remote: Option<Lyrics> = None;
    for source in &remote {
        let result = match source.as_str() {
            "lrcred" => lrcred(track),
            "lrclib" => lrclib(track),
            "netease" => netease(track),
            _ => None,
        };
        if let Some(found) = result {
            let done = found.rank() == 3;
            consider(&mut found_remote, found);
            if done {
                break;
            }
        }
    }
    if let Ok(bytes) = serde_json::to_vec(&Cached { at: now(), sources: order, result: found_remote.clone() }) {
        let _ = std::fs::create_dir_all(file.parent().unwrap());
        let _ = std::fs::write(&file, bytes);
    }
    if let Some(found) = found_remote {
        consider(&mut best, found);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(parse_time("1:02.5"), Some(62_500.0));
        assert_eq!(parse_time("00:01:02.5"), Some(62_500.0));
        assert_eq!(parse_time("2.25s"), Some(2_250.0));
        assert_eq!(parse_time("1500ms"), Some(1_500.0));
        assert_eq!(parse_time("x"), None);
    }

    #[test]
    fn lrc_lines_words_and_offset() {
        let lyrics = parse_lrc("[ar:Test]\n[offset:500]\n[00:02.00][00:10.00]Hola\n[00:04.00]\n[00:05.00]<00:05.00>Uno <00:05.50>dos\n", 20_000.0).unwrap();
        assert_eq!(lyrics.timing, "word");
        assert_eq!(lyrics.lines.len(), 3);
        assert_eq!(lyrics.lines[0].start, 1_500.0);
        assert_eq!(lyrics.lines[0].end, 3_500.0, "an empty line ends the previous one");
        assert_eq!(lyrics.lines[1].words.len(), 2);
        assert_eq!(lyrics.lines[1].words[0].end, 5_000.0);
        assert_eq!(lyrics.lines[1].text, "Uno dos");
        let tagged = parse_lrc("[00:01.00]v1:Porque ya no\n[00:03.00]v2: Respuesta\n[00:05.00]bg:(coro)\n[00:06.00]Time: 3:00", 9_000.0).unwrap();
        assert_eq!(tagged.lines[0].text, "Porque ya no");
        assert!(!tagged.lines[0].opposite && tagged.lines[1].opposite && tagged.lines[2].background);
        assert_eq!(tagged.lines[1].text, "Respuesta");
        assert_eq!(tagged.lines[3].text, "Time: 3:00", "ordinary colons are kept");
        let plain = parse_lrc("Primera\nSegunda", 0.0).unwrap();
        assert_eq!(plain.timing, "static");
    }

    #[test]
    fn ttml_words_syllables_background_and_duet() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div>
          <p begin="1.0" end="3.0" ttm:agent="v1"><span begin="1.0" end="1.4">Hel</span><span begin="1.4" end="1.8">lo</span> <span begin="2.0" end="3.0">world</span>
            <span ttm:role="x-bg"><span begin="2.2" end="2.8">(ooh)</span></span>
            <span ttm:role="x-translation">Hola mundo</span></p>
          <p begin="00:04.000" end="00:05.000" ttm:agent="v2"><span begin="4" end="5">Yes</span></p>
        </div></body></tt>"#;
        let lyrics = parse_ttml(xml).unwrap();
        assert_eq!(lyrics.timing, "word");
        let main = &lyrics.lines[0];
        assert_eq!(main.text, "Hello world");
        assert_eq!(main.words[0].text, "Hel");
        assert_eq!(main.words[1].text, "lo ");
        let bg = lyrics.lines.iter().find(|l| l.background).unwrap();
        assert_eq!(bg.text, "ooh");
        assert!(lyrics.lines.iter().find(|l| l.text == "Yes").unwrap().opposite);
    }
}
