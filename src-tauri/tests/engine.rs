//! Plays real files on the default audio device at volume 0.
//! Run with: cargo test --test engine -- --ignored
use std::{path::PathBuf, process::Command, sync::mpsc, time::{Duration, Instant}};
use wallfy_lib::player::{self, Command as C, Update};

fn tone(dir: &std::path::Path, name: &str, freq: u32) -> PathBuf {
    let path = dir.join(name);
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("sine=frequency={freq}:duration=3")])
        .arg(&path)
        .status()
        .expect("ffmpeg")
        .success();
    assert!(ok);
    path
}

#[test]
#[ignore = "needs an audio output device and ffmpeg"]
fn plays_seeks_and_advances_without_gaps() {
    let dir = std::env::temp_dir().join(format!("wallfy-engine-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files = vec![tone(&dir, "a.flac", 440), tone(&dir, "b.mp3", 550), tone(&dir, "c.opus", 660)];
    let (tx, rx) = mpsc::channel();
    let handle = player::spawn(0.0, move |u| { let _ = tx.send(u); });
    let started = Instant::now();
    handle.send(C::Play(files[0].clone(), files.clone()));

    let mut order = vec![];
    let mut max_position = 0.0f64;
    let mut paused_seen = false;
    let mut ended = false;
    let mut errors = vec![];
    let mut seeked = false;
    let mut paused_at: Option<Instant> = None;
    while started.elapsed() < Duration::from_secs(15) {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Update::TrackStarted(p)) => order.push((p, started.elapsed())),
            Ok(Update::Error(e)) => errors.push(e),
            Ok(Update::State(s)) => {
                if order.len() == 1 { max_position = max_position.max(s.position); }
                if s.paused { paused_seen = true; }
                if !s.playing && order.len() == 3 { ended = true; break; }
            }
            Err(_) => {}
        }
        // First track: seek near the end after 0.6 s.
        if !seeked && started.elapsed() > Duration::from_millis(600) {
            handle.send(C::Seek(2.4));
            seeked = true;
        }
        // Pause briefly on the second track.
        if order.len() == 2 && paused_at.is_none() {
            handle.send(C::Pause);
            paused_at = Some(Instant::now());
        }
        if let Some(at) = paused_at {
            if at.elapsed() > Duration::from_millis(500) && at.elapsed() < Duration::from_millis(700) {
                handle.send(C::Resume);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(errors.is_empty(), "errors: {errors:?}");
    let names: Vec<_> = order.iter().map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["a.flac", "b.mp3", "c.opus"], "timeline: {order:?}");
    // The seek skipped most of track A: B starts well before A's full 3 s.
    assert!(order[1].1 < Duration::from_millis(2300), "seek did not apply: {order:?}");
    assert!(max_position >= 0.4, "position never advanced");
    assert!(paused_seen, "pause was not reported");
    assert!(ended, "the queue did not finish");
    println!("timeline: {order:?}");
}
