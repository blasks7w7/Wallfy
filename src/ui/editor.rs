use super::*;
use egui::{FontId, Response, Sense, Stroke, StrokeKind, Ui};

impl PlayerApp {
    pub(super) fn element(
        &mut self,
        ui: &mut Ui,
        id: &str,
        default: Rect,
        region: Rect,
    ) -> (Rect, Response) {
        self.element_names
            .entry(id.into())
            .or_insert_with(|| id.replace('.', " / "));
        self.element_sizes.insert(id.into(), default.size());
        if self.hidden(id) {
            let rect = Rect::from_min_size(default.min, egui::Vec2::ZERO);
            return (rect, ui.interact(rect, egui::Id::new(id), Sense::hover()));
        }
        let free = self.config.layout_mode == LayoutMode::Free;
        let style = self.config.elements.get(id).cloned().unwrap_or_default();
        let minimum = if is_card(id) {
            vec2(80.0, 120.0)
        } else {
            vec2(20.0, 20.0)
        };
        let size = if free {
            style
                .size
                .map(|s| vec2(s[0], s[1]))
                .unwrap_or(default.size())
                .max(minimum)
                .min(region.size())
        } else {
            style
                .size
                .map(|s| {
                    vec2(s[0], s[1]).max(if is_card(id) || id == "player.cover" {
                        vec2(50.0, 76.0)
                    } else {
                        vec2(8.0, 8.0)
                    })
                })
                .unwrap_or(default.size())
                .min(default.size())
        }
        .max(vec2(8.0, 8.0));
        let position = if free {
            style
                .position
                .map(|p| region.min + vec2(p[0] * region.width(), p[1] * region.height()))
                .unwrap_or(default.min)
        } else {
            default.min
        };
        let position = pos2(
            position
                .x
                .clamp(region.left(), (region.right() - size.x).max(region.left())),
            position
                .y
                .clamp(region.top(), (region.bottom() - size.y).max(region.top())),
        );
        let rect = Rect::from_min_size(position, size);
        let response = ui.interact(
            rect,
            egui::Id::new(id),
            if self.editing {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        if let Some(group) = &self.current_group {
            self.order_regions
                .entry(group.clone())
                .or_default()
                .push((id.into(), rect.intersect(ui.clip_rect())));
        }
        if self.editing {
            if response.clicked() || response.secondary_clicked() || response.drag_started() {
                self.selected = Some(id.into());
            }
            if response.secondary_clicked() {
                self.settings_open = true;
                self.settings_tab = 1;
                self.inspector = true;
            }
            if response.dragged() {
                if free {
                    let delta = ui.input(|i| i.pointer.delta());
                    let x = ((position.x - region.left() + delta.x) / region.width())
                        .clamp(0.0, (1.0 - size.x / region.width()).max(0.0));
                    let y = ((position.y - region.top() + delta.y) / region.height())
                        .clamp(0.0, (1.0 - size.y / region.height()).max(0.0));
                    self.config.elements.entry(id.into()).or_default().position = Some([x, y]);
                    self.changed();
                } else if let Some(group) = &self.current_group {
                    self.drag_item = Some((group.clone(), id.into()));
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            let selected = self.selected.as_deref() == Some(id);
            if selected {
                self.selection_outline = Some((rect, ui.clip_rect()));
            }
            ui.painter().rect_stroke(
                rect.expand(1.0),
                4,
                Stroke::new(
                    0.5_f32,
                    self.accent()
                        .gamma_multiply(if selected { 0.9 } else { 0.25 }),
                ),
                StrokeKind::Outside,
            );
            if selected {
                let handle = Rect::from_min_size(rect.max - vec2(12.0, 12.0), vec2(12.0, 12.0));
                let resize = ui.interact(handle, egui::Id::new((id, "size")), Sense::drag());
                if resize.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                if resize.dragged() {
                    let limit = if free {
                        region.max - position
                    } else {
                        vec2(1200.0, 1200.0)
                    };
                    let size = (size + ui.input(|i| i.pointer.delta()))
                        .max(minimum)
                        .min(limit);
                    self.config.elements.entry(id.into()).or_default().size =
                        Some([size.x, size.y]);
                    self.changed();
                }
            }
        }
        (rect, response)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Layout calls specify a stable ID, geometry, icon and action."
    )]
    pub(super) fn button(
        &mut self,
        ui: &mut Ui,
        region: Rect,
        id: &str,
        default: Rect,
        icon: Icon,
        tooltip: &str,
        active: bool,
        action: Action,
    ) {
        let (rect, response) = self.element(ui, id, default, region);
        self.element_names.insert(id.into(), tooltip.into());
        if self.hidden(id) {
            return;
        }
        let tooltip = self.caption(id, tooltip);
        let tooltip = tooltip.as_str();
        let response = response.on_hover_text(tooltip);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
        let fill = if active {
            self.accent().gamma_multiply(0.18)
        } else if response.hovered() {
            self.accent().gamma_multiply(0.10)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 8, fill);
        if active {
            ui.painter().rect_stroke(
                rect,
                8,
                Stroke::new(1.0_f32, self.accent().gamma_multiply(0.45)),
                StrokeKind::Inside,
            );
        }
        let icon_rect = Rect::from_center_size(
            rect.center(),
            vec2(
                rect.width().min(rect.height()),
                rect.width().min(rect.height()),
            ) * 0.72,
        );
        let style = self.config.elements.get(id).cloned().unwrap_or_default();
        let texture = style.image.as_ref().and_then(|p| {
            self.images.texture_with(
                ui.ctx(),
                p,
                style.sync_bpm.unwrap_or(self.config.sync_bpm),
                style.beats_per_loop.unwrap_or(self.config.beats_per_loop),
            )
        });
        if let Some(texture) = texture {
            art::paint_image(ui.painter(), texture, icon_rect, false);
        } else {
            icons::draw(
                ui.painter(),
                icon_rect,
                icon,
                if active { self.accent() } else { self.text() },
            );
        }
        if response.clicked()
            && (!self.editing
                || matches!(
                    action,
                    Action::View(_) | Action::Edit | Action::Settings | Action::AddMedia
                ))
        {
            self.actions.push(action);
        }
        response.context_menu(|ui| {
            if ui
                .button(self.tr("Personalizar icono", "Customize icon"))
                .clicked()
            {
                self.open_editor();
                self.selected = Some(id.into());
                ui.close();
            }
        });
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Text drawing combines its stable ID, geometry and typography."
    )]
    pub(super) fn text_element(
        &mut self,
        ui: &mut Ui,
        region: Rect,
        id: &str,
        rect: Rect,
        text: &str,
        size: f32,
        color: Color32,
    ) {
        let (rect, _) = self.element(ui, id, rect, region);
        self.element_names
            .insert(id.into(), text.chars().take(32).collect());
        if self.hidden(id) {
            return;
        }
        let style = self.config.elements.get(id);
        let size = style.and_then(|style| style.text_size).unwrap_or(size);
        let text = self.caption(id, text);
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if let Some(texture) = self
            .config
            .elements
            .get(id)
            .and_then(|e| e.image.clone())
            .and_then(|path| self.images.texture(ui.ctx(), &path))
        {
            art::paint_image(&painter, texture, rect, false);
            return;
        }
        let galley = painter.layout(text, FontId::proportional(size), color, rect.width());
        painter.galley(rect.min, galley, color);
    }
    pub(super) fn order<T>(&self, group: &str, items: &mut [T], key: impl Fn(&T) -> String) {
        if self.config.layout_mode != LayoutMode::Ordered {
            return;
        }
        if let Some(order) = self.config.ordered.get(group) {
            let ranks: BTreeMap<_, _> = order.iter().enumerate().map(|(i, id)| (id, i)).collect();
            items.sort_by_key(|item| ranks.get(&key(item)).copied().unwrap_or(usize::MAX));
        }
    }
    pub(super) fn finish_order_drag(&mut self, ui: &mut Ui) {
        let Some((group, source)) = self.drag_item.clone() else {
            return;
        };
        let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let targets = self.order_regions.get(&group).cloned().unwrap_or_default();
        let target = targets
            .iter()
            .find(|(id, rect)| id != &source && rect.contains(pointer));
        if let Some((_, rect)) = target {
            ui.painter().rect_stroke(
                *rect,
                6,
                Stroke::new(3.0_f32, self.accent()),
                StrokeKind::Inside,
            );
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if ui.input(|i| i.pointer.any_released()) {
            if let Some((target, _)) = target {
                let order = self
                    .config
                    .ordered
                    .entry(group)
                    .or_insert_with(|| targets.iter().map(|(id, _)| id.clone()).collect());
                for (id, _) in &targets {
                    if !order.contains(id) {
                        order.push(id.clone());
                    }
                }
                crate::layout::move_item(order, &source, target);
                self.changed();
            } else if source.starts_with("decoration:") {
                if let Some((pane, _)) = self
                    .dock_regions
                    .iter()
                    .find(|(_, rect)| rect.contains(pointer))
                    .cloned()
                {
                    self.move_decoration(&source, &pane);
                }
            }
            self.drag_item = None;
        }
    }
    pub(super) fn draw_decorations(&mut self, ui: &mut Ui, section: &str, region: Rect) {
        let mut items: Vec<_> = self
            .config
            .decorations
            .iter()
            .filter(|d| d.section == section)
            .cloned()
            .collect();
        let group = format!("decorations:{section}");
        self.order(&group, &mut items, |d| d.id.clone());
        self.current_group = Some(group);
        let mut cursor = region.min;
        let mut row_height = 0.0_f32;
        for (index, item) in items.into_iter().enumerate() {
            let size = self
                .config
                .elements
                .get(&item.id)
                .and_then(|style| style.size)
                .map_or(vec2(116.0, 116.0), |size| vec2(size[0], size[1]));
            let size = vec2(size.x.min(region.width()), size.y);
            if cursor.x > region.left() && cursor.x + size.x > region.right() {
                cursor.x = region.left();
                cursor.y += row_height + 8.0;
                row_height = 0.0;
            }
            let default = Rect::from_min_size(cursor, size);
            cursor.x += size.x + 8.0;
            row_height = row_height.max(size.y);
            if self.config.layout_mode == LayoutMode::Ordered {
                ui.expand_to_include_rect(default);
            }
            let (rect, response) = self.element(ui, &item.id, default, region);
            self.element_names.insert(
                item.id.clone(),
                format!("{} {}", self.tr("Decoración", "Decoration"), index + 1),
            );
            let style = self
                .config
                .elements
                .get(&item.id)
                .cloned()
                .unwrap_or_default();
            if let Some(texture) = style.image.as_ref().and_then(|p| {
                self.images.texture_with(
                    ui.ctx(),
                    p,
                    style.sync_bpm.unwrap_or(self.config.sync_bpm),
                    style.beats_per_loop.unwrap_or(self.config.beats_per_loop),
                )
            }) {
                art::paint_image(ui.painter(), texture, rect, false);
            }
            response.context_menu(|ui| {
                if ui.button(self.tr("Personalizar", "Customize")).clicked() {
                    self.open_editor();
                    self.selected = Some(item.id.clone());
                    ui.close();
                }
                if ui
                    .button(self.tr("Eliminar decoración", "Remove decoration"))
                    .clicked()
                {
                    self.config.decorations.retain(|d| d.id != item.id);
                    self.changed();
                    ui.close();
                }
            });
        }
        self.current_group = None;
    }
}
pub(super) fn is_card(id: &str) -> bool {
    ["track:", "album:", "artist:", "playlist:"]
        .iter()
        .any(|prefix| id.starts_with(prefix))
}
