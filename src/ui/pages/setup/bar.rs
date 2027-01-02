//! The profile in use, and everything that can be done with it.

use crate::state::{headline, FilterState, FromUi};
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{self, Align, Layout, RichText, TextEdit, Ui};

const DELETE: &str = "delete profile";

pub fn show(ui: &mut Ui, v: &mut View) {
    let t = pal(ui);
    let profile = v.settings.current_profile().cloned();
    let changed = (profile.as_ref()).is_some_and(|p| p.is_changed(&v.settings, &v.snap.monitors));
    ui.horizontal(|ui| {
        let on = v.snap.filter.is_wanted();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut wanted = on;
            if toggle(ui, &mut wanted, "Filter").changed() {
                v.turn(wanted);
            }
            let keys = &v.settings.hotkeys.filter;
            ui.label(heavy(if on { "Filter on" } else { "Filter off" }, 13.5).color(t.soft))
                .on_hover_text(format!("{keys} does the same in every program."));
            ui.add_space(6.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let name = profile.as_ref().map_or("My setup", |p| &p.name);
                ui.add(egui::Label::new(heavy(name, 24.0).color(t.text)).truncate());
                if changed {
                    badge(ui, "Not saved yet");
                }
                let first = v.settings.start_profile.as_ref();
                if first.is_some() && first == profile.as_ref().map(|p| &p.id) {
                    badge(ui, "Default");
                }
            });
        });
    });
    let text = match (&profile, changed) {
        _ if matches!(v.naming_profile, Some((None, _))) => {
            "Give it a name. It saves the filter, the monitors and auto mode as they are now."
        }
        (Some(_), true) => "You changed something in the tabs below. Save it, or go back.",
        (Some(_), false) => "The filter, monitors and auto mode below are saved in this profile.",
        _ if v.settings.profiles.is_empty() => {
            "Set up the tabs below. Then save everything as a profile, for example for one film."
        }
        _ => "No profile is in use. Save these settings as a new one, or pick one on the left.",
    };
    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(t.mute)).wrap());
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| match v.naming_profile.take() {
        Some(naming) => name_field(ui, v, naming),
        None => actions(ui, v, profile.map(|p| (p.id, p.name)), changed),
    });
    if let FilterState::Paused(_) = v.snap.filter {
        hint(ui, headline(&v.snap, &v.library));
    }
    ui.add_space(8.0);
}

fn actions(ui: &mut Ui, v: &mut View, profile: Option<(String, String)>, changed: bool) {
    let Some((id, name)) = profile else {
        if button(ui, "Save as profile", Kind::Primary).clicked() {
            v.naming_profile = Some((None, String::new()));
        }
        reset(ui, v);
        return;
    };
    if v.is_asking(DELETE) {
        ui.label(RichText::new("It can't be brought back.").color(pal(ui).soft));
        if v.confirmed(ui, DELETE, "", "Delete this profile") {
            v.settings.delete_profile(&id);
            v.say = Some("The profile is deleted. Your current settings stay.".into());
        }
        return;
    }
    let kind = if changed { Kind::Primary } else { Kind::Normal };
    if button(ui, "Save changes", kind)
        .on_hover_text("Stores all three tabs and whether the filter is on.")
        .clicked()
    {
        v.save_profile(&id);
    }
    if changed && button(ui, "Go back to saved", Kind::Normal).clicked() {
        v.use_profile(&id);
    }
    if button(ui, "Save as new", Kind::Normal).clicked() {
        v.naming_profile = Some((None, String::new()));
    }
    reset(ui, v);
    let is_default = v.settings.start_profile.as_ref() == Some(&id);
    ui.menu_button(heavy("More", 13.0), |ui| {
        if ui.button("Rename").clicked() {
            v.naming_profile = Some((Some(id.clone()), name));
        }
        let text = if is_default {
            "Don't start with this profile"
        } else {
            "Make default: start with this profile"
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

fn reset(ui: &mut Ui, v: &mut View) {
    if button(ui, "Reset everything", Kind::Normal)
        .on_hover_text("Filter off, and your original monitor settings back. Profiles stay.")
        .clicked()
    {
        v.flush();
        v.send(FromUi::Restore(None));
    }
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
