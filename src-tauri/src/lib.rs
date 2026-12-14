//! Wallfy 2: Rust core (library, audio, preferences) behind a web interface.
mod animation;
pub mod art;
pub mod config;
mod covers;
pub mod dsp;
pub mod library;
pub mod lyrics;
mod lyric_tools;
mod media;
mod net;
mod opus;
pub mod player;
pub mod queue;
mod spectrum;
mod stats;
pub mod tempo;
pub mod themes;

use config::{Config, Override, Playlist};
use library::{key, ScanEvent, Track};
use player::{Command, Snapshot, Update};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc, LazyLock, Mutex},
};
use tauri::{Emitter, Manager, State};

pub struct App {
    dir: PathBuf,
    core: Mutex<Core>,
    player: player::Handle,
    media: Mutex<Option<media::Media>>,
    stats: Mutex<stats::Recorder>,
}

#[derive(Default)]
struct Core {
    config: Config,
    tracks: Vec<Track>,
    by_id: HashMap<String, usize>,
    scan_cancel: Option<Arc<AtomicBool>>,
    scanning: Option<(usize, usize)>,
    save_error: Option<String>,
}

impl Core {
    fn reindex(&mut self) {
        self.by_id = self.tracks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
    }
    /// Only IDs known to the library resolve to paths.
    fn path(&self, id: &str) -> Option<PathBuf> {
        self.by_id.get(id).map(|&i| self.tracks[i].path.clone())
    }
    fn paths(&self, ids: &[String]) -> Vec<PathBuf> {
        ids.iter().filter_map(|id| self.path(id)).collect()
    }
    fn track(&self, id: &str) -> Option<&Track> {
        self.by_id.get(id).map(|&i| &self.tracks[i])
    }
    /// Tracks with the user's edits applied, as the interface shows them.
    fn shown(&self) -> Vec<Track> {
        self.tracks.iter().map(|t| library::effective(t, &self.config)).collect()
    }
    fn shown_track(&self, id: &str) -> Option<Track> {
        self.track(id).map(|t| library::effective(t, &self.config))
    }
}

#[derive(Clone, Serialize)]
struct PlaylistView {
    name: String,
    tracks: Vec<String>,
    /// Changes when the custom cover changes (cache busting).
    cover: Option<String>,
}

#[derive(Clone, Serialize)]
struct OverrideView {
    title: Option<String>,
    cover: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct ConfigView {
    folder: Option<String>,
    volume: f64,
    language: String,
    theme: String,
    color_scheme: String,
    sort: u8,
    liked: Vec<String>,
    recent: Vec<String>,
    playlists: Vec<PlaylistView>,
    artist_names: BTreeMap<String, String>,
    artist_credits: BTreeMap<String, Vec<String>>,
    online_lyrics: bool,
    online_art: bool,
    lyric_sources: Vec<String>,
    overrides: BTreeMap<String, OverrideView>,
    design: serde_json::Value,
    trusted_scripts: BTreeMap<String, String>,
    ui: serde_json::Value,
    bpm_overrides: BTreeMap<String, f64>,
    equalizer: dsp::Equalizer,
    mix: player::Mix,
}

fn stamp(path: &Option<PathBuf>) -> Option<String> {
    path.as_ref().map(|p| format!("{:x}", art::fnv(&p.display().to_string())))
}

fn view(config: &Config) -> ConfigView {
    let ids = |paths: &[PathBuf]| paths.iter().map(|p| key(p)).collect();
    ConfigView {
        folder: config.folder.as_ref().map(|p| p.display().to_string()),
        volume: config.volume,
        language: config.language.clone(),
        theme: config.theme.clone(),
        color_scheme: config.color_scheme.clone(),
        sort: config.sort,
        liked: ids(&config.liked),
        recent: ids(&config.recent),
        playlists: config
            .playlists
            .iter()
            .map(|p| PlaylistView { name: p.name.clone(), tracks: ids(&p.tracks), cover: stamp(&p.cover) })
            .collect(),
        artist_names: config.artist_names.clone(),
        artist_credits: config.artist_credits.clone(),
        online_lyrics: config.online_lyrics,
        online_art: config.online_art,
        lyric_sources: config.lyric_sources.clone(),
        overrides: config
            .overrides
            .iter()
            .map(|(k, o)| (k.clone(), OverrideView { title: o.title.clone(), cover: stamp(&o.cover) }))
            .collect(),
        design: config.design.clone(),
        trusted_scripts: config.trusted_scripts.clone(),
        ui: config.ui.clone(),
        bpm_overrides: config.bpm_overrides.clone(),
        equalizer: config.equalizer.clone(),
        mix: config.mix.clone(),
    }
}

#[derive(Serialize)]
struct Init {
    config: ConfigView,
    tracks: Vec<Track>,
    scanning: Option<(usize, usize)>,
    error: Option<String>,
}

type Result<T> = std::result::Result<T, String>;

impl App {
    fn save(&self, core: &mut Core) {
        if core.save_error.is_some() {
            return; // Never overwrite a file we could not read.
        }
        if let Err(e) = core.config.save(&self.dir) {
            eprintln!("No se pudo guardar la configuración: {e}");
        }
    }
    fn edit(&self, change: impl FnOnce(&mut Core)) -> ConfigView {
        let mut core = self.core.lock().unwrap();
        change(&mut core);
        self.save(&mut core);
        view(&core.config)
    }
}

fn start_scan(app: &tauri::AppHandle) {
    let state = app.state::<App>();
    let mut core = state.core.lock().unwrap();
    let Some(folder) = core.config.folder.clone() else { return };
    if let Some(cancel) = core.scan_cancel.take() {
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let cancel = Arc::new(AtomicBool::new(false));
    core.scan_cancel = Some(cancel.clone());
    core.scanning = Some((0, 0));
    drop(core);
    let _ = app.emit("library-progress", (0, 0));
    let handle = app.clone();
    library::scan(folder, state.dir.clone(), cancel, move |event| {
        let state = handle.state::<App>();
        match event {
            ScanEvent::Progress(done, total) => {
                state.core.lock().unwrap().scanning = Some((done, total));
                let _ = handle.emit("library-progress", (done, total));
            }
            ScanEvent::Complete(mut tracks, warnings) => {
                let mut core = state.core.lock().unwrap();
                // Keep files opened from outside the folder during this session.
                let folder = core.config.folder.clone();
                for track in core.tracks.drain(..) {
                    let outside = folder.as_ref().is_none_or(|f| !track.path.starts_with(f));
                    if outside && !tracks.iter().any(|t| t.id == track.id) {
                        tracks.push(track);
                    }
                }
                core.tracks = tracks;
                core.reindex();
                core.scanning = None;
                core.scan_cancel = None;
                drop(core);
                let _ = handle.emit("library", warnings.len());
            }
            ScanEvent::Failed(error) => {
                let mut core = state.core.lock().unwrap();
                core.scanning = None;
                core.scan_cancel = None;
                drop(core);
                let _ = handle.emit("library", 0);
                let _ = handle.emit("error", error);
            }
        }
    });
}

/// Read tags for files opened from outside, add them to the session and play them.
fn open_paths(app: &tauri::AppHandle, files: Vec<PathBuf>) {
    let files: Vec<PathBuf> = files.into_iter().filter(|p| p.is_file() && library::audio_file(p)).collect();
    if files.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let tracks: Vec<Track> = files.iter().map(|p| library::read_track(p)).collect();
        let state = app.state::<App>();
        let mut core = state.core.lock().unwrap();
        for track in tracks {
            if !core.by_id.contains_key(&track.id) {
                core.tracks.push(track);
            }
        }
        core.reindex();
        drop(core);
        let _ = app.emit("library", 0);
        state.player.send(Command::Open(files));
    });
}

/// Command-line arguments: paths or file:// URIs (from file managers and launchers).
fn argument_paths(args: &[String], cwd: &std::path::Path) -> Vec<PathBuf> {
    args.iter()
        .filter(|a| !a.starts_with('-'))
        .filter_map(|a| {
            if a.starts_with("file:") {
                url::Url::parse(a).ok()?.to_file_path().ok()
            } else {
                let path = PathBuf::from(a);
                Some(if path.is_absolute() { path } else { cwd.join(path) })
            }
        })
        .collect()
}

fn focus(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[tauri::command]
async fn init(state: State<'_, App>) -> Result<Init> {
    let core = state.core.lock().unwrap();
    Ok(Init {
        config: view(&core.config),
        tracks: core.shown(),
        scanning: core.scanning,
        error: core.save_error.clone(),
    })
}

#[tauri::command]
async fn tracks(state: State<'_, App>) -> Result<Vec<Track>> {
    Ok(state.core.lock().unwrap().shown())
}

#[tauri::command]
fn set_folder(app: tauri::AppHandle, state: State<'_, App>, path: String) -> ConfigView {
    let view = state.edit(|core| {
        core.config.folder = Some(PathBuf::from(path));
        core.tracks.clear();
        core.reindex();
    });
    state.player.send(Command::Stop);
    start_scan(&app);
    view
}

#[tauri::command]
fn rescan(app: tauri::AppHandle) {
    start_scan(&app);
}

#[tauri::command]
fn open_files(app: tauri::AppHandle, paths: Vec<String>) -> Result<()> {
    let files: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    if !files.iter().any(|p| p.is_file() && library::audio_file(p)) {
        return Err("Formato no compatible. Usa FLAC, MP3, M4A, Opus, OGG o WAV.".into());
    }
    open_paths(&app, files);
    Ok(())
}

#[tauri::command]
fn play(state: State<'_, App>, id: String, pool: Vec<String>) -> Result<()> {
    let core = state.core.lock().unwrap();
    let path = core.path(&id).ok_or("Canción desconocida")?;
    let pool = core.paths(&pool);
    drop(core);
    state.player.send(Command::Play(path, pool));
    Ok(())
}

fn set_volume(state: &App, volume: f64) {
    let volume = volume.clamp(0.0, 1.0);
    state.core.lock().unwrap().config.volume = volume;
    state.player.send(Command::Volume(volume));
    if let Some(media) = state.media.lock().unwrap().as_ref() {
        media.send(media::Update::Volume(volume));
    }
}

#[tauri::command]
fn control(state: State<'_, App>, action: String, value: Option<f64>) -> Result<()> {
    let command = match action.as_str() {
        "toggle" => Command::Toggle,
        "play" => Command::Resume,
        "pause" => Command::Pause,
        "next" => Command::Next,
        "previous" => Command::Previous,
        "seek" => Command::Seek(value.ok_or("Falta la posición")?),
        "seek-by" => Command::SeekBy(value.ok_or("Falta el desplazamiento")?),
        "volume" => {
            set_volume(&state, value.ok_or("Falta el volumen")?);
            return Ok(());
        }
        "repeat" => Command::Repeat(None),
        "queue-remove" => Command::Remove(value.ok_or("Falta el índice")? as usize),
        "queue-play" => Command::PlayQueued(value.ok_or("Falta el índice")? as usize),
        other => return Err(format!("Acción desconocida: {other}")),
    };
    state.player.send(command);
    Ok(())
}

#[tauri::command]
fn shuffle(state: State<'_, App>, pool: Vec<String>) {
    let pool = state.core.lock().unwrap().paths(&pool);
    state.player.send(Command::Shuffle(Some(pool)));
}

#[tauri::command]
fn enqueue(state: State<'_, App>, ids: Vec<String>, next: bool) {
    let paths = state.core.lock().unwrap().paths(&ids);
    state.player.send(Command::Enqueue(paths, next));
}

#[tauri::command]
fn queue_move(state: State<'_, App>, from: usize, to: usize) {
    state.player.send(Command::Reorder(from, to));
}

#[tauri::command]
async fn queue(state: State<'_, App>) -> Result<Vec<String>> {
    Ok(state.player.queue().iter().map(|p| key(p)).collect())
}

#[tauri::command]
fn like(state: State<'_, App>, id: String) -> Result<ConfigView> {
    let path = state.core.lock().unwrap().path(&id).ok_or("Canción desconocida")?;
    Ok(state.edit(|core| {
        if core.config.liked.contains(&path) {
            core.config.liked.retain(|p| p != &path);
        } else {
            core.config.liked.push(path);
        }
    }))
}

#[tauri::command]
fn playlist(state: State<'_, App>, action: String, index: Option<usize>, name: Option<String>, ids: Option<Vec<String>>) -> Result<ConfigView> {
    let mut core = state.core.lock().unwrap();
    let paths = core.paths(&ids.unwrap_or_default());
    let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    let duplicate = |core: &Core, name: &str| {
        core.config.playlists.iter().enumerate().any(|(i, p)| Some(i) != index && p.name == name)
    };
    let valid = index.filter(|i| *i < core.config.playlists.len());
    match action.as_str() {
        "create" => {
            let name = name.ok_or("Escribe un nombre")?;
            if duplicate(&core, &name) {
                return Err("Ya existe una playlist con ese nombre".into());
            }
            core.config.playlists.push(Playlist { name, tracks: paths, cover: None });
        }
        "rename" => {
            let (i, name) = valid.zip(name).ok_or("Escribe un nombre")?;
            if duplicate(&core, &name) {
                return Err("Ya existe una playlist con ese nombre".into());
            }
            core.config.playlists[i].name = name;
        }
        "delete" => {
            core.config.playlists.remove(valid.ok_or("Playlist desconocida")?);
        }
        "add" => {
            let list = &mut core.config.playlists[valid.ok_or("Playlist desconocida")?].tracks;
            for path in paths {
                if !list.contains(&path) {
                    list.push(path);
                }
            }
        }
        "remove" => {
            let list = &mut core.config.playlists[valid.ok_or("Playlist desconocida")?].tracks;
            list.retain(|p| !paths.contains(p));
        }
        other => return Err(format!("Acción desconocida: {other}")),
    }
    state.save(&mut core);
    Ok(view(&core.config))
}

#[tauri::command]
fn preference(state: State<'_, App>, name: String, value: serde_json::Value) -> Result<ConfigView> {
    let text = || value.as_str().map(str::to_string).ok_or("Valor no válido");
    let flag = || value.as_bool().ok_or("Valor no válido");
    let mut core = state.core.lock().unwrap();
    match name.as_str() {
        "language" => core.config.language = text()?,
        "theme" => core.config.theme = text()?,
        "color_scheme" => core.config.color_scheme = text()?,
        "sort" => core.config.sort = value.as_u64().ok_or("Valor no válido")? as u8 % 4,
        "online_lyrics" => core.config.online_lyrics = flag()?,
        "online_art" => core.config.online_art = flag()?,
        "lyric_sources" => {
            let list: Vec<String> = serde_json::from_value(value).map_err(|e| e.to_string())?;
            core.config.lyric_sources = list
                .into_iter()
                .filter(|s| config::LYRIC_SOURCES.contains(&s.as_str()))
                .collect();
        }
        other => return Err(format!("Preferencia desconocida: {other}")),
    }
    state.save(&mut core);
    Ok(view(&core.config))
}

/// Copy an image into Wallfy's folder so it survives if the original moves.
#[tauri::command]
async fn import_image(state: State<'_, App>, path: String) -> Result<String> {
    let source = PathBuf::from(&path);
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| ["jpg", "jpeg", "png", "webp", "gif", "svg"].contains(&e.as_str()))
        .ok_or("Usa una imagen JPG, PNG, WebP, GIF o SVG")?;
    let bytes = std::fs::read(&source).map_err(|e| e.to_string())?;
    if bytes.len() > 25 << 20 {
        return Err("La imagen supera los 25 MB".into());
    }
    if extension == "svg" {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_lowercase();
        if !head.contains("<svg") {
            return Err("El archivo SVG no es válido".into());
        }
    } else {
        image::load_from_memory(&bytes).map_err(|_| "La imagen está dañada o no es compatible")?;
    }
    let dir = state.dir.join("imagenes");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let target = dir.join(format!("{stamp}.{extension}"));
    std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
    Ok(target.display().to_string())
}

/// Custom title and/or cover for `track:<id>`, `album:<album>\u0000<artist>`,
/// `artist:<name>` or `playlist:<index>`. Empty strings clear a field.
#[tauri::command]
fn set_override(
    app: tauri::AppHandle,
    state: State<'_, App>,
    key: String,
    title: Option<String>,
    cover: Option<String>,
    details: Option<TrackDetails>,
) -> Result<ConfigView> {
    let edits_tracks = key.starts_with("track:") && (title.is_some() || details.is_some());
    let clean = |value: Option<String>| value.map(|v| v.trim().to_string());
    let (title, cover) = (clean(title), clean(cover));
    let mut core = state.core.lock().unwrap();
    if let Some(index) = key.strip_prefix("playlist:") {
        let index: usize = index.parse().map_err(|_| "Playlist desconocida")?;
        let playlist = core.config.playlists.get_mut(index).ok_or("Playlist desconocida")?;
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            playlist.name = title;
        }
        if let Some(cover) = cover {
            playlist.cover = (!cover.is_empty()).then(|| PathBuf::from(cover));
        }
    } else if let Some(name) = key.strip_prefix("artist:").filter(|_| title.is_some()) {
        // Artist names keep using Wallfy 1's alias map.
        let name = name.to_string();
        match title.clone().filter(|t| !t.is_empty()) {
            Some(alias) => core.config.artist_names.insert(name, alias),
            None => core.config.artist_names.remove(&name),
        };
        if let Some(cover) = cover {
            let entry = core.config.overrides.entry(key.clone()).or_default();
            entry.cover = (!cover.is_empty()).then(|| PathBuf::from(cover));
        }
    } else {
        if !["track:", "album:", "artist:"].iter().any(|p| key.starts_with(p)) {
            return Err("Elemento desconocido".into());
        }
        let id = key.strip_prefix("track:").map(str::to_string);
        let entry = core.config.overrides.entry(key.clone()).or_default();
        if let Some(title) = title {
            entry.title = (!title.is_empty()).then_some(title);
        }
        if let Some(cover) = cover {
            entry.cover = (!cover.is_empty()).then(|| PathBuf::from(cover));
        }
        if let Some(details) = details {
            if details.reset {
                entry.title = None;
                entry.artists = None;
                entry.album = None;
                entry.album_artist = None;
                entry.year = None;
                entry.number = None;
            }
            let text = |v: Option<String>| v.map(|v| v.trim().to_string());
            if let Some(artists) = details.artists {
                let list: Vec<String> = artists.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
                entry.artists = (!list.is_empty()).then_some(list);
            }
            if let Some(v) = text(details.album) { entry.album = (!v.is_empty()).then_some(v); }
            if let Some(v) = text(details.album_artist) { entry.album_artist = (!v.is_empty()).then_some(v); }
            if let Some(v) = text(details.year) { entry.year = (!v.is_empty()).then_some(v); }
            if let Some(v) = details.number { entry.number = (v > 0).then_some(v); }
            // Edited credits replace Wallfy 1's per-track artist corrections.
            if details.reset || entry.artists.is_some() {
                if let Some(id) = &id {
                    core.config.artist_credits.remove(id);
                }
            }
        }
    }
    core.config.overrides.retain(|_, o| *o != Override::default());
    state.save(&mut core);
    let view = view(&core.config);
    drop(core);
    if edits_tracks {
        let _ = app.emit("library", 0);
    }
    Ok(view)
}

#[derive(serde::Deserialize)]
struct TrackDetails {
    #[serde(default)]
    reset: bool,
    artists: Option<Vec<String>>,
    album: Option<String>,
    album_artist: Option<String>,
    year: Option<String>,
    number: Option<u32>,
}

#[tauri::command]
fn set_ui(state: State<'_, App>, ui: serde_json::Value) -> Result<ConfigView> {
    if !ui.is_object() {
        return Err("Preferencias no válidas".into());
    }
    Ok(state.edit(|core| core.config.ui = ui))
}

#[tauri::command]
fn romanize(lines: Vec<lyrics::Line>, as_written: bool) -> Vec<Option<lyric_tools::RomanizedLine>> {
    lyric_tools::romanize(&lines, as_written)
}

#[tauri::command]
async fn translate(state: State<'_, App>, lines: Vec<String>, target: String) -> Result<Vec<String>> {
    let dir = state.dir.clone();
    tauri::async_runtime::spawn_blocking(move || lyric_tools::translate(&lines, &target, &dir))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn spectrum(bands: usize) -> Vec<f32> {
    spectrum::bands(bands)
}

#[derive(Serialize)]
struct TempoView {
    bpm: f64,
    offset: f64,
    /// "manual", "tag" or "detected".
    source: &'static str,
}

/// Tempo of a track: manual value, BPM tag, cached or freshly detected estimate.
#[tauri::command]
async fn tempo(state: State<'_, App>, id: String) -> Result<TempoView> {
    let (track, manual) = {
        let core = state.core.lock().unwrap();
        let track = core.track(&id).cloned().ok_or("Canción desconocida")?;
        (track, core.config.bpm_overrides.get(&id).copied())
    };
    if let Some(bpm) = manual {
        return Ok(TempoView { bpm, offset: 0.0, source: "manual" });
    }
    if let Some(bpm) = track.bpm {
        return Ok(TempoView { bpm, offset: 0.0, source: "tag" });
    }
    let dir = state.dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Wallfy 1's cache (tempo-v2.json) uses the same keys and format.
        if let Some(found) = cached_tempo(&dir, &id) {
            return Ok(TempoView { bpm: found.bpm, offset: found.offset, source: "detected" });
        }
        let found = tempo::detect(&track.path)?;
        store_tempo(&dir, id, found);
        Ok(TempoView { bpm: found.bpm, offset: found.offset, source: "detected" })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Cached tempo estimates (Wallfy 2's cache, then Wallfy 1's).
fn cached_tempo(dir: &std::path::Path, id: &str) -> Option<tempo::Tempo> {
    let read = |name: &str| -> Option<tempo::Tempo> {
        let bytes = std::fs::read(dir.join(name)).ok()?;
        serde_json::from_slice::<BTreeMap<String, tempo::Tempo>>(&bytes).ok()?.get(id).copied()
    };
    read("tempo-v3.json").or_else(|| read("tempo-v2.json"))
}

static TEMPO_WRITE: Mutex<()> = Mutex::new(());

fn store_tempo(dir: &std::path::Path, id: String, found: tempo::Tempo) {
    let _guard = TEMPO_WRITE.lock().unwrap();
    let path = dir.join("tempo-v3.json");
    let mut cache: BTreeMap<String, tempo::Tempo> =
        std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    cache.insert(id, found);
    if let Ok(bytes) = serde_json::to_vec(&cache) {
        let _ = std::fs::write(path, bytes);
    }
}

fn album_artist(track: &Track) -> &str {
    if track.album_artist.is_empty() { &track.artist } else { &track.album_artist }
}

/// Facts the audio engine needs to mix `current` into `next`. Never blocks on tempo
/// detection: a missing estimate starts one in the background for the next call.
fn plan_transition(handle: &tauri::AppHandle, current: &std::path::Path, next: &std::path::Path, beats: bool) -> player::Transition {
    static DETECTING: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);
    let Some(state) = handle.try_state::<App>() else { return Default::default() };
    let (a, b, manual) = {
        let core = state.core.lock().unwrap();
        let a = core.shown_track(&key(current));
        let b = core.shown_track(&key(next));
        let manual = |t: &Option<Track>| t.as_ref().and_then(|t| core.config.bpm_overrides.get(&t.id).copied().or(t.bpm));
        let manual = (manual(&a), manual(&b));
        (a, b, manual)
    };
    let (Some(a), Some(b)) = (a, b) else { return Default::default() };
    let same_album = !a.album.is_empty()
        && a.album == b.album
        && album_artist(&a) == album_artist(&b);
    let continuous = same_album
        && ((a.disc == b.disc && b.number == a.number + 1) || (b.disc == a.disc + 1 && b.number <= 1));
    let mut transition = player::Transition { continuous, ..Default::default() };
    if !beats {
        return transition;
    }
    let beat = |track: &Track, manual: Option<f64>| -> Option<player::Beat> {
        let found = cached_tempo(&state.dir, &track.id);
        match (manual, found) {
            // A manual or tagged BPM wins; the detected phase still helps if it agrees.
            (Some(bpm), found) => Some(player::Beat {
                bpm,
                offset: found.filter(|f| (f.bpm - bpm).abs() < 1.0).map(|f| f.offset),
            }),
            (None, Some(found)) if found.bpm > 0.0 => Some(player::Beat { bpm: found.bpm, offset: Some(found.offset) }),
            _ => {
                if DETECTING.lock().unwrap().insert(track.id.clone()) {
                    let (dir, id, path) = (state.dir.clone(), track.id.clone(), track.path.clone());
                    std::thread::spawn(move || {
                        if let Ok(found) = tempo::detect(&path) {
                            store_tempo(&dir, id.clone(), found);
                        }
                        DETECTING.lock().unwrap().remove(&id);
                    });
                }
                None
            }
        }
    };
    transition.outgoing = beat(&a, manual.0);
    transition.incoming = beat(&b, manual.1);
    transition
}

/// Equalizer and mixing settings. Either part may be omitted.
#[tauri::command]
fn set_audio(state: State<'_, App>, equalizer: Option<dsp::Equalizer>, mix: Option<player::Mix>) -> ConfigView {
    let mut core = state.core.lock().unwrap();
    if let Some(equalizer) = equalizer {
        let equalizer = equalizer.sanitized();
        dsp::set_equalizer(equalizer.clone());
        core.config.equalizer = equalizer;
    }
    if let Some(mix) = mix {
        let mix = mix.sanitized();
        state.player.send(Command::Mix(mix.clone()));
        core.config.mix = mix;
    }
    state.save(&mut core);
    view(&core.config)
}

#[tauri::command]
fn stats(state: State<'_, App>) -> serde_json::Value {
    serde_json::to_value(&state.stats.lock().unwrap().stats).unwrap_or_default()
}

#[tauri::command]
fn set_bpm(state: State<'_, App>, id: String, bpm: Option<f64>) -> ConfigView {
    state.edit(|core| match bpm.filter(|b| (20.0..=400.0).contains(b)) {
        Some(bpm) => {
            core.config.bpm_overrides.insert(id, bpm);
        }
        None => {
            core.config.bpm_overrides.remove(&id);
        }
    })
}

#[tauri::command]
async fn sprite(state: State<'_, App>, path: String) -> Result<animation::Sprite> {
    let dir = state.dir.clone();
    tauri::async_runtime::spawn_blocking(move || animation::sprite(&dir, std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_design(state: State<'_, App>, design: serde_json::Value) -> Result<ConfigView> {
    if !design.is_object() {
        return Err("Diseño no válido".into());
    }
    Ok(state.edit(|core| core.config.design = design))
}

#[tauri::command]
async fn lyrics(state: State<'_, App>, id: String, refresh: bool) -> Result<Option<lyrics::Lyrics>> {
    let (track, sources, online) = {
        let core = state.core.lock().unwrap();
        let track = core.shown_track(&id).ok_or("Canción desconocida")?;
        (track, core.config.lyric_sources.clone(), core.config.online_lyrics)
    };
    let dir = state.dir.clone();
    tauri::async_runtime::spawn_blocking(move || lyrics::fetch(&track, &dir, &sources, online, refresh))
        .await
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct ProviderView {
    id: &'static str,
    name: &'static str,
    online: bool,
    es: &'static str,
    en: &'static str,
}

#[tauri::command]
fn lyric_providers() -> Vec<ProviderView> {
    lyrics::PROVIDERS
        .iter()
        .map(|p| ProviderView { id: p.id, name: p.name, online: p.online, es: p.es, en: p.en })
        .collect()
}

#[tauri::command]
async fn theme_list(state: State<'_, App>) -> Result<Vec<themes::Theme>> {
    Ok(themes::list(&state.dir))
}

#[tauri::command]
async fn theme_install(state: State<'_, App>, folder: Option<String>, url: Option<String>) -> Result<Vec<String>> {
    let dir = state.dir.clone();
    tauri::async_runtime::spawn_blocking(move || match (folder, url) {
        (Some(folder), _) => themes::install_folder(&dir, std::path::Path::new(&folder)),
        (_, Some(url)) => themes::install_url(&dir, &url),
        _ => Err("Elige una carpeta o un enlace".into()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn theme_remove(state: State<'_, App>, name: String) -> Result<ConfigView> {
    themes::remove(&state.dir, &name)?;
    Ok(state.edit(|core| {
        core.config.trusted_scripts.remove(&name);
        if core.config.theme == name {
            core.config.theme = "Wallfy".into();
            core.config.color_scheme.clear();
        }
    }))
}

#[tauri::command]
fn theme_trust(state: State<'_, App>, name: String, hash: Option<String>) -> ConfigView {
    state.edit(|core| match hash {
        Some(hash) => {
            core.config.trusted_scripts.insert(name, hash);
        }
        None => {
            core.config.trusted_scripts.remove(&name);
        }
    })
}

struct CoverJob {
    app: tauri::AppHandle,
    route: String,
    size: u32,
    responder: tauri::UriSchemeResponder,
}

fn respond(responder: tauri::UriSchemeResponder, body: Option<(Vec<u8>, &str)>) {
    let response = match body {
        Some((bytes, mime)) => tauri::http::Response::builder()
            .header("Content-Type", mime)
            .header("Cache-Control", "max-age=86400")
            .body(bytes),
        None => tauri::http::Response::builder().status(404).body(Vec::new()),
    };
    responder.respond(response.unwrap());
}

/// Publish the current track to the desktop's media controls.
fn publish_track(app: &tauri::AppHandle, path: &std::path::Path) {
    let state = app.state::<App>();
    let Some(media) = state.media.lock().unwrap().clone() else { return };
    let id = key(path);
    let (title, artist, album, duration) = {
        let core = state.core.lock().unwrap();
        let Some(track) = core.shown_track(&id) else { return };
        let config = &core.config;
        let title = track.title.clone();
        let artist = track
            .artists
            .iter()
            .map(|a| config.artist_names.get(a).cloned().unwrap_or(a.clone()))
            .collect::<Vec<_>>()
            .join(", ");
        (title, artist, track.album.clone(), track.duration)
    };
    let cover = covers::resolve(app, &format!("t/{id}"), 512).and_then(|r| r.file);
    media.send(media::Update::Track { title, artist, album, duration, cover });
}

fn media_event(app: &tauri::AppHandle, event: media::MediaControlEvent) {
    use media::{MediaControlEvent as E, SeekDirection};
    let state = app.state::<App>();
    let sign = |d: SeekDirection| if matches!(d, SeekDirection::Forward) { 1.0 } else { -1.0 };
    let command = match event {
        E::Play => Command::Resume,
        E::Pause => Command::Pause,
        E::Toggle => Command::Toggle,
        E::Next => Command::Next,
        E::Previous => Command::Previous,
        E::Stop => Command::Pause,
        E::Seek(direction) => Command::SeekBy(10.0 * sign(direction)),
        E::SeekBy(direction, amount) => Command::SeekBy(amount.as_secs_f64() * sign(direction)),
        E::SetPosition(position) => Command::Seek(position.0.as_secs_f64()),
        E::SetVolume(volume) => {
            set_volume(&state, volume);
            return;
        }
        E::OpenUri(uri) => {
            open_paths(app, argument_paths(&[uri], std::path::Path::new("/")));
            return;
        }
        E::Raise => {
            focus(app);
            return;
        }
        E::Quit => {
            app.exit(0);
            return;
        }
        _ => return,
    };
    state.player.send(command);
}

/// Command-line tasks that do not open a window. Returns the exit code if one ran.
pub fn cli(args: &[String]) -> Option<i32> {
    let dir = std::env::var_os("WALLFY_CONFIG_DIR").map(PathBuf::from).or_else(|| config::directory().ok())?;
    match args.first().map(String::as_str) {
        Some("--install-theme") => {
            let mut code = 0;
            for source in &args[1..] {
                let path = std::path::Path::new(source);
                let result = if path.is_dir() { themes::install_folder(&dir, path) } else { themes::install_url(&dir, source) };
                match result {
                    Ok(names) => println!("{source}: {}", names.join(", ")),
                    Err(error) => {
                        eprintln!("{source}: {error}");
                        code = 1;
                    }
                }
            }
            Some(code)
        }
        Some("--help" | "-h") => {
            println!("Wallfy 2 — local music player\n\nwallfy [FILE…]\nwallfy --install-theme <GitHub URL | .zip URL | folder>…");
            Some(0)
        }
        _ => None,
    }
}

pub fn run() {
    let dir = config::directory().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let dir = std::env::var_os("WALLFY_CONFIG_DIR").map(PathBuf::from).unwrap_or(dir);
    tauri::Builder::default()
        // Must be first: a second launch hands its files to the running window and exits.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            focus(app);
            let paths = argument_paths(args.get(1..).unwrap_or_default(), std::path::Path::new(&cwd));
            open_paths(app, paths);
        }))
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("cover", |context, request, responder| {
            let app = context.app_handle().clone();
            // A few fixed workers: a grid of a thousand albums must not start a thousand threads.
            static POOL: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<CoverJob>>> = std::sync::OnceLock::new();
            let pool = POOL.get_or_init(|| {
                let (tx, rx) = std::sync::mpsc::channel::<CoverJob>();
                let rx = Arc::new(Mutex::new(rx));
                for _ in 0..6 {
                    let rx = rx.clone();
                    std::thread::spawn(move || loop {
                        let job = match rx.lock().unwrap().recv() {
                            Ok(job) => job,
                            Err(_) => break,
                        };
                        let found = covers::resolve(&job.app, &job.route, job.size);
                        respond(job.responder, found.map(|r| (r.bytes, r.mime)));
                    });
                }
                Mutex::new(tx)
            });
            let size = request
                .uri()
                .query()
                .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("s=")))
                .and_then(|s| s.parse().ok())
                .unwrap_or(300);
            let route = urlencoding_decode(request.uri().path());
            let _ = pool.lock().unwrap().send(CoverJob { app, route, size, responder });
        })
        .register_asynchronous_uri_scheme_protocol("theme", |context, request, responder| {
            let dir = context.app_handle().state::<App>().dir.clone();
            let path = request.uri().path().trim_start_matches('/').to_string();
            std::thread::spawn(move || {
                let decoded = path.split('/').map(urlencoding_decode).collect::<Vec<_>>().join("/");
                let found = themes::file(&dir, &decoded).and_then(|file| {
                    let mime = themes::mime(&file);
                    std::fs::read(&file).ok().map(|bytes| (bytes, mime))
                });
                respond(responder, found);
            });
        })
        .setup(move |app| {
            let (config, save_error) = match Config::load(&dir) {
                Ok(config) => (config, None),
                Err(e) => (
                    Config::default(),
                    Some(format!("Configuración dañada ({e}). No se sobrescribirá el archivo original.")),
                ),
            };
            let handle = app.handle().clone();
            dsp::set_equalizer(config.equalizer.clone());
            let planner_handle = app.handle().clone();
            let planner: player::Planner =
                Box::new(move |current, next, beats| plan_transition(&planner_handle, current, next, beats));
            let player = player::spawn(config.volume, config.mix.clone(), planner, move |update| {
                let Some(state) = handle.try_state::<App>() else { return };
                match update {
                    Update::State(snapshot) => {
                        {
                            let mut recorder = state.stats.lock().unwrap();
                            let moving = snapshot.playing && !snapshot.paused;
                            recorder.update(snapshot.current.clone().map(|id| (id, snapshot.duration)), moving);
                            recorder.save_if_needed(&state.dir, !moving);
                        }
                        let mut core = state.core.lock().unwrap();
                        if core.config.shuffle != snapshot.shuffle || core.config.repeat != snapshot.repeat {
                            core.config.shuffle = snapshot.shuffle;
                            core.config.repeat = snapshot.repeat;
                            state.save(&mut core);
                        }
                        drop(core);
                        if let Some(media) = state.media.lock().unwrap().as_ref() {
                            media.send(media::Update::Playback {
                                playing: snapshot.playing,
                                paused: snapshot.paused,
                                position: snapshot.position,
                            });
                        }
                        let _ = handle.emit::<Snapshot>("player", snapshot);
                    }
                    Update::TrackStarted(path) => {
                        // Repeat-one starts the same track again: that is a new play.
                        state.stats.lock().unwrap().restart();
                        let mut core = state.core.lock().unwrap();
                        core.config.recent.retain(|p| p != &path);
                        core.config.recent.insert(0, path.clone());
                        core.config.recent.truncate(200);
                        state.save(&mut core);
                        let view = view(&core.config);
                        drop(core);
                        let _ = handle.emit("config", view);
                        let handle = handle.clone();
                        std::thread::spawn(move || publish_track(&handle, &path));
                    }
                    Update::Error(error) => {
                        let _ = handle.emit("error", error);
                    }
                }
            });
            player.send(Command::SetShuffle(config.shuffle, None));
            player.send(Command::Repeat(Some(config.repeat)));
            let volume = config.volume;
            let recorder = stats::Recorder::load(&dir);
            app.manage(App {
                stats: Mutex::new(recorder),
                dir,
                core: Mutex::new(Core { config, save_error, ..Default::default() }),
                player,
                media: Mutex::new(None),
            });
            #[cfg(windows)]
            let hwnd = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as usize);
            #[cfg(not(windows))]
            let hwnd = None;
            let events = app.handle().clone();
            if let Some(media) = media::start(hwnd, move |event| media_event(&events, event)) {
                media.send(media::Update::Volume(volume));
                *app.state::<App>().media.lock().unwrap() = Some(media);
            }
            start_scan(app.handle());
            let args: Vec<String> = std::env::args().skip(1).collect();
            let cwd = std::env::current_dir().unwrap_or_default();
            open_paths(app.handle(), argument_paths(&args, &cwd));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            init, tracks, set_folder, rescan, open_files, play, control, shuffle, enqueue, queue_move, queue,
            like, playlist, preference, import_image, set_override, set_design, lyrics, lyric_providers,
            theme_list, theme_install, theme_remove, theme_trust, set_ui, romanize, translate, spectrum, tempo,
            set_bpm, sprite, stats, set_audio
        ])
        .run(tauri::generate_context!())
        .expect("error while running Wallfy");
}

/// Percent-decoding for theme file paths.
fn urlencoding_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if let (Some(high), Some(low)) = (bytes.get(i + 1).and_then(|&b| digit(b)), bytes.get(i + 2).and_then(|&b| digit(b))) {
                out.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
