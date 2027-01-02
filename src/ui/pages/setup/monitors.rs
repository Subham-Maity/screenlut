//! Settings inside the monitors. Only what a monitor really answers is shown.

use crate::display::feature::{gamma_of, with_gamma, Fact, Group, Values, FACTS};
use crate::display::{Control, Feature, Link, Monitor};
use crate::state::FromUi;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{self, ComboBox, RichText, Ui};
use std::cell::RefCell;

const GAMMAS: [i32; 5] = [180, 200, 220, 240, 260];

pub fn tab(ui: &mut Ui, v: &mut View) {
    let monitors = v.snap.monitors.clone();
    let chosen = v.screen().cloned();
    let only = chosen.or_else(|| monitors.first().filter(|_| !v.has_many()).cloned());
    if let Some(m) = only {
        card(ui, |ui| ui.push_id(&m.key, |ui| monitor(ui, v, &m, false)));
    } else {
        let v = RefCell::new(&mut *v);
        let cells = monitors.iter().map(|m| {
            let v = &v;
            Box::new(move |ui: &mut Ui| {
                card(ui, |ui| {
                    let v = &mut v.borrow_mut();
                    ui.push_id(&m.key, |ui| monitor(ui, v, m, true));
                    if small(ui, "All settings of this screen").clicked() {
                        v.target = Some(m.key.clone());
                    }
                });
            }) as Cell
        });
        grid(ui, 330.0, cells.collect());
    }
    ui.horizontal_wrapped(|ui| {
        if button(ui, "Read the screens again", Kind::Normal)
            .on_hover_text("After you changed something with the buttons of the screen")
            .clicked()
        {
            v.send(FromUi::ReadControls { again: true });
        }
        hint(ui, "Your old values are saved before the first change.");
    });
}

/// `brief` shows only the settings people use most.
pub fn monitor(ui: &mut Ui, v: &mut View, m: &Monitor, brief: bool) {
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
        let about = format!("{} x {}, {:.0} Hz{main}", m.width, m.height, m.refresh);
        ui.add(egui::Label::new(RichText::new(about).size(12.5).color(t.mute)).truncate());
    });
    if m.hdr_supported {
        let mut hdr = m.hdr;
        if toggle_setting(
            ui,
            "HDR",
            "Brighter lights in HDR films. The screen goes dark for a moment. Profiles never switch this.",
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
        Link::Ready => controls(ui, v, m, brief),
    }
    if brief {
        return;
    }
    line(ui);
    let mut included = !v.settings.leave.contains(&m.key);
    if toggle_setting(
        ui,
        "Profiles may change this screen",
        "Off: profiles and HDR mode only change the filter here, never the settings above.",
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

fn controls(ui: &mut Ui, v: &mut View, m: &Monitor, brief: bool) {
    for group in Group::ALL {
        let facts: Vec<&Fact> = FACTS
            .iter()
            .filter(|f| f.group == group && m.controls.contains_key(&f.feature))
            .collect();
        if facts.is_empty() || (brief && group != Group::Picture) {
            continue;
        }
        if group.is_fine() {
            egui::CollapsingHeader::new(heavy(group.title(), 13.5))
                .id_salt(group.title())
                .show(ui, |ui| {
                    hint(ui, group.about());
                    facts.iter().for_each(|f| control(ui, v, m, f));
                });
        } else {
            ui.add_space(6.0);
            ui.label(heavy(group.title(), 13.5).color(pal(ui).accent));
            if !brief {
                hint(ui, group.about());
            }
            facts.iter().for_each(|f| control(ui, v, m, f));
        }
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
    setting(ui, fact.title, about, |ui| {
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
            slider(ui, &mut value, 0..=control.max, "");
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
        .width(ui.available_width().min(180.0))
        .selected_text(now)
        .show_ui(ui, list);
}
