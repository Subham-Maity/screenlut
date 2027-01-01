//! What is going on now, and the things people change most.

use super::Page;
use crate::display::Feature;
use crate::state::headline;
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{RichText, Ui};

pub fn page(ui: &mut Ui, v: &mut View) {
    let on = v.snap.filter.is_wanted();
    let line = headline(&v.snap, &v.library);
    title_row(ui, "Home", "", |ui| {
        let (text, kind) = if on {
            ("Turn the filter off", Kind::Normal)
        } else {
            ("Turn the filter on", Kind::Primary)
        };
        if button(ui, text, kind).clicked() {
            v.turn(!on);
        }
        if button(ui, "Reset everything", Kind::Normal)
            .on_hover_text("Filter off, and your original monitor settings back")
            .clicked()
        {
            v.send(FromUi::Restore(None));
        }
    });

    card(ui, |ui| {
        let t = pal(ui);
        ui.label(heavy(line, 23.0).color(t.text));
        let hint_text = format!(
            "{} turns it on and off anywhere.",
            v.settings.hotkeys.filter
        );
        hint(ui, hint_text);
        ui.add_space(4.0);
        let mut strength = v.look().strength;
        setting(ui, "Strength", "", |ui| {
            if slider(ui, &mut strength, 0..=100, "%") {
                v.look_mut().strength = strength;
            }
        });
        let mut split = v.snap.split;
        if toggle_setting(
            ui,
            "Compare",
            "Only the right half of the screen gets the filter.",
            &mut split,
        ) {
            v.snap.split = split;
            v.send(FromUi::Split(split));
        }
    });

    favourites(ui, v);
    monitors(ui, v);
}

fn favourites(ui: &mut Ui, v: &mut View) {
    let stars = !v.settings.favourites.is_empty();
    let entries: Vec<_> = v
        .library
        .entries()
        .iter()
        .filter(|e| e.usable && (!stars || v.is_star(&e.id)))
        .take(if stars { 6 } else { 3 })
        .cloned()
        .collect();
    card(ui, |ui| {
        ui.horizontal(|ui| {
            card_title(ui, if stars { "Favourites" } else { "Filters" });
            ui.with_layout(
                eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                |ui| {
                    if small(ui, "All filters").clicked() {
                        v.open(Page::Filters);
                    }
                },
            );
        });
        ui.add_space(4.0);
        let (library, chosen) = (v.library.clone(), v.look().filter.clone());
        let mut picked = None;
        let pictures: Vec<_> = entries
            .iter()
            .map(|e| v.previews.tile(ui.ctx(), &library, &e.id).cloned())
            .collect();
        {
            let picked = std::cell::RefCell::new(&mut picked);
            let cells = entries.iter().zip(&pictures).map(|(e, picture)| {
                let (picked, chosen) = (&picked, &chosen);
                Box::new(move |ui: &mut Ui| {
                    let (resp, _) = tile(
                        ui,
                        picture.as_ref(),
                        &e.name,
                        &e.about,
                        e.id == *chosen,
                        None,
                    );
                    if resp.clicked() {
                        **picked.borrow_mut() = Some(e.id.clone());
                    }
                }) as Cell
            });
            grid(ui, 210.0, cells.collect());
        }
        if let Some(id) = picked {
            v.pick(&id);
        }
    });
}

fn monitors(ui: &mut Ui, v: &mut View) {
    if v.snap.monitors.is_empty() {
        return;
    }
    let list = v.snap.monitors.clone();
    for m in &list {
        card(ui, |ui| {
            let t = pal(ui);
            ui.horizontal(|ui| {
                draw_icon_inline(ui, 15.0, t.accent, UiIcon::Monitor);
                card_title(ui, &m.name);
                ui.label(
                    RichText::new(format!(
                        "{} x {}, {:.0} Hz, {}",
                        m.width,
                        m.height,
                        m.refresh,
                        if m.hdr { "HDR" } else { "SDR" }
                    ))
                    .size(12.5)
                    .color(t.mute),
                );
            });
            let mut filtered = !v.settings.skip.contains(&m.key);
            if toggle_setting(ui, "Filter on this monitor", "", &mut filtered) {
                v.settings.skip.retain(|k| k != &m.key);
                if !filtered {
                    v.settings.skip.push(m.key.clone());
                }
            }
            if m.hdr_supported {
                let mut hdr = m.hdr;
                if toggle_setting(
                    ui,
                    "HDR",
                    "The screen goes dark for a moment while it changes.",
                    &mut hdr,
                ) {
                    v.send(FromUi::Set {
                        monitor: m.key.clone(),
                        feature: Feature::Hdr,
                        value: hdr as i32,
                    });
                }
            }
        });
    }
}
