//! The profile in use, the switch for the filter, and the way back to normal.

use crate::state::{headline, FilterState, FromUi};
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::{Naming, View};
use eframe::egui::{Align, Label, Layout, RichText, Ui};

const DELETE: &str = "delete profile";

pub fn show(ui: &mut Ui, v: &mut View) {
    let t = pal(ui);
    let plain = v.is_plain();
    let profile = v.settings.current_profile().filter(|_| !plain).cloned();
    let name = match &profile {
        Some(p) => &p.name,
        None if plain => "Monitor default",
        None => "No profile",
    };
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let on = v.snap.filter.is_wanted();
            let mut wanted = on;
            if toggle(ui, &mut wanted, "Filter").changed() {
                v.turn(wanted);
            }
            let keys = &v.settings.hotkeys.filter;
            ui.label(heavy(if on { "Filter on" } else { "Filter off" }, 13.5).color(t.soft))
                .on_hover_text(format!("{keys} does the same in every program."));
            ui.add_space(4.0);
            if icon_button(ui, UiIcon::Back, "Reset everything")
                .on_hover_text(
                    "No filter, and every screen with its own settings again. Your profiles and filters stay.",
                )
                .clicked()
            {
                v.reset();
            }
            ui.add_space(6.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(heavy(name, 22.0).color(t.text)).truncate());
            });
        });
    });
    ui.horizontal_wrapped(|ui| {
        if let Some(Naming { id, about, text }) = v.naming_profile.take() {
            let left = name_field(ui, text, "Name, for example of a film", |name| match &id {
                Some(id) => v.rename_profile(id, name),
                None => v.new_profile(name),
            });
            v.naming_profile = left.map(|text| Naming { id, about, text });
        } else if let Some(p) = profile {
            let changed = p.what_changed(&v.settings, &v.snap.monitors);
            actions(ui, v, (p.id, p.name), &changed);
        } else if plain {
            say(ui, "No filter. Every screen uses its own settings.");
            let back = v.settings.last.is_some();
            if back && small(ui, "Bring my last setup back").clicked() {
                v.send(FromUi::BringBack);
            }
        } else {
            say(ui, "Keep this filter and the monitor settings together:");
            if small(ui, "Save as a profile").clicked() {
                v.name_new_profile();
            }
        }
    });
    if let FilterState::Paused(_) | FilterState::Asleep = v.snap.filter {
        hint(ui, headline(&v.snap, &v.library));
    }
    ui.add_space(6.0);
}

fn say(ui: &mut Ui, text: &str) {
    let color = pal(ui).mute;
    ui.label(RichText::new(text).size(13.0).color(color));
}

fn actions(ui: &mut Ui, v: &mut View, (id, name): (String, String), changed: &[&str]) {
    if v.is_asking(DELETE) {
        say(ui, "It can't be brought back. Your filters stay.");
        if v.confirmed(ui, DELETE, "", "Delete this profile") {
            v.settings.delete_profile(&id);
            v.say = Some("The profile is deleted. Your current settings stay.".into());
        }
        return;
    }
    if !changed.is_empty() {
        let text = format!("Changed in this profile: {}.", changed.join(" and "));
        say(ui, &text);
        if button(ui, "Save profile", Kind::Primary)
            .on_hover_text("Keeps which filter is used and the monitor settings in this profile.")
            .clicked()
        {
            v.save_profile(&id);
        }
        if button(ui, "Undo", Kind::Normal).clicked() {
            v.choose_profile(&id);
        }
        return;
    }
    say(ui, "This profile is saved.");
    if small(ui, "Rename").clicked() {
        v.naming_profile = Some(Naming {
            id: Some(id),
            text: name,
            ..Default::default()
        });
    }
    if small(ui, "Delete").clicked() {
        v.ask(DELETE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{demo, pages::Page, theme};
    use eframe::egui::{Context, Event, Key, Modifiers, RawInput};

    fn frame(ctx: &Context, v: &mut View, events: Vec<Event>) {
        let input = RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| show(ui, v)).textures_delta.clear();
    }

    #[test]
    fn a_new_profile_is_typed_and_saved_with_enter() {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        let mut v = View::new((Page::Setup, Default::default()), true);
        v.take(demo::snapshot());
        let before = v.settings.profiles.len();
        // Typing replaces the suggested name
        v.name_new_profile();
        assert!(!v.naming_profile.as_ref().unwrap().text.is_empty());
        for _ in 0..2 {
            frame(&ctx, &mut v, vec![]);
        }
        frame(&ctx, &mut v, vec![Event::Text("Film".into())]);
        assert_eq!(v.naming_profile.as_ref().unwrap().text, "Film");
        let enter = Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut v, vec![enter]);
        assert!(v.naming_profile.is_none());
        assert_eq!(v.settings.profiles.len(), before + 1);
        let new = v.settings.current_profile().unwrap();
        assert_eq!((new.name.as_str(), new.monitors.len()), ("Film", 2));
        assert!(new.filter_on);
        assert!(!new.is_changed(&v.settings, &v.snap.monitors));
    }
}
