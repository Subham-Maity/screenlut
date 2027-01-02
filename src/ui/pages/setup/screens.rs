//! Which screen is being changed? One card for each, and everything below follows the choice.

use crate::profile::MONITOR_DEFAULT;
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{RichText, Ui};

const WIDEST: f32 = 230.0;
/// Room for the words next to the cards
const WORDS: f32 = 320.0;

pub fn show(ui: &mut Ui, v: &mut View) {
    let monitors = v.snap.monitors.clone();
    let many = v.has_many();
    let count = monitors.len() + many as usize;
    if count == 0 {
        hint(ui, "Windows gives no screens at the moment.");
        return;
    }
    let beside = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let gaps = 8.0 * (count - 1) as f32;
        let width = ((ui.available_width() - gaps) / count as f32).min(WIDEST);
        if many {
            let states: Vec<String> = monitors.iter().map(|m| v.state_of(m)).collect();
            let state = match states.iter().all(|s| *s == states[0]) {
                true => states[0].clone(),
                false => "Each has its own".into(),
            };
            let icon = UiIcon::Screens;
            if screen_card(ui, width, icon, "All screens", &state, v.target.is_none()).clicked() {
                v.target = None;
            }
        }
        for (i, m) in monitors.iter().enumerate() {
            let name = match many {
                true => format!("{}. {}", i + 1, m.name),
                false => m.name.clone(),
            };
            let here = !many || v.target.as_ref() == Some(&m.key);
            let state = v.state_of(m);
            if screen_card(ui, width, UiIcon::Monitor, &name, &state, here).clicked() && many {
                v.target = Some(m.key.clone());
            }
        }
        let beside = many && ui.available_width() >= WORDS;
        if beside {
            ui.add_space(4.0);
            ui.vertical(|ui| words(ui, v));
        }
        beside
    });
    if many && !beside.inner {
        words(ui, v);
    }
    ui.add_space(6.0);
}

fn words(ui: &mut Ui, v: &mut View) {
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| match v.screen().map(|m| m.name.clone()) {
        Some(name) => one(ui, v, &name),
        None => all(ui, v),
    });
}

/// What can be done with one screen as a whole.
fn one(ui: &mut Ui, v: &mut View, name: &str) {
    let Some(key) = v.target.clone() else { return };
    let color = pal(ui).soft;
    ui.label(RichText::new(format!("Your changes only go to {name}.")).color(color));
    let list: Vec<(String, String)> = (v.settings.profiles.iter())
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();
    let mut picked = None;
    ui.menu_button(heavy("Use a profile here", 12.5), |ui| {
        if ui.button("Monitor default").clicked() {
            picked = Some(MONITOR_DEFAULT.to_string());
        }
        for (id, name) in list {
            if ui.button(name).clicked() {
                picked = Some(id);
            }
        }
    })
    .response
    .on_hover_text("Puts a saved profile on this screen. The other screens stay as they are.");
    if let Some(id) = picked {
        v.use_profile(&id, Some(key.clone()));
    }
    let alone = v.settings.own.contains_key(&key) || v.settings.skip.contains(&key);
    if alone
        && small(ui, "Same as the others")
            .on_hover_text("This screen uses the shared filter again.")
            .clicked()
    {
        v.settings.own.remove(&key);
        v.settings.skip.retain(|k| *k != key);
        v.settings.profile_on.remove(&key);
    }
    if small(ui, "Reset this screen")
        .on_hover_text("No filter here, and the screen's own settings back.")
        .clicked()
    {
        v.flush();
        v.send(FromUi::Restore(Some(key)));
    }
}

fn all(ui: &mut Ui, v: &mut View) {
    let color = pal(ui).soft;
    let alone = (v.snap.monitors.iter())
        .filter(|m| v.settings.own.contains_key(&m.key) || v.settings.skip.contains(&m.key))
        .count();
    if alone == 0 {
        let text = "Your changes go to all screens. Click one to change only that one.";
        ui.label(RichText::new(text).color(color));
        return;
    }
    let text = match alone {
        1 => "One screen has its own filter setting.",
        _ => "Several screens have their own filter setting.",
    };
    ui.label(RichText::new(text).color(color));
    if small(ui, "Use the same on all").clicked() {
        v.same_everywhere();
    }
}
