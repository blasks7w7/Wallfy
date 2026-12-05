use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};
use wallfy::{
    audio::{shuffled, Audio},
    config::{Config, Element, Placement, Playlist},
    library,
};

static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "onda-test-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn old_folder_import_and_custom_design_survive_restart() {
    let temp = Temp::new();
    let folder = temp.0.join("Música con espacios");
    fs::create_dir(&folder).unwrap();
    fs::write(temp.0.join("carpeta"), folder.to_str().unwrap()).unwrap();
    let mut config = Config::load(&temp.0).unwrap();
    assert_eq!(config.folder.as_ref(), Some(&folder));
    config.sections.insert(
        "player".into(),
        Placement {
            x: 0.1,
            y: 0.1,
            w: 0.3,
            h: 0.7,
        },
    );
    config.elements.insert(
        "player.play".into(),
        Element {
            position: Some([0.2, 0.3]),
            size: Some([60.0, 60.0]),
            image: Some(folder.join("icono.png")),
            ..Default::default()
        },
    );
    config.playlists.push(Playlist {
        name: "Viaje".into(),
        tracks: vec![folder.join("Una canción.flac")],
    });
    config.save(&temp.0).unwrap();
    let loaded = Config::load(&temp.0).unwrap();
    assert_eq!(loaded.sections["player"], config.sections["player"]);
    assert_eq!(
        loaded.elements["player.play"].image,
        config.elements["player.play"].image
    );
    assert_eq!(loaded.elements["player.play"].position, Some([0.2, 0.3]));
    assert_eq!(loaded.playlists[0].tracks, config.playlists[0].tracks);
    assert!(!temp.0.join("interfaz.json.tmp").exists());
}

#[test]
fn broken_preferences_are_reported_without_overwriting() {
    let temp = Temp::new();
    fs::write(temp.0.join("interfaz.json"), b"not json").unwrap();
    assert!(Config::load(&temp.0).is_err());
    assert_eq!(fs::read(temp.0.join("interfaz.json")).unwrap(), b"not json");
}

#[test]
fn collection_is_recursive_case_insensitive_and_avoids_symlink_loops() {
    let temp = Temp::new();
    let nested = temp.0.join("Album");
    fs::create_dir(&nested).unwrap();
    for name in ["uno.MP3", "dos.flac", "tres.m4a", "cuatro.opus", "no.txt"] {
        fs::write(nested.join(name), b"").unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&temp.0, nested.join("loop")).unwrap();
    let (paths, warnings) = library::collect(&temp.0).unwrap();
    assert_eq!(paths.len(), 4);
    assert!(warnings.is_empty());
}

#[test]
fn shuffle_visits_every_song_once_and_avoids_repeat_between_cycles() {
    let pool: Vec<_> = (0..30)
        .map(|n| PathBuf::from(format!("{n}.flac")))
        .collect();
    for _ in 0..100 {
        let mut first: Vec<_> = shuffled(&pool, Some(&pool[0])).into();
        assert_ne!(first.first(), Some(&pool[0]));
        first.sort();
        let mut sorted = pool.clone();
        sorted.sort();
        assert_eq!(first, sorted);
    }
    assert!(shuffled(&[], None).is_empty());
    assert_eq!(shuffled(&pool[..1], Some(&pool[0])).len(), 1);
}

/// Exercise the real decoders, process controls and automatic advancement without producing sound.
#[test]
fn four_formats_pause_seek_advance_and_stop() {
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let temp = Temp::new();
    let mut paths = Vec::new();
    for ext in ["flac", "mp3", "m4a", "opus"] {
        let path = temp.0.join(format!("canción de prueba.{ext}"));
        assert!(Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=48000:cl=stereo",
                "-t",
                "0.6",
                "-metadata",
                "title=Canción de prueba",
                "-metadata",
                "artist=Artista de prueba",
                "-metadata",
                "album=Álbum de prueba"
            ])
            .arg(&path)
            .status()
            .unwrap()
            .success());
        let track = library::read_track(&path);
        assert_eq!(track.title, "Canción de prueba");
        assert_eq!(track.artist, "Artista de prueba");
        assert!(track.duration > 0.4);
        paths.push(path);
    }
    let mut audio = Audio::default();
    audio.play(paths[0].clone(), paths.clone()).unwrap();
    audio.toggle_pause().unwrap();
    assert!(audio.paused);
    let paused = audio.position();
    std::thread::sleep(Duration::from_millis(80));
    assert!((paused - audio.position()).abs() < 0.02);
    audio.toggle_pause().unwrap();
    assert!(!audio.paused);
    audio.seek(0.1).unwrap();
    assert!(audio.position() >= 0.1);
    let mut visited = std::collections::HashSet::new();
    let until = Instant::now() + Duration::from_secs(10);
    while audio.active() && Instant::now() < until {
        visited.insert(audio.current.clone().unwrap());
        std::thread::sleep(Duration::from_millis(30));
        audio.tick().unwrap();
    }
    assert!(
        !audio.active(),
        "Playback should finish after the sequential queue"
    );
    assert_eq!(visited.len(), 4);
    audio.toggle_shuffle(paths.clone()).unwrap();
    assert!(audio.active());
    audio.toggle_pause().unwrap();
    audio.stop();
    assert!(!audio.active());
    assert!(audio.queue.is_empty());
}

#[test]
fn credited_artists_split_without_breaking_known_punctuation() {
    assert_eq!(
        library::split_artists("A; B feat. C & D"),
        vec!["A", "B", "C", "D"]
    );
    assert_eq!(library::split_artists("A, B, C"), vec!["A", "B", "C"]);
    assert_eq!(library::split_artists("AC/DC"), vec!["AC/DC"]);
    assert_eq!(
        library::split_artists("Tyler, The Creator"),
        vec!["Tyler, The Creator"]
    );
    assert_eq!(library::split_artists("名前; A; 名前"), vec!["名前", "A"]);
}
#[test]
fn old_config_migrates_without_mutating_original() {
    let temp = Temp::new();
    let old = temp.0.join("reproductor");
    let new = temp.0.join("wallfy");
    let mut original = Config {
        folder: Some(PathBuf::from("/music/音楽")),
        ..Default::default()
    };
    original.artist_names.insert("A".into(), "Renamed".into());
    original.save(&old).unwrap();
    let bytes = fs::read(old.join("interfaz.json")).unwrap();
    let mut migrated = Config::load(&new).unwrap();
    assert_eq!(migrated.folder, original.folder);
    migrated.accent = [12, 34, 56];
    migrated.save(&new).unwrap();
    assert_eq!(fs::read(old.join("interfaz.json")).unwrap(), bytes);
    assert_eq!(Config::load(&new).unwrap().accent, [12, 34, 56]);
}
#[test]
fn repeat_modes_and_queue_editing_keep_manual_order() {
    use wallfy::audio::Repeat;
    let mut audio = Audio::default();
    for name in ["a", "b", "c"] {
        audio.enqueue(PathBuf::from(name), false);
    }
    audio.reorder_queue(0, 2);
    assert_eq!(
        audio
            .queue
            .iter()
            .map(|p| p.to_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["b", "c", "a"]
    );
    audio.enqueue(PathBuf::from("next"), true);
    assert_eq!(audio.queue[0], PathBuf::from("next"));
    audio.cycle_repeat();
    assert_eq!(audio.repeat, Repeat::All);
    audio.cycle_repeat();
    assert_eq!(audio.repeat, Repeat::One);
    audio.cycle_repeat();
    assert_eq!(audio.repeat, Repeat::Off);
}
