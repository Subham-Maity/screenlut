//! One file per page.

pub mod app;
mod check;
mod hotkeys;
pub mod setup;

use super::view::View;
use eframe::egui::Ui;
use setup::Tab;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Filters and monitors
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
            "setup" | "filters" => setup(Tab::Filters),
            "tune" => setup(Tab::Edit),
            "monitors" => setup(Tab::Monitor),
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
        "Filter or monitor?",
        "There are two ways to change the picture, and they have a column each. A filter changes the colours of everything on the screen, and ScreenLUT does the work. Monitor settings are inside the screen itself, the same as with its own buttons. That is why both have a brightness and a contrast. They work at the same time.",
    ),
    (
        "Your own filters",
        "Click a filter, and its settings open next to it. You can change everything on top of a filter of the app: Save as my filter keeps your version, and the original stays. New filter begins with the normal picture. Your own filters keep their settings. Save filter stores them, and every profile with that filter gets them too.",
    ),
    (
        "Profiles",
        "A profile remembers which filter is used on each screen and the settings inside the screens. Make one per film, one for the evening, and one for work. A click on the left, the tray menu or the hotkey changes to it. Monitor default is always there: no filter, and every screen as you set it yourself. Whether HDR is on and the volume are never part of a profile.",
    ),
    (
        "One screen or all of them",
        "With All screens, every change goes everywhere. Click one screen and only that one changes. Use a profile here puts a saved profile on that screen alone.",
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
        "The same filter works in SDR and HDR. Bright highlights keep their brightness. Under Settings you can choose another filter for HDR.",
    ),
    (
        "Your monitor settings",
        "Before ScreenLUT changes anything in a monitor, it saves the old value. Reset everything puts it back. After a crash the app asks whether it should do that.",
    ),
    (
        "Games",
        "Turn the filter off in online games with anti-cheat. It can also switch off G-SYNC while it is on. Add a game under Settings and the filter pauses by itself.",
    ),
    (
        "Quality",
        "Automatic fits most PCs. Light gives the same colours with less work, for laptops without their own graphics card. Basic lets Windows change the colours: nearly no work, but only tint, contrast and saturation, and all screens together.",
    ),
    (
        "A screen stays black",
        "While the screens are off or waking up, ScreenLUT leaves them alone. If one still stays black, press Win+Ctrl+Shift+B. Windows then starts the graphics driver again. Turning the screen off and on at its own button helps too.",
    ),
];
