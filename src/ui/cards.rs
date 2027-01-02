//! Large things to click: tabs, screens, buttons with an icon, and pictures of filters.

use super::icons::{paint_icon, UiIcon};
use super::theme::{bold, pal};
use eframe::egui::{self, vec2, Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui};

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

pub fn one_line(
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
