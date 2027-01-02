//! What is not part of a profile: start, HDR, programs without the filter, updates, the end.

use super::setup::auto;
use crate::files;
use crate::ipc::{Anchor, Quality};
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::update::{self, Update};
use crate::ui::view::View;
use eframe::egui::{ComboBox, TextEdit, Ui};

pub fn page(ui: &mut Ui, v: &mut View) {
    title_row(
        ui,
        "Settings",
        &format!(
            "For the whole app, whatever profile you use. Version {}",
            env!("CARGO_PKG_VERSION")
        ),
        |_| {},
    );
    card(ui, |ui| {
        toggle_setting(
            ui,
            "Start with Windows",
            "Runs quietly in the tray.",
            &mut v.settings.start_with_windows,
        );
        start(ui, v);
        toggle_setting(
            ui,
            "Turn the filter on again at the start",
            "Only if it was on when the app ended, and if no profile is used at the start.",
            &mut v.settings.resume,
        );
        toggle_setting(ui, "Dark colours", "", &mut v.settings.dark);
        setting(
            ui,
            "Settings, profiles and filters",
            "Saved on this PC only.",
            |ui| {
                if button(ui, "Open folder", Kind::Normal).clicked() {
                    let _ = std::fs::create_dir_all(files::home());
                    update::open(&files::home().display().to_string());
                }
            },
        );
    });
    quality(ui, v);
    updates(ui, v);
    card(ui, |ui| {
        card_title(ui, "HDR");
        auto::show(ui, v);
        toggle_setting(
            ui,
            "HDR off at shutdown",
            "Windows only gives programs a few seconds, so this can't be promised.",
            &mut v.settings.hdr_off_at_shutdown,
        );
        setting(
            ui,
            "White in HDR",
            "Films use 203 nits. Pick the other one when a film looks too dark or too pale.",
            |ui| {
                let value = &mut v.settings.anchor;
                for (anchor, text) in [
                    (Anchor::Windows, "As in Windows"),
                    (Anchor::Film, "As in films"),
                ] {
                    if chip(ui, text, *value == anchor).clicked() {
                        *value = anchor;
                    }
                }
            },
        );
    });
    programs(ui, v);
    card(ui, |ui| {
        setting(
            ui,
            "End ScreenLUT",
            "Closing the window keeps it in the tray. This ends it completely.",
            |ui| {
                if button(ui, "Exit", Kind::Normal).clicked() {
                    v.flush();
                    v.send(FromUi::Exit);
                }
            },
        );
        setting(
            ui,
            "Remove the app",
            "This also puts your monitor settings back. Without the installer, click Reset everything first and then delete the file.",
            |ui| {
                if button(ui, "Open Windows settings", Kind::Normal).clicked() {
                    update::open("ms-settings:appsfeatures");
                }
            },
        );
    });
}

/// Which profile the app begins with.
fn start(ui: &mut Ui, v: &mut View) {
    setting(
        ui,
        "Start with a profile",
        "Used each time ScreenLUT starts.",
        |ui| {
            let list: Vec<(String, String)> = (v.settings.profiles.iter())
                .map(|p| (p.id.clone(), p.name.clone()))
                .collect();
            let value = &mut v.settings.start_profile;
            let now = list.iter().find(|(id, _)| Some(id) == value.as_ref());
            ComboBox::from_id_salt("start profile")
                .width(ui.available_width().min(220.0))
                .selected_text(now.map_or("No profile", |(_, name)| name))
                .truncate()
                .show_ui(ui, |ui| {
                    ui.selectable_value(value, None, "No profile");
                    for (id, name) in &list {
                        ui.selectable_value(value, Some(id.clone()), name);
                    }
                });
        },
    );
}

const QUALITIES: [(Quality, &str, &str); 4] = [
    (
        Quality::Automatic,
        "Automatic",
        "Uses Full or Light, whichever fits this PC. Basic if nothing else is fast enough.",
    ),
    (
        Quality::Full,
        "Full",
        "Everything, at the full speed of the screen. For PCs with a graphics card of their own.",
    ),
    (
        Quality::Light,
        "Light",
        "The same colours with much less work: 30 pictures per second, no clarity and no grain. For laptops.",
    ),
    (
        Quality::Basic,
        "Basic",
        "Windows changes the colours, with nearly no work. Only tint, contrast and saturation, and always on all screens together.",
    ),
];

fn quality(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "Quality");
        ui.horizontal_wrapped(|ui| {
            for (quality, name, about) in QUALITIES {
                let here = v.settings.quality == quality;
                if chip(ui, name, here).on_hover_text(about).clicked() {
                    v.settings.quality = quality;
                }
            }
        });
        let now = v.settings.quality;
        for (_, _, about) in QUALITIES.iter().filter(|(q, ..)| *q == now) {
            hint(ui, *about);
        }
        if v.settings.weak && now == Quality::Automatic {
            hint(ui, "This PC was too slow for the others, so it uses Basic now. Click Light to try again.");
        }
    });
}

fn updates(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "Updates");
        let text = match &v.update {
            Update::NotChecked => "Not checked yet.".to_string(),
            Update::Checking(_) => "Asking GitHub.".into(),
            Update::Newest => "You have the newest version.".into(),
            Update::Available(r) => format!("Version {} is available.", r.version()),
            Update::Loading(r, part, _) => {
                format!("Loading version {}: {:.0}%", r.version(), part * 100.0)
            }
            Update::Ready(r, _) => format!("Version {} is ready.", r.version()),
            Update::Failed(problem) => problem.clone(),
        };
        let about = match &v.update {
            Update::Available(r) => format!("{:.0} MB from GitHub.", r.megabytes()),
            Update::Ready(..) => {
                "ScreenLUT closes, installs it and opens again. Your profiles and filters stay."
                    .into()
            }
            _ => String::new(),
        };
        setting(ui, &text, &about, |ui| update_button(ui, v));
        toggle_setting(
            ui,
            "Look for updates every day",
            "Asks GitHub when you open this window. Nothing about you is sent. Off: only when you click.",
            &mut v.settings.look_for_updates,
        );
    });
}

/// The one next step of an update.
pub fn update_button(ui: &mut Ui, v: &mut View) {
    match &v.update {
        Update::Checking(_) | Update::Loading(..) => {
            ui.spinner();
        }
        Update::Available(_) => {
            if button(ui, "Download", Kind::Primary).clicked() && !v.demo {
                v.update.load(ui.ctx());
            }
            if button(ui, "What is new", Kind::Normal).clicked() {
                update::open_page();
            }
        }
        Update::Ready(_, file) => {
            if button(ui, "Install and restart", Kind::Primary).clicked() {
                let file = file.clone();
                v.flush();
                v.send(FromUi::Install(file));
            }
        }
        Update::NotChecked | Update::Newest | Update::Failed(_) => {
            if button(ui, "Check now", Kind::Normal).clicked() && !v.demo {
                v.update.check(ui.ctx());
            }
        }
    }
}

fn programs(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "Programs without the filter");
        hint(ui, "The filter pauses while one of these is in front. Add online games with anti-cheat here.");
        let mut gone = None;
        for (i, name) in v.settings.pause_for.iter().enumerate() {
            setting(ui, name, "", |ui| {
                if small(ui, "Remove").clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone {
            v.settings.pause_for.remove(i);
        }
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut v.new_program)
                    .hint_text("game.exe")
                    .desired_width(310.0),
            );
            if button(ui, "Add", Kind::Normal).clicked() {
                let mut name = v.new_program.trim().trim_matches('"').to_string();
                name = name
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or_default()
                    .to_string();
                if !name.is_empty() && !name.contains('.') {
                    name += ".exe";
                }
                let known = v
                    .settings
                    .pause_for
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&name));
                if !name.is_empty() && !known {
                    v.settings.pause_for.push(name);
                }
                v.new_program.clear();
            }
        });
    });
}
