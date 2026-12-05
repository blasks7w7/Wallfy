use super::*;
use egui::{Align2, FontId, Painter, Stroke, StrokeKind, Ui};

impl PlayerApp {
    pub(super) fn paint_frame(&mut self, ui: &Ui, id: &str, outer: Rect, title: &str) -> Rect {
        let style = self.config.elements.get(id).cloned().unwrap_or_default();
        let title = self.caption(id, title);
        let enabled = style.frame.unwrap_or(self.config.frames);
        let kind = style.frame_style.unwrap_or(self.config.frame_style);
        let color = Self::color(style.border_color.unwrap_or(self.config.frame_color));
        let thickness = if enabled {
            style.frame_thickness.unwrap_or(self.config.frame_thickness)
        } else {
            3.0
        };
        let t = thickness.clamp(2.0, (outer.width().min(outer.height()) * 0.18).max(2.0));
        let top = if kind == FrameStyle::Aero && enabled {
            30.0
        } else {
            26.0
        };
        let painter = ui.painter().with_clip_rect(outer.intersect(ui.clip_rect()));
        painter.rect_filled(
            outer,
            style.radius.unwrap_or(6.0) as u8,
            self.panel().gamma_multiply(1.2),
        );
        let interior = Rect::from_min_max(outer.min + vec2(t, top), outer.max - vec2(t, t));
        if enabled {
            match kind {
                FrameStyle::Aero => aero(&painter, outer, t),
                FrameStyle::Simple => {
                    painter.rect_stroke(
                        outer,
                        6,
                        Stroke::new(style.border_width.unwrap_or(self.config.frame_width), color),
                        StrokeKind::Inside,
                    );
                    painter.rect_filled(
                        Rect::from_min_size(outer.min, vec2(outer.width(), top)),
                        5,
                        color.gamma_multiply(0.45),
                    );
                }
                FrameStyle::Media => {
                    let path = style
                        .frame_image
                        .as_ref()
                        .or(self.config.frame_image.as_ref())
                        .cloned();
                    if let Some(texture) = path.and_then(|p| {
                        self.images.texture_with(
                            ui.ctx(),
                            &p,
                            style.sync_bpm.unwrap_or(self.config.sync_bpm),
                            style.beats_per_loop.unwrap_or(self.config.beats_per_loop),
                        )
                    }) {
                        art::paint_border(
                            &painter,
                            texture,
                            outer,
                            style.frame_insets.unwrap_or(self.config.frame_insets),
                            t,
                            top,
                        );
                    } else {
                        painter.rect_stroke(
                            outer,
                            5,
                            Stroke::new(2.0_f32, color),
                            StrokeKind::Inside,
                        );
                    }
                }
            }
        }
        let right_space = if enabled && kind == FrameStyle::Aero {
            48.0
        } else {
            8.0
        };
        let title_rect = Rect::from_min_max(
            outer.min + vec2(t + 2.0, 5.0),
            pos2(outer.right() - right_space, outer.top() + top - 3.0),
        );
        let color = if enabled && kind == FrameStyle::Aero {
            Color32::from_rgb(17, 28, 41)
        } else {
            self.text()
        };
        painter.with_clip_rect(title_rect).text(
            title_rect.left_center(),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(style.text_size.unwrap_or(11.5)),
            color,
        );
        interior
    }
    pub(super) fn draw_card(&mut self, ui: &mut Ui, canvas: Rect, card: &Card, default: Rect) {
        let (rect, response) = self.element(ui, &card.id, default, canvas);
        self.element_names
            .insert(card.id.clone(), card.title.clone());
        if self.hidden(&card.id) || !ui.is_rect_visible(rect) {
            return;
        }
        let style = self
            .config
            .elements
            .get(&card.id)
            .cloned()
            .unwrap_or_default();
        let title = self.caption(&card.id, &card.title);
        let subtitle_text = style
            .subtitle
            .clone()
            .unwrap_or_else(|| self.romanize(&card.subtitle));
        let body = Rect::from_min_max(rect.min, rect.max - vec2(0.0, 28.0));
        let picture = if card.circle {
            let size = body.width().min((body.height() - 26.0).max(12.0));
            let image = Rect::from_center_size(
                pos2(body.center().x, body.top() + 26.0 + size * 0.5),
                vec2(size, size),
            )
            .shrink(4.0);
            let title_rect =
                Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(rect.width() - 8.0, 20.0));
            ui.painter()
                .with_clip_rect(title_rect.intersect(ui.clip_rect()))
                .text(
                    title_rect.left_center(),
                    Align2::LEFT_CENTER,
                    &title,
                    FontId::proportional(style.text_size.unwrap_or(12.0)),
                    self.text(),
                );
            image
        } else {
            self.paint_frame(ui, &card.id, body, &card.title)
        };
        let image = style.image.clone().or_else(|| match &card.kind {
            CardKind::Artist(name) => self
                .config
                .elements
                .get(&format!("artist.hero:{name}"))
                .and_then(|style| style.image.clone()),
            _ => card.image.clone(),
        });
        let portrait = if let CardKind::Artist(name) = &card.kind {
            if image.is_none() {
                self.artist_portrait(name, ui.ctx())
            } else {
                None
            }
        } else {
            None
        };
        let image = image.or_else(|| portrait.as_ref().map(|portrait| portrait.path.clone()));
        let texture = image.and_then(|p| {
            self.images.texture_with(
                ui.ctx(),
                &p,
                style.sync_bpm.unwrap_or(self.config.sync_bpm),
                style.beats_per_loop.unwrap_or(self.config.beats_per_loop),
            )
        });
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if let Some(texture) = texture {
            art::paint_image(&painter, texture, picture, card.circle);
        } else {
            art::placeholder(&painter, picture, &card.title, card.circle);
        }
        if card.circle && style.frame.unwrap_or(self.config.frames) {
            let color = Self::color(style.border_color.unwrap_or(self.config.frame_color));
            let thickness = style
                .frame_thickness
                .unwrap_or(self.config.frame_thickness)
                .min(picture.width() * 0.2);
            if let Some(texture) = style
                .frame_image
                .clone()
                .or_else(|| self.config.frame_image.clone())
                .and_then(|path| {
                    self.images.texture_with(
                        ui.ctx(),
                        &path,
                        style.sync_bpm.unwrap_or(self.config.sync_bpm),
                        style.beats_per_loop.unwrap_or(self.config.beats_per_loop),
                    )
                })
            {
                art::paint_ring(&painter, texture, picture, thickness);
            } else {
                painter.circle_stroke(
                    picture.center(),
                    picture.width() * 0.5,
                    Stroke::new(style.border_width.unwrap_or(self.config.frame_width), color),
                );
            }
        }
        if card.image.is_none() {
            match &card.kind {
                CardKind::Track(path) => self.request_cover(path, ui.ctx()),
                CardKind::Album(album, artist) => {
                    if let Some(path) = self
                        .tracks
                        .iter()
                        .find(|t| {
                            &t.album == album
                                && self.album_artist(t) == *artist
                                && t.has_embedded_cover != Some(false)
                        })
                        .map(|t| t.path.clone())
                    {
                        self.request_cover(&path, ui.ctx());
                    }
                }
                _ => {}
            }
        }
        let subtitle = Rect::from_min_size(
            pos2(rect.left() + 2.0, rect.bottom() - 22.0),
            vec2(rect.width() - 4.0, 18.0),
        );
        painter
            .with_clip_rect(subtitle.intersect(ui.clip_rect()))
            .text(
                subtitle.min,
                Align2::LEFT_TOP,
                subtitle_text,
                FontId::proportional(10.5),
                self.muted(),
            );
        if response.hovered() && !self.editing {
            if card.circle {
                painter.circle_stroke(
                    picture.center(),
                    picture.width() * 0.5,
                    Stroke::new(2.0_f32, self.accent()),
                );
            } else {
                painter.rect_stroke(
                    body,
                    6,
                    Stroke::new(1.5_f32, self.accent()),
                    StrokeKind::Inside,
                );
            }
        }
        if matches!(&card.kind,CardKind::Track(path)if self.audio.current.as_ref()==Some(path)) {
            painter.circle_filled(
                pos2(body.right() - 11.0, body.top() + 12.0),
                3.0,
                self.accent(),
            );
        }
        if (response.clicked() && !self.editing)
            || (response.double_clicked() && matches!(card.kind, CardKind::Artist(_)))
        {
            self.actions.push(Action::Card(card.kind.clone()));
        }
        response
            .clone()
            .on_hover_text(format!("{}\n{}", card.title, card.subtitle));
        response.context_menu(|ui| {
            if let Some(portrait) = &portrait {
                ui.hyperlink_to(
                    self.tr("Fuente de la foto", "Photo source"),
                    &portrait.source,
                );
            }
            if ui
                .button(self.tr("Cambiar portada / imagen", "Change cover / image"))
                .clicked()
            {
                self.request_dialog(DialogTarget::Image(card.id.clone()), ui.ctx());
                ui.close();
            }
            if ui
                .button(self.tr("Personalizar marco", "Customize frame"))
                .clicked()
            {
                self.open_editor();
                self.selected = Some(card.id.clone());
                ui.close();
            }
            match &card.kind {
                CardKind::Artist(name) => {
                    if ui
                        .button(self.tr("Cambiar nombre del artista", "Rename artist"))
                        .clicked()
                    {
                        self.form = Some(Form::Artist(name.clone(), self.artist_label(name)));
                        ui.close();
                    }
                }
                CardKind::Track(path) => {
                    ui.separator();
                    if ui
                        .button(self.tr("Reproducir después", "Play next"))
                        .clicked()
                    {
                        self.audio.enqueue(path.clone(), true);
                        ui.close();
                    }
                    if ui
                        .button(self.tr("Añadir a la cola", "Add to queue"))
                        .clicked()
                    {
                        self.audio.enqueue(path.clone(), false);
                        ui.close();
                    }
                    if ui
                        .button(if self.config.liked.contains(path) {
                            self.tr("Quitar de favoritos", "Remove from liked songs")
                        } else {
                            self.tr("Añadir a favoritos", "Add to liked songs")
                        })
                        .clicked()
                    {
                        self.actions.push(Action::Like(path.clone()));
                        ui.close();
                    }
                    if ui
                        .button(self.tr("Editar artistas", "Edit artists"))
                        .clicked()
                    {
                        let names = self
                            .tracks
                            .iter()
                            .find(|t| &t.path == path)
                            .map(|t| self.artists(t).join("; "))
                            .unwrap_or_default();
                        self.form = Some(Form::Credits(path.clone(), names));
                        ui.close();
                    }
                    let names: Vec<_> = self
                        .config
                        .playlists
                        .iter()
                        .map(|p| p.name.clone())
                        .collect();
                    ui.menu_button(self.tr("Añadir a playlist", "Add to playlist"), |ui| {
                        for (index, name) in names.iter().enumerate() {
                            if ui.button(name).clicked() {
                                if !self.config.playlists[index].tracks.contains(path) {
                                    self.config.playlists[index].tracks.push(path.clone());
                                    self.changed();
                                }
                                ui.close();
                            }
                        }
                        if ui
                            .button(self.tr("Nueva playlist…", "New playlist…"))
                            .clicked()
                        {
                            self.form = Some(Form::Playlist(None, String::new()));
                            ui.close();
                        }
                    });
                    if let Some(CardKind::Playlist(index)) = self.filter {
                        if ui
                            .button(self.tr("Quitar de esta playlist", "Remove from this playlist"))
                            .clicked()
                        {
                            self.config.playlists[index].tracks.retain(|p| p != path);
                            self.changed();
                            ui.close();
                        }
                    }
                }
                CardKind::Playlist(index) => {
                    ui.separator();
                    if ui
                        .button(self.tr("Renombrar playlist", "Rename playlist"))
                        .clicked()
                    {
                        self.form = Some(Form::Playlist(Some(*index), card.title.clone()));
                        ui.close();
                    }
                    if ui
                        .button(self.tr("Eliminar playlist", "Delete playlist"))
                        .clicked()
                    {
                        self.form = Some(Form::DeletePlaylist(*index));
                        ui.close();
                    }
                }
                CardKind::Album(_, _) => {}
            }
        });
    }
}
fn aero(p: &Painter, r: Rect, t: f32) {
    p.rect_filled(r, 7, Color32::from_rgb(101, 157, 195));
    let title = Rect::from_min_size(r.min, vec2(r.width(), 30.0));
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [
        (title.left_top(), Color32::from_rgb(220, 239, 250)),
        (title.right_top(), Color32::from_rgb(188, 224, 246)),
        (title.right_bottom(), Color32::from_rgb(117, 179, 219)),
        (title.left_bottom(), Color32::from_rgb(159, 205, 234)),
    ] {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    p.add(mesh);
    p.rect_stroke(
        r.shrink(1.0),
        6,
        Stroke::new(1.0_f32, Color32::from_rgb(220, 242, 253)),
        StrokeKind::Inside,
    );
    p.rect_stroke(
        Rect::from_min_max(r.min + vec2(t - 1.0, 29.0), r.max - vec2(t - 1.0, t - 1.0)),
        1,
        Stroke::new(1.0_f32, Color32::from_rgb(56, 99, 128)),
        StrokeKind::Inside,
    );
    let close = Rect::from_min_size(pos2(r.right() - 25.0, r.top() + 2.0), vec2(22.0, 15.0));
    p.rect_filled(close, 3, Color32::from_rgb(190, 72, 55));
    icons::draw(p, close.shrink(2.0), Icon::Close, Color32::WHITE);
    for x in [r.right() - 44.0, r.right() - 34.0] {
        p.line_segment(
            [pos2(x, r.top() + 10.0), pos2(x + 5.0, r.top() + 10.0)],
            Stroke::new(1.0_f32, Color32::from_rgb(32, 70, 97)),
        );
    }
}
