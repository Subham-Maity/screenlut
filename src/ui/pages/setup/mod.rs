//! The main page, in the order people work: which screen, then the filter, the fine-tuning, the
//! settings inside the screen, and HDR. At the top is the profile that holds all of it.

mod auto;
mod bar;
mod gallery;
mod monitors;
mod overview;
mod preview;
mod screens;
mod tune;

use super::Page;
use crate::ui::parts::*;
use crate::ui::view::View;
use eframe::egui::{RichText, Ui};

pub use gallery::Show;
pub use preview::panel as preview_panel;
pub use tune::Part;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Filter,
    Tune,
    Screen,
    Hdr,
    All,
}

impl Tab {
    /// Both change the colours, so the preview is next to them.
    pub fn has_preview(self) -> bool {
        matches!(self, Tab::Filter | Tab::Tune)
    }
}

const TABS: [(Tab, UiIcon, &str, &str); 5] = [
    (
        Tab::Filter,
        UiIcon::Film,
        "1. Filter",
        "Pick a look. It covers the whole screen, in every player and browser.",
    ),
    (
        Tab::Tune,
        UiIcon::Sliders,
        "2. Fine-tune",
        "Your own touch on top of the filter. You can leave this out.",
    ),
    (
        Tab::Screen,
        UiIcon::Monitor,
        "3. Screen",
        "Brightness, contrast and more inside the screen itself, as with its own buttons.",
    ),
    (
        Tab::Hdr,
        UiIcon::Wand,
        "4. HDR",
        "Only if you use HDR: another look while HDR is on.",
    ),
    (
        Tab::All,
        UiIcon::Columns,
        "All in one",
        "The most used settings of all four steps next to each other.",
    ),
];

/// Stays at the top while the rest scrolls.
pub fn header(ui: &mut Ui, v: &mut View) {
    bar::show(ui, v);
    screens::show(ui, v);
    let now = v.tab;
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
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
    ui.add_space(2.0);
    if v.side_preview {
        hint(ui, TABS[v.tab as usize].3);
    }
    ui.add_space(4.0);
}

pub fn page(ui: &mut Ui, v: &mut View) {
    if !v.settings.welcomed {
        welcome(ui, v);
    }
    if v.tab.has_preview() && !v.side_preview {
        card(ui, |ui| preview::short(ui, v));
    }
    match v.tab {
        Tab::Filter => gallery::tab(ui, v),
        Tab::Tune => tune::tab(ui, v),
        Tab::Screen => monitors::tab(ui, v),
        Tab::Hdr => auto::tab(ui, v),
        Tab::All => overview::tab(ui, v),
    }
}

fn welcome(ui: &mut Ui, v: &mut View) {
    card(ui, |ui| {
        card_title(ui, "Welcome");
        let t = crate::ui::theme::pal(ui);
        for text in [
            "1. Choose a screen at the top, or all of them.",
            "2. Click a filter below. It is on at once.",
            "3. Save it all as a profile, for example for one film. One click brings it back.",
        ] {
            ui.label(RichText::new(text).color(t.text));
        }
        ui.add_space(4.0);
        hint(
            ui,
            "Protected video, such as Netflix, can't be filtered. Turn the filter off in online games with anti-cheat. Screenshots show the normal picture.",
        );
        let panic = &v.settings.hotkeys.panic;
        hint(ui, format!("{panic} puts everything back at any time."));
        ui.add_space(4.0);
        if button(ui, "Got it", Kind::Primary).clicked() {
            v.settings.welcomed = true;
            v.open(Page::Setup);
        }
    });
}
