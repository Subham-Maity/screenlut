//! The main page: one profile with its three tabs, and a fourth that shows all three at once.

mod auto;
mod bar;
mod filter;
mod monitors;
mod overview;
mod preview;

use super::Page;
use crate::ui::parts::*;
use crate::ui::view::View;
use eframe::egui::{RichText, Ui};

pub use filter::Part;
pub use preview::panel as preview_panel;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Filter,
    Monitors,
    Auto,
    All,
}

const TABS: [(Tab, UiIcon, &str, &str); 4] = [
    (
        Tab::Filter,
        UiIcon::Film,
        "Filter",
        "Colours of the picture",
    ),
    (
        Tab::Monitors,
        UiIcon::Monitor,
        "Monitors",
        "Settings inside the screen",
    ),
    (Tab::Auto, UiIcon::Wand, "Auto mode", "Another look for HDR"),
    (
        Tab::All,
        UiIcon::Columns,
        "All in one",
        "The three side by side",
    ),
];

/// Stays at the top while the rest scrolls.
pub fn header(ui: &mut Ui, v: &mut View) {
    bar::show(ui, v);
    let now = v.tab;
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.columns(TABS.len(), |cols| {
            for (ui, (id, icon, title, about)) in cols.iter_mut().zip(TABS) {
                if tab(ui, icon, title, about, id == now).clicked() {
                    picked = Some(id);
                }
            }
        });
    });
    if let Some(tab) = picked {
        v.open_tab(tab);
    }
    ui.add_space(6.0);
}

pub fn page(ui: &mut Ui, v: &mut View) {
    if !v.settings.welcomed {
        welcome(ui, v);
    }
    match v.tab {
        Tab::Filter => filter::tab(ui, v),
        Tab::Monitors => monitors::tab(ui, v),
        Tab::Auto => auto::tab(ui, v),
        Tab::All => overview::tab(ui, v),
    }
}

fn welcome(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "Welcome");
        let t = crate::ui::theme::pal(ui);
        for text in [
            "1. Filter: pick a look. It covers everything on your screen, in any video player.",
            "2. Monitors: set brightness, contrast and more inside each screen.",
            "3. Auto mode: only if you use HDR. It changes the look when HDR goes on or off.",
            "Then save all three as a profile, for example for one film, and come back to it with one click.",
        ] {
            ui.label(RichText::new(text).color(t.text));
        }
        ui.add_space(4.0);
        for text in [
            "Protected video, such as Netflix, can't be filtered. The filter steps aside there.",
            "Turn the filter off in online games with anti-cheat. An overlay can look suspicious to them.",
            "Screenshots and recordings show the normal picture, without the filter.",
        ] {
            hint(ui, text);
        }
        let panic = v.settings.hotkeys.panic.clone();
        ui.label(heavy(format!("{panic} puts everything back at any time."), 13.5).color(t.text));
        ui.add_space(4.0);
        if button(ui, "Start with a filter", Kind::Primary).clicked() {
            v.settings.welcomed = true;
            v.open(Page::Setup);
            v.open_tab(Tab::Filter);
        }
    });
}
