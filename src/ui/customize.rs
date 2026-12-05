use super::*;
use serde_json::Value;

const DESIGN_FIELDS: &[&str] = &[
    "sections",
    "elements",
    "accent",
    "frames",
    "frame_color",
    "frame_width",
    "frame_image",
    "dock",
    "layout_mode",
    "ordered",
    "decorations",
    "background",
    "panel",
    "text",
    "muted",
    "theme",
    "progress",
    "frame_style",
    "frame_insets",
    "frame_thickness",
    "sync_bpm",
    "beats_per_loop",
    "card_width",
    "ui_scale",
    "hidden",
    "labels",
];

pub(super) struct LyricPicker {
    pub path: PathBuf,
    pub url: String,
    pub invalid: bool,
}

impl PlayerApp {
    pub(super) fn design(&self) -> Value {
        let mut value = serde_json::to_value(&self.config).unwrap_or_default();
        if let Some(fields) = value.as_object_mut() {
            fields.retain(|key, _| DESIGN_FIELDS.contains(&key.as_str()));
        }
        value
    }

    pub(super) fn apply_design(&mut self, design: Value, ctx: &egui::Context) {
        let mut value = serde_json::to_value(&self.config).unwrap_or_default();
        if let (Some(fields), Some(saved)) = (value.as_object_mut(), design.as_object()) {
            for key in DESIGN_FIELDS {
                if let Some(field) = saved.get(*key) {
                    fields.insert((*key).into(), field.clone());
                }
            }
        }
        if let Ok(config) = serde_json::from_value(value) {
            self.config = config;
            self.setup(ctx);
            self.changed();
        }
    }

    pub(super) fn commit_edit(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.primary_down()) {
            return;
        }
        if let Some(before) = self.edit_start.take() {
            if self.design() != before {
                if self.undo.len() == 64 {
                    self.undo.remove(0);
                }
                self.undo.push(before);
            }
        }
    }

    pub(super) fn undo_edit(&mut self, ctx: &egui::Context) {
        if let Some(previous) = self.undo.pop() {
            self.apply_design(previous, ctx);
            self.edit_start = Some(self.design());
        }
    }

    pub(super) fn hidden(&self, id: &str) -> bool {
        self.config.layout_mode == LayoutMode::Free && self.config.hidden.contains(id)
    }

    pub(super) fn delete_selected(&mut self) {
        let Some(id) = self.selected.take() else {
            return;
        };
        if id.starts_with("decoration:") {
            self.config
                .decorations
                .retain(|decoration| decoration.id != id);
            self.config.elements.remove(&id);
        } else if self.config.layout_mode == LayoutMode::Free {
            self.config.hidden.insert(id);
        } else {
            self.selected = Some(id);
            return;
        }
        self.changed();
    }

    pub(super) fn caption(&self, id: &str, original: &str) -> String {
        self.config
            .elements
            .get(id)
            .and_then(|style| style.label.clone())
            .unwrap_or_else(|| self.romanize(original))
    }

    pub(super) fn romanize(&self, original: &str) -> String {
        if self.config.romaji
            && original
                .chars()
                .any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'))
        {
            let mut cache = self.romaji_cache.borrow_mut();
            if let Some(text) = cache.get(original) {
                return text.clone();
            }
            if cache.len() >= 4096 {
                cache.clear();
            }
            static ROMANIZER: std::sync::LazyLock<ib_romaji::HepburnRomanizer> =
                std::sync::LazyLock::new(ib_romaji::HepburnRomanizer::default);
            let mut text = String::new();
            let mut remaining = original;
            while let Some(first) = remaining.chars().next() {
                if let Some((length, reading)) = ROMANIZER
                    .romanize_and_try_for_each(remaining, |length, reading| Some((length, reading)))
                {
                    text.push_str(reading);
                    remaining = &remaining[length..];
                } else {
                    text.push(first);
                    remaining = &remaining[first.len_utf8()..];
                }
            }
            cache.insert(original.into(), text.clone());
            text
        } else {
            original.into()
        }
    }

    pub(super) fn draw_lyric_picker(&mut self, ctx: &egui::Context) {
        let Some(mut picker) = self.lyric_picker.take() else {
            return;
        };
        let mut open = true;
        let mut selection = None;
        egui::Window::new(self.tr("Elegir letra en LRCLIB", "Choose lyrics from LRCLIB"))
            .id(egui::Id::new("lyric-picker"))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(self.tr(
                    "Pega el enlace de la letra que quieres usar para esta canción.",
                    "Paste the link to the lyrics you want for this track.",
                ));
                let hint = "https://lrclib.net/tracks/3396226";
                let field = ui.add(
                    egui::TextEdit::singleline(&mut picker.url)
                        .hint_text(hint)
                        .desired_width(330.0),
                );
                if field.changed() {
                    picker.invalid = false;
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui
                    .button(self.tr("Vincular letra", "Link lyrics"))
                    .clicked()
                    || enter
                {
                    if let Some(id) = crate::lyrics::link_id(&picker.url) {
                        selection = Some(Some(id));
                    } else {
                        picker.invalid = true;
                    }
                }
                if picker.invalid {
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        self.tr(
                            "Introduce un enlace válido de LRCLIB.",
                            "Enter a valid LRCLIB link.",
                        ),
                    );
                }
                if ui
                    .button(self.tr("Restaurar búsqueda automática", "Restore automatic match"))
                    .clicked()
                {
                    selection = Some(None);
                }
            });
        if let Some(id) = selection {
            let key = library::key(&picker.path);
            if let Some(id) = id {
                self.config.lyric_routes.insert(key, id);
            } else {
                self.config.lyric_routes.remove(&key);
            }
            self.changed();
            if self.audio.current.as_ref() == Some(&picker.path) {
                self.lyrics = None;
                self.lyrics_pending = None;
                self.lyrics_line = None;
                self.request_lyrics(ctx);
            }
        } else if open {
            self.lyric_picker = Some(picker);
        }
    }
}

impl PlayerApp {
    pub(super) fn move_decoration(&mut self, id: &str, pane: &str) {
        if let Some(decoration) = self
            .config
            .decorations
            .iter_mut()
            .find(|entry| entry.id == id)
        {
            decoration.section = pane.into();
            if pane == "decorations" && !self.config.dock.panes().iter().any(|id| id == pane) {
                self.config.dock.insert_at("library", pane, Edge::Bottom);
            }
            self.changed();
        }
    }

    pub(super) fn caption_editor(
        &self,
        ui: &mut egui::Ui,
        field: &mut Option<String>,
        id: &str,
        subtitle: bool,
    ) {
        ui.horizontal(|ui| {
            ui.label(if subtitle {
                self.tr("Subtítulo", "Subtitle")
            } else {
                self.tr("Texto", "Text")
            });
            let hint = self.element_names.get(id).map_or("", String::as_str);
            let mut text = field.clone().unwrap_or_default();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut text)
                        .id_salt(("caption", id, subtitle))
                        .hint_text(hint)
                        .desired_width(150.0),
                )
                .changed()
            {
                *field = (!text.is_empty()).then_some(text);
            }
        });
    }

    pub(super) fn design_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui
            .add_enabled(
                !self.undo.is_empty(),
                egui::Button::new(self.tr("Deshacer · Ctrl+Z", "Undo · Ctrl+Z")),
            )
            .clicked()
        {
            self.undo_edit(ctx);
        }
        egui::CollapsingHeader::new(self.tr("Perfiles de diseño", "Layout profiles")).show(
            ui,
            |ui| {
                ui.text_edit_singleline(&mut self.profile_name);
                if ui
                    .button(self.tr("Guardar perfil", "Save profile"))
                    .clicked()
                    && !self.profile_name.trim().is_empty()
                {
                    self.config
                        .profiles
                        .insert(self.profile_name.trim().into(), self.design());
                    self.changed();
                }
                let names: Vec<_> = self.config.profiles.keys().cloned().collect();
                for name in names {
                    ui.horizontal(|ui| {
                        if ui.button(&name).clicked() {
                            self.apply_design(self.config.profiles[&name].clone(), ctx);
                        }
                        if ui
                            .small_button("×")
                            .on_hover_text(self.tr("Quitar perfil", "Remove profile"))
                            .clicked()
                        {
                            self.config.profiles.remove(&name);
                            self.changed();
                        }
                    });
                }
            },
        );
    }

    pub(super) fn interface_text_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(self.tr(
            "Edita el texto mostrado. Un campo vacío recupera el original.",
            "Edit the displayed text. Clear a field to restore the original.",
        ));
        let hint = self.tr("Filtrar textos…", "Filter text…");
        ui.add(
            egui::TextEdit::singleline(&mut self.label_filter)
                .id_salt("wallfy-label-filter")
                .hint_text(hint),
        );
        let filter = self.label_filter.to_lowercase();
        for line in include_str!("labels.txt").lines() {
            let (original, english) = line.split_once('\t').unwrap_or((line, line));
            let mut value = self
                .config
                .labels
                .get(original)
                .cloned()
                .unwrap_or_default();
            if ![original, english, &value]
                .iter()
                .any(|text| text.to_lowercase().contains(&filter))
            {
                continue;
            }
            let default = if self.config.language == Language::En {
                english
            } else {
                original
            };
            ui.push_id(original, |ui| {
                ui.label(default);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut value)
                            .id_salt("value")
                            .hint_text(default)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    if value.is_empty() {
                        self.config.labels.remove(original);
                    } else {
                        self.config.labels.insert(original.into(), value);
                    }
                    self.changed();
                }
            });
        }
    }
}
