//! The building blocks every page is made of.

pub use super::cards::*;
pub use super::icons::{draw_icon_inline, paint_icon, UiIcon};
use super::theme::{bold, pal};
use eframe::egui::{
    self, vec2, Align, Color32, FontId, Frame, Layout, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Normal,
    Danger,
}

/// One field of a grid.
pub type Cell<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

pub fn heavy(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(bold()).size(size)
}

pub fn hint(ui: &mut Ui, text: impl Into<String>) {
    let t = pal(ui);
    ui.label(RichText::new(text).size(12.5).color(t.mute));
}

pub fn title_row(ui: &mut Ui, title: &str, sub: &str, right: impl FnOnce(&mut Ui)) {
    let t = pal(ui);
    ui.horizontal(|ui| {
        ui.label(heavy(title, 25.0).color(t.text));
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
    if !sub.is_empty() {
        ui.label(RichText::new(sub).size(13.0).color(t.mute));
    }
    ui.add_space(8.0);
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = app_card_frame(ui)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner;
    ui.add_space(6.0);
    out
}

pub fn card_title(ui: &mut Ui, title: &str) {
    let t = pal(ui);
    ui.label(heavy(title, 15.0).color(t.text));
}

pub fn app_card_frame(ui: &Ui) -> Frame {
    let t = pal(ui);
    Frame::new()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.line))
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(18, 14))
}

pub fn button(ui: &mut Ui, text: &str, kind: Kind) -> Response {
    let t = pal(ui);
    let (fill, ink) = match kind {
        Kind::Primary => (t.accent, t.on_accent),
        Kind::Normal => (t.raised, t.text),
        Kind::Danger => (t.danger_deep, t.danger),
    };
    ui.add(
        egui::Button::new(heavy(text, 13.0).color(ink))
            .fill(fill)
            .stroke(Stroke::new(
                1.0,
                if kind == Kind::Normal { t.line } else { fill },
            ))
            .min_size(vec2(0.0, 32.0)),
    )
}

/// A lower button for the end of a row.
pub fn small(ui: &mut Ui, text: &str) -> Response {
    let t = pal(ui);
    ui.add(
        egui::Button::new(heavy(text, 12.5).color(t.text))
            .fill(t.raised)
            .stroke(Stroke::new(1.0, t.line))
            .min_size(vec2(0.0, 26.0)),
    )
}

/// A square button with only an icon. The text appears when pointing at it.
pub fn icon_only(ui: &mut Ui, icon: UiIcon, what: &str) -> Response {
    let t = pal(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(rect, 9.0, t.hover);
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(17.0, 17.0)),
        if resp.hovered() { t.text } else { t.soft },
        icon,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, what));
    resp.on_hover_text(what)
}

pub fn toggle(ui: &mut Ui, on: &mut bool, what: &str) -> Response {
    let t = pal(ui);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how = ui.ctx().animate_bool(resp.id, *on);
    let fill = t.hover.lerp_to_gamma(t.accent, how);
    ui.painter().rect(
        rect,
        11.0,
        fill,
        Stroke::new(1.0, if resp.has_focus() { t.text } else { t.line }),
        StrokeKind::Inside,
    );
    let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), how);
    ui.painter().circle_filled(
        egui::pos2(x, rect.center().y),
        8.0,
        t.soft.lerp_to_gamma(t.on_accent, how),
    );
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, what));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One setting: what it is on the left, the control on the right, both on the same middle line.
pub fn setting(ui: &mut Ui, title: &str, about: &str, control: impl FnOnce(&mut Ui)) {
    let right = (ui.available_width() * 0.45).clamp(60.0, 330.0);
    row(ui, title, about, right, control);
}

/// `right` is the room for the control.
fn row(ui: &mut Ui, title: &str, about: &str, right: f32, control: impl FnOnce(&mut Ui)) {
    let t = pal(ui);
    let width = ui.available_width();
    let left = width - right - 12.0;
    let tall = |text: &str, size: f32| {
        ui.painter()
            .layout(text.into(), FontId::proportional(size), t.text, left)
            .size()
            .y
    };
    let mut text_h = tall(title, 14.0);
    if !about.is_empty() {
        text_h += 2.0 + tall(about, 12.5);
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, text_h.max(32.0) + 8.0), Sense::hover());
    let text = Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - text_h / 2.0),
        vec2(left, text_h),
    );
    let mut words = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text)
            .layout(Layout::top_down(Align::LEFT)),
    );
    words.spacing_mut().item_spacing.y = 2.0;
    words.label(RichText::new(title).size(14.0).color(t.text));
    if !about.is_empty() {
        words.label(RichText::new(about).size(12.5).color(t.mute));
    }
    let side = Rect::from_min_max(egui::pos2(rect.right() - right, rect.top()), rect.max);
    let mut tools = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(side)
            .layout(Layout::right_to_left(Align::Center)),
    );
    control(&mut tools);
}

pub fn toggle_setting(ui: &mut Ui, title: &str, about: &str, on: &mut bool) -> bool {
    let mut changed = false;
    row(ui, title, about, 44.0, |ui| {
        changed = toggle(ui, on, title).changed()
    });
    changed
}

pub fn line(ui: &mut Ui) {
    let t = pal(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, t.line));
}

/// A choice in a row of choices.
pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let t = pal(ui);
    ui.add(
        egui::Button::new(heavy(text, 13.0).color(if selected { t.on_accent } else { t.soft }))
            .fill(if selected { t.accent } else { t.raised })
            .stroke(Stroke::new(1.0, if selected { t.accent } else { t.line }))
            .corner_radius(16.0)
            .min_size(vec2(0.0, 32.0)),
    )
}

/// A coloured dot with its meaning in words next to it.
pub fn status_dot(ui: &mut Ui, color: Color32, text: &str) {
    let t = pal(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.0, color);
        ui.label(RichText::new(text).size(12.5).color(t.soft));
    });
}

/// Puts equal columns next to each other, and below each other in a narrow window.
pub fn grid(ui: &mut Ui, min_width: f32, cells: Vec<Cell<'_>>) {
    let gap = 10.0;
    let fit = (((ui.available_width() + gap) / (min_width + gap)) as usize).max(1);
    let per_row = fit.min(cells.len().max(1));
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        let row: Vec<_> = cells.by_ref().take(per_row).collect();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.columns(per_row, |cols| {
                for (ui, cell) in cols.iter_mut().zip(row) {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    cell(ui);
                }
            });
        });
        ui.add_space(4.0);
    }
}

/// Something that needs an answer, above every page.
pub fn notice(ui: &mut Ui, text: &str, actions: impl FnOnce(&mut Ui)) {
    let t = pal(ui);
    Frame::new()
        .fill(t.accent_deep)
        .stroke(Stroke::new(1.0, t.accent))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(16, 9))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    actions(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(heavy(text, 14.0).color(t.text)).wrap());
                    });
                });
            });
        });
    ui.add_space(8.0);
}

/// A slider for a setting. True while it moves. The name is for screen readers.
pub fn slider(
    ui: &mut Ui,
    name: &str,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    unit: &str,
) -> bool {
    // The box with the number needs its own room next to the track
    let room = ui.available_width() - if unit.len() > 2 { 90.0 } else { 66.0 };
    let most = ui.spacing().slider_width;
    ui.spacing_mut().slider_width = room.clamp(40.0, most);
    let resp = ui.add(egui::Slider::new(value, range).suffix(unit));
    ui.ctx()
        .accesskit_node_builder(resp.id, |node| node.set_label(name));
    let changed = resp.changed();
    ui.spacing_mut().slider_width = most;
    changed
}

/// The name of a setting and its control in one line. What it does appears when pointing at it.
pub fn named(
    ui: &mut Ui,
    name: &str,
    about: &str,
    color: Color32,
    control: impl FnOnce(&mut Ui),
) -> Response {
    ui.horizontal(|ui| {
        let width = (ui.available_width() * 0.36).clamp(84.0, 132.0);
        let (rect, mut label) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
        let words = one_line(ui, name, FontId::proportional(13.5), color, width);
        let y = rect.center().y - words.size().y / 2.0;
        ui.painter()
            .galley(egui::pos2(rect.left(), y), words, color);
        if !about.is_empty() {
            label = label.on_hover_text(about);
        }
        label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
        control(ui);
        label
    })
    .inner
}

/// A slider with its name. Double-clicking the name sets it back to 0.
pub fn dial(ui: &mut Ui, name: &str, about: &str, value: &mut i32, low: i32) {
    let t = pal(ui);
    let back = low < 0;
    let color = if *value != 0 && back {
        t.accent
    } else {
        t.text
    };
    let about = match back {
        true => format!("{about}\nDouble-click to set it back to 0")
            .trim()
            .to_string(),
        false => about.to_string(),
    };
    let mut now = *value;
    let label = named(ui, name, &about, color, |ui| {
        ui.spacing_mut().slider_width = 400.0;
        slider(ui, name, &mut now, low..=100, if back { "" } else { "%" });
    });
    *value = if back && label.double_clicked() {
        0
    } else {
        now
    };
}

/// A part that opens and closes. Its name is coloured when something in it was changed.
pub fn section(
    ui: &mut Ui,
    salt: &str,
    title: &str,
    open: bool,
    changed: bool,
    add: impl FnOnce(&mut Ui),
) {
    let t = pal(ui);
    line(ui);
    let color = if changed { t.accent } else { t.text };
    egui::CollapsingHeader::new(heavy(title, 13.5).color(color))
        .id_salt(salt)
        .default_open(open)
        .show_unindented(ui, |ui| {
            add(ui);
            ui.add_space(4.0);
        });
}

/// Asks for a name. Gives the text back until `save` accepts it or the user cancels.
pub fn name_field(
    ui: &mut Ui,
    mut text: String,
    about: &str,
    save: impl FnOnce(&str) -> bool,
) -> Option<String> {
    let width = ui.available_width().min(260.0);
    let field = ui.add(
        egui::TextEdit::singleline(&mut text)
            .hint_text(about)
            .desired_width(width),
    );
    if ui.memory(|m| m.focused().is_none()) && !field.lost_focus() {
        field.request_focus();
        // It can be typed in from the next picture on, so that one comes at once
        ui.ctx().request_repaint();
        // Typing replaces the suggestion
        let mut state = egui::TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
        let end = egui::text::CCursor::new(text.chars().count());
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), end);
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), field.id);
    }
    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let (mut done, mut cancel) = (enter, false);
    ui.horizontal(|ui| {
        done |= button(ui, "Save", Kind::Primary).clicked();
        cancel = button(ui, "Cancel", Kind::Normal).clicked();
    });
    (!cancel && !(done && save(&text))).then_some(text)
}
