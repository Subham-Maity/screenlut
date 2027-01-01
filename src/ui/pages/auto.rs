//! Different looks for SDR and HDR, and what happens without the user.

use crate::ipc::Anchor;
use crate::state::Mode;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{ComboBox, RichText, TextEdit, Ui};

pub fn page(ui: &mut Ui, v: &mut View) {
    title_row(
        ui,
        "Auto mode",
        "Its own filter for SDR and for HDR.",
        |_| {},
    );
    card(ui, |ui| {
        let about = "The filter changes by itself when Windows switches HDR on or off. ScreenLUT never switches HDR for you here.";
        toggle_setting(ui, "Auto mode", about, &mut v.settings.auto.on);
    });
    let names: Vec<(String, String)> = v
        .library
        .entries()
        .iter()
        .filter(|e| e.usable)
        .map(|e| (e.id.clone(), e.name.clone()))
        .collect();
    let now = v.hdr();
    let auto = &mut v.settings.auto;
    let on = auto.on;
    let (sdr, hdr) = (&mut auto.sdr, &mut auto.hdr);
    let cells: Vec<Cell<'_>> = vec![
        Box::new(|ui| mode(ui, "SDR", on, !now, sdr, &names)),
        Box::new(|ui| mode(ui, "HDR", on, now, hdr, &names)),
    ];
    grid(ui, 330.0, cells);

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
}

fn mode(
    ui: &mut Ui,
    title: &str,
    on: bool,
    current: bool,
    m: &mut Mode,
    names: &[(String, String)],
) {
    app_card_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let t = pal(ui);
        ui.horizontal(|ui| {
            card_title(ui, title);
            if current {
                ui.label(RichText::new("now").size(12.5).color(t.good));
            }
        });
        ui.add_enabled_ui(on, |ui| {
            ui.push_id(title, |ui| {
                setting(ui, "Filter", "", |ui| {
                    let name = names
                        .iter()
                        .find(|(id, _)| *id == m.look.filter)
                        .map_or("Pick one", |(_, n)| n);
                    ComboBox::from_id_salt("filter")
                        .width(150.0)
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            for (id, name) in names {
                                if ui.selectable_label(*id == m.look.filter, name).clicked() {
                                    m.look.filter = id.clone();
                                    m.look.tweaks = Default::default();
                                }
                            }
                        });
                });
                ui.spacing_mut().slider_width = 90.0;
                setting(ui, "Strength", "", |ui| {
                    slider(ui, &mut m.look.strength, 0..=100, "%");
                });
                optional(ui, "Monitor brightness", &mut m.brightness);
                optional(ui, "Monitor contrast", &mut m.contrast);
            });
        });
    });
}

fn optional(ui: &mut Ui, title: &str, value: &mut Option<i32>) {
    setting(ui, title, "", |ui| {
        let mut on = value.is_some();
        if toggle(ui, &mut on, title).changed() {
            *value = on.then_some(50);
        }
        if let Some(v) = value {
            slider(ui, v, 0..=100, "");
        }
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
