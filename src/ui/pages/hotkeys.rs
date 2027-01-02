//! Hotkeys for every program. Click one and press the new keys.

use crate::core::parse_hotkey;
use crate::state::{Action, FromUi};
use crate::ui::parts::*;
use crate::ui::view::View;
use eframe::egui::{Event, Key, Ui};

const ROWS: [(Action, &str, &str); 4] = [
    (Action::Filter, "Filter on and off", ""),
    (
        Action::Next,
        "Next filter",
        "Goes through your favourites, or through all filters when you have none.",
    ),
    (
        Action::Profile,
        "Next profile",
        "Changes the filter, the monitors and auto mode together.",
    ),
    (
        Action::Panic,
        "Put everything back",
        "Filter off and your original monitor settings back. Works even when the window hangs.",
    ),
];

pub fn page(ui: &mut Ui, v: &mut View) {
    title_row(
        ui,
        "Hotkeys",
        "They work in every program, also in full screen.",
        |ui| {
            if button(ui, "Use the original ones", Kind::Normal).clicked() {
                v.settings.hotkeys = Default::default();
            }
        },
    );
    if let Some(action) = v.recording {
        if let Some(pressed) = pressed(ui) {
            v.recording = None;
            match pressed {
                Some(text) if parse_hotkey(&text).is_some() => set(v, action, text),
                Some(_) => {
                    v.say = Some("Use at least Ctrl or Alt together with another key.".into())
                }
                None => {}
            }
            v.flush();
            v.send(FromUi::PauseHotkeys(false));
        }
    }
    card(ui, |ui| {
        for (action, title, about) in ROWS {
            let taken = v.snap.taken.contains(&action);
            let about = if taken {
                "Another program already uses these keys. Pick other ones."
            } else {
                about
            };
            setting(ui, title, about, |ui| {
                let recording = v.recording == Some(action);
                let text = match v.settings.hotkeys.get(action) {
                    _ if recording => "Press the keys, or Esc",
                    "" => "Not set",
                    keys => keys,
                };
                if chip(ui, text, recording).clicked() {
                    v.recording = if recording { None } else { Some(action) };
                    v.send(FromUi::PauseHotkeys(!recording));
                }
            });
        }
    });
}

fn set(v: &mut View, action: Action, text: String) {
    let same = Action::ALL
        .iter()
        .any(|a| *a != action && v.settings.hotkeys.get(*a) == text);
    if same {
        v.say = Some("These keys already do something else here.".into());
    } else {
        *v.settings.hotkeys.get_mut(action) = text;
    }
}

/// `Some(None)` is Esc, `None` is nothing yet.
fn pressed(ui: &Ui) -> Option<Option<String>> {
    ui.input(|input| {
        input.events.iter().find_map(|event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return None;
            };
            if *key == Key::Escape {
                return Some(None);
            }
            let mut text = String::new();
            for (on, name) in [
                (modifiers.ctrl, "Ctrl+"),
                (modifiers.alt, "Alt+"),
                (modifiers.shift, "Shift+"),
            ] {
                if on {
                    text += name;
                }
            }
            Some(Some(text + key.name()))
        })
    })
}
