//! All filters as pictures. One click puts a filter on the chosen screens and opens its settings
//! next to it.

use crate::presets::{user, Entry, Kind as FilterKind};
use crate::ui::dialogs;
use crate::ui::parts::*;
use crate::ui::update;
use crate::ui::view::View;
use eframe::egui::Ui;
use std::cell::RefCell;

const GROUPS: [(FilterKind, &str); 3] = [
    (FilterKind::Mine, "My filters"),
    (FilterKind::Builtin, "Developer Subham's favourites"),
    (FilterKind::Starter, "Starter filters"),
];

/// How narrow the picture of a filter can be
const SMALLEST: f32 = 126.0;

enum Click {
    Nothing,
    Pick(String),
    Star(String),
}

pub fn column(ui: &mut Ui, v: &mut View) {
    if v.is_basic() && v.has_many() {
        hint(
            ui,
            "The basic quality colours all screens together. For a filter per screen, pick Light or Full under Settings.",
        );
    }
    if let Some(name) = v.new_filter.take() {
        v.new_filter = name_field(ui, name, "Name of the new filter", |name| v.create(name));
    } else {
        ui.horizontal_wrapped(|ui| {
            let new = icon_button(ui, UiIcon::Plus, "New filter")
                .on_hover_text("Begins with the normal picture. You set the colours yourself.");
            if new.clicked() {
                v.new_filter = Some(v.library.free_name("My filter"));
            }
            let import = button(ui, "Import", Kind::Normal).on_hover_text(
                "A .cube table from a video editor, or a .screenlut filter of a friend",
            );
            if import.clicked() {
                add_file(v);
            }
        });
    }
    ui.add_space(4.0);
    let entries: Vec<Entry> = (v.library.entries().iter())
        .filter(|e| !e.is_hidden())
        .cloned()
        .collect();
    let stars: Vec<&Entry> = entries.iter().filter(|e| v.is_star(&e.id)).collect();
    let bare = v.is_bare();
    let (width, about) = (ui.available_width(), "The normal picture");
    if screen_card(ui, width, UiIcon::Monitor, "No filter", about, bare).clicked() && !bare {
        v.bare();
    }
    ui.add_space(4.0);
    for (i, (kind, title)) in GROUPS.into_iter().enumerate() {
        // After the user's own ones
        if i == 1 && !stars.is_empty() {
            group(ui, "Starred", stars.len(), |ui| tiles(ui, v, &stars));
        }
        let list: Vec<&Entry> = entries.iter().filter(|e| e.kind == kind).collect();
        if list.is_empty() {
            continue;
        }
        group(ui, title, list.len(), |ui| {
            if kind == FilterKind::Builtin {
                let about = "Made by Subham Maity, who builds ScreenLUT.";
                if small(ui, "More from Subham").on_hover_text(about).clicked() {
                    update::open("https://github.com/Subham-Maity");
                }
                ui.add_space(4.0);
            }
            tiles(ui, v, &list);
        });
    }
}

fn group(ui: &mut Ui, title: &str, count: usize, add: impl FnOnce(&mut Ui)) {
    section(ui, title, &format!("{title} ({count})"), true, false, add);
}

fn add_file(v: &mut View) {
    let Some(path) = dialogs::open() else { return };
    match user::import(&path) {
        Ok(id) => {
            v.presets_changed();
            v.choose(&id);
            v.say = Some(format!("{} is imported.", v.library.name(&id)));
        }
        Err(problem) => v.say = Some(problem),
    }
}

fn tiles(ui: &mut Ui, v: &mut View, entries: &[&Entry]) {
    let now = (!v.is_bare()).then(|| v.look().filter.clone());
    let (library, ctx) = (v.library.clone(), ui.ctx().clone());
    let pictures: Vec<_> = (entries.iter())
        .map(|e| v.previews.tile(&ctx, &library, &e.id).cloned())
        .collect();
    let stars: Vec<bool> = entries.iter().map(|e| v.is_star(&e.id)).collect();
    let click = RefCell::new(Click::Nothing);
    let cells = entries.iter().enumerate().map(|(i, e)| {
        let (click, pictures, stars, now) = (&click, &pictures, &stars, &now);
        Box::new(move |ui: &mut Ui| {
            ui.add_enabled_ui(e.usable, |ui| {
                let here = now.as_ref() == Some(&e.id);
                let picture = pictures[i].as_ref();
                let (resp, star) = tile(ui, picture, &e.name, &e.about, here, Some(stars[i]));
                if star {
                    click.replace(Click::Star(e.id.clone()));
                } else if resp.clicked() {
                    click.replace(Click::Pick(e.id.clone()));
                }
            });
        }) as Cell
    });
    // One filter alone is no larger than the others
    let mut cells: Vec<Cell> = cells.collect();
    let row = ((ui.available_width() + 10.0) / (SMALLEST + 10.0)) as usize;
    while cells.len() < row {
        cells.push(Box::new(|_| {}));
    }
    grid(ui, SMALLEST, cells);
    match click.into_inner() {
        Click::Nothing => {}
        Click::Pick(id) => v.choose(&id),
        Click::Star(id) => v.star(&id),
    }
}
