//! The settings of the filter that is on the screen. A filter of the user keeps them itself, so
//! they are the same in every profile. A filter of the app can be changed on top, and the result is
//! saved as an own filter.

use super::{preview, tune};
use crate::presets::{user, Entry, Kind as FilterKind};
use crate::state::FromUi;
use crate::ui::dialogs;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::{Naming, View};
use eframe::egui::{Label, Ui};

const DELETE: &str = "delete filter";

/// Stays at the top while the sliders scroll: which filter it is, and saving.
pub fn head(ui: &mut Ui, v: &mut View) {
    let t = pal(ui);
    if v.is_bare() {
        ui.label(heavy("No filter", 16.0).color(t.text));
        return;
    }
    let Some(entry) = v.library.find(&v.look().filter).cloned() else {
        ui.label(heavy("Unknown filter", 16.0).color(t.text));
        return;
    };
    let open = v.naming.take().filter(|n| n.about == entry.id);
    if let Some(Naming { id, about, text }) = open {
        let left = name_field(ui, text, "Name of the filter", |name| match &id {
            Some(id) => v.rename_filter(id, name),
            None => v.copy(name),
        });
        v.naming = left.map(|text| Naming { id, about, text });
        return;
    }
    ui.add(Label::new(heavy(&entry.name, 16.0).color(t.accent)).truncate());
    if entry.kind != FilterKind::Mine {
        builtin(ui, v, &entry);
    } else if v.is_filter_changed() {
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Save filter", Kind::Primary)
                .on_hover_text("Every profile with this filter gets the new settings.")
                .clicked()
            {
                v.save_filter();
            }
            if button(ui, "Save as new", Kind::Normal)
                .on_hover_text("Leaves this filter as it was and makes a second one.")
                .clicked()
            {
                let text = v.library.free_name(&entry.name);
                v.naming = Some(Naming {
                    id: None,
                    about: entry.id.clone(),
                    text,
                });
            }
            if button(ui, "Undo", Kind::Normal).clicked() {
                v.undo_filter();
            }
        });
    } else {
        own(ui, v, &entry);
    }
    ui.add_space(4.0);
}

/// Its own recipe stays unknown: every slider begins at 0, which is the filter as it was made.
fn builtin(ui: &mut Ui, v: &mut View, entry: &Entry) {
    if !v.is_filter_changed() {
        hint(
            ui,
            "Change what you like on top of it. At 0 it looks as it was made.",
        );
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if button(ui, "Save as my filter", Kind::Primary)
            .on_hover_text("Your version goes to My filters. This filter stays as it is.")
            .clicked()
        {
            v.naming = Some(Naming {
                id: None,
                about: entry.id.clone(),
                text: v.name_for_own(&entry.id),
            });
        }
        if button(ui, "Undo", Kind::Normal).clicked() {
            v.undo_filter();
        }
    });
}

fn own(ui: &mut Ui, v: &mut View, entry: &Entry) {
    if v.is_asking(DELETE) {
        let used = v.used_in(&entry.id).join(", ");
        hint(ui, match used.is_empty() {
            true => "It can't be brought back.".into(),
            false => format!("It can't be brought back. These profiles use it and will go back to the filter it was made from: {used}."),
        });
    }
    ui.horizontal_wrapped(|ui| {
        if !v.is_asking(DELETE) {
            if small(ui, "Rename").clicked() {
                v.naming = Some(Naming {
                    id: Some(entry.id.clone()),
                    about: entry.id.clone(),
                    text: entry.name.clone(),
                });
            }
            if small(ui, "Duplicate").clicked() {
                let text = v.library.free_name(&entry.name);
                v.naming = Some(Naming {
                    id: None,
                    about: entry.id.clone(),
                    text,
                });
            }
            let about = match v.library.kept_back(&entry.id) {
                Some(base) => format!(
                    "The file holds only your own settings. {} is not in it, so it looks different there.",
                    base.name
                ),
                None => "The file holds the whole filter.".to_string(),
            };
            if small(ui, "Export").on_hover_text(&about).clicked() {
                if let Some(path) = dialogs::save(&entry.name) {
                    v.say = Some(match v.library.to_share(&entry.id).and_then(|p| user::export(&p, &path)) {
                        Ok(()) => format!("Exported. {about}"),
                        Err(problem) => problem,
                    });
                }
            }
        }
        if v.confirmed(ui, DELETE, "Delete", "Delete this filter") {
            v.delete_filter(&entry.id);
        }
    });
}

pub fn column(ui: &mut Ui, v: &mut View) {
    if v.is_bare() {
        return nothing(ui, v);
    }
    // The pictures for the README show the part that is open
    if !v.demo || v.part == tune::Part::Light {
        preview::picture(ui, v, 150.0);
        preview::source(ui, v);
    }
    let mut split = v.snap.split;
    if toggle_setting(
        ui,
        "Compare on the screen",
        "Only the right half gets the filter.",
        &mut split,
    ) {
        v.snap.split = split;
        v.send(FromUi::Split(split));
    }
    let mut strength = v.look().strength;
    dial(
        ui,
        "Strength",
        "How much of the filter you see.",
        &mut strength,
        0,
    );
    if strength != v.look().strength {
        v.look_mut().strength = strength;
    }
    ui.add_space(4.0);
    tune::sections(ui, v);
}

/// Sliders that change nothing would only confuse.
fn nothing(ui: &mut Ui, v: &mut View) {
    hint(
        ui,
        "This is the normal picture. Click a filter, and its settings appear here.",
    );
    ui.add_space(4.0);
    let id = v.look().filter.clone();
    let name = v.library.name(&id).to_string();
    if v.library.find(&id).is_some()
        && button(ui, &format!("Turn on {name}"), Kind::Normal).clicked()
    {
        v.choose(&id);
    }
}
