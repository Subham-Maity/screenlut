//! The filter: which one, where it shows, and every change on top of it.

use crate::color::six;
use crate::presets::{user, Kind as FilterKind};
use crate::ui::dialogs;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::update;
use crate::ui::view::View;
use crate::ui::wheel::wheel;
use eframe::egui::{self, vec2, Align, Layout, RichText, Ui};
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Pick,
    Wheels,
    Light,
    Single,
    Detail,
    Where,
}

const PARTS: [(Part, &str, &str); 6] = [
    (
        Part::Pick,
        "1. Filter",
        "Start with a ready look. One click changes the screen.",
    ),
    (
        Part::Wheels,
        "2. Colour wheels",
        "Colour grading as in film editing: give dark, middle and bright parts their own colour.",
    ),
    (
        Part::Light,
        "3. Light and colour",
        "How bright, how strong and how warm the whole picture is.",
    ),
    (
        Part::Single,
        "4. Single colours",
        "Change one colour and leave the others alone, such as the green of leaves.",
    ),
    (Part::Detail, "5. Effects", "Effects that are not colour."),
    (
        Part::Where,
        "6. Monitors",
        "Filter every monitor, only one, or give each one its own look.",
    ),
];

pub const ABOUT: &str = "A filter changes the colours of everything on the screen, in every player. Your films and your monitor stay as they are. Step 1 is enough. Steps 2 to 6 are for your own touch.";

pub fn tab(ui: &mut Ui, v: &mut View) {
    note(ui, ABOUT);
    if !v.side_preview {
        card(ui, |ui| {
            super::preview::picture(ui, v, 180.0);
            super::preview::chosen(ui, v);
            super::preview::own_filter(ui, v);
        });
    }
    if v.settings.auto.on && v.target.is_none() {
        let now = if v.hdr() { "HDR" } else { "SDR" };
        hint(
            ui,
            format!("Auto mode is on, so you are changing the look for {now} now."),
        );
    }
    targets(ui, v);
    ui.horizontal_wrapped(|ui| {
        for (part, title, _) in PARTS {
            if chip(ui, title, v.part == part).clicked() {
                v.part = part;
            }
        }
    });
    let (_, _, about) = PARTS[v.part as usize];
    ui.add_space(2.0);
    hint(ui, about);
    ui.add_space(4.0);
    match v.part {
        Part::Pick => gallery(ui, v),
        Part::Where => places(ui, v),
        part => changes(ui, v, part),
    }
}

/// Every monitor can share the look, have its own one, or stay without a filter.
fn places(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        for m in v.snap.monitors.clone() {
            let skipped = v.settings.skip.contains(&m.key);
            let own = v.settings.own.contains_key(&m.key);
            ui.horizontal_wrapped(|ui| {
                let size = vec2(150.0, 30.0);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(size.x);
                    ui.add(egui::Label::new(RichText::new(&m.name).size(14.0)).truncate());
                });
                for (text, about, selected, pick) in [
                    (
                        "Shared look",
                        "The same look as the other monitors",
                        !skipped && !own,
                        0,
                    ),
                    (
                        "Own look",
                        "A filter and changes only for this monitor",
                        !skipped && own,
                        1,
                    ),
                    (
                        "No filter",
                        "This monitor keeps its normal picture",
                        skipped,
                        2,
                    ),
                ] {
                    if chip(ui, text, selected).on_hover_text(about).clicked() && !selected {
                        place(v, &m.key, pick);
                    }
                }
            });
        }
        for (name, about) in [
            ("Shared look", "one filter for all monitors that share it."),
            (
                "Own look",
                "its own filter and changes. Pick it here, then go back to step 1.",
            ),
            (
                "No filter",
                "the normal picture, for example for work on the second screen.",
            ),
        ] {
            hint(ui, format!("{name}: {about}"));
        }
    });
}

/// Which look the sliders change, once a monitor has its own one.
fn targets(ui: &mut Ui, v: &mut View) {
    if v.settings.own.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let color = pal(ui).soft;
        ui.label(RichText::new("You are changing the look of:").color(color));
        if chip(ui, "All others", v.target.is_none()).clicked() {
            v.target = None;
        }
        for m in v.snap.monitors.clone() {
            let here = v.target.as_ref() == Some(&m.key);
            if v.settings.own.contains_key(&m.key) && chip(ui, &m.name, here).clicked() {
                v.target = Some(m.key);
            }
        }
    });
    ui.add_space(4.0);
}

fn place(v: &mut View, key: &str, pick: u8) {
    v.settings.skip.retain(|k| k != key);
    if v.target.as_deref() == Some(key) {
        v.target = None;
    }
    if pick == 1 {
        let look = v.look().clone();
        v.settings.own.insert(key.into(), look);
        v.target = Some(key.into());
    } else {
        v.settings.own.remove(key);
    }
    if pick == 2 {
        v.settings.skip.push(key.into());
    }
}

fn gallery(ui: &mut Ui, v: &mut View) {
    group(ui, v, FilterKind::Mine, "My filters", |ui, _| {
        hint(ui, "Saved by you, on this PC.");
    });
    group(
        ui,
        v,
        FilterKind::Builtin,
        "Developer Subham's favourites",
        |ui, _| {
            hint(
                ui,
                "Made by Subham Maity, who builds ScreenLUT. Use them, change them and save your version. The originals stay in the app and can't be exported.",
            );
            if small(ui, "More from Subham").clicked() {
                update::open("https://github.com/Subham-Maity");
            }
            ui.add_space(4.0);
        },
    );
    group(ui, v, FilterKind::Starter, "Starter filters", |ui, _| {
        hint(ui, "Simple looks to begin with.");
    });
    card(ui, |ui| {
        setting(
            ui,
            "Add a filter from a file",
            "A .cube table from a video editor, or a .screenlut filter of a friend.",
            |ui| {
                if button(ui, "Import", Kind::Normal).clicked() {
                    import(v);
                }
            },
        );
    });
}

fn import(v: &mut View) {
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

fn group(
    ui: &mut Ui,
    v: &mut View,
    kind: FilterKind,
    title: &str,
    about: impl FnOnce(&mut Ui, &mut View),
) {
    let mut entries: Vec<_> = (v.library.entries().iter())
        .filter(|e| e.kind == kind)
        .cloned()
        .collect();
    if entries.is_empty() {
        return;
    }
    // Starred ones first
    entries.sort_by_key(|e| !v.is_star(&e.id));
    ui.add_space(4.0);
    card_title(ui, title);
    about(ui, v);
    ui.add_space(4.0);
    let now = v.look().filter.clone();
    let (library, ctx) = (v.library.clone(), ui.ctx().clone());
    let pictures: Vec<_> = (entries.iter())
        .map(|e| v.previews.tile(&ctx, &library, &e.id).cloned())
        .collect();
    let stars: Vec<bool> = entries.iter().map(|e| v.is_star(&e.id)).collect();
    let (picked, starred) = (RefCell::new(None), RefCell::new(None));
    let cells = entries.iter().enumerate().map(|(i, e)| {
        let (picked, starred, pictures, stars, now) = (&picked, &starred, &pictures, &stars, &now);
        Box::new(move |ui: &mut Ui| {
            ui.add_enabled_ui(e.usable, |ui| {
                let (resp, star) = tile(
                    ui,
                    pictures[i].as_ref(),
                    &e.name,
                    &e.about,
                    e.id == *now,
                    Some(stars[i]),
                );
                if star {
                    *starred.borrow_mut() = Some(e.id.clone());
                } else if resp.clicked() {
                    *picked.borrow_mut() = Some(e.id.clone());
                }
            });
        }) as Cell
    });
    grid(ui, 166.0, cells.collect());
    if let Some(id) = starred.into_inner() {
        v.star(&id);
    }
    if let Some(id) = picked.into_inner() {
        v.pick(&id);
    }
}

fn changes(ui: &mut Ui, v: &mut View, part: Part) {
    let before = v.look().tweaks;
    let mut t = before;
    card(ui, |ui| match part {
        Part::Pick | Part::Where => {}
        Part::Wheels => wheels(ui, &mut t.wheels),
        Part::Light => light(ui, &mut t),
        Part::Single => single(ui, &mut t.six),
        Part::Detail => {
            dial(
                ui,
                "Clarity",
                "More depth in fine shapes. Below 0 the picture gets softer, which is kind to faces.",
                &mut t.clarity,
                -100,
            );
            dial(
                ui,
                "Dark corners",
                "Darkens the edges, so the eye stays in the middle.",
                &mut t.vignette,
                -100,
            );
            dial(
                ui,
                "Film grain",
                "Fine moving noise, like on old film.",
                &mut t.grain,
                -100,
            );
        }
    });
    let mut undone = t;
    match part {
        Part::Wheels => undone.wheels = Default::default(),
        Part::Single => undone.six = Default::default(),
        Part::Detail => (undone.clarity, undone.vignette, undone.grain) = (0, 0, 0),
        Part::Light => {
            undone = crate::color::tweak::Tweaks {
                wheels: t.wheels,
                six: t.six,
                clarity: t.clarity,
                vignette: t.vignette,
                grain: t.grain,
                ..Default::default()
            }
        }
        Part::Pick | Part::Where => {}
    }
    if undone != t && button(ui, "Set this page back to 0", Kind::Normal).clicked() {
        t = undone;
    }
    if t != before {
        v.look_mut().tweaks = t;
    }
}

pub fn wheels(ui: &mut Ui, w: &mut crate::color::wheels::Wheels) {
    let cells: Vec<Cell> = vec![
        Box::new(|ui| {
            wheel(
                ui,
                "Shadows",
                "The dark parts. Black itself stays black.",
                &mut w.shadows,
            )
        }),
        Box::new(|ui| wheel(ui, "Midtones", "Skin, rooms, landscapes", &mut w.middle)),
        Box::new(|ui| {
            wheel(
                ui,
                "Highlights",
                "Sky, lamps, bright walls",
                &mut w.highlights,
            )
        }),
        Box::new(|ui| wheel(ui, "Whole picture", "Everything at once", &mut w.all)),
    ];
    grid(ui, 138.0, cells);
}

fn light(ui: &mut Ui, t: &mut crate::color::tweak::Tweaks) {
    let heading = |ui: &mut Ui, text: &str| {
        ui.label(heavy(text, 13.5).color(pal(ui).accent));
    };
    let cells: Vec<Cell> = vec![
        Box::new(|ui| {
            heading(ui, "Light");
            for (name, about, value) in [
                (
                    "Brightness",
                    "Everything lighter or darker",
                    &mut t.brightness,
                ),
                (
                    "Contrast",
                    "Distance between dark and bright",
                    &mut t.contrast,
                ),
                (
                    "Gamma",
                    "Only the middle tones lighter or darker",
                    &mut t.gamma,
                ),
                (
                    "Highlights",
                    "Bring back clouds and bright faces",
                    &mut t.highlights,
                ),
                ("Shadows", "See more or less in dark scenes", &mut t.shadows),
                (
                    "White level",
                    "How bright the brightest point is",
                    &mut t.whites,
                ),
                (
                    "Black level",
                    "Deep black, or a faded film look",
                    &mut t.blacks,
                ),
            ] {
                dial(ui, name, about, value, -100);
            }
        }),
        Box::new(|ui| {
            heading(ui, "Colour");
            for (name, about, value) in [
                ("Saturation", "-100 is black and white", &mut t.saturation),
                ("Warmth", "Blue to orange", &mut t.warmth),
                ("Tint", "Green to pink", &mut t.tint),
                ("Red", "Only the red light", &mut t.red),
                ("Green", "Only the green light", &mut t.green),
                ("Blue", "Only the blue light", &mut t.blue),
            ] {
                dial(ui, name, about, value, -100);
            }
            hint(ui, "Double-click a name to set it back to 0.");
        }),
    ];
    grid(ui, 270.0, cells);
}

fn single(ui: &mut Ui, all: &mut six::Six) {
    let colours = [
        [0.85, 0.25, 0.22],
        [0.88, 0.76, 0.24],
        [0.30, 0.70, 0.32],
        [0.24, 0.74, 0.76],
        [0.28, 0.44, 0.90],
        [0.80, 0.32, 0.76],
    ];
    let same = *all;
    let cells = all.0.iter_mut().enumerate().map(|(i, one)| {
        Box::new(move |ui: &mut Ui| {
            ui.horizontal(|ui| {
                // The dot shows the colour as it is after the change
                let c = same
                    .apply(colours[i])
                    .map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    8.0,
                    egui::Color32::from_rgb(c[0], c[1], c[2]),
                );
                card_title(ui, six::NAMES[i]);
            });
            let next = six::NAMES[(i + 1) % 6].to_lowercase();
            let last = six::NAMES[(i + 5) % 6].to_lowercase();
            dial(
                ui,
                "Shade",
                &format!("From {last} to {next}"),
                &mut one.shade,
                -100,
            );
            dial(ui, "Strength", "Grey to strong", &mut one.strength, -100);
            dial(ui, "Light", "Darker to lighter", &mut one.light, -100);
            ui.add_space(6.0);
        }) as Cell
    });
    grid(ui, 270.0, cells.collect());
}
