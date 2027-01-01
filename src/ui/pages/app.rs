//! Start with Windows, updates and the end of the app.

use crate::files;
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::update::{self, Update};
use crate::ui::view::View;
use eframe::egui::Ui;

pub fn page(ui: &mut Ui, v: &mut View) {
    title_row(
        ui,
        "App and updates",
        &format!("Version {}", env!("CARGO_PKG_VERSION")),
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
            "Only if it was on when the app ended.",
            &mut v.settings.resume,
        );
        toggle_setting(ui, "Dark colours", "", &mut v.settings.dark);
        setting(ui, "Settings and presets", "Saved on this PC only.", |ui| {
            if button(ui, "Open folder", Kind::Normal).clicked() {
                let _ = std::fs::create_dir_all(files::home());
                update::open(&files::home().display().to_string());
            }
        });
    });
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
            "This also puts your monitor settings back. Without the installer, click Reset everything on Home and delete the file.",
            |ui| {
                if button(ui, "Open Windows settings", Kind::Normal).clicked() {
                    update::open("ms-settings:appsfeatures");
                }
            },
        );
    });
}
