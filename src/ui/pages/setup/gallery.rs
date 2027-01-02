//! All filters as pictures. One click puts a filter on the chosen screens.

use crate::presets::{user, Entry, Kind as FilterKind};
use crate::ui::dialogs;
use crate::ui::parts::*;
use crate::ui::previews::PLAIN;
use crate::ui::update;
use crate::ui::view::View;
use eframe::egui::Ui;
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Show {
    #[default]
    All,
    Stars,
    Only(FilterKind),
}

pub const GROUPS: [(FilterKind, &str, &str); 3] = [
    (FilterKind::Mine, "My filters", "Saved by you, on this PC."),
    (
        FilterKind::Builtin,
        "Developer Subham's favourites",
        "Made by Subham Maity, who builds ScreenLUT. Change them and save your version. The originals can't be exported.",
    ),
    (
        FilterKind::Starter,
        "Starter filters",
        "Simple looks to begin with.",
    ),
];

enum Click {
    Nothing,
    /// The normal picture
    Bare,
    Pick(String),
    Star(String),
}

pub fn tab(ui: &mut Ui, v: &mut View) {
    if v.is_basic() && v.has_many() {
        hint(
            ui,
            "The basic quality colours all screens together. For a filter per screen, pick Light or Full under Settings.",
        );
    }
    choices(ui, v);
    let entries: Vec<Entry> = v.library.entries().to_vec();
    if v.show == Show::Stars {
        let stars: Vec<&Entry> = entries.iter().filter(|e| v.is_star(&e.id)).collect();
        if stars.is_empty() {
            hint(ui, "No favourites yet. Click the star on a filter.");
        }
        tiles(ui, v, &stars, true);
        return;
    }
    let mut first = true;
    for (kind, title, about) in GROUPS {
        if !matches!(v.show, Show::All) && v.show != Show::Only(kind) {
            continue;
        }
        let mut list: Vec<&Entry> = entries.iter().filter(|e| e.kind == kind).collect();
        if list.is_empty() {
            continue;
        }
        // Starred ones first
        list.sort_by_key(|e| !v.is_star(&e.id));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            card_title(ui, title);
            if kind == FilterKind::Builtin && small(ui, "More from Subham").clicked() {
                update::open("https://github.com/Subham-Maity");
            }
        });
        if kind == FilterKind::Builtin {
            hint(ui, about);
        }
        ui.add_space(2.0);
        tiles(ui, v, &list, first);
        first = false;
    }
}

/// Which filters to show, and filters from a file.
fn choices(ui: &mut Ui, v: &mut View) {
    let has = |kind| v.library.entries().iter().any(|e| e.kind == kind);
    let mut list = vec![(Show::All, "All"), (Show::Stars, "Favourites")];
    for (kind, name) in [
        (FilterKind::Mine, "Mine"),
        (FilterKind::Builtin, "Subham's"),
        (FilterKind::Starter, "Starter"),
    ] {
        if has(kind) {
            list.push((Show::Only(kind), name));
        }
    }
    ui.horizontal_wrapped(|ui| {
        for (show, name) in list {
            if chip(ui, name, v.show == show).clicked() {
                v.show = show;
            }
        }
        ui.add_space(8.0);
        let import = button(ui, "Import", Kind::Normal)
            .on_hover_text("A .cube table from a video editor, or a .screenlut filter of a friend");
        if import.clicked() {
            add_file(v);
        }
    });
}

fn add_file(v: &mut View) {
    let Some(path) = dialogs::open() else { return };
    match user::import(&path) {
        Ok(id) => {
            v.presets_changed();
            v.pick(&id);
            v.say = Some(format!("{} is imported.", v.library.name(&id)));
        }
        Err(problem) => v.say = Some(problem),
    }
}

/// `plain` puts the normal picture in front of them.
fn tiles(ui: &mut Ui, v: &mut View, entries: &[&Entry], plain: bool) {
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
    let normal = v.previews.tile(&ctx, &library, PLAIN).cloned();
    let (bare, click_here) = (v.is_bare(), &click);
    let none = Box::new(move |ui: &mut Ui| {
        let about = "The normal picture";
        let (resp, _) = tile(ui, normal.as_ref(), "No filter", about, bare, None);
        if resp.clicked() && !bare {
            click_here.replace(Click::Bare);
        }
    }) as Cell;
    grid(
        ui,
        150.0,
        plain.then_some(none).into_iter().chain(cells).collect(),
    );
    match click.into_inner() {
        Click::Nothing => {}
        Click::Bare => v.bare(),
        Click::Pick(id) => v.pick(&id),
        Click::Star(id) => v.star(&id),
    }
}
