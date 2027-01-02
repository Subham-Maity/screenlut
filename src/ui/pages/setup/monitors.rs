//! Settings inside the monitors. Only what a monitor really answers is shown.

use crate::display::feature::{gamma_of, with_gamma, Fact, Group, Values, FACTS};
use crate::display::{Control, Feature, Link, Monitor};
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{self, ComboBox, Ui};

const GAMMAS: [i32; 5] = [180, 200, 220, 240, 260];

pub fn column(ui: &mut Ui, v: &mut View) {
    let list = match v.screen().cloned() {
        Some(one) => vec![one],
        None => v.snap.monitors.clone(),
    };
    for (i, m) in list.iter().enumerate() {
        if i > 0 {
            ui.add_space(14.0);
            line(ui);
            ui.add_space(6.0);
        }
        ui.push_id(&m.key, |ui| monitor(ui, v, m));
    }
    ui.add_space(8.0);
    line(ui);
    if small(ui, "Read the screens again")
        .on_hover_text("After you changed something with the buttons of the screen")
        .clicked()
    {
        v.send(FromUi::ReadControls { again: true });
    }
}

fn monitor(ui: &mut Ui, v: &mut View, m: &Monitor) {
    let t = pal(ui);
    let set = |feature, value| FromUi::Set {
        monitor: m.key.clone(),
        feature,
        value,
    };
    ui.add(egui::Label::new(heavy(&m.name, 16.0).color(t.accent)).truncate());
    let main = if m.primary { ", main monitor" } else { "" };
    let about = format!("{} x {}, {:.0} Hz{main}", m.width, m.height, m.refresh);
    hint(ui, about);
    if m.hdr_supported {
        let mut hdr = m.hdr;
        if toggle_setting(
            ui,
            "HDR",
            "The screen goes dark for a moment. Not part of a profile.",
            &mut hdr,
        ) {
            v.send(set(Feature::Hdr, hdr as i32));
        }
    }
    if let (Some(white), true) = (m.white, m.hdr) {
        let mut nits = white;
        named(
            ui,
            "SDR brightness",
            "How bright normal programs are while HDR is on.",
            t.text,
            |ui| {
                if slider(
                    ui,
                    "Brightness of normal programs",
                    &mut nits,
                    80..=480,
                    " nits",
                ) {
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
    line(ui);
    let mut included = !v.settings.leave.contains(&m.key);
    if toggle_setting(
        ui,
        "Profiles may change this screen",
        "Off: profiles only change the filter on this screen.",
        &mut included,
    ) {
        v.settings.leave.retain(|k| *k != m.key);
        if !included {
            v.settings.leave.push(m.key.clone());
        }
    }
    if m.changed {
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Put my old values back", Kind::Normal).clicked() {
                v.send(FromUi::OldValues(m.key.clone()));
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
    for group in Group::ALL {
        let facts: Vec<&Fact> = FACTS
            .iter()
            .filter(|f| f.group == group && m.controls.contains_key(&f.feature))
            .collect();
        if facts.is_empty() {
            continue;
        }
        let open = group == Group::Picture;
        section(ui, group.title(), group.title(), open, false, |ui| {
            hint(ui, group.about());
            facts.iter().for_each(|f| control(ui, v, m, f));
        });
    }
}

fn control(ui: &mut Ui, v: &mut View, m: &Monitor, fact: &Fact) {
    let Some(control) = m.controls.get(&fact.feature).copied() else {
        return;
    };
    let about = if control.locked {
        "The monitor doesn't allow that right now."
    } else {
        fact.about
    };
    let t = pal(ui);
    let color = if control.locked { t.mute } else { t.text };
    named(ui, fact.title, about, color, |ui| {
        let Some(value) = input(ui, fact, control) else {
            return;
        };
        // The slider has to follow the mouse, and `core` answers a moment later
        let shown = v.snap.monitors.iter_mut().find(|x| x.key == m.key);
        if let Some(c) = shown.and_then(|x| x.controls.get_mut(&fact.feature)) {
            c.value = value;
        }
        v.send(FromUi::Set {
            monitor: m.key.clone(),
            feature: fact.feature,
            value,
        });
    });
}

/// The new value when the user changed it.
fn input(ui: &mut Ui, fact: &Fact, control: Control) -> Option<i32> {
    let mut value = control.value;
    match fact.values {
        Values::Scale => {
            ui.spacing_mut().slider_width = 400.0;
            slider(ui, fact.title, &mut value, 0..=control.max, "");
        }
        Values::Switch => {
            let mut on = value != 0;
            toggle(ui, &mut on, fact.title);
            value = on as i32;
        }
        Values::Choice(list) => {
            let now = list.iter().find(|(n, _)| *n == value);
            pick(ui, fact.title, now.map_or("", |(_, name)| name), |ui| {
                for (n, name) in list {
                    ui.selectable_value(&mut value, *n, *name);
                }
            });
        }
        Values::Gamma => {
            let show = |g: i32| format!("{}.{}", g / 100, g % 100 / 10);
            let now = gamma_of(value)?;
            let mut gamma = now;
            pick(ui, fact.title, &show(now), |ui| {
                for g in GAMMAS {
                    ui.selectable_value(&mut gamma, g, show(g));
                }
            });
            if gamma != now {
                value = with_gamma(value, gamma);
            }
        }
    }
    (value != control.value).then_some(value)
}

fn pick(ui: &mut Ui, id: &str, now: &str, list: impl FnOnce(&mut Ui)) {
    ComboBox::from_id_salt(id)
        .width((ui.available_width() - 4.0).min(200.0))
        .selected_text(now)
        .show_ui(ui, list);
}
