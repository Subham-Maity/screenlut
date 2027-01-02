//! A small picture that follows every change at once, next to the settings.

use crate::presets::{user, Kind as FilterKind, Look};
use crate::state::FromUi;
use crate::ui::dialogs;
use crate::ui::parts::*;
use crate::ui::previews::Source;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, ComboBox, FontId, Rect, ScrollArea, Sense, Stroke, TextEdit,
    Ui,
};

pub fn panel(ui: &mut Ui, v: &mut View) {
    ScrollArea::vertical()
        .id_salt("preview")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            card_title(ui, "Preview");
            picture(ui, v, 300.0);
            source(ui, v);
            ui.add_space(6.0);
            chosen(ui, v);
            if !v.is_bare() {
                line(ui);
                own_filter(ui, v);
            }
        });
}

/// For a narrow window: a small picture with the most important things next to it.
pub fn short(ui: &mut Ui, v: &mut View) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui(vec2(196.0, 112.0), |ui| picture(ui, v, 112.0));
        ui.vertical(|ui| chosen(ui, v));
    });
    if v.tab == super::Tab::Tune || v.naming.is_some() {
        own_filter(ui, v);
    }
}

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

fn source(ui: &mut Ui, v: &mut View) {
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

/// The name of the filter and how strong it is.
pub fn chosen(ui: &mut Ui, v: &mut View) {
    let t = pal(ui);
    if v.is_bare() {
        ui.label(heavy("No filter", 16.0).color(t.text));
        hint(ui, "The normal picture. Click a filter to turn it on.");
        return;
    }
    let entry = v.library.find(&v.look().filter);
    let (name, about) = entry.map_or(("No filter".into(), String::new()), |e| {
        (e.name.clone(), e.about.clone())
    });
    ui.add(egui::Label::new(heavy(name, 16.0).color(t.accent)).truncate());
    if !about.is_empty() {
        hint(ui, about);
    }
    let mut strength = v.look().strength;
    dial(
        ui,
        "Strength",
        if v.side_preview {
            "How much of the filter you see."
        } else {
            ""
        },
        &mut strength,
        0,
    );
    if strength != v.look().strength {
        v.look_mut().strength = strength;
    }
    let mut split = v.snap.split;
    if toggle_setting(
        ui,
        "Compare on the screen",
        if v.side_preview {
            "Only the right half gets the filter."
        } else {
            ""
        },
        &mut split,
    ) {
        v.snap.split = split;
        v.send(FromUi::Split(split));
    }
}

/// Saving the colours alone, without the rest of a profile.
pub fn own_filter(ui: &mut Ui, v: &mut View) {
    if v.is_bare() {
        return;
    }
    let look = v.look().clone();
    let Some(entry) = v.library.find(&look.filter).cloned() else {
        return;
    };
    if let Some((rename, mut text)) = v.naming.take() {
        let field = ui.add(
            TextEdit::singleline(&mut text)
                .hint_text("Name of the filter")
                .desired_width(f32::INFINITY),
        );
        if text.is_empty() {
            field.request_focus();
        }
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            if button(ui, "Save", Kind::Primary).clicked() || enter {
                match save(v, &look, rename.as_deref(), &text) {
                    Ok(()) => return,
                    Err(problem) => v.say = Some(problem),
                }
            }
            if !button(ui, "Cancel", Kind::Normal).clicked() {
                v.naming = Some((rename, text));
            }
        });
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if button(ui, "Save as my filter", Kind::Normal)
            .on_hover_text("Keeps only these colours. A profile also keeps the screens and HDR.")
            .clicked()
        {
            v.naming = Some((None, String::new()));
        }
        let changed = look.tweaks != Default::default();
        if changed && button(ui, "Undo my changes", Kind::Normal).clicked() {
            v.look_mut().tweaks = Default::default();
        }
        // Only the user's own filters can be changed or leave the app
        if entry.kind != FilterKind::Mine {
            return;
        }
        if button(ui, "Rename", Kind::Normal).clicked() {
            v.naming = Some((Some(entry.id.clone()), entry.name.clone()));
        }
        if button(ui, "Export", Kind::Normal).clicked() {
            if let Some(path) = dialogs::save(&entry.name) {
                v.say = Some(match user::export(&entry.id, &path) {
                    Ok(()) => "The filter is exported.".into(),
                    Err(problem) => problem,
                });
            }
        }
        if v.confirmed(ui, "delete filter", "Delete", "Delete this filter") {
            match user::delete(&entry.id) {
                Ok(()) => {
                    *v.look_mut() = Look::default();
                    v.settings.favourites.retain(|f| *f != entry.id);
                    v.presets_changed();
                }
                Err(problem) => v.say = Some(problem),
            }
        }
    });
}

fn save(v: &mut View, look: &Look, rename: Option<&str>, name: &str) -> Result<(), String> {
    let id = match rename {
        Some(id) => user::rename(id, name).map(|()| id.to_string())?,
        None => user::add(&user::Preset::new(name, &v.library.flattened(look))?)?,
    };
    v.presets_changed();
    v.pick(&id);
    v.say = Some("Saved. It is at the top of the filters.".into());
    Ok(())
}
