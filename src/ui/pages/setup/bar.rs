//! The profile in use, the switch for the filter, and the way back to normal.

use crate::state::{headline, FilterState, FromUi};
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{self, Align, Layout, RichText, TextEdit, Ui};

const DELETE: &str = "delete profile";

pub fn show(ui: &mut Ui, v: &mut View) {
    let t = pal(ui);
    let plain = v.is_plain();
    let profile = v.settings.current_profile().filter(|_| !plain).cloned();
    let changed = (profile.as_ref()).is_some_and(|p| p.is_changed(&v.settings, &v.snap.monitors));
    let name = match &profile {
        Some(p) => &p.name,
        None if plain => "Monitor default",
        None => "New setup",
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
                    "No filter, and every screen with its own settings again. Your profiles stay.",
                )
                .clicked()
            {
                v.reset();
            }
            ui.add_space(6.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(heavy(name, 22.0).color(t.text)).truncate());
            });
        });
    });
    ui.horizontal_wrapped(|ui| match v.naming_profile.take() {
        Some(naming) => name_field(ui, v, naming),
        None => match profile {
            Some(p) => actions(ui, v, (p.id, p.name), changed),
            None if plain => {
                say(ui, "No filter. Every screen uses its own settings.");
                let back = v.settings.last.is_some();
                if back && small(ui, "Bring my last setup back").clicked() {
                    v.send(FromUi::BringBack);
                }
            }
            None => {
                say(ui, "Not saved yet.");
                if button(ui, "Save as a profile", Kind::Primary)
                    .on_hover_text("Keeps the filter, the screen settings and HDR under one name.")
                    .clicked()
                {
                    v.naming_profile = Some((None, String::new()));
                }
            }
        },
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

fn actions(ui: &mut Ui, v: &mut View, (id, name): (String, String), changed: bool) {
    if v.is_asking(DELETE) {
        say(ui, "It can't be brought back.");
        if v.confirmed(ui, DELETE, "", "Delete this profile") {
            v.settings.delete_profile(&id);
            v.say = Some("The profile is deleted. Your current settings stay.".into());
        }
        return;
    }
    let is_default = v.settings.start_profile.as_ref() == Some(&id);
    if changed {
        say(ui, "You changed something.");
        if button(ui, "Save changes", Kind::Primary)
            .on_hover_text("Stores the filter, the screen settings and HDR in this profile.")
            .clicked()
        {
            v.save_profile(&id);
        }
        if button(ui, "Undo changes", Kind::Normal).clicked() {
            v.use_profile(&id, None);
        }
    } else if is_default {
        say(ui, "All saved. ScreenLUT starts with this profile.");
    } else {
        say(ui, "All saved in this profile.");
    }
    ui.menu_button(heavy("More", 12.5), |ui| {
        if ui.button("Save as a new profile").clicked() {
            v.naming_profile = Some((None, String::new()));
        }
        if ui.button("Rename").clicked() {
            v.naming_profile = Some((Some(id.clone()), name));
        }
        let text = if is_default {
            "Don't start with this profile"
        } else {
            "Start ScreenLUT with this profile"
        };
        if ui.button(text).clicked() {
            v.settings.start_profile = (!is_default).then(|| id.clone());
        }
        ui.separator();
        if ui.button("Delete this profile").clicked() {
            v.ask(DELETE);
        }
    });
}

fn name_field(ui: &mut Ui, v: &mut View, (id, mut name): (Option<String>, String)) {
    let field = ui.add(
        TextEdit::singleline(&mut name)
            .hint_text("Name, for example of a film")
            .desired_width(260.0),
    );
    if name.is_empty() {
        field.request_focus();
    }
    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if button(ui, "Save", Kind::Primary).clicked() || enter {
        let result = match &id {
            Some(id) => v.rename_profile(id, &name),
            None => v.new_profile(&name),
        };
        match result {
            Ok(()) => return,
            Err(problem) => v.say = Some(problem),
        }
    }
    if !button(ui, "Cancel", Kind::Normal).clicked() {
        v.naming_profile = Some((id, name));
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
        v.naming_profile = Some((None, String::new()));
        frame(&ctx, &mut v, vec![]);
        frame(&ctx, &mut v, vec![Event::Text("Film".into())]);
        assert_eq!(v.naming_profile, Some((None, "Film".into())));
        let enter = Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut v, vec![enter]);
        assert_eq!(v.naming_profile, None);
        assert_eq!(v.settings.profiles.len(), before + 1);
        let new = v.settings.current_profile().unwrap();
        assert_eq!((new.name.as_str(), new.monitors.len()), ("Film", 2));
        assert!(new.filter_on);
        assert!(!new.is_changed(&v.settings, &v.snap.monitors));
    }
}
