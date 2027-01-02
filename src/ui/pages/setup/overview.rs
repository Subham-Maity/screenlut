//! The steps next to each other, with the settings people use most.

use super::{auto, gallery::GROUPS, monitors, preview, Tab};
use crate::ui::parts::*;
use crate::ui::view::View;
use eframe::egui::{ComboBox, Ui};
use std::cell::RefCell;

pub fn tab(ui: &mut Ui, v: &mut View) {
    let v = RefCell::new(v);
    let cells: Vec<Cell> = vec![
        Box::new(|ui| colours(ui, &mut v.borrow_mut())),
        Box::new(|ui| screens(ui, &mut v.borrow_mut())),
        Box::new(|ui| {
            card(ui, |ui| {
                card_title(ui, "HDR");
                auto::switch(ui, &mut v.borrow_mut());
            });
            if v.borrow().settings.auto.on {
                auto::modes(ui, &mut v.borrow_mut());
            }
        }),
    ];
    grid(ui, 285.0, cells);
}

fn colours(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "Filter");
        preview::picture(ui, v, 200.0);
        picker(ui, v);
        preview::chosen(ui, v);
        if v.is_bare() {
            return;
        }
        line(ui);
        let before = v.look().tweaks;
        let mut t = before;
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
        if small(ui, "All fine-tuning").clicked() {
            v.open_tab(Tab::Tune);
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
            for (kind, title, _) in GROUPS {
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
    let chosen = v.screen().cloned();
    let list = chosen.map_or_else(|| v.snap.monitors.clone(), |m| vec![m]);
    for m in list {
        card(ui, |ui| {
            ui.push_id(&m.key, |ui| monitors::monitor(ui, v, &m, true));
        });
    }
    if small(ui, "All screen settings").clicked() {
        v.open_tab(Tab::Screen);
    }
}
