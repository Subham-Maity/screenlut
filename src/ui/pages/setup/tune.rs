//! Changes on top of the filter.

use crate::color::six;
use crate::color::tweak::Tweaks;
use crate::color::wheels::Wheels;
use crate::ui::parts::*;
use crate::ui::view::View;
use crate::ui::wheel::wheel;
use eframe::egui::{self, vec2, Ui};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Light,
    Colour,
    Wheels,
    Single,
    Detail,
}

const PARTS: [(Part, &str, &str); 5] = [
    (
        Part::Light,
        "Light",
        "How bright and how strong the picture is.",
    ),
    (Part::Colour, "Colour", "How warm and how colourful it is."),
    (
        Part::Wheels,
        "Colour wheels",
        "As in film editing: give dark, middle and bright parts their own colour.",
    ),
    (
        Part::Single,
        "Single colours",
        "Change one colour and leave the others alone, such as the green of leaves.",
    ),
    (Part::Detail, "Effects", "Effects that are not colour."),
];

pub fn tab(ui: &mut Ui, v: &mut View) {
    if v.is_bare() {
        nothing(ui, v);
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (part, title, about) in PARTS {
            if chip(ui, title, v.part == part)
                .on_hover_text(about)
                .clicked()
            {
                v.part = part;
            }
        }
    });
    hint(ui, PARTS[v.part as usize].2);
    ui.add_space(4.0);
    if v.part == Part::Detail && !v.settings.quality_now().has_effects() {
        hint(
            ui,
            "The quality you use leaves out clarity and grain. You can change it under Settings.",
        );
    }
    changes(ui, v);
}

/// Sliders that change nothing would only confuse.
fn nothing(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        let name = v.library.name(&v.look().filter).to_string();
        card_title(ui, "No filter here at the moment");
        hint(ui, "Turn a filter on first. Then you can change it here.");
        ui.add_space(4.0);
        if button(ui, &format!("Turn on {name}"), Kind::Primary).clicked() {
            let id = v.look().filter.clone();
            v.pick(&id);
        }
    });
}

fn changes(ui: &mut Ui, v: &mut View) {
    let part = v.part;
    let before = v.look().tweaks;
    let mut t = before;
    card(ui, |ui| match part {
        Part::Light => light(ui, &mut t),
        Part::Colour => colour(ui, &mut t),
        Part::Wheels => wheels(ui, &mut t.wheels),
        Part::Single => single(ui, &mut t.six),
        Part::Detail => effects(ui, &mut t),
    });
    let undone = without(part, t);
    ui.horizontal_wrapped(|ui| {
        if undone != t && button(ui, "Set this page back to 0", Kind::Normal).clicked() {
            t = undone;
        }
        hint(ui, "Double-click a name to set it back to 0.");
    });
    if t != before {
        v.look_mut().tweaks = t;
    }
}

fn effects(ui: &mut Ui, t: &mut Tweaks) {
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

/// The same changes, but with one part of them at 0.
fn without(part: Part, t: Tweaks) -> Tweaks {
    let zero = Tweaks::default();
    match part {
        Part::Wheels => Tweaks {
            wheels: zero.wheels,
            ..t
        },
        Part::Single => Tweaks { six: zero.six, ..t },
        Part::Detail => Tweaks {
            clarity: 0,
            vignette: 0,
            grain: 0,
            ..t
        },
        Part::Light => Tweaks {
            brightness: 0,
            contrast: 0,
            gamma: 0,
            highlights: 0,
            shadows: 0,
            whites: 0,
            blacks: 0,
            ..t
        },
        Part::Colour => Tweaks {
            saturation: 0,
            warmth: 0,
            tint: 0,
            red: 0,
            green: 0,
            blue: 0,
            ..t
        },
    }
}

pub fn wheels(ui: &mut Ui, w: &mut Wheels) {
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

fn light(ui: &mut Ui, t: &mut Tweaks) {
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
}

fn colour(ui: &mut Ui, t: &mut Tweaks) {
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
