mod art;
mod cards;
mod customize;
mod docking;
mod editor;
mod icons;
mod player;
mod settings;
#[cfg(test)]
mod tests;
mod views;

use crate::{
    analysis::Tempo,
    audio::{Audio, Repeat},
    config::{Config, Decoration, FrameStyle, Language, LayoutMode, Playlist, ProgressStyle},
    layout::{Dock, Edge},
    library::{self, Scan, ScanEvent, Track},
};
use eframe::egui::{self, pos2, vec2, Color32, Rect};
use icons::Icon;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Songs,
    Albums,
    Artists,
    Playlists,
    Liked,
    Recent,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum CardKind {
    Track(PathBuf),
    Album(String, String),
    Artist(String),
    Playlist(usize),
}
#[derive(Clone)]
struct Card {
    id: String,
    title: String,
    subtitle: String,
    image: Option<PathBuf>,
    circle: bool,
    kind: CardKind,
}
enum Action {
    View(View),
    Folder,
    Open,
    Refresh,
    Shuffle,
    Repeat,
    Play,
    Previous,
    Next,
    Edit,
    Settings,
    AddMedia,
    Queue,
    Lyrics,
    NewPlaylist,
    Back,
    Sort,
    Card(CardKind),
    Like(PathBuf),
}
#[derive(Clone)]
enum DialogTarget {
    Folder,
    File,
    Image(String),
    Frame(String),
    GlobalFrame,
    Decoration(String),
    Font,
}
enum Message {
    Dialog(DialogTarget, Result<Option<PathBuf>, String>),
    OpenTracks(Vec<Track>),
    Cover(PathBuf, Option<PathBuf>),
    Tempo(PathBuf, Result<Tempo, String>),
    Lyrics(u64, PathBuf, Result<crate::lyrics::Lyrics, String>),
    ArtistPortrait(u64, Option<crate::artist_portraits::Portrait>),
    ArtistProfiles(String, Result<Vec<crate::artist_profiles::Profile>, String>),
}
#[derive(Clone)]
enum Form {
    Artist(String, String),
    Credits(PathBuf, String),
    Playlist(Option<usize>, String),
    DeletePlaylist(usize),
}

pub struct PlayerApp {
    config: Config,
    undo: Vec<serde_json::Value>,
    edit_start: Option<serde_json::Value>,
    profile_name: String,
    label_filter: String,
    element_sizes: BTreeMap<String, egui::Vec2>,
    artist_results: BTreeMap<String, Result<Vec<crate::artist_profiles::Profile>, String>>,
    artist_pending: Option<String>,
    artist_portraits: BTreeMap<u64, Option<crate::artist_portraits::Portrait>>,
    portraits_in_flight: usize,
    gallery: Option<Rc<views::Gallery>>,
    search_index: RefCell<Option<Vec<String>>>,
    artist_queries: BTreeMap<String, String>,
    lyric_picker: Option<customize::LyricPicker>,
    lyrics_line: Option<usize>,
    tap_times: Vec<Instant>,
    romaji_cache: std::cell::RefCell<BTreeMap<String, String>>,
    config_dir: PathBuf,
    save_error: bool,
    dirty: Option<Instant>,
    audio: Audio,
    tracks: Vec<Track>,
    scan: Option<Scan>,
    scanning: String,
    images: art::Images,
    requested_covers: HashSet<PathBuf>,
    cover_busy: bool,
    view: View,
    filter: Option<CardKind>,
    back_stack: Vec<(View, Option<CardKind>)>,
    search: String,
    editing: bool,
    selected: Option<String>,
    inspector: bool,
    settings_open: bool,
    settings_tab: usize,
    show_queue: bool,
    show_lyrics: bool,
    form: Option<Form>,
    toast: String,
    toast_until: Instant,
    dialog_pending: bool,
    tx: mpsc::Sender<Message>,
    rx: mpsc::Receiver<Message>,
    actions: Vec<Action>,
    element_names: BTreeMap<String, String>,
    selection_outline: Option<(Rect, Rect)>,
    current_group: Option<String>,
    order_regions: BTreeMap<String, Vec<(String, Rect)>>,
    drag_item: Option<(String, String)>,
    drag_section: Option<String>,
    dock_regions: Vec<(String, Rect)>,
    floating_drag: Option<String>,
    tempo: BTreeMap<PathBuf, Tempo>,
    tempo_requested: HashSet<PathBuf>,
    tempo_busy: bool,
    tempo_status: String,
    lyrics: Option<(PathBuf, Result<crate::lyrics::Lyrics, String>)>,
    lyrics_pending: Option<PathBuf>,
    lyrics_request: u64,
    observed_track: Option<PathBuf>,
    started: Instant,
    bridge: Option<crate::desktop::Bridge>,
    loaded_fonts: Vec<String>,
    queue_drag: Option<usize>,
    decoration_section: String,
    screenshot: Option<PathBuf>,
    screenshot_at: Instant,
    screenshot_requested: bool,
}
impl PlayerApp {
    pub fn open_editor(&mut self) {
        self.editing = true;
        self.settings_open = true;
        self.settings_tab = 1;
        self.inspector = true;
    }
    pub fn show_view(&mut self, view: &str) {
        self.view = match view {
            "albums" | "albumes" => View::Albums,
            "artists" | "artistas" => View::Artists,
            "playlists" => View::Playlists,
            "liked" => View::Liked,
            "recent" => View::Recent,
            _ => View::Songs,
        };
        self.filter = None;
    }
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        dir: PathBuf,
        screenshot: Option<PathBuf>,
    ) -> Self {
        let mut app = Self::create(dir, screenshot);
        app.setup(&cc.egui_ctx);
        app.loaded_fonts = crate::fonts::install(&cc.egui_ctx, &app.config.fonts);
        app.start_scan(&cc.egui_ctx);
        #[cfg(unix)]
        if app.screenshot.is_none() {
            match crate::desktop::Bridge::start(cc.egui_ctx.clone()) {
                Ok(bridge) => app.bridge = Some(bridge),
                Err(e) => eprintln!("MPRIS: {e}"),
            }
        }
        app
    }
    pub fn create(dir: PathBuf, screenshot: Option<PathBuf>) -> Self {
        let (config, error) = match Config::load(&dir) {
            Ok(c) => (c, None),
            Err(e) => (
                Config::default(),
                Some(format!(
                    "Configuration: {e}. The original file will not be overwritten."
                )),
            ),
        };
        let mut audio = Audio::default();
        audio.volume = config.volume;
        let (tx, rx) = mpsc::channel();
        Self {
            config,
            undo: vec![],
            edit_start: None,
            profile_name: String::new(),
            label_filter: String::new(),
            element_sizes: BTreeMap::new(),
            artist_results: BTreeMap::new(),
            artist_pending: None,
            artist_portraits: BTreeMap::new(),
            portraits_in_flight: 0,
            gallery: None,
            search_index: RefCell::new(None),
            artist_queries: BTreeMap::new(),
            lyric_picker: None,
            lyrics_line: None,
            tap_times: vec![],
            romaji_cache: Default::default(),
            config_dir: dir,
            save_error: error.is_some(),
            dirty: None,
            audio,
            tracks: vec![],
            scan: None,
            scanning: String::new(),
            images: art::Images::default(),
            requested_covers: HashSet::new(),
            cover_busy: false,
            view: View::Songs,
            filter: None,
            back_stack: vec![],
            search: String::new(),
            editing: false,
            selected: None,
            inspector: true,
            settings_open: false,
            settings_tab: 0,
            show_queue: false,
            show_lyrics: false,
            form: None,
            toast: error.unwrap_or_default(),
            toast_until: Instant::now() + Duration::from_secs(12),
            dialog_pending: false,
            tx,
            rx,
            actions: vec![],
            element_names: BTreeMap::new(),
            selection_outline: None,
            current_group: None,
            order_regions: BTreeMap::new(),
            drag_item: None,
            drag_section: None,
            dock_regions: vec![],
            floating_drag: None,
            tempo: BTreeMap::new(),
            tempo_requested: HashSet::new(),
            tempo_busy: false,
            tempo_status: String::new(),
            lyrics: None,
            lyrics_pending: None,
            lyrics_request: 0,
            observed_track: None,
            started: Instant::now(),
            bridge: None,
            loaded_fonts: vec![],
            queue_drag: None,
            decoration_section: "decorations".into(),
            screenshot,
            screenshot_at: Instant::now() + Duration::from_secs(6),
            screenshot_requested: false,
        }
    }
    fn tr(&self, es: &str, en: &str) -> String {
        self.config.labels.get(es).cloned().unwrap_or_else(|| {
            if self.config.language == Language::En {
                en.into()
            } else {
                es.into()
            }
        })
    }
    fn view_title(&self, view: View) -> String {
        match view {
            View::Songs => self.tr("Canciones", "Songs"),
            View::Albums => self.tr("Álbumes", "Albums"),
            View::Artists => self.tr("Artistas", "Artists"),
            View::Playlists => self.tr("Playlists", "Playlists"),
            View::Liked => self.tr("Favoritos", "Liked songs"),
            View::Recent => self.tr("Recientes", "Recently played"),
        }
    }
    fn color(rgb: [u8; 3]) -> Color32 {
        Color32::from_rgb(rgb[0], rgb[1], rgb[2])
    }
    fn accent(&self) -> Color32 {
        Self::color(self.config.accent)
    }
    fn text(&self) -> Color32 {
        Self::color(self.config.text)
    }
    fn muted(&self) -> Color32 {
        Self::color(self.config.muted)
    }
    fn panel(&self) -> Color32 {
        Self::color(self.config.panel)
    }
    fn background(&self) -> Color32 {
        Self::color(self.config.background)
    }
    pub fn setup(&mut self, ctx: &egui::Context) {
        ctx.set_zoom_factor(self.config.ui_scale.clamp(70, 120) as f32 / 100.0);
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = self.background();
        visuals.window_fill = self.panel();
        visuals.override_text_color = Some(self.text());
        visuals.selection.bg_fill = self.accent().gamma_multiply(0.3);
        visuals.widgets.inactive.bg_fill = self.panel().gamma_multiply(1.6);
        visuals.widgets.hovered.bg_fill = self.accent().gamma_multiply(0.25);
        ctx.set_visuals(visuals);
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = vec2(9.0, 9.0);
        style.spacing.button_padding = vec2(10.0, 7.0);
        ctx.set_style(style);
    }
    fn invalidate_library(&mut self) {
        self.gallery = None;
        *self.search_index.get_mut() = None;
    }

    fn changed(&mut self) {
        self.invalidate_library();
        self.dirty = Some(Instant::now());
    }
    fn notify(&mut self, text: impl Into<String>) {
        self.toast = text.into();
        self.toast_until = Instant::now() + Duration::from_secs(10);
    }
    fn persist(&mut self) {
        if self.save_error {
            return;
        }
        match self.config.save(&self.config_dir) {
            Ok(()) => self.dirty = None,
            Err(e) => {
                self.dirty = None;
                self.notify(format!(
                    "{}: {e}",
                    self.tr("No se pudo guardar", "Could not save")
                ));
            }
        }
    }
    fn artist_label(&self, name: &str) -> String {
        self.config
            .artist_names
            .get(name)
            .cloned()
            .unwrap_or_else(|| {
                if name == "Artista desconocido" {
                    self.tr("Artista desconocido", "Unknown artist")
                } else {
                    name.into()
                }
            })
    }
    fn artists(&self, track: &Track) -> Vec<String> {
        self.config
            .artist_credits
            .get(&library::key(&track.path))
            .cloned()
            .unwrap_or_else(|| {
                if track.artists.is_empty() {
                    library::split_artists(&track.artist)
                } else {
                    track.artists.clone()
                }
            })
    }
    fn artist_caption(&self, track: &Track) -> String {
        self.artists(track)
            .iter()
            .map(|a| self.artist_label(a))
            .collect::<Vec<_>>()
            .join(" · ")
    }
    fn current_track(&self) -> Option<Track> {
        self.audio
            .current
            .as_ref()
            .and_then(|p| self.tracks.iter().find(|t| &t.path == p))
            .cloned()
    }
    fn start_scan(&mut self, ctx: &egui::Context) {
        if let Some(folder) = &self.config.folder {
            let ctx = ctx.clone();
            self.scanning = self.tr("Leyendo biblioteca…", "Reading library…");
            self.scan = Some(library::scan(
                folder.clone(),
                self.config_dir.clone(),
                move || ctx.request_repaint(),
            ));
        }
    }
    pub fn open_files(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        let files: Vec<_> = paths
            .into_iter()
            .filter(|p| p.is_file() && library::audio_file(p))
            .collect();
        if files.is_empty() {
            self.notify(self.tr(
                "Arrastra archivos FLAC, MP3, M4A u Opus.",
                "Drop FLAC, MP3, M4A or Opus files.",
            ));
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tracks = files.iter().map(|p| library::read_track(p)).collect();
            let _ = tx.send(Message::OpenTracks(tracks));
            ctx.request_repaint();
        });
    }
    fn request_dialog(&mut self, target: DialogTarget, ctx: &egui::Context) {
        if self.dialog_pending {
            return;
        }
        self.dialog_pending = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let folder = self.config.folder.clone();
        let english = self.config.language == Language::En;
        std::thread::spawn(move || {
            let kind = match &target {
                DialogTarget::Folder => crate::platform::Picker::Folder,
                DialogTarget::File => crate::platform::Picker::Audio,
                DialogTarget::Font => crate::platform::Picker::Font,
                _ => crate::platform::Picker::Media,
            };
            let result = crate::platform::pick(kind, folder.as_deref(), english);
            let _ = tx.send(Message::Dialog(target, result));
            ctx.request_repaint();
        });
    }
    fn import_image(&self, path: &Path) -> Result<PathBuf, String> {
        if !art::supported(path) {
            return Err("JPG, PNG, GIF, WebP, MP4, WebM, MKV, MOV".into());
        }
        if art::animated(path) {
            art::dimensions(path)?;
        } else {
            image::ImageReader::open(path)
                .map_err(|e| e.to_string())?
                .with_guessed_format()
                .map_err(|e| e.to_string())?
                .into_dimensions()
                .map_err(|e| e.to_string())?;
        }
        let dir = self.config_dir.join("imagenes");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let out = dir.join(format!(
            "{stamp}.{}",
            path.extension().unwrap_or_default().to_string_lossy()
        ));
        std::fs::copy(path, &out).map_err(|e| e.to_string())?;
        Ok(out)
    }
    fn handle_dialog(&mut self, target: DialogTarget, path: PathBuf, ctx: &egui::Context) {
        match target {
            DialogTarget::Folder => {
                self.audio.stop();
                self.config.folder = Some(path);
                self.tracks.clear();
                self.filter = None;
                self.changed();
                self.persist();
                self.start_scan(ctx);
            }
            DialogTarget::File => self.open_files(vec![path], ctx),
            DialogTarget::Font => {
                if !crate::fonts::valid(&path) {
                    self.notify(self.tr("Fuente no válida.", "Invalid font file."));
                    return;
                }
                let dir = self.config_dir.join("fonts");
                if let Err(e) = std::fs::create_dir_all(&dir) {
                    self.notify(e.to_string());
                    return;
                }
                let output = dir.join(path.file_name().unwrap_or_default());
                match std::fs::copy(&path, &output) {
                    Ok(_) => {
                        self.config.fonts.push(output);
                        self.loaded_fonts = crate::fonts::install(ctx, &self.config.fonts);
                        self.changed();
                    }
                    Err(e) => self.notify(e.to_string()),
                }
            }
            target => match self.import_image(&path) {
                Ok(path) => {
                    match target {
                        DialogTarget::Image(id) => {
                            self.config.elements.entry(id).or_default().image = Some(path)
                        }
                        DialogTarget::Frame(id) => {
                            let style = self.config.elements.entry(id).or_default();
                            style.frame_image = Some(path);
                            style.frame_style = Some(FrameStyle::Media);
                            style.frame = Some(true);
                        }
                        DialogTarget::GlobalFrame => {
                            self.config.frame_image = Some(path);
                            self.config.frame_style = FrameStyle::Media;
                            self.config.frames = true;
                        }
                        DialogTarget::Decoration(section) => {
                            if section == "decorations"
                                && !self.config.dock.panes().iter().any(|p| p == "decorations")
                            {
                                self.config
                                    .dock
                                    .insert_at("library", "decorations", Edge::Bottom);
                            }
                            let id = format!(
                                "decoration:{}",
                                path.file_stem().unwrap_or_default().to_string_lossy()
                            );
                            let e = self.config.elements.entry(id.clone()).or_default();
                            e.image = Some(path);
                            e.size = Some([120.0, 120.0]);
                            self.config.decorations.push(Decoration {
                                id: id.clone(),
                                section,
                            });
                            self.selected = Some(id);
                        }
                        _ => {}
                    }
                    self.changed();
                }
                Err(e) => self.notify(e),
            },
        }
    }
    fn paths(&self) -> Vec<PathBuf> {
        self.filtered_tracks()
            .into_iter()
            .map(|t| t.path.clone())
            .collect()
    }
    fn play_track(&mut self, path: PathBuf) {
        if let Err(e) = self.audio.play(path, self.paths()) {
            self.notify(format!(
                "{}: {e}",
                self.tr("No se pudo reproducir", "Could not play")
            ));
        }
    }
    fn navigate(&mut self, kind: CardKind) {
        self.back_stack.push((self.view, self.filter.clone()));
        self.filter = Some(kind);
        self.search.clear();
    }
    fn actions(&mut self, ctx: &egui::Context) {
        for action in std::mem::take(&mut self.actions) {
            let result = match action {
                Action::View(view) => {
                    self.back_stack.push((self.view, self.filter.clone()));
                    self.view = view;
                    self.filter = None;
                    self.search.clear();
                    Ok(())
                }
                Action::Folder => {
                    self.request_dialog(DialogTarget::Folder, ctx);
                    Ok(())
                }
                Action::Open => {
                    self.request_dialog(DialogTarget::File, ctx);
                    Ok(())
                }
                Action::Refresh => {
                    self.start_scan(ctx);
                    Ok(())
                }
                Action::Shuffle => self.audio.toggle_shuffle(self.paths()),
                Action::Repeat => {
                    self.audio.cycle_repeat();
                    Ok(())
                }
                Action::Play => {
                    if self.audio.current.is_some() {
                        self.audio.toggle_pause()
                    } else if let Some(t) = self.filtered_tracks().first() {
                        self.audio.play(t.path.clone(), self.paths())
                    } else {
                        self.notify(self.tr("Elige una canción.", "Choose a track."));
                        Ok(())
                    }
                }
                Action::Previous => self.audio.previous(),
                Action::Next => self.audio.next_track(),
                Action::Edit => {
                    self.editing = !self.editing;
                    if self.editing {
                        self.settings_open = true;
                        self.settings_tab = 1;
                        self.inspector = true;
                    } else {
                        self.persist();
                    }
                    Ok(())
                }
                Action::Settings => {
                    self.settings_open = !self.settings_open;
                    self.inspector = true;
                    Ok(())
                }
                Action::AddMedia => {
                    self.request_dialog(
                        DialogTarget::Decoration(self.decoration_section.clone()),
                        ctx,
                    );
                    Ok(())
                }
                Action::Queue => {
                    self.show_queue = !self.show_queue;
                    self.show_lyrics = false;
                    Ok(())
                }
                Action::Lyrics => {
                    self.show_lyrics = !self.show_lyrics;
                    self.lyrics_line = None;
                    self.show_queue = false;
                    if self.show_lyrics {
                        self.request_lyrics(ctx);
                    }
                    Ok(())
                }
                Action::Sort => {
                    self.config.sort = (self.config.sort + 1) % 4;
                    self.changed();
                    Ok(())
                }
                Action::NewPlaylist => {
                    self.form = Some(Form::Playlist(None, String::new()));
                    Ok(())
                }
                Action::Back => {
                    if let Some((view, filter)) = self.back_stack.pop() {
                        self.view = view;
                        self.filter = filter;
                    } else {
                        self.filter = None;
                    }
                    self.search.clear();
                    Ok(())
                }
                Action::Card(CardKind::Track(path)) => {
                    self.play_track(path);
                    Ok(())
                }
                Action::Card(group) => {
                    self.navigate(group);
                    Ok(())
                }
                Action::Like(path) => {
                    if self.config.liked.contains(&path) {
                        self.config.liked.retain(|p| p != &path);
                    } else {
                        self.config.liked.push(path);
                    }
                    self.changed();
                    Ok(())
                }
            };
            if let Err(e) = result {
                self.notify(e.to_string());
            }
        }
    }
    fn poll(&mut self, ctx: &egui::Context) {
        self.images.poll(ctx);
        for error in std::mem::take(&mut self.images.errors) {
            self.notify(error);
        }
        let events: Vec<_> = self
            .scan
            .as_ref()
            .map(|s| s.receiver.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                ScanEvent::Progress(n, total) => {
                    self.scanning = format!("{} {n}/{total}", self.tr("Leyendo", "Reading"))
                }
                ScanEvent::Complete(mut tracks, warnings) => {
                    for track in self.tracks.drain(..) {
                        if !tracks.iter().any(|t| t.path == track.path) {
                            tracks.push(track);
                        }
                    }
                    self.tracks = tracks;
                    self.invalidate_library();
                    self.scanning.clear();
                    self.scan = None;
                    if !warnings.is_empty() {
                        self.notify(format!(
                            "{}: {}",
                            self.tr("Archivos omitidos", "Skipped files"),
                            warnings.len()
                        ));
                    }
                }
                ScanEvent::Failed(e) => {
                    self.scan = None;
                    self.scanning.clear();
                    self.notify(e);
                }
            }
        }
        while let Ok(message) = self.rx.try_recv() {
            match message {
                Message::OpenTracks(tracks) => {
                    let paths: Vec<_> = tracks.iter().map(|t| t.path.clone()).collect();
                    for track in tracks {
                        if !self.tracks.iter().any(|t| t.path == track.path) {
                            self.tracks.push(track);
                        }
                    }
                    self.invalidate_library();
                    if let Some(first) = paths.first() {
                        if let Err(e) = self.audio.play(first.clone(), paths) {
                            self.notify(e.to_string());
                        }
                    }
                }
                Message::Cover(path, cover) => {
                    self.cover_busy = false;
                    if let Some(t) = self.tracks.iter_mut().find(|t| t.path == path) {
                        if cover.is_some() {
                            t.cover = cover;
                            self.gallery = None;
                        }
                    }
                }
                Message::Dialog(target, result) => {
                    self.dialog_pending = false;
                    match result {
                        Ok(Some(path)) => self.handle_dialog(target, path, ctx),
                        Ok(None) => {}
                        Err(e) => self.notify(e),
                    }
                }
                Message::Tempo(path, result) => {
                    self.tempo_busy = false;
                    match result {
                        Ok(tempo) => {
                            self.tempo.insert(path.clone(), tempo);
                            self.tempo_status.clear();
                            let file = self.config_dir.join("tempo-v2.json");
                            let data: BTreeMap<_, _> = self
                                .tempo
                                .iter()
                                .map(|(p, t)| (library::key(p), t))
                                .collect();
                            if let Ok(bytes) = serde_json::to_vec(&data) {
                                let _ = std::fs::create_dir_all(&self.config_dir);
                                let _ = std::fs::write(file, bytes);
                            }
                        }
                        Err(e) => self.tempo_status = e,
                    }
                }
                Message::ArtistPortrait(key, portrait) => {
                    self.portraits_in_flight -= 1;
                    self.artist_portraits.insert(key, portrait);
                }
                Message::ArtistProfiles(artist, result) => {
                    self.artist_pending = None;
                    self.artist_results.insert(artist, result);
                }
                Message::Lyrics(request, path, result) => {
                    if request == self.lyrics_request && self.lyrics_pending.as_ref() == Some(&path)
                    {
                        self.lyrics_pending = None;
                        self.lyrics = Some((path, result));
                    }
                }
            }
        }
        if let Err(e) = self.audio.tick() {
            self.notify(e.to_string());
        }
        if self.observed_track != self.audio.current {
            let previous = self.observed_track.take();
            self.observed_track = self.audio.current.clone();
            self.lyrics = None;
            self.lyrics_pending = None;
            self.lyrics_line = None;
            self.tap_times.clear();
            if let Some(path) = previous.as_ref() {
                self.config.recent.retain(|p| p != path);
                self.config.recent.insert(0, path.clone());
                self.config.recent.truncate(100);
                self.changed();
            }
            if self.show_lyrics {
                self.request_lyrics(ctx);
            }
        }
        let tempo_settings = self.settings_open && self.settings_tab == 0;
        if std::mem::take(&mut self.images.needs_tempo) || tempo_settings {
            self.request_tempo(ctx);
        }
        let tempo = self.current_tempo();
        self.images.clock = art::AnimationClock {
            song: self.audio.current.as_ref().map(|_| self.audio.position()),
            song_advancing: self.audio.active() && !self.audio.paused,
            bpm: tempo.map(|t| t.bpm),
            offset: tempo.map(|t| t.offset).unwrap_or(0.0),
            wall: self.started.elapsed().as_secs_f64(),
        };
        self.images.sync = self.config.sync_bpm;
        self.images.beats = self.config.beats_per_loop;
        self.poll_desktop(ctx);
        if self
            .dirty
            .is_some_and(|t| t.elapsed() > Duration::from_millis(650))
        {
            self.persist();
        }
    }
    fn current_tempo(&self) -> Option<Tempo> {
        let path = self.audio.current.as_ref()?;
        if let Some(&bpm) = self.config.bpm_overrides.get(&library::key(path)) {
            return Some(Tempo {
                bpm,
                offset: 0.0,
                confidence: 1.0,
            });
        }
        if let Some(tempo) = self.tempo.get(path) {
            return Some(*tempo);
        }
        self.tracks
            .iter()
            .find(|t| &t.path == path)?
            .bpm
            .map(|bpm| Tempo {
                bpm,
                offset: 0.0,
                confidence: 1.0,
            })
    }
    fn request_tempo(&mut self, ctx: &egui::Context) {
        if self.tempo_busy {
            return;
        }
        let Some(track) = self.current_track() else {
            return;
        };
        if self.current_tempo().is_some() || !self.tempo_requested.insert(track.path.clone()) {
            return;
        }
        let cache: BTreeMap<String, Tempo> = std::fs::read(self.config_dir.join("tempo-v2.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if let Some(tempo) = cache.get(&library::key(&track.path)) {
            self.tempo.insert(track.path, *tempo);
            return;
        }
        self.tempo_busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::analysis::detect(&track.path);
            let _ = tx.send(Message::Tempo(track.path, result));
            ctx.request_repaint();
        });
    }
    fn request_lyrics(&mut self, ctx: &egui::Context) {
        let Some(track) = self.current_track() else {
            return;
        };
        if self.lyrics_pending.as_ref() == Some(&track.path)
            || self.lyrics.as_ref().is_some_and(|(p, _)| p == &track.path)
        {
            return;
        }
        self.lyrics_pending = Some(track.path.clone());
        self.lyrics_request = self.lyrics_request.wrapping_add(1);
        let request = self.lyrics_request;
        let dir = self.config_dir.clone();
        let online = self.config.online_lyrics;
        let route = self
            .config
            .lyric_routes
            .get(&library::key(&track.path))
            .copied();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::lyrics::fetch(&track, &dir, online, route);
            let _ = tx.send(Message::Lyrics(request, track.path, result));
            ctx.request_repaint();
        });
    }
    fn artist_portrait(
        &mut self,
        artist: &str,
        ctx: &egui::Context,
    ) -> Option<crate::artist_portraits::Portrait> {
        if artist.trim().is_empty() || artist == "Artista desconocido" {
            return None;
        }
        let alias = self.artist_label(artist);
        let profile = self.config.artist_profiles.get(artist);
        let key = crate::artist_portraits::key(artist, &alias, profile);
        if let Some(portrait) = self.artist_portraits.get(&key) {
            return portrait.clone();
        }
        // At most three requests, including local disk reads, and one per artist.
        if self.portraits_in_flight >= 3 {
            return None;
        }
        self.portraits_in_flight += 1;
        self.artist_portraits.insert(key, None);
        let profile = profile.cloned();
        let artist = artist.to_owned();
        let cache = self.config_dir.join("retratos");
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::artist_portraits::fetch(&cache, &artist, &alias, profile.as_ref());
            let _ = tx.send(Message::ArtistPortrait(key, result));
            ctx.request_repaint();
        });
        None
    }
    fn request_cover(&mut self, path: &Path, ctx: &egui::Context) {
        if self.cover_busy
            || self.requested_covers.contains(path)
            || self
                .tracks
                .iter()
                .find(|track| track.path == path)
                .is_some_and(|track| track.has_embedded_cover == Some(false))
        {
            return;
        }
        if !self.requested_covers.insert(path.to_path_buf()) {
            return;
        }
        self.cover_busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let path = path.to_path_buf();
        let mut hash = 0xcbf29ce484222325u64;
        for b in library::key(&path).bytes() {
            hash = (hash ^ b as u64).wrapping_mul(0x100000001b3);
        }
        let output = self
            .config_dir
            .join("caratulas")
            .join(format!("{hash:x}.png"));
        std::thread::spawn(move || {
            let cover = art::extract_cover(&path, &output).then_some(output);
            let _ = tx.send(Message::Cover(path, cover));
            ctx.request_repaint();
        });
    }
    fn snapshot(&self) -> crate::desktop::Snapshot {
        let track = self.current_track();
        crate::desktop::Snapshot {
            playing: self.audio.active(),
            paused: self.audio.paused,
            position: self.audio.position(),
            volume: self.audio.volume,
            shuffle: self.audio.shuffle,
            repeat: match self.audio.repeat {
                Repeat::Off => "None",
                Repeat::All => "Playlist",
                Repeat::One => "Track",
            }
            .into(),
            title: track.as_ref().map(|t| t.title.clone()).unwrap_or_default(),
            artists: track
                .as_ref()
                .map(|t| {
                    self.artists(t)
                        .iter()
                        .map(|a| self.artist_label(a))
                        .collect()
                })
                .unwrap_or_default(),
            album: track.as_ref().map(|t| t.album.clone()).unwrap_or_default(),
            duration: track.as_ref().map(|t| t.duration).unwrap_or(0.0),
            path: self.audio.current.clone(),
            cover: track.and_then(|t| t.cover),
            can_next: !self.audio.queue.is_empty()
                || self.audio.shuffle
                || self.audio.repeat != Repeat::Off,
        }
    }
    fn poll_desktop(&mut self, ctx: &egui::Context) {
        let commands: Vec<_> = self
            .bridge
            .as_ref()
            .map(|b| b.receiver.try_iter().collect())
            .unwrap_or_default();
        for command in commands {
            use crate::desktop::Command as C;
            let result = match command {
                C::PlayPause => self.audio.toggle_pause(),
                C::Play if !self.audio.active() || self.audio.paused => self.audio.toggle_pause(),
                C::Pause if self.audio.active() && !self.audio.paused => self.audio.toggle_pause(),
                C::Next => self.audio.next_track(),
                C::Previous => self.audio.previous(),
                C::Stop => {
                    self.audio.stop();
                    Ok(())
                }
                C::Seek(delta) => {
                    self.seek((self.audio.position() + delta).max(0.0));
                    Ok(())
                }
                C::Position(id, seconds)
                    if id == self.snapshot().id()
                        && seconds >= 0.0
                        && self.current_track().is_some_and(|t| seconds <= t.duration) =>
                {
                    self.seek(seconds);
                    Ok(())
                }
                C::Volume(v) => {
                    self.config.volume = v;
                    self.changed();
                    self.audio.set_volume(v)
                }
                C::Shuffle(v) if v != self.audio.shuffle => self.audio.toggle_shuffle(self.paths()),
                C::Repeat(value) => {
                    self.audio.repeat = match value.as_str() {
                        "Track" => Repeat::One,
                        "Playlist" => Repeat::All,
                        _ => Repeat::Off,
                    };
                    Ok(())
                }
                C::Open(path) => {
                    self.open_files(vec![path], ctx);
                    Ok(())
                }
                C::OpenFiles(paths) => {
                    self.open_files(paths, ctx);
                    Ok(())
                }
                C::Raise => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    Ok(())
                }
                C::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(e) = result {
                self.notify(e.to_string());
            }
        }
        if let Some(bridge) = &self.bridge {
            bridge.publish(self.snapshot());
        }
    }
    fn seek(&mut self, seconds: f64) {
        if let Err(e) = self.audio.seek(seconds) {
            self.notify(e.to_string());
        } else if let Some(bridge) = &self.bridge {
            bridge.seeked(seconds);
        }
    }
    fn keyboard(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            self.open_editor();
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if self.editing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
            self.undo_edit(ctx);
            return;
        }
        if self.editing && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            self.delete_selected();
            return;
        }
        if !self.editing && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.actions.push(Action::Play);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowRight)) {
            self.actions.push(Action::Next);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowLeft)) {
            self.actions.push(Action::Previous);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::O)) {
            self.actions.push(Action::Open);
        }
    }
    pub fn draw(&mut self, ctx: &egui::Context) {
        if self.editing && self.edit_start.is_none() {
            self.edit_start = Some(self.design());
        }
        self.poll(ctx);
        if ctx.input(|input| input.focused) {
            self.keyboard(ctx);
        } else {
            self.drag_item = None;
            self.drag_section = None;
            self.floating_drag = None;
            self.queue_drag = None;
        }
        self.element_names.clear();
        self.order_regions.clear();
        self.dock_regions.clear();
        self.selection_outline = None;
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            self.open_files(dropped, ctx);
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(self.background())).show(ctx,|ui|{
            let bounds=ui.max_rect().shrink(16.0);self.draw_header(ui,Rect::from_min_size(bounds.min,vec2(bounds.width(),50.0)));
            if self.editing { ui.painter().rect_stroke(ui.max_rect().shrink(2.0), 6, egui::Stroke::new(3.0_f32,self.accent()), egui::StrokeKind::Inside); let badge=self.tr("MODO PERSONALIZACIÓN","CUSTOMIZATION MODE"); ui.painter().text(pos2(bounds.center().x,bounds.top()+22.0),egui::Align2::CENTER_CENTER,badge,egui::FontId::proportional(13.0),self.accent()); }
            let stage=Rect::from_min_max(pos2(bounds.left(),bounds.top()+62.0),pos2(bounds.right(),bounds.bottom()-26.0));
            self.draw_sections(ui,stage);if self.config.layout_mode==LayoutMode::Free{self.draw_decorations(ui,"canvas",stage);}
            if let Some((rect,clip))=self.selection_outline{let p=ui.painter().with_clip_rect(clip);p.rect_stroke(rect.expand(2.0),5,egui::Stroke::new(1.5_f32,self.accent()),egui::StrokeKind::Outside);if self.editing {p.rect_filled(Rect::from_min_size(rect.max-vec2(12.0,12.0),vec2(12.0,12.0)),2,self.accent());}}
            self.finish_order_drag(ui);self.finish_dock_drag(ui,stage);
            let status=if Instant::now()<self.toast_until&&!self.toast.is_empty(){self.toast.clone()}else if !self.scanning.is_empty(){self.scanning.clone()}else if self.dialog_pending{self.tr("Selector de archivos abierto…","File picker is open…")}else if self.editing{match self.config.layout_mode{LayoutMode::Ordered=>self.tr("ORDENADO · Arrastra cabeceras para acoplar · Reordena por filas · F2: ajustes","ORDERED · Drag headers to dock · Reorder within rows · F2: settings"),LayoutMode::Free=>self.tr("LIBRE · Arrastra y redimensiona · Clic derecho para personalizar · F2: ajustes","FREE · Drag and resize · Right-click to customize · F2: settings")}}else{format!("{} {} · Wallfy",self.tracks.len(),self.tr("canciones","tracks"))};
            ui.painter().with_clip_rect(bounds).text(pos2(bounds.left(),bounds.bottom()-5.0),egui::Align2::LEFT_BOTTOM,status,egui::FontId::proportional(11.0),self.muted());
            if !ctx.input(|i|i.raw.hovered_files.is_empty()){ui.painter().rect_filled(stage,12,Color32::from_black_alpha(190));ui.painter().text(stage.center(),egui::Align2::CENTER_CENTER,self.tr("Suelta la música aquí","Drop your music here"),egui::FontId::proportional(28.0),self.accent());}
        });
        if self.settings_open && self.inspector {
            self.draw_settings(ctx);
        }
        self.draw_forms(ctx);
        self.draw_lyric_picker(ctx);
        self.actions(ctx);
        self.commit_edit(ctx);
        self.element_sizes.clear();
        if self.audio.active() && !self.audio.paused {
            let interval = if self.show_lyrics && ctx.input(|input| input.focused) {
                120
            } else {
                250
            };
            ctx.request_repaint_after(Duration::from_millis(interval));
        }
        if let Some(dirty) = self.dirty {
            ctx.request_repaint_after(Duration::from_millis(655).saturating_sub(dirty.elapsed()));
        }
        if let Some(path) = self.screenshot.clone() {
            ctx.request_repaint_after(Duration::from_millis(100));
            if !self.screenshot_requested && Instant::now() >= self.screenshot_at {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                self.screenshot_requested = true;
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = event {
                    let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                    if let Err(e) = image::save_buffer(
                        &path,
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    ) {
                        eprintln!("Screenshot: {e}");
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}
impl eframe::App for PlayerApp {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.draw(ctx);
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.dirty.is_some() {
            self.persist();
        }
        self.audio.stop();
    }
}
