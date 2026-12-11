//! Live checks against the public services. Run with: cargo test --test online -- --ignored --nocapture
use std::path::PathBuf;
use wallfy_lib::{art, library::Track, lyrics};

fn track(title: &str, artist: &str, album: &str, duration: f64, isrc: Option<&str>) -> Track {
    Track {
        id: String::new(), path: PathBuf::from("/nonexistent/x.flac"), file: String::new(),
        title: title.into(), artist: artist.into(), artists: vec![artist.into()], album: album.into(),
        album_artist: artist.into(), year: String::new(), number: 0, disc: 0, duration, bpm: None, cover: false,
        isrc: isrc.map(str::to_string), original: None,
    }
}

#[test]
#[ignore = "network"]
fn providers_answer() {
    let dir = std::env::temp_dir().join(format!("wallfy-online-{}", std::process::id()));
    let song = track("Bohemian Rhapsody", "Queen", "A Night at the Opera", 354.0, None);
    for source in ["lrcred", "lrclib", "netease"] {
        let found = lyrics::fetch(&song, &dir, &[source.to_string()], true, true);
        match &found {
            Some(l) => println!("{source}: {} · {} · {} lines · first: {:?}", l.source, l.timing, l.lines.len(), l.lines.first().map(|x| &x.text)),
            None => println!("{source}: none"),
        }
    }
    let best = lyrics::fetch(&song, &dir, &["lrcred".into(), "lrclib".into(), "netease".into()], true, true);
    println!("best: {:?}", best.as_ref().map(|l| (&l.source, &l.timing)));
    assert!(best.is_some());
    println!("artist portrait: {:?}", art::artist(&dir, "Queen"));
    println!("album cover: {:?}", art::album(&dir, "A Night at the Opera", "Queen"));
    let _ = std::fs::remove_dir_all(dir);
}
