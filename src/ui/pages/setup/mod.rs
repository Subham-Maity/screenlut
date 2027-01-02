//! The main page. Everything is next to each other, as in photo editors: the filters to pick from,
//! the settings of the picked filter, and the settings inside the monitor. Only a narrow window
//! shows one of them at a time.

pub mod auto;
mod bar;
mod edit;
mod filters;
mod monitors;
mod preview;
mod screens;
mod tune;

use super::Page;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{pos2, CornerRadius, Margin, Rect, RichText, ScrollArea, Ui, UiBuilder};

pub use tune::Part;

/// The three columns. A narrow window has them as tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Filters,
    Edit,
    Monitor,
}

const COLUMNS: [(Tab, UiIcon, &str, &str); 3] = [
    (
        Tab::Filters,
        UiIcon::Film,
        "Filters",
        "Click one to put it on the screen.",
    ),
    (
        Tab::Edit,
        UiIcon::Sliders,
        "Filter settings",
        "The colours of the filter you clicked.",
    ),
    (
        Tab::Monitor,
        UiIcon::Monitor,
        "Monitor settings",
        "Inside the screen itself, like its own buttons.",
    ),
];

const GAP: f32 = 10.0;
/// Below this, three columns have no room next to each other
const ALL_THREE: f32 = 800.0;
const WIDEST: f32 = 470.0;

pub fn page(ui: &mut Ui, v: &mut View) {
    if !v.settings.welcomed {
        welcome(ui, v);
    }
    bar::show(ui, v);
    screens::show(ui, v);
    let room = ui.available_rect_before_wrap();
    if room.width() >= ALL_THREE {
        // More room is best used for more pictures
        let side = ((room.width() - 2.0 * GAP) * 0.335).min(WIDEST);
        let first = room.width() - 2.0 * (side + GAP);
        let mut left = room.left();
        for (column, width) in COLUMNS.iter().zip([first, side, side]) {
            let place =
                Rect::from_min_max(pos2(left, room.top()), pos2(left + width, room.bottom()));
            show(ui, v, column, place);
            left += width + GAP;
        }
        return;
    }
    ui.spacing_mut().item_spacing.x = 4.0;
    ui.columns(COLUMNS.len(), |cols| {
        for (ui, (id, icon, title, about)) in cols.iter_mut().zip(COLUMNS) {
            if tab(ui, icon, title, about, id == v.tab).clicked() {
                v.open_tab(id);
            }
        }
    });
    ui.add_space(6.0);
    let place = ui.available_rect_before_wrap();
    show(ui, v, &COLUMNS[v.tab as usize], place);
}

fn show(ui: &mut Ui, v: &mut View, column: &(Tab, UiIcon, &str, &str), place: Rect) {
    let (id, icon, title, about) = *column;
    let t = pal(ui);
    ui.scope_builder(UiBuilder::new().max_rect(place).id_salt(title), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let frame = app_card_frame(ui).inner_margin(Margin {
            left: 14,
            right: 6,
            top: 12,
            bottom: 1,
        });
        frame.corner_radius(CornerRadius::same(12)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                draw_icon_inline(ui, 15.0, t.accent, icon);
                card_title(ui, title);
            });
            hint(ui, about);
            ui.add_space(4.0);
            if id == Tab::Edit {
                edit::head(ui, v);
            }
            // A newly picked filter starts at the top again
            let salt = match id {
                Tab::Edit => v.look().filter.clone(),
                _ => String::new(),
            };
            ScrollArea::vertical()
                .id_salt((title, salt))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Room for the scroll bar
                    ui.set_width(ui.available_width() - 10.0);
                    match id {
                        Tab::Filters => filters::column(ui, v),
                        Tab::Edit => edit::column(ui, v),
                        Tab::Monitor => monitors::column(ui, v),
                    }
                    ui.add_space(16.0);
                });
        });
    });
}

fn welcome(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "Welcome");
        let t = pal(ui);
        for text in [
            "Filters: click one, and it is on the screen at once.",
            "Filter settings: change its colours. Save keeps them in that filter.",
            "Monitor settings: what your screen can do by itself, such as its brightness.",
            "New profile, on the left, keeps all of it together. One click brings it back.",
        ] {
            ui.label(RichText::new(text).color(t.text));
        }
        let panic = &v.settings.hotkeys.panic;
        hint(ui, format!("{panic} puts everything back at any time. Turn the filter off in online games with anti-cheat."));
        ui.add_space(4.0);
        if button(ui, "Got it", Kind::Primary).clicked() {
            v.settings.welcomed = true;
            v.open(Page::Setup);
        }
    });
}
