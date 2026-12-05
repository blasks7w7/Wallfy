use super::views::at;
use super::*;
use egui::{Align2, FontId, Sense, Stroke, StrokeKind, Ui, UiBuilder};

impl PlayerApp {
    pub(super) fn draw_player(&mut self, ui: &mut Ui, r: Rect) {
        if r.height() < 280.0 || r.width() < 110.0 {
            ui.label(self.tr("Amplía el reproductor.", "Enlarge the player."));
            return;
        }
        let track = self.current_track();
        let ordered = self.config.layout_mode == LayoutMode::Ordered;
        let lane = |ids: &[&str], base: f32| {
            if ordered {
                ids.iter()
                    .filter_map(|id| self.config.elements.get(*id)?.size)
                    .map(|size| size[1])
                    .fold(base, f32::max)
            } else {
                base
            }
        };
        let mut heights = [
            lane(&["player.progress"], 44.0),
            lane(&["player.previous", "player.play", "player.next"], 48.0),
            lane(
                &[
                    "player.shuffle",
                    "player.repeat",
                    "player.queue",
                    "player.lyrics",
                    "player.like",
                ],
                34.0,
            ),
            lane(&["player.volume"], 30.0),
        ];
        let total = heights.iter().sum::<f32>();
        let factor = ((r.height() - 135.0) / total).min(1.0);
        for height in &mut heights {
            *height *= factor;
        }
        let [progress_height, transport_height, tools_height, volume_height] = heights;
        let controls_y = r.height() - heights.iter().sum::<f32>() - 50.0;
        let transport_y = controls_y + progress_height + 12.0;
        let tools_y = transport_y + transport_height + 11.0;
        let volume_y = tools_y + tools_height + 16.0;
        let upper = at(r, 0.0, 0.0, r.width(), controls_y - 10.0);
        if self.show_queue {
            self.draw_queue(ui, upper);
        } else if self.show_lyrics {
            self.draw_lyrics(ui, upper);
        } else {
            let title = track
                .as_ref()
                .map(|t| t.title.clone())
                .unwrap_or_else(|| self.tr("Tu próxima canción", "Your next song"));
            let size = r.width().min((upper.height() - 74.0).max(0.0));
            let default = at(upper, (upper.width() - size) * 0.5, 0.0, size, size);
            let (rect, response) = self.element(ui, "player.cover", default, r);
            self.element_names.insert(
                "player.cover".into(),
                self.tr("Portada actual", "Current cover"),
            );
            if size >= 55.0 && !self.hidden("player.cover") {
                let picture = self.paint_frame(ui, "player.cover", rect, &title);
                let card_id = track
                    .as_ref()
                    .map(|t| format!("track:{}", library::key(&t.path)));
                let custom = self
                    .config
                    .elements
                    .get("player.cover")
                    .and_then(|e| e.image.clone())
                    .or_else(|| {
                        card_id
                            .as_ref()
                            .and_then(|id| self.config.elements.get(id))
                            .and_then(|e| e.image.clone())
                    });
                let path = custom.or_else(|| track.as_ref().and_then(|t| t.cover.clone()));
                if let Some(texture) = path.and_then(|path| self.images.texture(ui.ctx(), &path)) {
                    art::paint_image(ui.painter(), texture, picture, false);
                } else {
                    art::placeholder(ui.painter(), picture, &title, false);
                }
                if let Some(track) = &track {
                    if track.cover.is_none() {
                        self.request_cover(&track.path, ui.ctx());
                    }
                }
                response.context_menu(|ui| {
                    if ui
                        .button(self.tr("Cambiar portada de la canción", "Change song cover"))
                        .clicked()
                    {
                        if let Some(id) = &card_id {
                            self.request_dialog(DialogTarget::Image(id.clone()), ui.ctx());
                        }
                        ui.close();
                    }
                    if ui
                        .button(self.tr(
                            "Personalizar marco del reproductor",
                            "Customize player frame",
                        ))
                        .clicked()
                    {
                        self.open_editor();
                        self.selected = Some("player.cover".into());
                        ui.close();
                    }
                });
            }
            let size = if size >= 55.0 { size } else { 0.0 };
            self.text_element(
                ui,
                r,
                "player.title",
                at(upper, 4.0, size + 10.0, upper.width() - 8.0, 26.0),
                &title,
                17.0,
                self.text(),
            );
            let (artists_rect, _) = self.element(
                ui,
                "player.artists",
                at(upper, 4.0, size + 42.0, upper.width() - 8.0, 28.0),
                r,
            );
            let custom_artists = self
                .config
                .elements
                .get("player.artists")
                .and_then(|style| style.label.clone());
            if self.hidden("player.artists") {
            } else if let Some(label) = custom_artists {
                ui.painter()
                    .with_clip_rect(artists_rect.intersect(ui.clip_rect()))
                    .text(
                        artists_rect.min,
                        Align2::LEFT_TOP,
                        label,
                        FontId::proportional(
                            self.config.elements["player.artists"]
                                .text_size
                                .unwrap_or(12.0),
                        ),
                        self.muted(),
                    );
            } else if !self.editing {
                let mut child = ui.new_child(UiBuilder::new().max_rect(artists_rect));
                child.set_clip_rect(artists_rect.intersect(ui.clip_rect()));
                child.horizontal_wrapped(|ui| {
                    if let Some(track) = &track {
                        for artist in self.artists(track) {
                            let response = ui
                                .push_id(("playing-artist", &artist), |ui| {
                                    ui.link(self.romanize(&self.artist_label(&artist)))
                                })
                                .inner;
                            if response.clicked() {
                                self.actions
                                    .push(Action::Card(CardKind::Artist(artist.clone())));
                            }
                            response.context_menu(|ui| {
                                if ui
                                    .button(self.tr("Cambiar nombre", "Rename artist"))
                                    .clicked()
                                {
                                    self.form = Some(Form::Artist(
                                        artist.clone(),
                                        self.artist_label(&artist),
                                    ));
                                    ui.close();
                                }
                            });
                        }
                    } else {
                        ui.weak(self.tr("Abre tu carpeta de música", "Open your music folder"));
                    }
                });
            } else {
                ui.painter().text(
                    artists_rect.min,
                    Align2::LEFT_TOP,
                    track
                        .as_ref()
                        .map(|t| self.artist_caption(t))
                        .unwrap_or_else(|| self.tr("Artistas", "Artists")),
                    FontId::proportional(12.0),
                    self.muted(),
                );
            }
        }
        self.draw_progress(
            ui,
            r,
            at(r, 4.0, controls_y, r.width() - 8.0, progress_height),
            track.as_ref().map(|t| t.duration).unwrap_or(0.0),
        );
        self.button_row(
            ui,
            at(r, 0.0, transport_y, r.width(), transport_height),
            "player.transport",
            vec![
                (
                    "player.previous",
                    Icon::Previous,
                    self.tr("Anterior · Ctrl+←", "Previous · Ctrl+←"),
                    false,
                    Action::Previous,
                ),
                (
                    "player.play",
                    if self.audio.active() && !self.audio.paused {
                        Icon::Pause
                    } else {
                        Icon::Play
                    },
                    self.tr("Reproducir / pausar · Espacio", "Play / pause · Space"),
                    true,
                    Action::Play,
                ),
                (
                    "player.next",
                    Icon::Next,
                    self.tr("Siguiente · Ctrl+→", "Next · Ctrl+→"),
                    false,
                    Action::Next,
                ),
            ],
        );
        let repeat_title = match self.audio.repeat {
            Repeat::Off => self.tr("Repetir: desactivado", "Repeat: off"),
            Repeat::All => self.tr("Repetir: todo", "Repeat: all"),
            Repeat::One => self.tr("Repetir: una canción", "Repeat: one track"),
        };
        let mut tools = vec![
            (
                "player.shuffle",
                Icon::Shuffle,
                self.tr("Aleatorio", "Shuffle"),
                self.audio.shuffle,
                Action::Shuffle,
            ),
            (
                "player.repeat",
                Icon::Repeat,
                repeat_title,
                self.audio.repeat != Repeat::Off,
                Action::Repeat,
            ),
            (
                "player.queue",
                Icon::Queue,
                self.tr("Cola", "Queue"),
                self.show_queue,
                Action::Queue,
            ),
            (
                "player.lyrics",
                Icon::Lyrics,
                self.tr("Letra", "Lyrics"),
                self.show_lyrics,
                Action::Lyrics,
            ),
        ];
        if let Some(track) = &track {
            tools.push((
                "player.like",
                Icon::Heart,
                self.tr("Favorito", "Like"),
                self.config.liked.contains(&track.path),
                Action::Like(track.path.clone()),
            ));
        }
        self.button_row(
            ui,
            at(r, 0.0, tools_y, r.width(), tools_height),
            "player.tools",
            tools,
        );
        if self.audio.repeat == Repeat::One {
            if let Some(response) = ui.ctx().read_response(egui::Id::new("player.repeat")) {
                ui.painter().text(
                    response.rect.center(),
                    Align2::CENTER_CENTER,
                    "1",
                    FontId::proportional(9.0),
                    self.accent(),
                );
            }
        }
        let (volume_rect, _) = self.element(
            ui,
            "player.volume",
            at(r, 6.0, volume_y, r.width() - 12.0, volume_height),
            r,
        );
        if self.hidden("player.volume") {
            return;
        }
        icons::draw(
            ui.painter(),
            Rect::from_min_size(volume_rect.min, vec2(24.0, 24.0)),
            Icon::Volume,
            self.muted(),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
            volume_rect.min + vec2(34.0, 0.0),
            volume_rect.max,
        )));
        child.set_clip_rect(volume_rect.intersect(ui.clip_rect()));
        child.spacing_mut().slider_width = (volume_rect.width() - 52.0).max(30.0);
        let response = child
            .add_enabled(
                !self.editing,
                egui::Slider::new(&mut self.config.volume, 0.0..=1.0).show_value(false),
            )
            .on_hover_text(format!(
                "{}: {:.0}%",
                self.tr("Volumen", "Volume"),
                self.config.volume * 100.0
            ));
        if response.drag_stopped() || (response.changed() && !response.dragged()) {
            if let Err(e) = self.audio.set_volume(self.config.volume) {
                self.notify(e.to_string());
            }
            self.changed();
        }
    }
    fn draw_progress(&mut self, ui: &mut Ui, region: Rect, default: Rect, duration: f64) {
        let (rect, _) = self.element(ui, "player.progress", default, region);
        if self.hidden("player.progress") {
            return;
        }
        let bar = Rect::from_min_max(
            rect.min,
            pos2(rect.right(), (rect.bottom() - 18.0).max(rect.top() + 4.0)),
        );
        let ratio = if duration > 0.0 {
            (self.audio.position() / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        match self.config.progress {
            ProgressStyle::Line => {
                let line = Rect::from_center_size(bar.center(), vec2(bar.width(), 4.0));
                painter.rect_filled(line, 2, self.muted().gamma_multiply(0.3));
                let mut filled = line;
                filled.max.x = filled.left() + line.width() * ratio;
                painter.rect_filled(filled, 2, self.accent());
                if duration > 0.0 {
                    painter.circle_filled(pos2(filled.right(), line.center().y), 5.0, self.text());
                }
            }
            ProgressStyle::Bars => {
                let count = (bar.width() / 5.0).max(1.0) as usize;
                for i in 0..count {
                    let phase = i as f32 * 0.7;
                    let height = 5.0 + phase.sin().abs() * (bar.height() - 6.0).max(0.0);
                    let x = bar.left() + (i as f32 + 0.5) * bar.width() / count as f32;
                    painter.line_segment(
                        [
                            pos2(x, bar.center().y - height * 0.5),
                            pos2(x, bar.center().y + height * 0.5),
                        ],
                        Stroke::new(
                            2.0_f32,
                            if i as f32 / count as f32 <= ratio {
                                self.accent()
                            } else {
                                self.muted().gamma_multiply(0.6)
                            },
                        ),
                    );
                }
            }
        }
        painter.text(
            rect.left_bottom(),
            Align2::LEFT_BOTTOM,
            time(self.audio.position()),
            FontId::proportional(10.0),
            self.muted(),
        );
        painter.text(
            rect.right_bottom(),
            Align2::RIGHT_BOTTOM,
            time(duration),
            FontId::proportional(10.0),
            self.muted(),
        );
        if !self.editing && duration > 0.0 {
            let response = ui.interact(bar, egui::Id::new("player.seek"), Sense::click_and_drag());
            if response.clicked() || response.drag_stopped() {
                if let Some(pos) = response.interact_pointer_pos() {
                    self.seek(
                        ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0) as f64 * duration,
                    );
                }
            }
        }
    }
    pub(super) fn draw_queue(&mut self, ui: &mut Ui, r: Rect) {
        let mut child = ui.new_child(UiBuilder::new().id_salt("queue-content").max_rect(r));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        child.horizontal(|ui| {
            ui.heading(self.tr("Cola", "Queue"));
            let rect = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover()).0;
            self.button(
                ui,
                r,
                "queue.close",
                rect,
                Icon::Close,
                &self.tr("Cerrar cola", "Close queue"),
                false,
                Action::Queue,
            );
        });
        if let Some(track) = self.current_track() {
            child.label(
                egui::RichText::new(self.tr("Reproduciendo", "Now playing")).color(self.accent()),
            );
            child.label(&track.title);
            child.weak(self.artist_caption(&track));
            child.separator();
        }
        child.weak(self.tr(
            "A continuación · arrastra para reordenar",
            "Up next · drag to reorder",
        ));
        let queue: Vec<_> = self.audio.queue.iter().cloned().collect();
        let mut reorder = None;
        let mut remove = None;
        let mut play = None;
        egui::ScrollArea::vertical()
            .id_salt("queue-list")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                if queue.is_empty() {
                    ui.weak(self.tr("La cola está vacía", "Your queue is empty"));
                }
                for (index, path) in queue.iter().enumerate() {
                    let track = self.tracks.iter().find(|t| &t.path == path).cloned();
                    let title = track.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| {
                        path.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    });
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 58.0),
                        Sense::click_and_drag(),
                    );
                    if response.hovered() {
                        ui.painter()
                            .rect_filled(rect, 5, self.accent().gamma_multiply(0.1));
                    }
                    let picture = Rect::from_min_size(rect.min + vec2(3.0, 7.0), vec2(40.0, 40.0));
                    let cover = self
                        .config
                        .elements
                        .get(&format!("track:{}", library::key(path)))
                        .and_then(|e| e.image.clone())
                        .or_else(|| track.as_ref().and_then(|t| t.cover.clone()));
                    if let Some(texture) = cover.and_then(|p| self.images.texture(ui.ctx(), &p)) {
                        art::paint_image(ui.painter(), texture, picture, false);
                    } else {
                        art::placeholder(ui.painter(), picture, &title, false);
                    }
                    let text_rect =
                        Rect::from_min_max(rect.min + vec2(52.0, 8.0), rect.max - vec2(6.0, 4.0));
                    let painter = ui
                        .painter()
                        .with_clip_rect(text_rect.intersect(ui.clip_rect()));
                    painter.text(
                        text_rect.min,
                        Align2::LEFT_TOP,
                        &title,
                        FontId::proportional(12.0),
                        self.text(),
                    );
                    painter.text(
                        text_rect.min + vec2(0.0, 22.0),
                        Align2::LEFT_TOP,
                        track
                            .as_ref()
                            .map(|t| self.artist_caption(t))
                            .unwrap_or_default(),
                        FontId::proportional(10.0),
                        self.muted(),
                    );
                    if response.double_clicked() {
                        play = Some(index);
                    }
                    if response.drag_started() {
                        self.queue_drag = Some(index);
                    }
                    if let Some(from) = self.queue_drag {
                        if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| rect.contains(p)))
                        {
                            ui.painter().rect_stroke(
                                rect,
                                5,
                                Stroke::new(1.5_f32, self.accent()),
                                StrokeKind::Inside,
                            );
                            if ui.input(|i| i.pointer.any_released()) {
                                reorder = Some((from, index));
                            }
                        }
                    }
                    response.context_menu(|ui| {
                        if ui.button(self.tr("Reproducir ahora", "Play now")).clicked() {
                            play = Some(index);
                            ui.close();
                        }
                        if ui
                            .button(self.tr("Quitar de la cola", "Remove from queue"))
                            .clicked()
                        {
                            remove = Some(index);
                            ui.close();
                        }
                        if ui
                            .button(self.tr("Reproducir después", "Play next"))
                            .clicked()
                        {
                            reorder = Some((index, 0));
                            ui.close();
                        }
                    });
                }
            });
        if let Some((a, b)) = reorder {
            self.audio.reorder_queue(a, b);
        }
        if let Some(i) = remove {
            self.audio.queue.remove(i);
        }
        if let Some(i) = play {
            if let Err(e) = self.audio.play_queued(i) {
                self.notify(e.to_string());
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.queue_drag = None;
        }
    }
    fn draw_lyrics(&mut self, ui: &mut Ui, r: Rect) {
        self.request_lyrics(ui.ctx());
        let mut child = ui.new_child(UiBuilder::new().id_salt("lyrics-content").max_rect(r));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        child.horizontal(|ui| {
            ui.heading(self.tr("Letra", "Lyrics"));
            let rect = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover()).0;
            self.button(
                ui,
                r,
                "lyrics.close",
                rect,
                Icon::Close,
                &self.tr("Cerrar letra", "Close lyrics"),
                false,
                Action::Lyrics,
            );
        });
        if let Some(track) = self.current_track() {
            child.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.config.online_lyrics,
                        egui::Button::new(self.tr("Pegar enlace de LRCLIB", "Paste LRCLIB link")),
                    )
                    .clicked()
                {
                    self.lyric_picker = Some(customize::LyricPicker {
                        url: self
                            .config
                            .lyric_routes
                            .get(&library::key(&track.path))
                            .map_or_else(String::new, |id| {
                                format!("https://lrclib.net/tracks/{id}")
                            }),
                        path: track.path,
                        invalid: false,
                    });
                }
                if ui.checkbox(&mut self.config.romaji, "Rōmaji").changed() {
                    self.lyrics_line = None;
                    self.changed();
                }
            });
        }
        match self.lyrics.clone() {
            Some((_, Ok(lyrics))) => {
                child.weak(&lyrics.source);
                if lyrics.instrumental {
                    child.label(self.tr("Instrumental", "Instrumental"));
                    return;
                }
                let mut lines = crate::lyrics::parse_lrc(&lyrics.text);
                let timed = !lines.is_empty();
                if !timed {
                    lines = lyrics
                        .text
                        .lines()
                        .map(|text| crate::lyrics::Line {
                            seconds: 0.0,
                            text: text.into(),
                        })
                        .collect();
                }
                let position = self.audio.position();
                let active = timed
                    .then(|| lines.iter().rposition(|line| line.seconds <= position))
                    .flatten();
                let follow = active != self.lyrics_line;
                self.lyrics_line = active;
                egui::ScrollArea::vertical()
                    .id_salt("lyrics-scroll")
                    .max_height(child.available_height().max(30.0))
                    .auto_shrink([false, false])
                    .show(&mut child, |ui| {
                        for (index, line) in lines.iter().enumerate() {
                            let selected = timed && active == Some(index);
                            let response = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(self.romanize(&line.text))
                                        .size(if selected { 20.0 } else { 16.0 })
                                        .color(if selected { self.accent() } else { self.text() }),
                                )
                                .wrap()
                                .sense(Sense::click()),
                            );
                            if selected && follow {
                                response.scroll_to_me(Some(egui::Align::Center));
                            }
                            if response.clicked() && timed {
                                self.seek(line.seconds);
                            }
                            ui.add_space(10.0);
                        }
                    });
            }
            Some((_, Err(error))) => {
                child.label(self.tr(
                    "No se encontró una letra disponible.",
                    "No lyrics are available.",
                ));
                child.weak(error);
                if child.button(self.tr("Reintentar", "Retry")).clicked() {
                    self.lyrics = None;
                    self.request_lyrics(ui.ctx());
                }
            }
            None => {
                if self.audio.current.is_some() {
                    child.spinner();
                    child.weak(self.tr("Buscando letra…", "Looking for lyrics…"));
                } else {
                    child.weak(self.tr(
                        "Reproduce una canción para ver su letra.",
                        "Play a track to see its lyrics.",
                    ));
                }
            }
        }
    }
}
fn time(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
