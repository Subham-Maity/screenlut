//! A small picture that follows every change at once, next to the settings.

use crate::ui::dialogs;
use crate::ui::parts::*;
use crate::ui::previews::Source;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{self, pos2, vec2, Align2, Color32, ComboBox, FontId, Rect, Sense, Stroke, Ui};

/// Before on the left, after on the right.
pub fn picture(ui: &mut Ui, v: &mut View, highest: f32) {
    let t = pal(ui);
    let mut look = v.look().clone();
    if v.is_bare() {
        look.strength = 0;
    }
    let width = ui.available_width();
    let Some([before, after]) = v.previews.large(ui.ctx(), &v.library, &look) else {
        hint(ui, "This filter isn't in this copy of the app.");
        return;
    };
    let size = before.size_vec2();
    let scale = (width / size.x).min(highest / size.y);
    let (space, resp) =
        ui.allocate_exact_size(vec2(width, size.y * scale), Sense::click_and_drag());
    let rect = Rect::from_center_size(space.center(), size * scale);
    if let Some(at) = resp.interact_pointer_pos() {
        v.divider = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    }
    let x = egui::lerp(rect.x_range(), v.divider);
    let painter = ui.painter();
    let part = |texture: &egui::TextureHandle, from: f32, to: f32| {
        let place = |f: f32| egui::lerp(rect.x_range(), f);
        painter.image(
            texture.id(),
            Rect::from_x_y_ranges(place(from)..=place(to), rect.y_range()),
            Rect::from_min_max(pos2(from, 0.0), pos2(to, 1.0)),
            Color32::WHITE,
        );
    };
    part(&before, 0.0, v.divider);
    part(&after, v.divider, 1.0);
    painter.vline(x, rect.y_range(), Stroke::new(2.0, Color32::WHITE));
    painter.circle(
        pos2(x, rect.center().y),
        6.0,
        Color32::WHITE,
        Stroke::new(1.5, Color32::from_gray(40)),
    );
    for (text, at, align, show) in [
        (
            "Before",
            rect.left_top(),
            Align2::LEFT_TOP,
            v.divider > 0.25,
        ),
        (
            "After",
            rect.right_top(),
            Align2::RIGHT_TOP,
            v.divider < 0.75,
        ),
    ] {
        if show {
            let side = if align == Align2::LEFT_TOP { 8.0 } else { -8.0 };
            let at = at + vec2(side, 6.0);
            let font = FontId::proportional(11.5);
            painter.text(
                at + vec2(1.0, 1.0),
                align,
                text,
                font.clone(),
                Color32::BLACK,
            );
            painter.text(at, align, text, font, Color32::WHITE);
        }
    }
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, t.line),
        egui::StrokeKind::Outside,
    );
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, true, "Line between before and after")
    });
    resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text("Drag the white line");
}

pub fn source(ui: &mut Ui, v: &mut View) {
    let monitors = v.snap.monitors.clone();
    let text = match &v.previews.source {
        Source::Sample => "Sample picture".to_string(),
        Source::Own => "Your own picture".into(),
        Source::Live(display) => {
            let m = monitors.iter().find(|m| m.display == *display);
            format!("Live: {}", m.map_or("a monitor", |m| &m.name))
        }
    };
    let now = v.previews.source.clone();
    ComboBox::from_id_salt("preview source")
        .width(ui.available_width() - 4.0)
        .selected_text(text)
        .truncate()
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(now == Source::Sample, "Sample picture")
                .clicked()
            {
                v.previews.show_sample();
            }
            if ui
                .selectable_label(now == Source::Own, "Your own picture...")
                .clicked()
            {
                if let Some(path) = dialogs::open_picture() {
                    if !v.previews.show_file(&path) {
                        v.say = Some("This file can't be shown as a picture.".into());
                    }
                }
            }
            for m in &monitors {
                let live = Source::Live(m.display.clone());
                if ui
                    .selectable_label(now == live, format!("Live: {}", m.name))
                    .on_hover_text("What is on this monitor right now. Nothing is saved.")
                    .clicked()
                    && !v.demo
                {
                    let ctx = ui.ctx().clone();
                    v.previews.show_live(&m.display, &ctx);
                }
            }
        });
}
