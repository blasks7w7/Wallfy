//! Vector icons are easy to replace; user-provided bitmap images take precedence.
use eframe::egui::{self, pos2, vec2, Color32, Painter, Rect, Stroke};

#[derive(Clone, Copy)]
pub enum Icon {
    Music,
    Album,
    Artist,
    Playlist,
    Folder,
    Play,
    Pause,
    Previous,
    Next,
    Shuffle,
    Settings,
    Repeat,
    Heart,
    Volume,
    Clock,
    Close,
    Sort,
    Check,
    Queue,
    Lyrics,
    Refresh,
    Plus,
}

pub fn draw(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let r = Rect::from_center_size(
        rect.center(),
        vec2(
            rect.width().min(rect.height()),
            rect.width().min(rect.height()),
        ) * 0.78,
    );
    let point = |x: f32, y: f32| pos2(r.left() + x * r.width(), r.top() + y * r.height());
    let s = Stroke::new(1.8_f32, color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([point(a.0, a.1), point(b.0, b.1)], s);
    };
    match icon {
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![point(0.32, 0.16), point(0.84, 0.5), point(0.32, 0.84)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            for x in [0.26, 0.59] {
                p.rect_filled(
                    Rect::from_min_max(point(x, 0.18), point(x + 0.15, 0.82)),
                    1,
                    color,
                );
            }
        }
        Icon::Previous | Icon::Next => {
            let flip = matches!(icon, Icon::Previous);
            let x = |x| if flip { 1.0 - x } else { x };
            p.add(egui::Shape::convex_polygon(
                vec![point(x(0.18), 0.2), point(x(0.7), 0.5), point(x(0.18), 0.8)],
                color,
                Stroke::NONE,
            ));
            line((x(0.8), 0.2), (x(0.8), 0.8));
        }
        Icon::Music => {
            line((0.36, 0.73), (0.36, 0.18));
            line((0.36, 0.18), (0.83, 0.08));
            line((0.83, 0.08), (0.83, 0.64));
            p.circle_filled(point(0.22, 0.78), r.width() * 0.14, color);
            p.circle_filled(point(0.69, 0.68), r.width() * 0.14, color);
        }
        Icon::Album => {
            p.circle_stroke(r.center(), r.width() * 0.41, s);
            p.circle_stroke(r.center(), r.width() * 0.13, s);
            line((0.22, 0.4), (0.4, 0.22));
        }
        Icon::Artist => {
            p.circle_stroke(point(0.5, 0.27), r.width() * 0.18, s);
            p.add(egui::Shape::line(
                vec![
                    point(0.15, 0.88),
                    point(0.18, 0.68),
                    point(0.32, 0.55),
                    point(0.68, 0.55),
                    point(0.82, 0.68),
                    point(0.85, 0.88),
                ],
                s,
            ));
        }
        Icon::Playlist | Icon::Queue => {
            for y in [0.25, 0.5, 0.75] {
                line((0.28, y), (0.88, y));
                p.circle_filled(point(0.1, y), 1.5, color);
            }
        }
        Icon::Folder => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(0.08, 0.23),
                    point(0.4, 0.23),
                    point(0.5, 0.35),
                    point(0.92, 0.35),
                    point(0.92, 0.83),
                    point(0.08, 0.83),
                ],
                s,
            ));
        }
        Icon::Shuffle => {
            line((0.1, 0.25), (0.32, 0.25));
            line((0.32, 0.25), (0.7, 0.75));
            line((0.7, 0.75), (0.9, 0.75));
            line((0.1, 0.75), (0.32, 0.75));
            line((0.32, 0.75), (0.7, 0.25));
            line((0.7, 0.25), (0.9, 0.25));
            for y in [0.25, 0.75] {
                line((0.76, y - 0.13), (0.9, y));
                line((0.76, y + 0.13), (0.9, y));
            }
        }
        Icon::Settings => {
            p.circle_stroke(r.center(), r.width() * 0.28, s);
            p.circle_stroke(r.center(), r.width() * 0.10, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let v = vec2(a.cos(), a.sin());
                p.line_segment(
                    [
                        r.center() + v * r.width() * 0.29,
                        r.center() + v * r.width() * 0.43,
                    ],
                    s,
                );
            }
        }
        Icon::Repeat => {
            p.add(egui::Shape::line(
                vec![
                    point(0.12, 0.58),
                    point(0.12, 0.25),
                    point(0.85, 0.25),
                    point(0.7, 0.1),
                ],
                s,
            ));
            p.add(egui::Shape::line(
                vec![
                    point(0.88, 0.42),
                    point(0.88, 0.75),
                    point(0.15, 0.75),
                    point(0.3, 0.9),
                ],
                s,
            ));
        }
        Icon::Heart => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(0.5, 0.85),
                    point(0.1, 0.45),
                    point(0.1, 0.25),
                    point(0.25, 0.15),
                    point(0.4, 0.15),
                    point(0.5, 0.3),
                    point(0.6, 0.15),
                    point(0.75, 0.15),
                    point(0.9, 0.25),
                    point(0.9, 0.45),
                ],
                s,
            ));
        }
        Icon::Volume => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(0.1, 0.35),
                    point(0.3, 0.35),
                    point(0.55, 0.12),
                    point(0.55, 0.88),
                    point(0.3, 0.65),
                    point(0.1, 0.65),
                ],
                s,
            ));
            line((0.75, 0.3), (0.9, 0.5));
            line((0.9, 0.5), (0.75, 0.7));
        }
        Icon::Clock => {
            p.circle_stroke(r.center(), r.width() * 0.4, s);
            line((0.5, 0.22), (0.5, 0.5));
            line((0.5, 0.5), (0.7, 0.65));
        }
        Icon::Close => {
            line((0.2, 0.2), (0.8, 0.8));
            line((0.2, 0.8), (0.8, 0.2));
        }
        Icon::Sort => {
            line((0.15, 0.22), (0.85, 0.22));
            line((0.15, 0.5), (0.65, 0.5));
            line((0.15, 0.78), (0.4, 0.78));
        }
        Icon::Check => {
            line((0.12, 0.5), (0.39, 0.77));
            line((0.39, 0.77), (0.9, 0.2));
        }
        Icon::Lyrics => {
            p.rect_stroke(
                Rect::from_min_max(point(0.35, 0.1), point(0.65, 0.62)),
                8,
                s,
                egui::StrokeKind::Inside,
            );
            line((0.2, 0.45), (0.2, 0.63));
            line((0.2, 0.63), (0.5, 0.8));
            line((0.5, 0.8), (0.8, 0.63));
            line((0.8, 0.63), (0.8, 0.45));
            line((0.5, 0.8), (0.5, 0.96));
        }
        Icon::Refresh => {
            p.circle_stroke(r.center(), r.width() * 0.3, s);
            line((0.8, 0.1), (0.8, 0.38));
            line((0.8, 0.38), (0.54, 0.38));
        }
        Icon::Plus => {
            line((0.18, 0.5), (0.82, 0.5));
            line((0.5, 0.18), (0.5, 0.82));
        }
    }
}
