//! Different looks for SDR and HDR, and the change between them.

use crate::presets::Look;
use crate::state::Mode;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{ComboBox, Ui};

/// A part of the settings page, because few people need it.
pub fn show(ui: &mut Ui, v: &mut View) {
    switch(ui, v);
    if v.settings.auto.on {
        modes(ui, v);
        if !v.settings.own.is_empty() {
            hint(ui, "Screens with their own filter keep it in SDR and HDR.");
        }
    }
}

fn switch(ui: &mut Ui, v: &mut View) {
    let about = if v.settings.auto.on {
        "On: ScreenLUT changes between these two by itself. It never turns HDR on or off."
    } else {
        "Off: the same filter is used in SDR and HDR. That is fine for most people."
    };
    let on = &mut v.settings.auto.on;
    if toggle_setting(ui, "Another filter while HDR is on", about, on) && *on {
        // A good start: what the user sees right now, in both boxes that are still untouched
        let look = v.settings.look.clone();
        for mode in [&mut v.settings.auto.sdr, &mut v.settings.auto.hdr] {
            if *mode == Mode::default() {
                mode.look = look.clone();
            }
        }
    }
}

fn modes(ui: &mut Ui, v: &mut View) {
    let names: Vec<(Look, String)> = (v.library.entries().iter())
        .filter(|e| e.usable && !e.is_hidden())
        .map(|e| (e.look(), e.name.clone()))
        .collect();
    let now = v.hdr();
    let auto = &mut v.settings.auto;
    let on = auto.on;
    let (sdr, hdr) = (&mut auto.sdr, &mut auto.hdr);
    let cells: Vec<Cell<'_>> = vec![
        Box::new(|ui| {
            mode(
                ui,
                "SDR",
                "Normal films and programs",
                (on, !now),
                sdr,
                &names,
            )
        }),
        Box::new(|ui| {
            mode(
                ui,
                "HDR",
                "While HDR is on in Windows",
                (on, now),
                hdr,
                &names,
            )
        }),
    ];
    grid(ui, 330.0, cells);
}

fn mode(
    ui: &mut Ui,
    title: &str,
    about: &str,
    (on, current): (bool, bool),
    m: &mut Mode,
    names: &[(Look, String)],
) {
    app_card_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            card_title(ui, title);
            if current {
                status_dot(ui, pal(ui).good, "now");
            }
        });
        hint(ui, about);
        ui.add_enabled_ui(on, |ui| {
            ui.push_id(title, |ui| {
                let name = (names.iter())
                    .find(|(look, _)| look.filter == m.look.filter)
                    .map_or("Pick a filter", |(_, n)| n);
                ComboBox::from_id_salt("filter")
                    .width(ui.available_width() - 4.0)
                    .selected_text(name)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (look, name) in names {
                            let here = look.filter == m.look.filter;
                            if ui.selectable_label(here, name).clicked() {
                                m.look = look.clone();
                            }
                        }
                    });
                let strength = &mut m.look.strength;
                dial(
                    ui,
                    "Strength",
                    "How much of the filter you see",
                    strength,
                    0,
                );
                optional(ui, "Set the brightness of the monitors", &mut m.brightness);
                optional(ui, "Set the contrast of the monitors", &mut m.contrast);
            });
        });
    });
}

fn optional(ui: &mut Ui, title: &str, value: &mut Option<i32>) {
    let mut on = value.is_some();
    if toggle_setting(ui, title, "", &mut on) {
        *value = on.then_some(50);
    }
    if let Some(v) = value {
        ui.spacing_mut().slider_width = 400.0;
        slider(ui, title, v, 0..=100, "");
    }
}
