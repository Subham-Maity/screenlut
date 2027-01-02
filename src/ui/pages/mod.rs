//! One file per page.

mod app;
mod check;
mod hotkeys;
pub mod setup;

use super::view::View;
use eframe::egui::Ui;
use setup::Tab;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Filter, monitors and auto mode
    Setup,
    Hotkeys,
    Check,
    App,
}

impl Page {
    /// For `--page <name>`, which opens the window on a page.
    pub fn from_name(name: &str) -> Option<(Self, Tab)> {
        let setup = |tab| (Page::Setup, tab);
        let plain = |page| (page, Tab::default());
        Some(match name.to_lowercase().as_str() {
            "setup" | "filters" => setup(Tab::Filter),
            "monitors" => setup(Tab::Monitors),
            "auto" => setup(Tab::Auto),
            "all" => setup(Tab::All),
            "hotkeys" => plain(Page::Hotkeys),
            "check" => plain(Page::Check),
            "app" => plain(Page::App),
            _ => return None,
        })
    }
}

pub fn show(ui: &mut Ui, v: &mut View) {
    match v.page {
        Page::Setup => setup::page(ui, v),
        Page::Hotkeys => hotkeys::page(ui, v),
        Page::Check => check::page(ui, v),
        Page::App => app::page(ui, v),
    }
}

pub const GUIDE: &[(&str, &str)] = &[
    (
        "Profiles",
        "A profile is everything together: the filter, the settings of each monitor and auto mode. Make one per film, one for the evening, and one for work. A click on the left, the tray menu or the hotkey changes to it. The default profile is used when ScreenLUT starts. Whether HDR is on and the volume are never part of a profile.",
    ),
    (
        "Filter, monitor or auto mode?",
        "The filter changes the colours of the picture on your PC. The monitor settings change the screen itself, as its own buttons do. Auto mode only decides which look is used in SDR and which in HDR.",
    ),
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
        "Turn the filter off in online games with anti-cheat. It can also switch off G-SYNC while it is on. Add a game under App settings and the filter pauses by itself.",
    ),
    (
        "Basic look",
        "On a slow PC the basic look changes the colours without any delay. It can do tint, contrast and saturation, and it covers all monitors.",
    ),
];
