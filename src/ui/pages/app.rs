//! What is not part of a profile: start, HDR, programs without the filter, updates, the end.

use crate::files;
use crate::ipc::Anchor;
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::update::{self, Update};
use crate::ui::view::View;
use eframe::egui::{TextEdit, Ui};

pub fn page(ui: &mut Ui, v: &mut View) {
    title_row(
        ui,
        "App settings",
        &format!(
            "These count for every profile. Version {}",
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
        toggle_setting(
            ui,
            "Turn the filter on again at the start",
            "Only if it was on when the app ended. A default profile decides by itself.",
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
    card(ui, |ui| {
        card_title(ui, "HDR");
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
        card_title(ui, "Updates");
        v.update.poll();
        let text = match &v.update {
            Update::NotChecked => "Not checked yet.".to_string(),
            Update::Checking(_) => "Asking GitHub.".into(),
            Update::Newest => "You have the newest version.".into(),
            Update::Available(tag) => {
                format!("Version {} is available.", tag.trim_start_matches('v'))
            }
            Update::Failed => "GitHub didn't answer. Try again later.".into(),
        };
        setting(
            ui,
            &text,
            "ScreenLUT only goes online when you click this.",
            |ui| match &v.update {
                Update::Checking(_) => {
                    ui.spinner();
                }
                Update::Available(_) => {
                    if button(ui, "Open the download page", Kind::Primary).clicked() {
                        update::open_page();
                    }
                }
                _ => {
                    if button(ui, "Check now", Kind::Normal).clicked() {
                        v.update.check(ui.ctx());
                    }
                }
            },
        );
    });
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
            "This also puts your monitor settings back. Without the installer, click Reset everything in My setup and delete the file.",
            |ui| {
                if button(ui, "Open Windows settings", Kind::Normal).clicked() {
                    update::open("ms-settings:appsfeatures");
                }
            },
        );
    });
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
