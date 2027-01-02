//! Small line icons, drawn so that no icon font is needed.

use eframe::egui;

#[derive(Clone, Copy)]
pub enum UiIcon {
    Plus,
    /// An arrow that turns back
    Back,
    /// Two screens, one behind the other
    Screens,
    Columns,
    Film,
    Monitor,
    Wand,
    Keyboard,
    Star,
    StarFull,
    Info,
    Sliders,
    Tray,
    Sun,
    Moon,
    Check,
}

pub fn paint_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32, icon: UiIcon) {
    let w = rect.width();
    let h = rect.height();
    let l = rect.left();
    let t = rect.top();
    let p = |x: f32, y: f32| egui::pos2(l + x * w, t + y * h);
    let st = egui::Stroke::new(1.5, color);

    match icon {
        UiIcon::Plus => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.82)], st);
            painter.line_segment([p(0.18, 0.50), p(0.82, 0.50)], st);
        }
        UiIcon::Back => {
            let on_circle = |i: usize| {
                let a = std::f32::consts::PI * (1.15 + i as f32 / 12.0 * 1.55);
                p(0.52 + 0.34 * a.cos(), 0.54 + 0.34 * a.sin())
            };
            for i in 0..12 {
                painter.line_segment([on_circle(i), on_circle(i + 1)], st);
            }
            let tip = on_circle(0);
            painter.line_segment([tip, tip + egui::vec2(-0.02 * w, -0.28 * h)], st);
            painter.line_segment([tip, tip + egui::vec2(0.27 * w, -0.03 * h)], st);
        }
        UiIcon::Screens => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.06, 0.32), p(0.70, 0.76)),
                2.0,
                st,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.28, 0.16), p(0.94, 0.16)], st);
            painter.line_segment([p(0.94, 0.16), p(0.94, 0.58)], st);
            painter.line_segment([p(0.24, 0.90), p(0.52, 0.90)], st);
        }
        UiIcon::Columns => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.08, 0.16), p(0.92, 0.84)),
                2.0,
                st,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.36, 0.16), p(0.36, 0.84)], st);
            painter.line_segment([p(0.64, 0.16), p(0.64, 0.84)], st);
        }
        UiIcon::Film => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.84)),
                2.0,
                st,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.30, 0.16), p(0.30, 0.84)], st);
            painter.line_segment([p(0.70, 0.16), p(0.70, 0.84)], st);
            for y in [0.38, 0.62] {
                painter.line_segment([p(0.10, y), p(0.30, y)], st);
                painter.line_segment([p(0.70, y), p(0.90, y)], st);
            }
        }
        UiIcon::Monitor => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.10, 0.18), p(0.90, 0.70)),
                2.0,
                st,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.50, 0.70), p(0.50, 0.86)], st);
            painter.line_segment([p(0.32, 0.86), p(0.68, 0.86)], st);
        }
        UiIcon::Wand => {
            painter.line_segment([p(0.14, 0.86), p(0.62, 0.38)], st);
            for (a, b) in [
                (p(0.74, 0.10), p(0.74, 0.34)),
                (p(0.62, 0.22), p(0.86, 0.22)),
                (p(0.34, 0.14), p(0.34, 0.28)),
                (p(0.27, 0.21), p(0.41, 0.21)),
                (p(0.80, 0.56), p(0.80, 0.70)),
                (p(0.73, 0.63), p(0.87, 0.63)),
            ] {
                painter.line_segment([a, b], st);
            }
        }
        UiIcon::Keyboard => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.08, 0.24), p(0.92, 0.76)),
                2.0,
                st,
                egui::StrokeKind::Inside,
            );
            for x in [0.26, 0.42, 0.58, 0.74] {
                painter.circle_filled(p(x, 0.42), 1.0, color);
            }
            painter.line_segment([p(0.32, 0.60), p(0.68, 0.60)], st);
        }
        UiIcon::Star | UiIcon::StarFull => {
            let corner = |i: usize| {
                let r = if i.is_multiple_of(2) { 0.44 } else { 0.19 };
                let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
                p(0.5 + r * a.cos(), 0.53 + r * a.sin())
            };
            if matches!(icon, UiIcon::StarFull) {
                for i in 0..10 {
                    let part = vec![p(0.5, 0.53), corner(i), corner((i + 1) % 10)];
                    painter.add(egui::Shape::convex_polygon(part, color, egui::Stroke::NONE));
                }
            }
            for i in 0..10 {
                painter.line_segment([corner(i), corner((i + 1) % 10)], st);
            }
        }
        UiIcon::Info => {
            painter.circle_stroke(rect.center(), w * 0.40, st);
            painter.circle_filled(p(0.50, 0.30), 1.1, color);
            painter.line_segment([p(0.50, 0.44), p(0.50, 0.72)], st);
        }
        UiIcon::Sliders => {
            for y in [0.26, 0.50, 0.74] {
                painter.line_segment([p(0.14, y), p(0.86, y)], st);
            }
            painter.circle_filled(p(0.36, 0.26), 2.1, color);
            painter.circle_filled(p(0.66, 0.50), 2.1, color);
            painter.circle_filled(p(0.44, 0.74), 2.1, color);
        }
        UiIcon::Tray => {
            painter.line_segment([p(0.18, 0.60), p(0.18, 0.84)], st);
            painter.line_segment([p(0.18, 0.84), p(0.82, 0.84)], st);
            painter.line_segment([p(0.82, 0.84), p(0.82, 0.60)], st);
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.64)], st);
            painter.line_segment([p(0.32, 0.48), p(0.50, 0.66)], st);
            painter.line_segment([p(0.68, 0.48), p(0.50, 0.66)], st);
        }
        UiIcon::Sun => {
            painter.circle_stroke(rect.center(), w * 0.22, st);
            for (dx, dy) in [
                (0.0, -1.0),
                (0.0, 1.0),
                (-1.0, 0.0),
                (1.0, 0.0),
                (-0.7, -0.7),
                (0.7, -0.7),
                (-0.7, 0.7),
                (0.7, 0.7),
            ] {
                let c = rect.center();
                let r1 = w * 0.30;
                let r2 = w * 0.43;
                painter.line_segment(
                    [
                        egui::pos2(c.x + dx * r1, c.y + dy * r1),
                        egui::pos2(c.x + dx * r2, c.y + dy * r2),
                    ],
                    st,
                );
            }
        }
        UiIcon::Moon => {
            let pts = [
                p(0.62, 0.16),
                p(0.42, 0.24),
                p(0.32, 0.42),
                p(0.34, 0.62),
                p(0.48, 0.78),
                p(0.68, 0.84),
                p(0.82, 0.78),
                p(0.64, 0.70),
                p(0.56, 0.52),
                p(0.58, 0.34),
                p(0.72, 0.20),
                p(0.62, 0.16),
            ];
            for seg in pts.windows(2) {
                painter.line_segment([seg[0], seg[1]], st);
            }
        }
        UiIcon::Check => {
            painter.line_segment([p(0.18, 0.54), p(0.42, 0.76)], st);
            painter.line_segment([p(0.42, 0.76), p(0.84, 0.26)], st);
        }
    }
}

pub fn draw_icon_inline(ui: &mut egui::Ui, size: f32, color: egui::Color32, icon: UiIcon) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_icon(&ui.painter_at(rect), rect, color, icon);
}
