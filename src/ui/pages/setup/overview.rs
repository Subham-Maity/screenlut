//! The three tabs next to each other, with the settings people use most.

use super::{auto, filter, monitors, preview, Part, Tab};
use crate::presets::Kind as FilterKind;
use crate::ui::parts::*;
use crate::ui::view::View;
use eframe::egui::{ComboBox, Ui};
use std::cell::RefCell;

pub fn tab(ui: &mut Ui, v: &mut View) {
    note(
        ui,
        "Set everything in one go: the colours, the screens and what happens with HDR. Each tab has more settings of its own. Save changes at the top stores all of it.",
    );
    let v = RefCell::new(v);
    let cells: Vec<Cell> = vec![
        Box::new(|ui| colours(ui, &mut v.borrow_mut())),
        Box::new(|ui| screens(ui, &mut v.borrow_mut())),
        Box::new(|ui| {
            card(ui, |ui| {
                card_title(ui, "3. Auto mode");
                auto::switch(ui, &mut v.borrow_mut());
            });
            auto::modes(ui, &mut v.borrow_mut());
        }),
    ];
    grid(ui, 285.0, cells);
}

fn colours(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "1. Filter");
        preview::picture(ui, v, 220.0);
        picker(ui, v);
        preview::chosen(ui, v);
        line(ui);
        let before = v.look().tweaks;
        let mut t = before;
        filter::wheels(ui, &mut t.wheels);
        for (name, value) in [
            ("Brightness", &mut t.brightness),
            ("Contrast", &mut t.contrast),
            ("Shadows", &mut t.shadows),
            ("Saturation", &mut t.saturation),
            ("Warmth", &mut t.warmth),
        ] {
            dial(ui, name, "", value, -100);
        }
        if t != before {
            v.look_mut().tweaks = t;
        }
        if small(ui, "All filter settings").clicked() {
            v.part = Part::Light;
            v.open_tab(Tab::Filter);
        }
    });
}

/// Every filter in one list, for where there is no room for pictures.
fn picker(ui: &mut Ui, v: &mut View) {
    let now = v.look().filter.clone();
    let mut picked = None;
    ComboBox::from_id_salt("filter")
        .width(ui.available_width() - 4.0)
        .selected_text(v.library.name(&now))
        .truncate()
        .show_ui(ui, |ui| {
            for (kind, title) in [
                (FilterKind::Mine, "My filters"),
                (FilterKind::Builtin, "Developer Subham's favourites"),
                (FilterKind::Starter, "Starter filters"),
            ] {
                let list = || (v.library.entries().iter()).filter(|e| e.usable && e.kind == kind);
                if list().next().is_some() {
                    hint(ui, title);
                }
                for e in list() {
                    if ui.selectable_label(e.id == now, &e.name).clicked() {
                        picked = Some(e.id.clone());
                    }
                }
            }
        });
    if let Some(id) = picked {
        v.pick(&id);
    }
}

fn screens(ui: &mut Ui, v: &mut View) {
    for (i, m) in v.snap.monitors.clone().into_iter().enumerate() {
        card(ui, |ui| {
            if i == 0 {
                card_title(ui, "2. Monitors");
            }
            ui.push_id(&m.key, |ui| monitors::monitor(ui, v, &m, true));
        });
    }
    if small(ui, "All monitor settings").clicked() {
        v.open_tab(Tab::Monitors);
    }
}
