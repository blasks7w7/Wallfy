use super::*;
use crate::{config::Placement, layout::Axis};
use egui::{Align2, FontId, Sense, Stroke, StrokeKind, Ui, UiBuilder};

fn rectangles(
    ui: &mut Ui,
    tree: &mut Dock,
    rect: Rect,
    id: &str,
    editing: bool,
    accent: Color32,
    panes: &mut Vec<(String, Rect)>,
) -> bool {
    match tree {
        Dock::Pane(name) => {
            panes.push((name.clone(), rect));
            false
        }
        Dock::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let horizontal = *axis == Axis::Horizontal;
            let total = if horizontal {
                rect.width()
            } else {
                rect.height()
            };
            let gap = 10.0;
            *ratio = ratio.clamp(0.06, 0.94);
            let length = (total - gap) * (*ratio);
            let a = Rect::from_min_size(
                rect.min,
                if horizontal {
                    vec2(length, rect.height())
                } else {
                    vec2(rect.width(), length)
                },
            );
            let b = Rect::from_min_max(
                if horizontal {
                    pos2(a.right() + gap, rect.top())
                } else {
                    pos2(rect.left(), a.bottom() + gap)
                },
                rect.max,
            );
            let splitter = if horizontal {
                Rect::from_min_max(a.right_top(), b.left_bottom())
            } else {
                Rect::from_min_max(a.left_bottom(), b.right_top())
            };
            let response = ui.interact(splitter, egui::Id::new(("split", id)), Sense::drag());
            let mut changed = false;
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(if horizontal {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                });
            }
            if response.dragged() {
                let delta = ui.input(|i| i.pointer.delta());
                *ratio = (*ratio
                    + if horizontal {
                        delta.x / total
                    } else {
                        delta.y / total
                    })
                .clamp(0.06, 0.94);
                changed = true;
            }
            if editing {
                ui.painter().line_segment(
                    if horizontal {
                        [splitter.center_top(), splitter.center_bottom()]
                    } else {
                        [splitter.left_center(), splitter.right_center()]
                    },
                    Stroke::new(1.0_f32, accent.gamma_multiply(0.25)),
                );
            }
            changed |= rectangles(ui, first, a, &format!("{id}a"), editing, accent, panes);
            changed |= rectangles(ui, second, b, &format!("{id}b"), editing, accent, panes);
            changed
        }
    }
}
impl PlayerApp {
    fn pane_title(&self, id: &str) -> String {
        match id {
            "navigation" => self.tr("Biblioteca", "Library"),
            "library" => self.tr("Colección", "Collection"),
            "player" => self.tr("Reproducción", "Now playing"),
            "queue" => self.tr("Cola", "Queue"),
            "decorations" => self.tr("Decoraciones", "Decorations"),
            _ => self.tr("Wallfy", "Wallfy"),
        }
    }
    pub(super) fn draw_sections(&mut self, ui: &mut Ui, stage: Rect) {
        let mut dock = self.config.dock.clone();
        if self.config.layout_mode == LayoutMode::Free {
            for id in self.config.sections.keys() {
                if let Some(reduced) = dock.clone().remove(id) {
                    dock = reduced;
                }
            }
        }
        let mut panes = Vec::new();
        let changed = rectangles(
            ui,
            &mut dock,
            stage,
            "root",
            self.editing,
            self.accent(),
            &mut panes,
        );
        if changed {
            self.config.dock = dock;
            self.changed();
        }
        self.dock_regions = panes.clone();
        for (id, rect) in panes {
            if self.config.layout_mode == LayoutMode::Free && self.config.sections.contains_key(&id)
            {
                continue;
            }
            self.draw_pane(ui, &id, rect, stage, false);
        }
        if self.config.layout_mode == LayoutMode::Free {
            for (id, mut placement) in self.config.sections.clone() {
                placement.sanitize();
                let rect = Rect::from_min_size(
                    stage.min + vec2(placement.x * stage.width(), placement.y * stage.height()),
                    vec2(placement.w * stage.width(), placement.h * stage.height()),
                );
                // An egui Area is a floating panel inside the same OS window.
                egui::Area::new(egui::Id::new(("floating", &id)))
                    .order(egui::Order::Middle)
                    .fixed_pos(rect.min)
                    .movable(false)
                    .show(ui.ctx(), |child| {
                        child.set_min_size(rect.size());
                        self.draw_pane(child, &id, rect, stage, true);
                    });
            }
        }
    }
    fn draw_pane(&mut self, ui: &mut Ui, id: &str, rect: Rect, stage: Rect, floating: bool) {
        let section_id = format!("section:{id}");
        if self.hidden(&section_id) {
            return;
        }
        let title = self.caption(&section_id, &self.pane_title(id));
        self.element_names.insert(section_id.clone(), title.clone());
        ui.painter().rect_filled(rect, 10, self.panel());
        ui.painter().rect_stroke(
            rect,
            10,
            Stroke::new(1.0_f32, self.accent().gamma_multiply(0.22)),
            StrokeKind::Inside,
        );
        let header = Rect::from_min_size(
            rect.min + vec2(10.0, 4.0),
            vec2((rect.width() - 20.0).max(1.0), 28.0),
        );
        ui.painter().with_clip_rect(header).text(
            header.left_center(),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(10.0),
            self.muted(),
        );
        if self.editing {
            let response = ui.interact(
                header,
                egui::Id::new((id, "move-section")),
                Sense::click_and_drag(),
            );
            for x in [header.right() - 8.0, header.right() - 3.0] {
                for y in [
                    header.center().y - 5.0,
                    header.center().y,
                    header.center().y + 5.0,
                ] {
                    ui.painter().circle_filled(pos2(x, y), 1.1, self.accent());
                }
            }
            if response.clicked() {
                self.selected = Some(section_id);
            }
            if response.drag_started() {
                self.drag_section = Some(id.into());
                self.selected = Some(format!("section:{id}"));
                if floating {
                    self.floating_drag = Some(id.into());
                }
            }
            if response.dragged() && floating {
                if let Some(p) = self.config.sections.get_mut(id) {
                    let delta = ui.input(|i| i.pointer.delta());
                    p.x += delta.x / stage.width();
                    p.y += delta.y / stage.height();
                    p.sanitize();
                    self.changed();
                }
            }
            response.context_menu(|ui| {
                if !floating
                    && self.config.layout_mode == LayoutMode::Free
                    && ui
                        .button(self.tr("Desacoplar panel", "Float panel"))
                        .clicked()
                {
                    self.config.sections.insert(
                        id.into(),
                        Placement {
                            x: 0.2,
                            y: 0.15,
                            w: 0.45,
                            h: 0.7,
                        },
                    );
                    self.changed();
                    ui.close();
                }
                if floating
                    && ui
                        .button(self.tr("Volver a acoplar", "Dock panel"))
                        .clicked()
                {
                    self.config.sections.remove(id);
                    if !self.config.dock.panes().contains(&id.to_string()) {
                        self.config.dock.insert_at("library", id, Edge::Right);
                    }
                    self.changed();
                    ui.close();
                }
                if ui
                    .button(self.tr("Restaurar paneles", "Reset panels"))
                    .clicked()
                {
                    self.config.dock = Dock::default();
                    if !self.config.decorations.is_empty() {
                        self.config
                            .dock
                            .insert_at("library", "decorations", Edge::Bottom);
                    }
                    self.config.sections.clear();
                    self.changed();
                    ui.close();
                }
            });
            if floating {
                let resize = Rect::from_min_size(rect.max - vec2(16.0, 16.0), vec2(16.0, 16.0));
                let response =
                    ui.interact(resize, egui::Id::new((id, "resize-section")), Sense::drag());
                ui.painter().line_segment(
                    [resize.left_bottom(), resize.right_top()],
                    Stroke::new(2.0_f32, self.accent()),
                );
                if response.dragged() {
                    if let Some(p) = self.config.sections.get_mut(id) {
                        let delta = ui.input(|i| i.pointer.delta());
                        p.w = (p.w + delta.x / stage.width()).clamp(0.1, (1.0 - p.x).max(0.1));
                        p.h = (p.h + delta.y / stage.height()).clamp(0.2, (1.0 - p.y).max(0.2));
                        self.changed();
                    }
                }
            }
        }
        let body = Rect::from_min_max(rect.min + vec2(10.0, 38.0), rect.max - vec2(10.0, 12.0));
        if body.width() < 25.0 || body.height() < 30.0 {
            return;
        }
        let mut content = body;
        if self.config.layout_mode == LayoutMode::Ordered
            && id != "decorations"
            && self
                .config
                .decorations
                .iter()
                .any(|decoration| decoration.section == id)
        {
            let height = (body.height() * 0.30).min(200.0);
            content.max.y -= height + 6.0;
            let strip = Rect::from_min_max(pos2(body.left(), body.bottom() - height), body.max);
            self.decoration_strip(ui, id, strip);
        }
        let body = content;
        let mut child = ui.new_child(UiBuilder::new().id_salt(("pane", id)).max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        match id {
            "navigation" => self.draw_navigation(&mut child, body),
            "library" => self.draw_library(&mut child, body),
            "player" => self.draw_player(&mut child, body),
            "queue" => self.draw_queue(&mut child, body),
            "decorations" => self.decoration_strip(&mut child, id, body),
            _ => {}
        }
        if self.config.layout_mode == LayoutMode::Free && id != "decorations" {
            self.draw_decorations(&mut child, id, body);
        }
    }
    fn decoration_strip(&mut self, ui: &mut Ui, id: &str, area: Rect) {
        let mut strip = ui.new_child(
            UiBuilder::new()
                .id_salt(("decoration-strip", id))
                .max_rect(area),
        );
        strip.set_clip_rect(area.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical()
            .max_height(area.height())
            .show(&mut strip, |ui| {
                let (canvas, _) = ui
                    .allocate_exact_size(vec2(ui.available_width(), area.height()), Sense::hover());
                let canvas = if self.config.layout_mode == LayoutMode::Ordered {
                    Rect::from_min_size(
                        canvas.min,
                        vec2(
                            canvas.width(),
                            1300.0 * self.config.decorations.len().max(1) as f32,
                        ),
                    )
                } else {
                    canvas
                };
                self.draw_decorations(ui, id, canvas);
            });
    }
    pub(super) fn finish_dock_drag(&mut self, ui: &mut Ui, stage: Rect) {
        let Some(source) = self.drag_section.clone() else {
            return;
        };
        let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let target = self
            .dock_regions
            .iter()
            .find(|(id, rect)| id != &source && rect.contains(pointer))
            .cloned();
        let mut edge = Edge::Center;
        if let Some((_, rect)) = &target {
            let x = (pointer.x - rect.left()) / rect.width();
            let y = (pointer.y - rect.top()) / rect.height();
            edge = if x < 0.22 {
                Edge::Left
            } else if x > 0.78 {
                Edge::Right
            } else if y < 0.25 {
                Edge::Top
            } else if y > 0.75 {
                Edge::Bottom
            } else {
                Edge::Center
            };
            let mut preview = *rect;
            match edge {
                Edge::Left => preview.max.x = rect.center().x,
                Edge::Right => preview.min.x = rect.center().x,
                Edge::Top => preview.max.y = rect.center().y,
                Edge::Bottom => preview.min.y = rect.center().y,
                Edge::Center => {}
            }
            ui.painter()
                .rect_filled(preview, 8, self.accent().gamma_multiply(0.22));
            ui.painter().rect_stroke(
                preview,
                8,
                Stroke::new(2.0_f32, self.accent()),
                StrokeKind::Inside,
            );
            ui.painter().text(
                preview.center(),
                Align2::CENTER_CENTER,
                if edge == Edge::Center {
                    self.tr("Intercambiar", "Swap")
                } else {
                    self.tr("Acoplar aquí", "Dock here")
                },
                FontId::proportional(18.0),
                self.text(),
            );
        }
        if ui.input(|i| i.pointer.any_released()) {
            if let Some((target, _)) = target {
                self.config.sections.remove(&source);
                if self.config.dock.move_pane(&source, &target, edge) {
                    self.changed();
                }
            } else if self.config.layout_mode == LayoutMode::Free && self.floating_drag.is_none() {
                let p = Placement {
                    x: ((pointer.x - stage.left()) / stage.width()).clamp(0.0, 0.55),
                    y: ((pointer.y - stage.top()) / stage.height()).clamp(0.0, 0.3),
                    w: 0.45,
                    h: 0.7,
                };
                self.config.sections.insert(source, p);
                self.changed();
            }
            self.drag_section = None;
            self.floating_drag = None;
        }
    }
}
