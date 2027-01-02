//! A colour wheel: drag the point towards a colour.

use super::parts::{heavy, hint, slider};
use super::theme::pal;
use crate::color::wheels::{hue_at, Wheel};
use eframe::egui::{
    self, epaint::Vertex, pos2, vec2, Color32, Mesh, Pos2, Sense, Shape, Stroke, Ui,
};

const PARTS: u32 = 48;
/// Rings as (how far out, how colourful, how bright)
const RINGS: [(f32, f32, f32); 3] = [(0.45, 0.35, 0.62), (0.88, 0.85, 0.72), (1.0, 1.0, 0.82)];

pub fn wheel(ui: &mut Ui, title: &str, about: &str, value: &mut Wheel) {
    let t = pal(ui);
    ui.vertical_centered(|ui| {
        ui.label(heavy(title, 14.0).color(t.text));
        let side = ui.available_width().min(158.0);
        disc(ui, side, title, value);
        let (text, color) = match value.name() {
            Some(name) => (name, t.accent),
            None => ("No colour added".into(), t.mute),
        };
        ui.label(egui::RichText::new(text).size(12.5).color(color));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(egui::RichText::new("Light").size(12.5).color(t.soft));
            slider(ui, "Light", &mut value.light, -100..=100, "");
        });
        hint(ui, about);
    });
}

fn disc(ui: &mut Ui, side: f32, title: &str, value: &mut Wheel) {
    let t = pal(ui);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(side, side), Sense::click_and_drag());
    let middle = rect.center();
    let radius = side / 2.0 - 5.0;
    if let Some(at) = resp
        .interact_pointer_pos()
        .filter(|_| resp.dragged() || resp.clicked())
    {
        let d = (at - middle) / radius;
        let d = d / d.length().max(1.0);
        (value.x, value.y) = ((d.x * 100.0) as i32, (-d.y * 100.0) as i32);
        resp.mark_changed();
    }
    if resp.double_clicked() {
        (value.x, value.y) = (0, 0);
    }
    if resp.has_focus() {
        ui.memory_mut(|m| {
            let arrows = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            m.set_focus_lock_filter(resp.id, arrows);
        });
        let step = |key| ui.input(|i| i.num_presses(key)) as i32 * 2;
        let x = step(egui::Key::ArrowRight) - step(egui::Key::ArrowLeft);
        let y = step(egui::Key::ArrowUp) - step(egui::Key::ArrowDown);
        let (x, y) = (value.x + x, value.y + y);
        if x * x + y * y <= 100 * 100 {
            (value.x, value.y) = (x, y);
        }
    }

    let painter = ui.painter();
    painter.add(Shape::mesh(colours(middle, radius)));
    let edge = if resp.has_focus() { t.text } else { t.line };
    painter.circle_stroke(middle, radius + 1.0, Stroke::new(2.0, edge));
    let thin = Stroke::new(1.0, Color32::from_black_alpha(70));
    painter.hline(middle.x - radius..=middle.x + radius, middle.y, thin);
    painter.vline(middle.x, middle.y - radius..=middle.y + radius, thin);
    let point = middle + vec2(value.x as f32, -value.y as f32) / 100.0 * (radius - 4.0);
    let dark = Color32::from_rgb(20, 24, 28);
    painter.line_segment([middle, point], Stroke::new(2.0, dark));
    painter.circle(point, 6.5, Color32::WHITE, Stroke::new(2.0, dark));

    let now = value.name().unwrap_or_else(|| "no colour".into());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{title}, {now}"))
    });
    resp.on_hover_cursor(egui::CursorIcon::Crosshair)
        .on_hover_text("Drag towards a colour. Double-click to go back to the middle.");
}

fn colours(middle: Pos2, radius: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut add = |pos: Pos2, color: Color32| {
        mesh.vertices.push(Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    };
    add(middle, Color32::from_gray(150));
    for (out, colourful, bright) in RINGS {
        for i in 0..PARTS {
            let angle = i as f32 / PARTS as f32 * std::f32::consts::TAU;
            let hue = hue_at(angle.to_degrees());
            let c = hue.map(|v| ((0.6 + (v - 0.6) * colourful) * bright * 255.0) as u8);
            add(
                pos2(
                    middle.x + angle.cos() * radius * out,
                    middle.y - angle.sin() * radius * out,
                ),
                Color32::from_rgb(c[0], c[1], c[2]),
            );
        }
    }
    for i in 0..PARTS {
        let next = (i + 1) % PARTS;
        mesh.add_triangle(0, 1 + i, 1 + next);
        for ring in 1..RINGS.len() as u32 {
            let (inner, outer) = (1 + (ring - 1) * PARTS, 1 + ring * PARTS);
            mesh.add_triangle(inner + i, outer + i, outer + next);
            mesh.add_triangle(inner + i, outer + next, inner + next);
        }
    }
    mesh
}
