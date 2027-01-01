//! One file per page.

mod app;
mod auto;
mod check;
mod filters;
mod home;
mod hotkeys;
mod monitors;

use super::view::View;
use eframe::egui::Ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Filters,
    Monitors,
    Auto,
    Hotkeys,
    Check,
    App,
}

impl Page {
    /// For `--page <name>`, which opens the window on a page.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.to_lowercase().as_str() {
            "home" => Page::Home,
            "filters" => Page::Filters,
            "monitors" => Page::Monitors,
            "auto" => Page::Auto,
            "hotkeys" => Page::Hotkeys,
            "check" => Page::Check,
            "app" => Page::App,
            _ => return None,
        })
    }
}

pub fn show(ui: &mut Ui, v: &mut View) {
    match v.page {
        Page::Home => home::page(ui, v),
        Page::Filters => filters::page(ui, v),
        Page::Monitors => monitors::page(ui, v),
        Page::Auto => auto::page(ui, v),
        Page::Hotkeys => hotkeys::page(ui, v),
        Page::Check => check::page(ui, v),
        Page::App => app::page(ui, v),
    }
}

pub const GUIDE: &[(&str, &str)] = &[
    (
        "The filter",
        "ScreenLUT looks at the picture of each monitor, changes its colours on the graphics card and shows the result on top. Your mouse and keyboard go straight through it. It works with every player and with the browser.",
    ),
    (
        "What it can't do",
        "Protected video, such as Netflix or Prime Video, is hidden from every program. The filter notices that and steps aside, so you see the normal picture. Screenshots and recordings don't show the filter. The Start menu and some notifications can appear without it.",
    ),
    (
        "HDR",
        "The same filter works in SDR and HDR. Bright highlights keep their brightness. Auto mode can use a different filter for each.",
    ),
    (
        "Your monitor settings",
        "Before ScreenLUT changes anything in a monitor, it saves the old value. Reset everything puts it back. After a crash the app asks whether it should do that.",
    ),
    (
        "Games",
        "Turn the filter off in online games with anti-cheat. It can also switch off G-SYNC while it is on. Add a game under Auto mode and the filter pauses by itself.",
    ),
    (
        "Basic look",
        "On a slow PC the basic look changes the colours without any delay. It can do tint, contrast and saturation, and it covers all monitors.",
    ),
];
