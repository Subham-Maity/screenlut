//! The building blocks every page is made of.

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

/// A slider for a setting. True while it moves.
pub fn slider(
    ui: &mut Ui,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    unit: &str,
) -> bool {
    // The box with the number needs its own room next to the track
    let room = ui.available_width() - if unit.len() > 2 { 90.0 } else { 66.0 };
    let most = ui.spacing().slider_width;
    ui.spacing_mut().slider_width = room.clamp(40.0, most);
    let changed = ui
        .add(egui::Slider::new(value, range).suffix(unit))
        .changed();
    ui.spacing_mut().slider_width = most;
    changed
}

/// A slider with its name on the left and what it does below. Double-clicking the name sets it
/// back to 0.
pub fn dial(ui: &mut Ui, name: &str, about: &str, value: &mut i32, low: i32) {
    let t = pal(ui);
    ui.horizontal(|ui| {
        let (rect, label) = ui.allocate_exact_size(vec2(98.0, 26.0), Sense::click());
        let color = if *value != 0 && low < 0 {
            t.accent
        } else {
            t.text
        };
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            name,
            FontId::proportional(13.5),
            color,
        );
        if low < 0 {
            if label.double_clicked() {
                *value = 0;
            }
            label.on_hover_text("Double-click to set it back to 0");
        }
        ui.spacing_mut().slider_width = 400.0;
        slider(ui, value, low..=100, if low < 0 { "" } else { "%" });
    });
    if !about.is_empty() {
        ui.add_space(-4.0);
        ui.label(RichText::new(about).size(11.5).color(t.mute));
        ui.add_space(4.0);
    }
}

/// One tab of a row of equal tabs. In a narrow window the icon goes and the words stay.
pub fn tab(ui: &mut Ui, icon: UiIcon, title: &str, about: &str, selected: bool) -> Response {
    let t = pal(ui);
    let size = vec2(ui.available_width(), 38.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let color = if selected { t.accent } else { t.soft };
    if selected || resp.hovered() || resp.has_focus() {
        let fill = if selected { t.accent_deep } else { t.hover };
        ui.painter().rect_filled(rect, 9.0, fill);
    }
    let words = one_line(
        ui,
        title,
        FontId::new(13.5, bold()),
        color,
        rect.width() - 8.0,
    );
    let wide = words.size().x + 24.0;
    let with_icon = wide + 12.0 < rect.width();
    let mut x = rect.center().x - if with_icon { wide } else { words.size().x } / 2.0;
    if with_icon {
        let at = egui::pos2(x + 8.0, rect.center().y);
        let place = Rect::from_center_size(at, vec2(15.0, 15.0));
        paint_icon(ui.painter(), place, color, icon);
        x += 24.0;
    }
    let y = rect.center().y - words.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, y), words, color);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, title));
    resp.on_hover_text(about)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn one_line(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// A screen to choose: its picture, its name and what it shows right now.
pub fn screen_card(
    ui: &mut Ui,
    width: f32,
    icon: UiIcon,
    name: &str,
    state: &str,
    selected: bool,
) -> Response {
    let t = pal(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 54.0), Sense::click());
    let fill = match (selected, resp.hovered()) {
        (true, _) => t.accent_deep,
        (_, true) => t.hover,
        _ => t.panel,
    };
    let strong = selected || resp.has_focus();
    let edge = Stroke::new(
        if selected { 1.5 } else { 1.0 },
        if strong { t.accent } else { t.line },
    );
    ui.painter()
        .rect(rect, 10.0, fill, edge, StrokeKind::Inside);
    let side = if width > 120.0 { 26.0 } else { 0.0 };
    let color = if selected { t.accent } else { t.soft };
    if side > 0.0 {
        let at = egui::pos2(rect.left() + 27.0, rect.center().y);
        let place = Rect::from_center_size(at, vec2(side, side));
        paint_icon(ui.painter(), place, color, icon);
    }
    let left = if side > 0.0 { 50.0 } else { 12.0 };
    let room = width - left - 10.0;
    let head_color = if selected { t.accent } else { t.text };
    let head = one_line(ui, name, FontId::new(13.5, bold()), head_color, room);
    let body = one_line(ui, state, FontId::proportional(12.0), t.mute, room);
    let at = rect.min + vec2(left, 0.0);
    ui.painter().galley(at + vec2(0.0, 9.0), head, head_color);
    ui.painter().galley(at + vec2(0.0, 28.0), body, t.mute);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name));
    resp.on_hover_text(format!("{name}\n{state}"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A button with an icon in front of its words.
pub fn icon_button(ui: &mut Ui, icon: UiIcon, text: &str) -> Response {
    let t = pal(ui);
    let words = one_line(ui, text, FontId::new(13.0, bold()), t.text, f32::INFINITY);
    let size = vec2(words.size().x + 46.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() { t.hover } else { t.raised };
    let edge = if resp.has_focus() { t.accent } else { t.line };
    ui.painter()
        .rect(rect, 8.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    let at = egui::pos2(rect.left() + 19.0, rect.center().y);
    let place = Rect::from_center_size(at, vec2(14.0, 14.0));
    paint_icon(ui.painter(), place, t.accent, icon);
    let y = rect.center().y - words.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(rect.left() + 32.0, y), words, t.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A wide picture with a name below it, as one large button. The second answer is the star.
pub fn tile(
    ui: &mut Ui,
    picture: Option<&egui::TextureHandle>,
    name: &str,
    about: &str,
    selected: bool,
    star: Option<bool>,
) -> (Response, bool) {
    let t = pal(ui);
    let width = ui.available_width();
    let image_h = (width * 9.0 / 16.0).round();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, image_h + 48.0), Sense::click());
    let fill = match (selected, resp.hovered()) {
        (true, _) => t.accent_deep,
        (_, true) => t.hover,
        _ => t.raised,
    };
    let edge = if selected || resp.has_focus() {
        t.accent
    } else {
        t.line
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    let image = Rect::from_min_size(rect.min, vec2(width, image_h));
    if let Some(picture) = picture {
        let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let round = egui::CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        };
        egui::Image::from_texture(picture)
            .uv(whole)
            .corner_radius(round)
            .paint_at(ui, image);
    }
    ui.painter().rect_stroke(
        rect,
        10.0,
        Stroke::new(if selected { 1.5 } else { 1.0 }, edge),
        StrokeKind::Inside,
    );
    let room = width - 24.0;
    let name_color = if selected { t.accent } else { t.text };
    let head = one_line(ui, name, FontId::new(13.5, bold()), name_color, room - 20.0);
    let body = one_line(ui, about, FontId::proportional(11.5), t.mute, room);
    ui.painter()
        .galley(image.left_bottom() + vec2(12.0, 6.0), head, t.text);
    ui.painter()
        .galley(image.left_bottom() + vec2(12.0, 26.0), body, t.mute);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name));

    let mut starred = false;
    if let Some(on) = star {
        let at = Rect::from_center_size(image.right_bottom() + vec2(-18.0, 15.0), vec2(26.0, 26.0));
        let star = ui.interact(at, resp.id.with("star"), Sense::click());
        let color = if on {
            t.accent
        } else if star.hovered() {
            t.text
        } else {
            t.mute
        };
        let icon = if on { UiIcon::StarFull } else { UiIcon::Star };
        paint_icon(
            ui.painter(),
            Rect::from_center_size(at.center(), vec2(15.0, 15.0)),
            color,
            icon,
        );
        let what = if on {
            "Remove from favourites"
        } else {
            "Add to favourites"
        };
        star.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, what));
        starred = star.on_hover_text(what).clicked();
    }
    (
        resp.on_hover_text(about)
            .on_hover_cursor(egui::CursorIcon::PointingHand),
        starred,
    )
}
