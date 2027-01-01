//! Settings inside the monitors. Only what a monitor really answers is shown.

use crate::display::{Control, Feature, Link, Monitor};
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{ComboBox, RichText, Ui};

/// The numbers of the DDC/CI standard for 0x14.
const PRESETS: &[(i32, &str)] = &[
    (1, "sRGB"),
    (2, "Native"),
    (4, "5000 K, warm"),
    (5, "6500 K"),
    (6, "7500 K"),
    (7, "8200 K"),
    (8, "9300 K, cool"),
    (11, "User 1"),
    (12, "User 2"),
];

const GAMMAS: [i32; 5] = [180, 200, 220, 240, 260];

pub fn page(ui: &mut Ui, v: &mut View) {
    title_row(
        ui,
        "Monitors",
        "Old values are saved before the first change.",
        |ui| {
            if button(ui, "Read again", Kind::Normal).clicked() {
                v.send(FromUi::ReadControls { again: true });
            }
        },
    );
    if v.snap.monitors.is_empty() {
        hint(ui, "Windows gives no monitors at the moment.");
    }
    for m in v.snap.monitors.clone() {
        card(ui, |ui| ui.push_id(&m.key, |ui| monitor(ui, v, &m)));
    }
}

fn monitor(ui: &mut Ui, v: &mut View, m: &Monitor) {
    let t = pal(ui);
    let set = |feature, value| FromUi::Set {
        monitor: m.key.clone(),
        feature,
        value,
    };
    ui.horizontal(|ui| {
        draw_icon_inline(ui, 15.0, t.accent, UiIcon::Monitor);
        card_title(ui, &m.name);
        let main = if m.primary { ", main monitor" } else { "" };
        ui.label(
            RichText::new(format!(
                "{} x {}, {:.0} Hz{main}",
                m.width, m.height, m.refresh
            ))
            .size(12.5)
            .color(t.mute),
        );
    });
    if m.hdr_supported {
        let mut hdr = m.hdr;
        if toggle_setting(
            ui,
            "HDR",
            "The screen goes dark for a moment while it changes.",
            &mut hdr,
        ) {
            v.send(set(Feature::Hdr, hdr as i32));
        }
    }
    if let (Some(white), true) = (m.white, m.hdr) {
        let mut nits = white;
        setting(
            ui,
            "SDR brightness",
            "How bright normal programs are while HDR is on.",
            |ui| {
                if slider(ui, &mut nits, 80..=480, " nits") {
                    v.send(set(Feature::White, nits));
                }
            },
        );
    }
    match m.link {
        Link::NotAsked | Link::Reading => {
            ui.horizontal(|ui| {
                ui.spinner();
                hint(ui, "Asking the monitor what it supports");
            });
        }
        Link::None => hint(
            ui,
            "This monitor doesn't answer. Look for DDC/CI in its own menu and turn it on. Many TVs, docks and adapters don't support it.",
        ),
        Link::Avoided => setting(
            ui,
            "This monitor is left alone",
            "The PC stopped the last time it was read. Trying again can make that happen again.",
            |ui| {
                if button(ui, "Try again", Kind::Normal).clicked() {
                    v.send(FromUi::TryAgain(m.key.clone()));
                }
            },
        ),
        Link::Ready => controls(ui, v, m),
    }
    if m.changed {
        line(ui);
        ui.horizontal(|ui| {
            if button(ui, "Restore this monitor", Kind::Normal).clicked() {
                v.send(FromUi::Restore(Some(m.key.clone())));
            }
            let key = format!("accept {}", m.key);
            if v.confirmed(
                ui,
                &key,
                "Use the current values as original",
                "Forget the old values",
            ) {
                v.send(FromUi::Accept(m.key.clone()));
            }
        });
    }
}

fn controls(ui: &mut Ui, v: &mut View, m: &Monitor) {
    for (feature, title) in [
        (Feature::Brightness, "Brightness"),
        (Feature::Contrast, "Contrast"),
        (Feature::Preset, "Colour preset"),
        (Feature::Gamma, "Gamma"),
        (Feature::Red, "Red"),
        (Feature::Green, "Green"),
        (Feature::Blue, "Blue"),
    ] {
        let Some(control) = m.controls.get(&feature).copied() else {
            continue;
        };
        let about = if control.locked {
            "This monitor doesn't allow that right now."
        } else {
            ""
        };
        setting(ui, title, about, |ui| {
            let new = match feature {
                Feature::Preset => preset(ui, control),
                Feature::Gamma => gamma(ui, control),
                _ => {
                    let mut value = control.value;
                    slider(ui, &mut value, 0..=control.max, "").then_some(value)
                }
            };
            if let Some(value) = new {
                // The slider has to follow the mouse, and `core` answers a moment later
                if let Some(c) = v
                    .snap
                    .monitors
                    .iter_mut()
                    .find(|x| x.key == m.key)
                    .and_then(|x| x.controls.get_mut(&feature))
                {
                    c.value = value;
                }
                v.send(FromUi::Set {
                    monitor: m.key.clone(),
                    feature,
                    value,
                });
            }
        });
    }
}

fn preset(ui: &mut Ui, control: Control) -> Option<i32> {
    let name = |n: i32| {
        let known = PRESETS.iter().find(|(k, _)| *k == n);
        known.map_or(format!("Number {n}"), |(_, name)| name.to_string())
    };
    let mut value = control.value;
    ComboBox::from_id_salt("preset")
        .width(180.0)
        .selected_text(name(value))
        .show_ui(ui, |ui| {
            for (n, name) in PRESETS {
                ui.selectable_value(&mut value, *n, *name);
            }
        });
    (value != control.value).then_some(value)
}

fn gamma(ui: &mut Ui, control: Control) -> Option<i32> {
    // The high byte is the gamma x 100 - 100, the low byte belongs to the monitor
    let show = |g: i32| format!("{}.{:02}", g / 100, g % 100);
    let now = (control.value >> 8 & 0xFF) + 100;
    let mut value = now;
    ComboBox::from_id_salt("gamma")
        .width(180.0)
        .selected_text(show(now))
        .show_ui(ui, |ui| {
            for g in GAMMAS {
                ui.selectable_value(&mut value, g, show(g));
            }
        });
    (value != now).then(|| (value - 100) << 8 | control.value & 0xFF)
}
