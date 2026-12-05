use super::*;
use egui::{Event, Id, Modifiers, PointerButton, RawInput};
use std::process::Command;

#[test]
fn custom_images_are_copied_and_saved_with_frame_preferences() {
    let dir = std::env::temp_dir().join(format!("onda-image-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("original.png");
    image::RgbaImage::from_pixel(12, 12, image::Rgba([180, 130, 240, 255]))
        .save(&source)
        .unwrap();
    let mut app = PlayerApp::create(dir.join("config"), None);
    let imported = app.import_image(&source).unwrap();
    assert_ne!(imported, source);
    std::fs::remove_file(&source).unwrap();
    assert!(image::open(&imported).is_ok());
    let control = app.config.elements.entry("player.play".into()).or_default();
    control.image = Some(imported.clone());
    let card = app
        .config
        .elements
        .entry("artist:Prueba".into())
        .or_default();
    card.frame = Some(true);
    card.border_width = Some(4.0);
    card.border_color = Some([255, 120, 180]);
    card.frame_image = Some(imported.clone());
    app.persist();
    let loaded = Config::load(&dir.join("config")).unwrap();
    assert_eq!(loaded.elements["player.play"].image, Some(imported.clone()));
    assert_eq!(loaded.elements["artist:Prueba"].frame_image, Some(imported));
    assert_eq!(loaded.elements["artist:Prueba"].border_width, Some(4.0));
    std::fs::remove_dir_all(dir).unwrap();
}

fn frame(app: &mut PlayerApp, ctx: &egui::Context, events: Vec<Event>) -> egui::FullOutput {
    let modifiers = events
        .iter()
        .find_map(|event| match event {
            Event::Key { modifiers, .. } => Some(*modifiers),
            _ => None,
        })
        .unwrap_or_default();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1320.0, 920.0))),
        modifiers,
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| app.draw(ctx))
}
fn pointer(pos: egui::Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    }
}
fn drag(app: &mut PlayerApp, ctx: &egui::Context, id: Id, delta: egui::Vec2) {
    let center = ctx
        .read_response(id)
        .expect("Widget must exist")
        .rect
        .center();
    frame(app, ctx, vec![Event::PointerMoved(center)]);
    frame(app, ctx, vec![pointer(center, true)]);
    frame(app, ctx, vec![Event::PointerMoved(center + delta)]);
    frame(app, ctx, vec![pointer(center + delta, false)]);
}
fn app() -> (PlayerApp, egui::Context) {
    let mut app = PlayerApp::create(
        std::env::temp_dir().join(format!("onda-ui-{}", std::process::id())),
        None,
    );
    app.save_error = true; // A headless UI test must not write user settings.
    app.editing = true;
    app.config.layout_mode = LayoutMode::Free;
    app.inspector = false;
    let ctx = egui::Context::default();
    app.setup(&ctx);
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    (app, ctx)
}

#[test]
fn buttons_sections_and_cards_can_be_dragged_without_playing_audio() {
    let (mut app, ctx) = app();
    drag(&mut app, &ctx, Id::new("nav.songs"), vec2(0.0, 30.0));
    assert!(app.config.elements["nav.songs"].position.is_some());
    let path = PathBuf::from("/not-real/track.flac");
    app.requested_covers.insert(path.clone());
    app.tracks.push(Track {
        path: path.clone(),
        title: "Prueba".into(),
        artist: "Artista".into(),
        album: "Álbum".into(),
        duration: 60.0,
        cover: None,
        has_embedded_cover: None,
        artists: vec!["Artista".into()],
        album_artist: "Artista".into(),
        year: String::new(),
        number: 0,
        bpm: None,
    });
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let id = format!("track:{}", library::key(&path));
    drag(&mut app, &ctx, Id::new(&id), vec2(25.0, 20.0));
    assert!(app.config.elements[&id].position.is_some());
    assert!(!app.audio.active());
}

#[test]
fn resizing_and_reset_leave_the_controls_accessible() {
    let (mut app, ctx) = app();
    app.selected = Some("player.play".into());
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let original = ctx.read_response(Id::new("player.play")).unwrap().rect;
    drag(
        &mut app,
        &ctx,
        Id::new(("player.play", "size")),
        vec2(18.0, 16.0),
    );
    let size = app.config.elements["player.play"]
        .size
        .expect("Resize must be stored");
    assert!(size[0] > original.width());
    assert!(size[1] > original.height());
    app.config.elements.remove("player.play");
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let rect = ctx.read_response(Id::new("player.play")).unwrap().rect;
    assert_eq!(rect.width(), original.width());
    assert_eq!(rect.height(), original.height());
}

#[test]
fn navigation_changes_view_and_the_edit_button_can_exit_edit_mode() {
    let (mut app, ctx) = app();
    app.editing = false;
    frame(&mut app, &ctx, vec![]);
    let p = ctx
        .read_response(Id::new("nav.artists"))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(p), pointer(p, true)],
    );
    frame(&mut app, &ctx, vec![pointer(p, false)]);
    assert_eq!(app.view, View::Artists);
    app.editing = true;
    frame(&mut app, &ctx, vec![]);
    let p = ctx
        .read_response(Id::new("global.edit"))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(p), pointer(p, true)],
    );
    frame(&mut app, &ctx, vec![pointer(p, false)]);
    assert!(!app.editing);
}

#[test]
fn ordered_buttons_reorder_without_overlap_or_saved_free_positions() {
    let (mut app, ctx) = app();
    app.config.layout_mode = LayoutMode::Ordered;
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let start = ctx.read_response(Id::new("nav.songs")).unwrap().rect;
    let end = ctx.read_response(Id::new("nav.artists")).unwrap().rect;
    drag(
        &mut app,
        &ctx,
        Id::new("nav.songs"),
        end.center() - start.center(),
    );
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.config.ordered["nav.rows"][2], "nav.songs");
    let songs = ctx.read_response(Id::new("nav.songs")).unwrap().rect;
    let artists = ctx.read_response(Id::new("nav.artists")).unwrap().rect;
    assert!(!songs.intersects(artists));
    assert!(!app.audio.active());
}
#[test]
fn section_header_docks_below_library_without_losing_sections() {
    let (mut app, ctx) = app();
    app.config.layout_mode = LayoutMode::Ordered;
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let start = ctx
        .read_response(Id::new(("player", "move-section")))
        .unwrap()
        .rect
        .center();
    let library = app
        .dock_regions
        .iter()
        .find(|(id, _)| id == "library")
        .unwrap()
        .1;
    let target = pos2(library.center().x, library.bottom() - 20.0);
    drag(
        &mut app,
        &ctx,
        Id::new(("player", "move-section")),
        target - start,
    );
    frame(&mut app, &ctx, vec![]);
    assert!(app.config.dock.valid());
    assert_eq!(app.config.dock.panes().len(), 3);
    let library = app
        .dock_regions
        .iter()
        .find(|(id, _)| id == "library")
        .unwrap()
        .1;
    let player = app
        .dock_regions
        .iter()
        .find(|(id, _)| id == "player")
        .unwrap()
        .1;
    assert!(player.top() >= library.bottom());
    assert!(!player.intersects(library));
}
#[test]
fn credited_artists_have_separate_pages_and_aliases() {
    let (mut app, ctx) = app();
    let path = PathBuf::from("/not-real/artists.flac");
    app.requested_covers.insert(path.clone());
    let mut track = library::read_track(&path);
    track.artist = "A; B; C".into();
    track.artists = vec!["A".into(), "B".into(), "C".into()];
    track.album = "Album".into();
    track.album_artist = "A".into();
    app.tracks.push(track);
    app.config.artist_names.insert("B".into(), "名前".into());
    app.view = View::Artists;
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    for artist in ["A", "B", "C"] {
        assert!(ctx
            .read_response(Id::new(format!("artist:{artist}")))
            .is_some());
    }
    assert_eq!(app.artist_label("B"), "名前");
    app.artist_results.insert(
        "B".into(),
        Ok(vec![crate::artist_profiles::Profile {
            id: "fixture".into(),
            name: "Resultado de MusicBrainz".into(),
            country: None,
            kind: None,
            disambiguation: None,
        }]),
    );
    app.editing = false;
    frame(&mut app, &ctx, vec![]);
    let card = ctx
        .read_response(Id::new("artist:B"))
        .unwrap()
        .rect
        .center();
    frame(&mut app, &ctx, vec![Event::PointerMoved(card)]);
    frame(&mut app, &ctx, vec![pointer(card, true)]);
    frame(&mut app, &ctx, vec![pointer(card, false)]);
    assert!(
        matches!(&app.filter, Some(CardKind::Artist(name)) if name == "B"),
        "{:?}",
        app.filter
    );
    app.config
        .elements
        .entry("artist:B".into())
        .or_default()
        .position = Some([0.40, 0.35]);
    assert_eq!(app.filtered_tracks().len(), 1);
    let output = frame(&mut app, &ctx, vec![]);
    let portrait = ctx.read_response(Id::new("artist.hero:B")).unwrap().rect;
    let library = app
        .dock_regions
        .iter()
        .find(|(name, _)| name == "library")
        .unwrap()
        .1;
    assert!(portrait.left() - library.left() < 20.0);
    assert!(portrait.top() - library.top() < 48.0);
    assert!(app.order_regions.contains_key("artist-albums:B"));
    let response_pos = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "Resultado de MusicBrainz" => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("Profile search result should be visible");
    frame(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(response_pos),
            pointer(response_pos, true),
        ],
    );
    frame(&mut app, &ctx, vec![pointer(response_pos, false)]);
    assert_eq!(
        app.config.artist_profiles["B"].name,
        "Resultado de MusicBrainz"
    );
    let target = library.center();
    frame(&mut app, &ctx, vec![Event::PointerMoved(target)]);
    frame(
        &mut app,
        &ctx,
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -1200.0),
            modifiers: Modifiers::default(),
        }],
    );
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(app.order_regions.contains_key("artist-songs:B"));
}

#[test]
fn dropping_multiple_files_starts_first_and_queues_the_rest() {
    let dir = std::env::temp_dir().join(format!("wallfy-drop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let first = dir.join("音楽.flac");
    let second = dir.join("next.flac");
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=22050:cl=mono",
            "-t",
            "2"
        ])
        .arg(&first)
        .status()
        .unwrap()
        .success());
    std::fs::copy(&first, &second).unwrap();
    let (mut app, ctx) = app();
    app.editing = false;
    app.audio.volume = 0.0;
    for path in [&first, &second] {
        app.requested_covers.insert(path.clone());
        app.tempo_requested.insert(path.clone());
    }
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1320.0, 920.0))),
        dropped_files: vec![
            egui::DroppedFile {
                path: Some(first.clone()),
                ..Default::default()
            },
            egui::DroppedFile {
                path: Some(second.clone()),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.draw(ctx));
    let until = Instant::now() + Duration::from_secs(5);
    while !app.audio.active() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
        frame(&mut app, &ctx, vec![]);
    }
    assert_eq!(app.audio.current.as_ref(), Some(&first));
    assert_eq!(app.audio.queue.front(), Some(&second));
    assert_eq!(app.tracks.len(), 2);
    app.audio.stop();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn delete_and_undo_follow_the_customization_mode() {
    let (mut app, ctx) = app();
    app.config.layout_mode = LayoutMode::Ordered;
    app.selected = Some("player.play".into());
    app.delete_selected();
    assert!(!app.hidden("player.play"));

    let id = "decoration:test".to_owned();
    app.config.decorations.push(Decoration {
        id: id.clone(),
        section: "library".into(),
    });
    let before = app.design();
    app.edit_start = Some(before);
    app.selected = Some(id.clone());
    app.delete_selected();
    frame(&mut app, &ctx, vec![]);
    assert!(app.config.decorations.is_empty());

    let modifiers = Modifiers {
        ctrl: true,
        command: true,
        ..Default::default()
    };
    frame(
        &mut app,
        &ctx,
        vec![Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
    );
    assert_eq!(app.config.decorations[0].id, id);

    app.config.layout_mode = LayoutMode::Free;
    app.selected = Some("player.play".into());
    app.delete_selected();
    assert!(app.hidden("player.play"));
}

#[test]
fn romaji_handles_kana_and_retains_latin_text() {
    let (mut app, _) = app();
    app.config.romaji = true;
    assert_eq!(app.romanize("カナ (Live)"), "kana (Live)");
    assert_ne!(app.romanize("東京"), "東京");
}

#[test]
fn interface_text_editor_saves_typed_overrides() {
    let (mut app, ctx) = app();
    app.label_filter = "selector de archivos abierto".into();
    let render = |app: &mut PlayerApp, events: Vec<Event>, focus: bool| {
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if focus {
                        let item = ui.make_persistent_id(Id::new("Selector de archivos abierto…"));
                        ui.memory_mut(|memory| memory.request_focus(item.with(Id::new("value"))));
                    }
                    app.interface_text_settings(ui);
                });
            },
        );
    };
    render(&mut app, vec![], false);
    render(&mut app, vec![Event::Text("Elige un archivo".into())], true);
    assert_eq!(
        app.tr("Selector de archivos abierto…", "File picker is open…"),
        "Elige un archivo"
    );
}

#[test]
fn library_search_matches_words_across_metadata_and_refreshes_after_alias_edits() {
    let (mut app, _) = app();
    let mut track = library::read_track(Path::new("/not-real/search.flac"));
    track.title = "Un nuevo día".into();
    track.artist = "Ensemble".into();
    track.artists = vec!["Ensemble".into()];
    track.album = "Memorias".into();
    app.tracks.push(track);
    app.search = "memorias DÍA ensemble".into();
    assert_eq!(app.filtered_tracks().len(), 1);
    app.search = "día other".into();
    assert!(app.filtered_tracks().is_empty());
    app.config
        .artist_names
        .insert("Ensemble".into(), "Other".into());
    app.changed();
    assert_eq!(app.filtered_tracks().len(), 1);
}
