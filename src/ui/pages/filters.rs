//! All filters, the changes to the chosen one, and the user's own presets.

use crate::presets::{user, Kind as FilterKind, Look};
use crate::ui::dialogs;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{self, vec2, TextEdit, Ui};
use std::cell::RefCell;

pub fn page(ui: &mut Ui, v: &mut View) {
    title_row(
        ui,
        "Filters",
        "Pick a look. It changes the picture at once.",
        |ui| {
            if button(ui, "Import", Kind::Normal)
                .on_hover_text("A .screenlut preset or a .cube table")
                .clicked()
            {
                if let Some(path) = dialogs::open() {
                    match user::import(&path) {
                        Ok(id) => {
                            v.presets_changed();
                            v.pick(&id);
                            v.say = Some(format!("{} is imported.", v.library.name(&id)));
                        }
                        Err(problem) => v.say = Some(problem),
                    }
                }
            }
        },
    );
    if v.settings.auto.on {
        let text = if v.hdr() {
            "Auto mode is on. This changes the filter for HDR."
        } else {
            "Auto mode is on. This changes the filter for SDR."
        };
        hint(ui, text);
        ui.add_space(4.0);
    }
    chosen(ui, v);
    for (kind, title) in [
        (FilterKind::Mine, "My presets"),
        (FilterKind::Builtin, "Built-in"),
        (FilterKind::Starter, "Starter"),
    ] {
        group(ui, v, kind, title);
    }
}

fn group(ui: &mut Ui, v: &mut View, kind: FilterKind, title: &str) {
    let entries: Vec<_> = v
        .library
        .entries()
        .iter()
        .filter(|e| e.kind == kind)
        .cloned()
        .collect();
    if entries.is_empty() {
        return;
    }
    ui.add_space(4.0);
    card_title(ui, title);
    ui.add_space(4.0);
    let (library, now) = (v.library.clone(), v.look().filter.clone());
    let ctx = ui.ctx().clone();
    let pictures: Vec<_> = entries
        .iter()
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
    grid(ui, 200.0, cells.collect());
    if let Some(id) = starred.into_inner() {
        v.star(&id);
    }
    if let Some(id) = picked.into_inner() {
        v.pick(&id);
    }
}

fn chosen(ui: &mut Ui, v: &mut View) {
    let Some(entry) = v.library.find(&v.look().filter).cloned() else {
        return;
    };
    let mut look = v.look().clone();
    let before = look.clone();
    let picture = v.previews.large(ui.ctx(), &v.library, &look).cloned();
    card(ui, |ui| {
        ui.horizontal(|ui| {
            card_title(ui, &entry.name);
            hint(ui, entry.about.clone());
        });
        ui.add_space(4.0);
        let Look {
            strength, tweaks, ..
        } = &mut look;
        let t = tweaks;
        let cells: Vec<Cell> = vec![
            Box::new(|ui| {
                if let Some(picture) = &picture {
                    let width = ui.available_width();
                    let image = egui::Image::from_texture(picture).corner_radius(10.0);
                    ui.add(image.fit_to_exact_size(vec2(width, width * 9.0 / 16.0)));
                    hint(ui, "Left without the filter, right with it");
                }
                sliders(ui, "", [("Strength", strength, 0)]);
            }),
            Box::new(|ui| {
                sliders(
                    ui,
                    "Light",
                    [
                        ("Brightness", &mut t.brightness, -100),
                        ("Contrast", &mut t.contrast, -100),
                        ("Gamma", &mut t.gamma, -100),
                        ("Highlights", &mut t.highlights, -100),
                        ("Shadows", &mut t.shadows, -100),
                        ("White level", &mut t.whites, -100),
                        ("Black level", &mut t.blacks, -100),
                    ],
                );
            }),
            Box::new(|ui| {
                sliders(
                    ui,
                    "Colour",
                    [
                        ("Saturation", &mut t.saturation, -100),
                        ("Warmth", &mut t.warmth, -100),
                        ("Tint", &mut t.tint, -100),
                        ("Red", &mut t.red, -100),
                        ("Green", &mut t.green, -100),
                        ("Blue", &mut t.blue, -100),
                    ],
                );
            }),
            Box::new(|ui| {
                sliders(
                    ui,
                    "Detail",
                    [
                        ("Clarity", &mut t.clarity, -100),
                        ("Dark corners", &mut t.vignette, -100),
                        ("Film grain", &mut t.grain, -100),
                    ],
                );
                hint(ui, "Double-click a name to set it back to 0.");
            }),
        ];
        grid(ui, 320.0, cells);
        line(ui);
        ui.horizontal_wrapped(|ui| {
            actions(ui, v, &entry.id, entry.kind, &entry.name, &before);
        });
    });
    // Saving or deleting a preset has already changed the look by itself
    if look != before && *v.look() == before {
        *v.look_mut() = look;
    }
}

fn sliders<const N: usize>(ui: &mut Ui, title: &str, rows: [(&str, &mut i32, i32); N]) {
    if !title.is_empty() {
        ui.label(heavy(title, 13.5).color(pal(ui).accent));
    }
    ui.spacing_mut().slider_width = (ui.available_width() - 170.0).clamp(90.0, 300.0);
    egui::Grid::new(("tweaks", title))
        .num_columns(2)
        .min_col_width(86.0)
        .spacing([10.0, 1.0])
        .show(ui, |ui| {
            for (name, value, low) in rows {
                let label = ui.add(egui::Label::new(name).sense(egui::Sense::click()));
                if label.double_clicked() && low < 0 {
                    *value = 0;
                }
                slider(ui, value, low..=100, if low < 0 { "" } else { "%" });
                ui.end_row();
            }
        });
}

fn actions(ui: &mut Ui, v: &mut View, id: &str, kind: FilterKind, name: &str, look: &Look) {
    if let Some((rename, mut text)) = v.naming.clone() {
        let field = ui.add(
            TextEdit::singleline(&mut text)
                .hint_text("Name of the preset")
                .desired_width(240.0),
        );
        if text.is_empty() {
            field.request_focus();
        }
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        v.naming = Some((rename.clone(), text.clone()));
        if button(ui, "Save", Kind::Primary).clicked() || enter {
            let result = match &rename {
                Some(id) => user::rename(id, &text).map(|()| id.clone()),
                None => {
                    user::Preset::new(&text, &v.library.flattened(look)).and_then(|p| user::add(&p))
                }
            };
            match result {
                Ok(new) => {
                    v.naming = None;
                    v.presets_changed();
                    v.pick(&new);
                    v.say = Some("Saved.".into());
                }
                Err(problem) => v.say = Some(problem),
            }
        }
        if button(ui, "Cancel", Kind::Normal).clicked() {
            v.naming = None;
        }
        return;
    }
    if button(ui, "Save as my preset", Kind::Primary).clicked() {
        v.naming = Some((None, String::new()));
    }
    if look.tweaks != Default::default() && button(ui, "Undo my changes", Kind::Normal).clicked() {
        v.look_mut().tweaks = Default::default();
    }
    // Only the user's own presets can be changed or leave the app
    if kind != FilterKind::Mine {
        return;
    }
    if button(ui, "Rename", Kind::Normal).clicked() {
        v.naming = Some((Some(id.into()), name.into()));
    }
    if button(ui, "Export", Kind::Normal).clicked() {
        if let Some(path) = dialogs::save(name) {
            v.say = Some(match user::export(id, &path) {
                Ok(()) => "The preset is exported.".into(),
                Err(problem) => problem,
            });
        }
    }
    if v.confirmed(ui, "delete", "Delete", "Delete this preset") {
        match user::delete(id) {
            Ok(()) => {
                *v.look_mut() = Look::default();
                v.settings.favourites.retain(|f| f != id);
                v.presets_changed();
            }
            Err(problem) => v.say = Some(problem),
        }
    }
}
