use super::*;
use egui::{Align2, FontId, Sense, Ui, UiBuilder};

pub(super) fn at(r: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(r.min + vec2(x, y), vec2(w.max(8.0), h.max(8.0)))
}
pub(super) struct Gallery {
    view: View,
    filter: Option<CardKind>,
    search: String,
    count: usize,
    library_len: usize,
    card_size: egui::Vec2,
    album_size: egui::Vec2,
    cards: Vec<Card>,
    albums: Vec<Card>,
    card_group: String,
    album_group: String,
}

impl PlayerApp {
    pub(super) fn filtered_tracks(&self) -> Vec<&Track> {
        let query = self.search.trim().to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        if !terms.is_empty()
            && self
                .search_index
                .borrow()
                .as_ref()
                .is_none_or(|index| index.len() != self.tracks.len())
        {
            let index = self
                .tracks
                .iter()
                .map(|track| {
                    let searchable = format!(
                        "{} {} {}",
                        track.title,
                        self.artist_caption(track),
                        track.album
                    );
                    if self.config.romaji {
                        format!(
                            "{} {}",
                            searchable.to_lowercase(),
                            self.romanize(&searchable).to_lowercase()
                        )
                    } else {
                        searchable.to_lowercase()
                    }
                })
                .collect();
            *self.search_index.borrow_mut() = Some(index);
        }
        let search_index = self.search_index.borrow();
        let mut tracks: Vec<_> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(index, track)| {
                let matches_group = match &self.filter {
                    Some(CardKind::Album(album, artist)) => {
                        &track.album == album && self.album_artist(track) == *artist
                    }
                    Some(CardKind::Artist(artist)) => self.artists(track).contains(artist),
                    Some(CardKind::Playlist(index)) => self
                        .config
                        .playlists
                        .get(*index)
                        .is_some_and(|p| p.tracks.contains(&track.path)),
                    _ => true,
                };
                let matches_view = match self.view {
                    View::Liked if self.filter.is_none() => self.config.liked.contains(&track.path),
                    View::Recent if self.filter.is_none() => {
                        self.config.recent.contains(&track.path)
                    }
                    _ => true,
                };
                let matches_search = terms.is_empty()
                    || search_index.as_ref().is_some_and(|entries| {
                        terms.iter().all(|term| entries[index].contains(term))
                    });
                (matches_group && matches_view && matches_search).then_some(track)
            })
            .collect();
        if let Some(CardKind::Playlist(index)) = self.filter {
            if let Some(playlist) = self.config.playlists.get(index) {
                tracks.sort_by_key(|t| {
                    playlist
                        .tracks
                        .iter()
                        .position(|p| p == &t.path)
                        .unwrap_or(usize::MAX)
                });
            }
        } else if self.view == View::Recent && self.filter.is_none() {
            tracks.sort_by_key(|t| {
                self.config
                    .recent
                    .iter()
                    .position(|p| p == &t.path)
                    .unwrap_or(usize::MAX)
            });
        } else if matches!(self.filter, Some(CardKind::Album(_, _))) {
            tracks.sort_by_key(|t| (t.number, t.title.to_lowercase()));
        } else {
            match self.config.sort {
                1 => tracks.sort_by_cached_key(|t| self.artist_caption(t).to_lowercase()),
                2 => tracks.sort_by_cached_key(|t| (t.album.to_lowercase(), t.number)),
                3 => tracks.sort_by(|a, b| a.duration.total_cmp(&b.duration)),
                _ => tracks.sort_by_cached_key(|t| t.title.to_lowercase()),
            }
        }
        tracks
    }
    pub(super) fn album_artist(&self, track: &Track) -> String {
        if track.album_artist.is_empty() {
            self.artists(track)
                .first()
                .cloned()
                .unwrap_or_else(|| track.artist.clone())
        } else {
            track.album_artist.clone()
        }
    }
    fn track_card(&self, t: &Track) -> Card {
        Card {
            id: format!("track:{}", library::key(&t.path)),
            title: t.title.clone(),
            subtitle: self.artist_caption(t),
            image: t.cover.clone(),
            circle: false,
            kind: CardKind::Track(t.path.clone()),
        }
    }
    fn album_cards(&self, tracks: Vec<&Track>) -> Vec<Card> {
        let mut groups: BTreeMap<(String, String), Vec<&Track>> = BTreeMap::new();
        for track in tracks {
            groups
                .entry((track.album.clone(), self.album_artist(track)))
                .or_default()
                .push(track);
        }
        groups
            .into_iter()
            .map(|((album, artist), tracks)| Card {
                id: format!("album:{}:{album}{artist}", album.len()),
                title: if album == "Sin álbum" {
                    self.tr("Sin álbum", "Unknown album")
                } else {
                    album.clone()
                },
                subtitle: format!("{} · {}", self.artist_label(&artist), tracks.len()),
                image: tracks.iter().find_map(|t| t.cover.clone()),
                circle: false,
                kind: CardKind::Album(album, artist),
            })
            .collect()
    }
    fn cards(&self, tracks: Vec<&Track>) -> Vec<Card> {
        if self.filter.is_some() || matches!(self.view, View::Songs | View::Liked | View::Recent) {
            return tracks.iter().map(|t| self.track_card(t)).collect();
        }
        match self.view {
            View::Albums => self.album_cards(tracks),
            View::Artists => {
                let mut groups: BTreeMap<String, usize> = BTreeMap::new();
                for track in tracks {
                    for artist in self.artists(track) {
                        *groups.entry(artist).or_default() += 1;
                    }
                }
                groups
                    .into_iter()
                    .map(|(artist, count)| Card {
                        id: format!("artist:{artist}"),
                        title: self.artist_label(&artist),
                        subtitle: format!("{count} {}", self.tr("canciones", "tracks")),
                        image: None,
                        circle: true,
                        kind: CardKind::Artist(artist),
                    })
                    .collect()
            }
            View::Playlists => self
                .config
                .playlists
                .iter()
                .enumerate()
                .filter(|(_, p)| p.name.to_lowercase().contains(&self.search.to_lowercase()))
                .map(|(i, p)| Card {
                    id: format!("playlist:{i}"),
                    title: p.name.clone(),
                    subtitle: format!("{} {}", p.tracks.len(), self.tr("canciones", "tracks")),
                    image: p.tracks.iter().find_map(|path| {
                        self.tracks
                            .iter()
                            .find(|t| &t.path == path)
                            .and_then(|t| t.cover.clone())
                    }),
                    circle: false,
                    kind: CardKind::Playlist(i),
                })
                .collect(),
            _ => vec![],
        }
    }
    fn gallery(&mut self) -> Rc<Gallery> {
        if let Some(gallery) = self.gallery.as_ref() {
            if gallery.view == self.view
                && gallery.filter == self.filter
                && gallery.search == self.search
                && gallery.library_len == self.tracks.len()
            {
                return Rc::clone(gallery);
            }
        }
        let tracks = self.filtered_tracks();
        let count = tracks.len();
        let (mut albums, card_group, album_group) =
            if let Some(CardKind::Artist(artist)) = &self.filter {
                (
                    self.album_cards(tracks.clone()),
                    format!("artist-songs:{artist}"),
                    format!("artist-albums:{artist}"),
                )
            } else {
                (
                    Vec::new(),
                    format!("cards:{:?}:{:?}", self.view, self.filter),
                    String::new(),
                )
            };
        let mut cards = self.cards(tracks);
        self.order(&card_group, &mut cards, |card| card.id.clone());
        self.order(&album_group, &mut albums, |card| card.id.clone());
        let max_sizes = |cards: &[Card]| {
            cards
                .iter()
                .filter_map(|card| self.config.elements.get(&card.id)?.size)
                .fold(egui::Vec2::ZERO, |largest, size| {
                    largest.max(vec2(size[0], size[1]))
                })
        };
        let gallery = Rc::new(Gallery {
            library_len: self.tracks.len(),
            card_size: max_sizes(&cards),
            album_size: max_sizes(&albums),
            view: self.view,
            filter: self.filter.clone(),
            search: self.search.clone(),
            count,
            cards,
            albums,
            card_group,
            album_group,
        });
        self.gallery = Some(Rc::clone(&gallery));
        gallery
    }

    pub(super) fn button_row(
        &mut self,
        ui: &mut Ui,
        region: Rect,
        group: &str,
        mut buttons: Vec<(&str, Icon, String, bool, Action)>,
    ) {
        self.order(group, &mut buttons, |b| b.0.into());
        self.current_group = Some(group.into());
        let base = (region.width() / buttons.len().max(1) as f32).min(62.0);
        let widths: Vec<_> = buttons
            .iter()
            .map(|button| {
                if self.config.layout_mode == LayoutMode::Ordered {
                    self.config
                        .elements
                        .get(button.0)
                        .and_then(|e| e.size)
                        .map_or(base, |size| size[0] + 4.0)
                } else {
                    base
                }
            })
            .collect();
        let total = widths.iter().sum::<f32>();
        let scale = (region.width() / total.max(1.0)).min(1.0);
        let mut x = (region.width() - total * scale) * 0.5;
        for ((id, icon, title, active, action), width) in buttons.into_iter().zip(widths) {
            let width = width * scale;
            self.button(
                ui,
                if self.config.layout_mode == LayoutMode::Free {
                    ui.max_rect()
                } else {
                    region
                },
                id,
                at(region, x + 2.0, 0.0, width - 4.0, region.height()),
                icon,
                &title,
                active,
                action,
            );
            x += width;
        }
        self.current_group = None;
    }
    pub(super) fn draw_header(&mut self, ui: &mut Ui, r: Rect) {
        self.text_element(
            ui,
            r,
            "global.brand",
            at(r, 4.0, 3.0, 190.0, 36.0),
            "Wallfy",
            27.0,
            self.text(),
        );
        let mut buttons = vec![
            (
                "global.folder",
                Icon::Folder,
                self.tr("Carpeta de música", "Music folder"),
                false,
                Action::Folder,
            ),
            (
                "global.settings",
                Icon::Settings,
                self.tr("Ajustes", "Settings"),
                self.settings_open,
                Action::Settings,
            ),
        ];
        if self.editing {
            buttons.insert(
                0,
                (
                    "global.add",
                    Icon::Plus,
                    self.tr("Añadir imagen, GIF o vídeo", "Add image, GIF or video"),
                    false,
                    Action::AddMedia,
                ),
            );
            buttons.push((
                "global.edit",
                Icon::Check,
                self.tr("Terminar ajuste", "Finish adjusting"),
                true,
                Action::Edit,
            ));
        }
        let width = buttons.len() as f32 * 48.0;
        self.button_row(
            ui,
            at(r, r.width() - width, 0.0, width, 42.0),
            "header.controls",
            buttons,
        );
    }
    pub(super) fn draw_navigation(&mut self, ui: &mut Ui, r: Rect) {
        let mut items = vec![
            (View::Songs, Icon::Music, "nav.songs"),
            (View::Albums, Icon::Album, "nav.albums"),
            (View::Artists, Icon::Artist, "nav.artists"),
            (View::Playlists, Icon::Playlist, "nav.playlists"),
            (View::Liked, Icon::Heart, "nav.liked"),
            (View::Recent, Icon::Clock, "nav.recent"),
        ];
        self.order("nav.rows", &mut items, |i| i.2.into());
        self.current_group = Some("nav.rows".into());
        let height = ((r.height() - 110.0) / 6.0).clamp(32.0, 62.0);
        let viewport = Rect::from_min_max(
            r.min,
            pos2(r.right(), (r.bottom() - 58.0).max(r.top() + 12.0)),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt("navigation-scroll")
                .max_rect(viewport),
        );
        child.set_clip_rect(viewport.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let ordered = self.config.layout_mode == LayoutMode::Ordered;
                let heights: Vec<_> = items
                    .iter()
                    .map(|item| {
                        if ordered {
                            self.config
                                .elements
                                .get(item.2)
                                .and_then(|e| e.size)
                                .map_or(height, |size| size[1] + 8.0)
                        } else {
                            height
                        }
                    })
                    .collect();
                let (canvas, _) = ui.allocate_exact_size(
                    vec2(ui.available_width(), heights.iter().sum::<f32>() + 8.0),
                    Sense::hover(),
                );
                let mut y = 8.0;
                for ((view, icon, id), height) in items.into_iter().zip(heights) {
                    let width = if ordered {
                        canvas.width()
                    } else {
                        canvas.width().min(58.0)
                    };
                    self.button(
                        ui,
                        if self.config.layout_mode == LayoutMode::Free {
                            r
                        } else {
                            canvas
                        },
                        id,
                        at(
                            canvas,
                            (canvas.width() - width) * 0.5,
                            y,
                            width,
                            if ordered
                                && self
                                    .config
                                    .elements
                                    .get(id)
                                    .is_some_and(|e| e.size.is_some())
                            {
                                height - 8.0
                            } else {
                                (height - 8.0).min(48.0)
                            },
                        ),
                        icon,
                        &self.view_title(view),
                        self.view == view && self.filter.is_none(),
                        Action::View(view),
                    );
                    y += height;
                }
            });
        self.current_group = None;
        self.button_row(
            ui,
            at(r, 0.0, r.height() - 48.0, r.width(), 42.0),
            "nav.utilities",
            vec![
                (
                    "nav.open",
                    Icon::Plus,
                    self.tr("Abrir archivo", "Open track"),
                    false,
                    Action::Open,
                ),
                (
                    "nav.refresh",
                    Icon::Refresh,
                    self.tr("Actualizar biblioteca", "Refresh library"),
                    false,
                    Action::Refresh,
                ),
            ],
        );
    }
    pub(super) fn draw_library(&mut self, ui: &mut Ui, r: Rect) {
        if r.height() < 190.0 {
            ui.label(self.tr(
                "Amplía el panel para ver la biblioteca.",
                "Enlarge the panel to view the library.",
            ));
            return;
        }
        let artist = if let Some(CardKind::Artist(name)) = &self.filter {
            Some(name.clone())
        } else {
            None
        };
        let title = match &self.filter {
            Some(CardKind::Album(name, _)) => name.clone(),
            Some(CardKind::Artist(name)) => self.artist_label(name),
            Some(CardKind::Playlist(i)) => self
                .config
                .playlists
                .get(*i)
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            _ => self.view_title(self.view),
        };
        let hero = artist.is_some();
        let text_x = if hero { 96.0 } else { 4.0 };
        if let Some(name) = &artist {
            let id = format!("artist.hero:{name}");
            let shared_id = format!("artist:{name}");
            let (rect, response) = self.element(ui, &id, at(r, 4.0, 4.0, 80.0, 80.0), r);
            self.element_names
                .insert(id.clone(), self.artist_label(name));
            if !self.hidden(&id) {
                let image = self
                    .config
                    .elements
                    .get(&id)
                    .and_then(|e| e.image.clone())
                    .or_else(|| {
                        self.config
                            .elements
                            .get(&shared_id)
                            .and_then(|e| e.image.clone())
                    });
                let portrait = if image.is_none() {
                    self.artist_portrait(name, ui.ctx())
                } else {
                    None
                };
                let image =
                    image.or_else(|| portrait.as_ref().map(|portrait| portrait.path.clone()));
                if let Some(texture) = image.and_then(|path| self.images.texture(ui.ctx(), &path)) {
                    art::paint_image(ui.painter(), texture, rect, true);
                } else {
                    art::placeholder(ui.painter(), rect, name, true);
                }
                response.context_menu(|ui| {
                    if let Some(portrait) = &portrait {
                        ui.hyperlink_to(
                            self.tr("Fuente de la foto", "Photo source"),
                            &portrait.source,
                        );
                    }
                    if ui
                        .button(self.tr("Cambiar retrato", "Change portrait"))
                        .clicked()
                    {
                        self.request_dialog(DialogTarget::Image(id.clone()), ui.ctx());
                        ui.close();
                    }
                    if ui
                        .button(self.tr("Cambiar nombre", "Rename artist"))
                        .clicked()
                    {
                        self.form = Some(Form::Artist(name.clone(), self.artist_label(name)));
                        ui.close();
                    }
                });
            }
        }
        self.text_element(
            ui,
            r,
            &artist.as_ref().map_or_else(
                || "library.title".into(),
                |name| format!("artist.title:{name}"),
            ),
            at(r, text_x, 5.0, (r.width() - text_x - 82.0).max(80.0), 42.0),
            &title,
            25.0,
            self.text(),
        );
        let mut tools = Vec::new();
        if !self.back_stack.is_empty() || self.filter.is_some() {
            tools.push((
                "library.back",
                Icon::Previous,
                self.tr("Atrás", "Back"),
                false,
                Action::Back,
            ));
        }
        if self.view == View::Playlists && self.filter.is_none() {
            tools.push((
                "library.new-playlist",
                Icon::Plus,
                self.tr("Crear playlist", "Create playlist"),
                false,
                Action::NewPlaylist,
            ));
        }
        let sort = self.tr(
            "Orden: título / artista / álbum / duración",
            "Sort: title / artist / album / duration",
        );
        tools.push((
            "library.sort",
            Icon::Sort,
            format!("{sort} ({})", self.config.sort + 1),
            false,
            Action::Sort,
        ));
        let tool_width = tools.len() as f32 * 36.0;
        self.button_row(
            ui,
            at(r, r.width() - tool_width, 0.0, tool_width, 34.0),
            "library.tools",
            tools,
        );
        let (search, _) = self.element(
            ui,
            "library.search",
            at(r, 4.0, 94.0, r.width() - 8.0, 36.0),
            r,
        );
        self.element_names
            .insert("library.search".into(), self.tr("Buscador", "Search field"));
        if self.hidden("library.search") {
        } else if self.editing {
            ui.painter().rect_filled(search, 6, self.background());
            ui.painter().text(
                search.left_center() + vec2(10.0, 0.0),
                Align2::LEFT_CENTER,
                self.caption(
                    "library.search",
                    &self.tr("Buscar en tu colección…", "Search your collection…"),
                ),
                FontId::proportional(13.0),
                self.muted(),
            );
        } else {
            let hint = self.tr(
                "Buscar canción, artista o álbum…",
                "Search songs, artists or albums…",
            );
            let hint = self.caption("library.search", &hint);
            ui.put(
                search,
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(hint)
                    .margin(vec2(10.0, 9.0)),
            );
        }
        let gallery = self.gallery();
        let description = if !self.scanning.is_empty() {
            self.scanning.clone()
        } else {
            format!(
                "{} {}",
                gallery.count,
                self.tr("canciones en tu colección", "tracks in your collection")
            )
        };
        self.text_element(
            ui,
            r,
            &artist.as_ref().map_or_else(
                || "library.description".into(),
                |name| format!("artist.description:{name}"),
            ),
            at(r, text_x, 54.0, r.width() - text_x - 6.0, 24.0),
            &description,
            12.0,
            self.muted(),
        );
        if self.hidden("library.grid") {
            return;
        }
        let (scroll, _) = self.element(
            ui,
            "library.grid",
            at(r, 0.0, 146.0, r.width(), r.height() - 146.0),
            r,
        );
        self.element_names
            .insert("library.grid".into(), self.tr("Cuadrícula", "Grid"));
        let mut child = ui.new_child(UiBuilder::new().id_salt("library-content").max_rect(scroll));
        child.set_clip_rect(scroll.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(("library-scroll",format!("{:?}",self.view),title)).auto_shrink([false,false]).show(&mut child,|ui|{
            if let Some(artist)=artist{
                self.draw_artist_profile(ui, &artist);
                ui.heading(self.tr("Álbumes","Albums"));ui.add_space(8.0);self.grid(ui,&gallery.album_group,&gallery.albums,gallery.album_size);
                ui.add_space(18.0);ui.heading(self.tr("Canciones","Songs"));ui.add_space(8.0);self.grid(ui,&gallery.card_group,&gallery.cards,gallery.card_size);
            }else{
                if gallery.cards.is_empty(){ui.add_space(40.0);ui.heading(self.tr("Tu colección empieza aquí.","Your collection starts here."));ui.label(if self.view==View::Playlists{self.tr("Crea una playlist con + y añade canciones desde su menú contextual.","Create a playlist with + and add tracks from their context menu.")}else{self.tr("Elige una carpeta o arrastra archivos de música a la ventana.","Choose a folder or drop music files onto the window.")});}
                self.grid(ui,&gallery.card_group,&gallery.cards,gallery.card_size);
            }
        });
    }
    fn draw_artist_profile(&mut self, ui: &mut Ui, artist: &str) {
        ui.push_id(("artist-profile", artist), |ui| {
            ui.heading(self.tr("Perfil de artista", "Artist profile"));
            if let Some(profile) = self.config.artist_profiles.get(artist).cloned() {
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(
                        &profile.name,
                        format!("https://musicbrainz.org/artist/{}", profile.id),
                    );
                    let details = [profile.kind, profile.country, profile.disambiguation]
                        .into_iter()
                        .flatten()
                        .filter(|text| !text.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if !details.is_empty() {
                        ui.weak(details);
                    }
                    if ui
                        .small_button(self.tr("Cambiar perfil", "Change profile"))
                        .clicked()
                    {
                        self.config.artist_profiles.remove(artist);
                        self.changed();
                    }
                });
                return;
            }
            let busy = self.artist_pending.is_some();
            let mut query = self
                .artist_queries
                .get(artist)
                .cloned()
                .unwrap_or_else(|| artist.into());
            let mut search = !busy && !self.artist_results.contains_key(artist);
            ui.horizontal_wrapped(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut query)
                        .id_salt("search")
                        .desired_width(180.0)
                        .hint_text(self.tr("Nombre en MusicBrainz", "Name in MusicBrainz")),
                );
                search |= !busy
                    && (response.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                search |= ui
                    .add_enabled(
                        !busy && !query.trim().is_empty(),
                        egui::Button::new(self.tr("Buscar en MusicBrainz", "Search MusicBrainz")),
                    )
                    .clicked();
                if response.changed() {
                    self.artist_queries.insert(artist.into(), query.clone());
                }
            });
            if search && !query.trim().is_empty() {
                let artist = artist.to_owned();
                let query_for_worker = query.clone();
                self.artist_pending = Some(artist.clone());
                let tx = self.tx.clone();
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let result = crate::artist_profiles::search(query_for_worker.trim());
                    let _ = tx.send(Message::ArtistProfiles(artist, result));
                    ctx.request_repaint();
                });
            }
            if self.artist_pending.as_deref() == Some(artist) {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.tr(
                        "Buscando perfil en MusicBrainz…",
                        "Looking up artist in MusicBrainz…",
                    ));
                });
            } else if let Some(result) = self.artist_results.get(artist).cloned() {
                match result {
                    Ok(profiles) if !profiles.is_empty() => {
                        for profile in profiles {
                            let details =
                                [&profile.kind, &profile.country, &profile.disambiguation]
                                    .into_iter()
                                    .filter_map(Option::as_deref)
                                    .filter(|text| !text.is_empty());
                            let name = std::iter::once(profile.name.as_str())
                                .chain(details)
                                .collect::<Vec<_>>()
                                .join(" · ");
                            if ui.button(name).clicked() {
                                self.config.artist_profiles.insert(artist.into(), profile);
                                self.changed();
                            }
                        }
                    }
                    Ok(_) => {
                        ui.weak(self.tr(
                            "Sin resultados. Prueba con otro nombre o alias.",
                            "No results. Try another name or alias.",
                        ));
                    }
                    Err(error) => {
                        ui.weak(format!(
                            "{} {error}",
                            self.tr("Falló la búsqueda.", "Search failed.")
                        ));
                        if let Ok(mut url) = url::Url::parse("https://musicbrainz.org/search") {
                            url.query_pairs_mut()
                                .append_pair("query", &query)
                                .append_pair("type", "artist")
                                .append_pair("method", "indexed");
                            ui.hyperlink_to(
                                self.tr("Abrir búsqueda en el navegador", "Open search in browser"),
                                url.as_str(),
                            );
                        }
                    }
                }
            }
        });
    }
    fn grid(&mut self, ui: &mut Ui, group: &str, cards: &[Card], custom_size: egui::Vec2) {
        let width = ui.available_width().max(30.0);
        let ordered = self.config.layout_mode == LayoutMode::Ordered;
        let cell_width = if ordered {
            self.config.card_width.max(custom_size.x)
        } else {
            self.config.card_width
        };
        let columns = ((width + 14.0) / (cell_width + 14.0)).floor().max(1.0) as usize;
        let card_width = ((width - 14.0 * (columns - 1) as f32) / columns as f32).max(28.0);
        let card_height = if ordered {
            (card_width + 62.0).max(custom_size.y)
        } else {
            card_width + 62.0
        };
        let height = cards.len().div_ceil(columns) as f32 * (card_height + 16.0);
        let height = if self.config.layout_mode == LayoutMode::Free {
            height + 160.0
        } else {
            height
        };
        let (canvas, _) = ui.allocate_exact_size(vec2(width, height.max(1.0)), Sense::hover());
        self.current_group = Some(group.into());
        let clip = ui.clip_rect();
        let row_height = card_height + 16.0;
        let first = if ordered && !self.editing {
            ((clip.top() - canvas.top()) / row_height).floor().max(0.0) as usize * columns
        } else {
            0
        };
        let last = if ordered && !self.editing {
            (((clip.bottom() - canvas.top()) / row_height)
                .ceil()
                .max(0.0) as usize
                * columns)
                .min(cards.len())
        } else {
            cards.len()
        };
        for (index, card) in cards.iter().enumerate().take(last).skip(first) {
            let rect = at(
                canvas,
                (index % columns) as f32 * (card_width + 14.0),
                (index / columns) as f32 * (card_height + 16.0),
                card_width,
                card_height,
            );
            if !self.editing
                && !ui.is_rect_visible(rect)
                && (ordered || !self.config.elements.contains_key(&card.id))
            {
                continue;
            }
            self.draw_card(ui, canvas, card, rect);
        }
        self.current_group = None;
    }
}
