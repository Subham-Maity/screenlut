//! The list on the left: the setup, the profiles and the other pages.

use super::pages::Page;
use super::parts::*;
use super::theme::{self, pal};
use super::view::View;
use crate::profile::Profile;
use crate::state::{headline, FilterState, Settings};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Rect, Response, RichText, Sense, Ui,
};

const MORE: [(Page, &str, UiIcon); 3] = [
    (Page::Hotkeys, "Hotkeys", UiIcon::Keyboard),
    (Page::App, "App settings", UiIcon::Sliders),
    (Page::Check, "Check this PC", UiIcon::Check),
];

pub fn show(ui: &mut Ui, v: &mut View) {
    let t = pal(ui);
    ui.horizontal(|ui| {
        draw_icon_inline(ui, 20.0, t.accent, UiIcon::Film);
        ui.label(heavy("ScreenLUT", 18.0).color(t.accent));
    });
    ui.add_space(10.0);
    ui.spacing_mut().item_spacing.y = 3.0;
    let here = v.page == Page::Setup;
    if entry(ui, "My setup", "", UiIcon::Film, here).clicked() {
        v.open(Page::Setup);
    }
    group(ui, "Profiles");
    profiles(ui, v);
    group(ui, "More");
    for (page, name, icon) in MORE {
        if entry(ui, name, "", icon, v.page == page).clicked() {
            v.open(page);
        }
    }
    bottom(ui, v);
}

fn group(ui: &mut Ui, name: &str) {
    ui.add_space(9.0);
    ui.label(RichText::new(name).size(12.0).color(pal(ui).mute));
}

fn profiles(ui: &mut Ui, v: &mut View) {
    // The other pages and the state below need about this much
    let room = (ui.available_height() - 290.0).max(100.0);
    let mut picked = None;
    egui::ScrollArea::vertical()
        .id_salt("profiles")
        .max_height(room)
        .show(ui, |ui| {
            for p in &v.settings.profiles {
                let current = v.settings.profile.as_ref() == Some(&p.id);
                let default = v.settings.start_profile.as_ref() == Some(&p.id);
                let icon = if default {
                    UiIcon::StarFull
                } else {
                    UiIcon::Film
                };
                let about = format!("{}\n{}", p.name, summary(p, &v.settings, v));
                let line = v.library.name(&p.main_look().filter);
                if entry(ui, &p.name, line, icon, current)
                    .on_hover_text(about)
                    .clicked()
                {
                    picked = Some(p.id.clone());
                }
            }
        });
    if let Some(id) = picked {
        v.open(Page::Setup);
        v.use_profile(&id);
    }
    if entry(ui, "New profile", "", UiIcon::Plus, false)
        .on_hover_text("Saves the filter, the monitors and auto mode as they are now")
        .clicked()
    {
        v.open(Page::Setup);
        v.naming_profile = Some((None, String::new()));
    }
}

/// What a profile would change, for somebody who points at it.
fn summary(p: &Profile, settings: &Settings, v: &View) -> String {
    let mut lines = vec![format!(
        "Filter: {} at {}%{}",
        v.library.name(&p.main_look().filter),
        p.main_look().strength,
        if p.filter_on { "" } else { ", off" }
    )];
    let screens: Vec<&str> = p.monitors.values().map(|s| s.name.as_str()).collect();
    lines.push(match screens.is_empty() {
        true => "Monitors: left as they are".into(),
        false => format!("Monitors: {}", screens.join(", ")),
    });
    lines.push(format!(
        "Auto mode: {}",
        if p.auto.on { "on" } else { "off" }
    ));
    if settings.start_profile.as_ref() == Some(&p.id) {
        lines.push("Default: ScreenLUT starts with it".into());
    }
    lines.join("\n")
}

/// One line of the list, or two when there is more to say.
fn entry(ui: &mut Ui, name: &str, about: &str, icon: UiIcon, selected: bool) -> Response {
    let t = pal(ui);
    let high = if about.is_empty() { 35.0 } else { 45.0 };
    let size = vec2(ui.available_width(), high);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if selected || resp.hovered() || resp.has_focus() {
        let fill = if selected {
            t.raised
        } else {
            t.hover.gamma_multiply(0.6)
        };
        ui.painter().rect_filled(rect, 9.0, fill);
    }
    let middle = rect.center().y;
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 20.0, middle), vec2(16.0, 16.0)),
        if selected { t.accent } else { t.mute },
        icon,
    );
    let words = |text: &str, font: FontId, color: Color32, y: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 46.0);
        let galley = ui.painter().layout_job(job);
        let at = Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + 38.0, y), galley.size());
        ui.painter().galley(at.min, galley, color);
    };
    let (font, color) = if selected {
        (FontId::new(13.5, theme::bold()), t.text)
    } else {
        (FontId::proportional(13.5), t.soft)
    };
    if about.is_empty() {
        words(name, font, color, middle);
    } else {
        words(name, font, color, middle - 8.0);
        words(about, FontId::proportional(11.5), t.mute, middle + 9.0);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, name));
    resp
}

fn bottom(ui: &mut Ui, v: &mut View) {
    let t = pal(ui);
    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if icon_only(ui, UiIcon::Info, "How it works").clicked() {
                v.guide = true;
            }
            let dark = v.settings.dark;
            let (icon, what) = if dark {
                (UiIcon::Sun, "Light colours")
            } else {
                (UiIcon::Moon, "Dark colours")
            };
            if icon_only(ui, icon, what).clicked() {
                v.settings.dark = !dark;
            }
            if icon_only(ui, UiIcon::Tray, "Hide in the tray").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        ui.add_space(2.0);
        let line = headline(&v.snap, &v.library);
        ui.add(egui::Label::new(RichText::new(line).size(12.0).color(t.mute)).truncate());
        let (color, text) = match &v.snap.filter {
            FilterState::On(_) => (t.good, "On"),
            FilterState::Starting | FilterState::Paused(_) => (t.accent, "Waiting"),
            FilterState::Stopped(_) => (t.danger, "Stopped"),
            FilterState::Off => (t.mute, "Off"),
        };
        status_dot(ui, color, text);
    });
}
