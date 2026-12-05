use super::*;
use egui::{RichText, Ui};

impl PlayerApp {
    pub(super) fn draw_settings(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let title = self.tr("Ajustes", "Settings");
        egui::Window::new(title)
            .id(egui::Id::new("settings"))
            .default_width(360.0)
            .default_pos(pos2(700.0, 110.0))
            .resizable(true)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (index, label) in [
                        (0, self.tr("General", "General")),
                        (1, self.tr("Personalizar", "Customize")),
                        (2, self.tr("Biblioteca", "Library")),
                        (3, self.tr("Textos", "Text")),
                    ] {
                        ui.selectable_value(&mut self.settings_tab, index, label);
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(650.0)
                    .show(ui, |ui| match self.settings_tab {
                        0 => self.general_settings(ui, ctx),
                        1 => self.personalize_settings(ui, ctx),
                        2 => self.library_settings(ui, ctx),
                        _ => self.interface_text_settings(ui),
                    });
            });
        self.settings_open = self.settings_open && open;
    }
    fn general_settings(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            ui.label(self.tr("Escala de interfaz", "Interface scale"));
            for scale in [70, 80, 90, 100, 120] {
                if ui
                    .selectable_value(&mut self.config.ui_scale, scale, format!("{scale}%"))
                    .changed()
                {
                    self.setup(ctx);
                    self.changed();
                }
            }
        });
        let romaji = self.tr("Mostrar japonés en rōmaji", "Show Japanese in rōmaji");
        if ui.checkbox(&mut self.config.romaji, romaji).changed() {
            self.changed();
        }
        ui.heading(self.tr("Idioma", "Language"));
        let before = self.config.language;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.config.language, Language::Es, "Español");
            ui.selectable_value(&mut self.config.language, Language::En, "English");
        });
        if before != self.config.language {
            self.changed();
        }
        ui.separator();
        ui.heading(self.tr("Colores y temas", "Colors and themes"));
        let old = self.config.theme.clone();
        egui::ComboBox::from_id_salt("theme")
            .selected_text(&self.config.theme)
            .show_ui(ui, |ui| {
                for name in ["Obsidian", "Violet", "Ocean", "Forest", "Aero", "Custom"] {
                    ui.selectable_value(&mut self.config.theme, name.into(), name);
                }
            });
        if old != self.config.theme {
            let colors = match self.config.theme.as_str() {
                "Violet" => Some(([20, 15, 29], [33, 24, 46], [204, 166, 255])),
                "Ocean" => Some(([9, 20, 27], [17, 35, 43], [94, 213, 232])),
                "Forest" => Some(([13, 22, 18], [22, 37, 29], [119, 218, 161])),
                "Aero" => Some(([11, 22, 36], [19, 40, 61], [135, 205, 249])),
                "Obsidian" => Some(([14, 14, 18], [22, 22, 28], [184, 163, 246])),
                _ => None,
            };
            if let Some((background, panel, accent)) = colors {
                self.config.background = background;
                self.config.panel = panel;
                self.config.accent = accent;
                self.config.text = [239, 236, 245];
                self.config.muted = [155, 151, 169];
            }
            self.changed();
            self.setup(ctx);
        }
        let labels = [
            self.tr("Fondo", "Background"),
            self.tr("Paneles", "Panels"),
            self.tr("Texto", "Text"),
            self.tr("Texto secundario", "Secondary text"),
            self.tr("Acento", "Accent"),
        ];
        let mut changed = false;
        egui::Grid::new("colors").num_columns(2).show(ui, |ui| {
            for (label, color) in labels.into_iter().zip([
                &mut self.config.background,
                &mut self.config.panel,
                &mut self.config.text,
                &mut self.config.muted,
                &mut self.config.accent,
            ]) {
                ui.label(label);
                changed |= ui.color_edit_button_srgb(color).changed();
                ui.end_row();
            }
        });
        if changed {
            self.config.theme = "Custom".into();
            self.changed();
            self.setup(ctx);
        }
        ui.separator();
        ui.heading(self.tr("Barra de reproducción", "Playback progress"));
        let old = self.config.progress;
        let bars = self.tr("Barras", "Bars");
        let line = self.tr("Línea tipo Spotify", "Spotify-style line");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.config.progress, ProgressStyle::Bars, bars);
            ui.selectable_value(&mut self.config.progress, ProgressStyle::Line, line);
        });
        if old != self.config.progress {
            self.changed();
        }
        ui.separator();
        ui.heading(self.tr("Animaciones y ritmo", "Animations and tempo"));
        let label = self.tr(
            "Sincronizar GIF y vídeos con el BPM",
            "Sync GIFs and videos to BPM",
        );
        if ui.checkbox(&mut self.config.sync_bpm, label).changed() {
            self.changed();
        }
        let label = self.tr("Pulsos por vuelta", "Beats per loop");
        if ui
            .add(egui::Slider::new(&mut self.config.beats_per_loop, 0.25..=16.0).text(label))
            .changed()
        {
            self.changed();
        }
        if let Some(track) = self.current_track() {
            if self.tempo_busy {
                ui.label(self.tr("Detectando el pulso…", "Detecting the beat…"));
            }
            let detected = self.current_tempo().map(|t| t.bpm);
            ui.label(format!(
                "BPM: {}",
                detected
                    .map(|b| format!("{b:.1}"))
                    .unwrap_or_else(|| "—".into())
            ));
            let key = library::key(&track.path);
            let mut manual = self
                .config
                .bpm_overrides
                .get(&key)
                .copied()
                .unwrap_or(detected.unwrap_or(120.0));
            ui.horizontal(|ui| {
                ui.label(self.tr("Ajuste manual", "Manual tempo"));
                if ui
                    .add(
                        egui::DragValue::new(&mut manual)
                            .range(20.0..=400.0)
                            .speed(0.5),
                    )
                    .changed()
                {
                    self.config.bpm_overrides.insert(key.clone(), manual);
                    self.changed();
                }
                if ui
                    .button("✓")
                    .on_hover_text(self.tr("Aplicar BPM", "Apply BPM"))
                    .clicked()
                {
                    self.config.bpm_overrides.insert(key.clone(), manual);
                    self.changed();
                }
                if ui
                    .button("↺")
                    .on_hover_text(self.tr("Usar detección automática", "Use detected tempo"))
                    .clicked()
                {
                    self.config.bpm_overrides.remove(&key);
                    self.tempo_requested.remove(&track.path);
                    self.tempo.remove(&track.path);
                    self.changed();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(self.tr("Marcar pulso", "Tap tempo")).clicked() {
                    let now = Instant::now();
                    if self
                        .tap_times
                        .last()
                        .is_some_and(|last| now.duration_since(*last).as_secs_f64() > 2.0)
                    {
                        self.tap_times.clear();
                    }
                    self.tap_times.push(now);
                    if self.tap_times.len() > 9 {
                        self.tap_times.remove(0);
                    }
                    if self.tap_times.len() >= 4 {
                        let mut intervals: Vec<_> = self
                            .tap_times
                            .windows(2)
                            .map(|p| p[1].duration_since(p[0]).as_secs_f64())
                            .collect();
                        intervals.sort_by(f64::total_cmp);
                        let bpm = 60.0 / intervals[intervals.len() / 2];
                        if (20.0..=400.0).contains(&bpm) {
                            self.config.bpm_overrides.insert(key.clone(), bpm);
                            self.changed();
                        }
                    }
                }
                for (label, factor) in [("½×", 0.5), ("2×", 2.0)] {
                    if ui
                        .add_enabled(detected.is_some(), egui::Button::new(label))
                        .clicked()
                    {
                        if let Some(bpm) = detected {
                            self.config
                                .bpm_overrides
                                .insert(key.clone(), (bpm * factor).clamp(20.0, 400.0));
                            self.changed();
                        }
                    }
                }
            });
            if !self.tempo_status.is_empty() {
                ui.small(&self.tempo_status);
            }
        } else {
            ui.small(self.tr(
                "Reproduce una canción para detectar su BPM.",
                "Play a track to detect its BPM.",
            ));
        }
        ui.small(self.tr(
            "La detección es una estimación. Ajusta el BPM si la canción cambia de tempo.",
            "Tempo detection is an estimate. Adjust BPM for tracks with tempo changes.",
        ));
        ui.separator();
        ui.heading(self.tr("Fuentes y caracteres", "Fonts and characters"));
        ui.label(format!(
            "{}: {}",
            self.tr("Fuentes de respaldo cargadas", "Loaded fallback fonts"),
            self.loaded_fonts.len()
        ));
        ui.label(self.tr(
            "Incluye fuentes del sistema para kanji, chino, coreano y otros alfabetos.",
            "Uses system fonts for kanji, Chinese, Korean and other scripts.",
        ));
        if ui
            .button("+")
            .on_hover_text(self.tr("Añadir fuente TTF, OTF o TTC", "Add a TTF, OTF or TTC font"))
            .clicked()
        {
            self.request_dialog(DialogTarget::Font, ctx);
        }
    }
    fn personalize_settings(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.design_settings(ui, ctx);
        ui.heading(self.tr("Personalizar", "Customize"));
        let label = self.tr("Activar modo ajuste", "Enable adjustment mode");
        if ui.checkbox(&mut self.editing, label).changed() && !self.editing {
            self.persist();
        }
        let previous = self.config.layout_mode;
        let ordered = self.tr("Ordenado", "Ordered");
        let free = self.tr("Libre / absoluto", "Free / absolute");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.config.layout_mode, LayoutMode::Ordered, ordered);
            ui.selectable_value(&mut self.config.layout_mode, LayoutMode::Free, free);
        });
        if previous != self.config.layout_mode {
            if self.config.layout_mode == LayoutMode::Ordered {
                for decoration in &mut self.config.decorations {
                    if decoration.section == "canvas" {
                        decoration.section = "decorations".into();
                    }
                }
                if !self.config.decorations.is_empty()
                    && !self.config.dock.panes().iter().any(|p| p == "decorations")
                {
                    self.config
                        .dock
                        .insert_at("library", "decorations", Edge::Bottom);
                }
                for id in self.config.sections.keys() {
                    if !self.config.dock.panes().contains(id) {
                        let target = self
                            .config
                            .dock
                            .panes()
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "library".into());
                        self.config.dock.insert_at(&target, id, Edge::Right);
                    }
                }
            }
            self.changed();
        }
        ui.label(match self.config.layout_mode{LayoutMode::Ordered=>self.tr("Las tarjetas y los controles se insertan en su fila. Las secciones se acoplan: nunca se tapan unas a otras.","Cards and controls insert into their row. Sections dock without covering each other."),LayoutMode::Free=>self.tr("Posición y tamaño libres. Clic derecho en una cabecera para desacoplar el panel. Se permite superponer elementos.","Free position and size. Right-click a header to float a panel. Elements may overlap.")});
        ui.horizontal(|ui| {
            if ui
                .button(RichText::new("+").size(24.0))
                .on_hover_text(self.tr("Añadir imagen, GIF o vídeo", "Add image, GIF or video"))
                .clicked()
            {
                self.actions.push(Action::AddMedia);
            }
            {
                egui::ComboBox::from_id_salt("decoration-section")
                    .selected_text(self.pane_label(&self.decoration_section))
                    .show_ui(ui, |ui| {
                        for id in ["canvas", "navigation", "library", "player", "decorations"] {
                            if id == "canvas" && self.config.layout_mode == LayoutMode::Ordered {
                                continue;
                            }
                            let label = self.pane_label(id);
                            ui.selectable_value(&mut self.decoration_section, id.into(), label);
                        }
                    });
            }
        });
        ui.separator();
        let selected_name = self
            .selected
            .as_ref()
            .and_then(|id| self.element_names.get(id))
            .cloned()
            .unwrap_or_else(|| self.tr("Selecciona un elemento", "Select an element"));
        let mut options: Vec<_> = self
            .element_names
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for id in &self.config.hidden {
            if !options.iter().any(|(existing, _)| existing == id) {
                options.push((id.clone(), id.clone()));
            }
        }
        egui::ComboBox::from_id_salt("selected-element")
            .selected_text(selected_name)
            .width(ui.available_width() - 16.0)
            .show_ui(ui, |ui| {
                for (id, name) in options {
                    ui.selectable_value(&mut self.selected, Some(id), name);
                }
            });
        if let Some(id) = self.selected.clone() {
            if self.config.hidden.contains(&id)
                && ui
                    .button(self.tr("Volver a mostrar", "Show again"))
                    .clicked()
            {
                self.config.hidden.remove(&id);
                self.changed();
            }
            if let Some(section) = self
                .config
                .decorations
                .iter()
                .find(|d| d.id == id)
                .map(|d| d.section.clone())
            {
                let mut destination = section.clone();
                egui::ComboBox::from_id_salt("media_destination")
                    .selected_text(self.pane_label(&section))
                    .show_ui(ui, |ui| {
                        for pane in ["navigation", "library", "player", "decorations", "canvas"] {
                            if pane != "canvas" || self.config.layout_mode == LayoutMode::Free {
                                ui.selectable_value(
                                    &mut destination,
                                    pane.into(),
                                    self.pane_label(pane),
                                );
                            }
                        }
                    });
                if destination != section {
                    self.move_decoration(&id, &destination);
                }
            }
            if id.starts_with("section:") {
                let mut label = self
                    .config
                    .elements
                    .get(&id)
                    .and_then(|style| style.label.clone());
                self.caption_editor(ui, &mut label, &id, false);
                let style = self.config.elements.entry(id.clone()).or_default();
                if style.label != label {
                    style.label = label;
                    self.changed();
                }
                ui.label(self.tr("Arrastra la cabecera hasta un borde para acoplar. Suéltala en el centro para intercambiar paneles.","Drag the header onto an edge to dock. Drop in the center to swap panels."));
            } else {
                let card =
                    editor::is_card(&id) || id == "player.cover" || id.starts_with("artist.hero:");
                let mut style = self.config.elements.get(&id).cloned().unwrap_or_default();
                let before = serde_json::to_string(&style).unwrap_or_default();
                self.caption_editor(ui, &mut style.label, &id, false);
                if card && !id.starts_with("artist.hero:") {
                    self.caption_editor(ui, &mut style.subtitle, &id, true);
                }
                if !matches!(
                    id.as_str(),
                    "library.search" | "library.grid" | "player.progress" | "player.volume"
                ) {
                    ui.horizontal(|ui| {
                        if ui
                            .button("▧")
                            .on_hover_text(if card {
                                self.tr("Cambiar portada / retrato", "Change cover / portrait")
                            } else {
                                self.tr("Cambiar icono / imagen", "Change icon / image")
                            })
                            .clicked()
                        {
                            self.request_dialog(DialogTarget::Image(id.clone()), ctx);
                        }
                        ui.label(if card {
                            self.tr("Portada / retrato", "Cover / portrait")
                        } else {
                            self.tr("Icono / imagen", "Icon / image")
                        });
                        if ui
                            .button("×")
                            .on_hover_text(
                                self.tr("Quitar imagen personalizada", "Remove custom image"),
                            )
                            .clicked()
                        {
                            style.image = None;
                        }
                    });
                }
                let mut size = style.size.unwrap_or_else(|| {
                    self.element_sizes
                        .get(&id)
                        .map_or([120.0, 120.0], |s| [s.x, s.y])
                });
                let size_label = self.tr("Ancho × alto", "Width × height");
                ui.horizontal(|ui| {
                    ui.label(size_label);
                    let width = ui
                        .add(egui::DragValue::new(&mut size[0]).range(20.0..=1200.0))
                        .changed();
                    let height = ui
                        .add(egui::DragValue::new(&mut size[1]).range(20.0..=1200.0))
                        .changed();
                    if width || height {
                        style.size = Some(size);
                    }
                });
                let mut text_size = style.text_size.unwrap_or(0.0);
                if ui
                    .add(
                        egui::DragValue::new(&mut text_size)
                            .range(0.0..=72.0)
                            .prefix(self.tr("Tamaño de texto · ", "Text size · ")),
                    )
                    .changed()
                {
                    style.text_size = (text_size > 0.0).then_some(text_size);
                }
                if card {
                    ui.separator();
                    ui.label(self.tr(
                        "Marco exterior (independiente de la portada)",
                        "Outer frame (separate from cover art)",
                    ));
                    let mut enabled = style.frame.unwrap_or(self.config.frames);
                    if ui
                        .checkbox(&mut enabled, self.tr("Mostrar bordes", "Show borders"))
                        .changed()
                    {
                        style.frame = Some(enabled);
                    }
                    let mut kind = style.frame_style.unwrap_or(self.config.frame_style);
                    self.frame_kind(ui, &mut kind, "item-frame");
                    if kind != style.frame_style.unwrap_or(self.config.frame_style) {
                        style.frame_style = Some(kind);
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .button("▧")
                            .on_hover_text(self.tr(
                                "Cargar imagen, GIF o vídeo para el borde",
                                "Load image, GIF or video for the border",
                            ))
                            .clicked()
                        {
                            self.request_dialog(DialogTarget::Frame(id.clone()), ctx);
                        }
                        ui.label(self.tr("Imagen del marco", "Frame media"));
                        if ui
                            .button("×")
                            .on_hover_text(self.tr("Quitar marco multimedia", "Remove frame media"))
                            .clicked()
                        {
                            style.frame_image = None;
                            style.frame_style = Some(FrameStyle::Simple);
                        }
                    });
                    let mut color = style.border_color.unwrap_or(self.config.frame_color);
                    if ui.color_edit_button_srgb(&mut color).changed() {
                        style.border_color = Some(color);
                    }
                    let mut thickness =
                        style.frame_thickness.unwrap_or(self.config.frame_thickness);
                    if ui
                        .add(
                            egui::Slider::new(&mut thickness, 2.0..=24.0)
                                .text(self.tr("Ancho del borde", "Border width")),
                        )
                        .changed()
                    {
                        style.frame_thickness = Some(thickness);
                    }
                    if kind == FrameStyle::Media {
                        let mut insets = style.frame_insets.unwrap_or(self.config.frame_insets);
                        if self.inset_editor(ui, &mut insets) {
                            style.frame_insets = Some(insets);
                        }
                    }
                }
                let mut sync = style.sync_bpm.unwrap_or(self.config.sync_bpm);
                if ui
                    .checkbox(&mut sync, self.tr("Animación al BPM", "Animate to BPM"))
                    .changed()
                {
                    style.sync_bpm = Some(sync);
                }
                let mut beats = style.beats_per_loop.unwrap_or(self.config.beats_per_loop);
                if ui
                    .add(
                        egui::Slider::new(&mut beats, 0.25..=16.0)
                            .text(self.tr("Pulsos por vuelta", "Beats per loop")),
                    )
                    .changed()
                {
                    style.beats_per_loop = Some(beats);
                }
                if serde_json::to_string(&style).unwrap_or_default() != before {
                    self.config.elements.insert(id.clone(), style);
                    self.changed();
                }
                if ui
                    .button(self.tr("Restaurar elemento", "Reset element"))
                    .clicked()
                {
                    self.config.elements.remove(&id);
                    self.changed();
                }
                if id.starts_with("decoration:")
                    && ui
                        .button(self.tr("Eliminar decoración", "Remove decoration"))
                        .clicked()
                {
                    self.config.decorations.retain(|d| d.id != id);
                    self.selected = None;
                    self.changed();
                }
            }
        }
        ui.separator();
        let title = self.tr(
            "Marcos para toda la biblioteca",
            "Frames for the whole library",
        );
        egui::CollapsingHeader::new(title).show(ui, |ui| {
            let label = self.tr("Activar marcos", "Enable frames");
            let mut changed = ui.checkbox(&mut self.config.frames, label).changed();
            let mut kind = self.config.frame_style;
            self.frame_kind(ui, &mut kind, "global-frame");
            if kind != self.config.frame_style {
                self.config.frame_style = kind;
                changed = true;
            }
            changed |= ui
                .color_edit_button_srgb(&mut self.config.frame_color)
                .changed();
            let label = self.tr("Ancho del borde", "Border width");
            changed |= ui
                .add(egui::Slider::new(&mut self.config.frame_thickness, 2.0..=24.0).text(label))
                .changed();
            ui.horizontal(|ui| {
                if ui
                    .button("▧")
                    .on_hover_text(
                        self.tr("Elegir imagen, GIF o vídeo", "Choose image, GIF or video"),
                    )
                    .clicked()
                {
                    self.request_dialog(DialogTarget::GlobalFrame, ctx);
                }
                if ui
                    .button("×")
                    .on_hover_text(self.tr("Quitar marco multimedia", "Remove frame media"))
                    .clicked()
                {
                    self.config.frame_image = None;
                    self.config.frame_style = FrameStyle::Simple;
                    changed = true;
                }
            });
            let mut insets = self.config.frame_insets;
            if self.config.frame_style == FrameStyle::Media && self.inset_editor(ui, &mut insets) {
                self.config.frame_insets = insets;
                changed = true;
            }
            if changed {
                self.changed();
            }
        });
        ui.separator();
        if ui
            .button(self.tr("Restaurar distribución", "Reset layout"))
            .clicked()
        {
            self.config.dock = Dock::default();
            self.config.sections.clear();
            self.config.ordered.clear();
            self.config.hidden.clear();
            for element in self.config.elements.values_mut() {
                element.position = None;
                element.size = None;
            }
            if !self.config.decorations.is_empty() {
                self.config
                    .dock
                    .insert_at("library", "decorations", Edge::Bottom);
            }
            self.changed();
        }
        if ui
            .add_sized(
                [ui.available_width(), 34.0],
                egui::Button::new(self.tr("Guardar y terminar", "Save and finish")),
            )
            .clicked()
        {
            self.editing = false;
            self.settings_open = false;
            self.persist();
        }
        ui.small(if self.dirty.is_some() {
            self.tr("Guardando…", "Saving…")
        } else {
            self.tr("Guardado automático", "Changes save automatically")
        });
    }
    fn frame_kind(&self, ui: &mut Ui, kind: &mut FrameStyle, id: &str) {
        egui::ComboBox::from_id_salt(id)
            .selected_text(match kind {
                FrameStyle::Simple => self.tr("Borde simple", "Simple border"),
                FrameStyle::Aero => self.tr("Aero / Windows 7", "Aero / Windows 7"),
                FrameStyle::Media => self.tr("Imagen / GIF / vídeo", "Image / GIF / video"),
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    kind,
                    FrameStyle::Simple,
                    self.tr("Borde simple", "Simple border"),
                );
                ui.selectable_value(kind, FrameStyle::Aero, "Aero / Windows 7");
                ui.selectable_value(
                    kind,
                    FrameStyle::Media,
                    self.tr("Imagen / GIF / vídeo", "Image / GIF / video"),
                );
            });
    }
    fn inset_editor(&self, ui: &mut Ui, insets: &mut [f32; 4]) -> bool {
        let mut changed = false;
        ui.small(self.tr(
            "Recorte de los bordes de la imagen (el centro no se pinta).",
            "Source edge slices (the center is never painted).",
        ));
        for (index, label) in [
            self.tr("Izquierda", "Left"),
            self.tr("Arriba", "Top"),
            self.tr("Derecha", "Right"),
            self.tr("Abajo", "Bottom"),
        ]
        .into_iter()
        .enumerate()
        {
            changed |= ui
                .add(egui::Slider::new(&mut insets[index], 0.01..=0.45).text(label))
                .changed();
        }
        changed
    }
    fn pane_label(&self, id: &str) -> String {
        match id {
            "canvas" => self.tr("Lienzo completo", "Whole canvas"),
            "navigation" => self.tr("Navegación", "Navigation"),
            "library" => self.tr("Biblioteca", "Library"),
            "player" => self.tr("Reproducción", "Player"),
            _ => self.tr("Panel de decoraciones", "Decorations panel"),
        }
    }
    fn library_settings(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.heading(self.tr("Biblioteca", "Library"));
        let folder = self
            .config
            .folder
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| self.tr("Sin carpeta", "No folder"));
        ui.label(folder);
        ui.horizontal(|ui| {
            if ui
                .button("▱")
                .on_hover_text(self.tr("Elegir carpeta", "Choose folder"))
                .clicked()
            {
                self.request_dialog(DialogTarget::Folder, ctx);
            }
            if ui
                .button("↻")
                .on_hover_text(self.tr("Actualizar biblioteca", "Refresh library"))
                .clicked()
            {
                self.start_scan(ctx);
            }
        });
        ui.separator();
        ui.heading(self.tr("Letras", "Lyrics"));
        let label = self.tr(
            "Buscar letras en internet con LRCLIB",
            "Find lyrics online with LRCLIB",
        );
        if ui.checkbox(&mut self.config.online_lyrics, label).changed() {
            self.lyrics = None;
            self.changed();
        }
        ui.small(self.tr("Solo al abrir Letra: se envían título, artistas, álbum y duración. No se sube el audio. Los resultados se guardan para usarlos sin conexión.","Only when Lyrics is opened: title, artists, album and duration are sent. Audio is never uploaded. Results are cached for offline use."));
        ui.hyperlink_to("LRCLIB", "https://lrclib.net");
        ui.separator();
        ui.heading(self.tr("Artistas", "Artists"));
        ui.label(self.tr("Clic derecho en un artista para cambiar su nombre. En una canción, «Editar artistas» permite separar los créditos con punto y coma.","Right-click an artist to rename them. On a song, ‘Edit artists’ lets you separate credits with semicolons."));
        ui.small(self.tr(
            "Los cambios se guardan en Wallfy; no se modifican las etiquetas originales.",
            "Changes are saved in Wallfy; original file tags are not modified.",
        ));
    }
    pub(super) fn draw_forms(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.form.take() else {
            return;
        };
        let mut keep = true;
        let mut open = true;
        let title = match &form {
            Form::Artist(_, _) => self.tr("Cambiar nombre del artista", "Rename artist"),
            Form::Credits(_, _) => self.tr("Editar artistas", "Edit artists"),
            Form::Playlist(Some(_), _) => self.tr("Renombrar playlist", "Rename playlist"),
            Form::Playlist(None, _) => self.tr("Nueva playlist", "New playlist"),
            Form::DeletePlaylist(_) => self.tr("Eliminar playlist", "Delete playlist"),
        };
        egui::Window::new(title)
            .id(egui::Id::new("form"))
            .default_width(340.0)
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                match &mut form {
                    Form::Artist(_, name) | Form::Playlist(_, name) => {
                        ui.text_edit_singleline(name);
                    }
                    Form::Credits(_, names) => {
                        ui.label(self.tr(
                            "Un artista por nombre, separados con ;",
                            "Separate artist names with ;",
                        ));
                        ui.text_edit_multiline(names);
                    }
                    Form::DeletePlaylist(index) => {
                        ui.label(
                            self.config
                                .playlists
                                .get(*index)
                                .map(|p| p.name.as_str())
                                .unwrap_or_default(),
                        );
                        ui.label(self.tr(
                            "Las canciones permanecerán en tu biblioteca.",
                            "The tracks will stay in your library.",
                        ));
                    }
                }
                if ui
                    .button(if matches!(form, Form::DeletePlaylist(_)) {
                        self.tr("Eliminar", "Delete")
                    } else {
                        self.tr("Guardar", "Save")
                    })
                    .clicked()
                {
                    match &form {
                        Form::Artist(key, name) if !name.trim().is_empty() => {
                            self.config
                                .artist_names
                                .insert(key.clone(), name.trim().into());
                            keep = false;
                        }
                        Form::Credits(path, names) => {
                            let names: Vec<String> = names
                                .split([';', '\n'])
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                                .collect();
                            if !names.is_empty() {
                                self.config.artist_credits.insert(library::key(path), names);
                                keep = false;
                            }
                        }
                        Form::Playlist(index, name) if !name.trim().is_empty() => {
                            let name = name.trim();
                            if !self
                                .config
                                .playlists
                                .iter()
                                .enumerate()
                                .any(|(i, p)| Some(i) != *index && p.name == name)
                            {
                                if let Some(index) = index {
                                    self.config.playlists[*index].name = name.into();
                                } else {
                                    self.config.playlists.push(Playlist {
                                        name: name.into(),
                                        tracks: vec![],
                                    });
                                    self.view = View::Playlists;
                                    self.filter = None;
                                }
                                keep = false;
                            }
                        }
                        Form::DeletePlaylist(index) => {
                            if *index < self.config.playlists.len() {
                                self.config.playlists.remove(*index);
                                self.filter = None;
                                self.back_stack.clear();
                            }
                            keep = false;
                        }
                        _ => {}
                    }
                    if !keep {
                        self.changed();
                    } else {
                        self.notify(self.tr(
                            "Revisa el nombre: no puede estar vacío ni repetido.",
                            "Check the name: it cannot be empty or duplicated.",
                        ));
                    }
                }
            });
        if keep && open {
            self.form = Some(form);
        }
    }
}
