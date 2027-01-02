//! The icon next to the clock and its menu.

use crate::display::Monitor;
use crate::presets::Library;
use crate::profile::MONITOR_DEFAULT;
use crate::state::{FilterState, Settings};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum Pick {
    Open,
    Toggle,
    Auto,
    Filter(String),
    Profile(String),
    Hdr(String),
    Reset,
    Exit,
}

/// Everything the menu shows. It is only built again when this changes.
#[derive(Clone, PartialEq)]
struct Shown {
    on: bool,
    auto: bool,
    filter: String,
    filters: Vec<(String, String)>,
    profile: Option<String>,
    profiles: Vec<(String, String)>,
    monitors: Vec<(String, String, bool)>,
    tooltip: String,
}

pub struct Tray {
    icon: TrayIcon,
    shown: Option<Shown>,
    items: Vec<(tray_icon::menu::MenuId, Entry)>,
}

#[derive(Clone)]
enum Entry {
    Open,
    Toggle,
    Auto,
    Filter(String),
    Profile(String),
    Hdr(String),
    Reset,
    Exit,
}

impl Tray {
    pub fn new() -> Option<Self> {
        let icon = TrayIconBuilder::new()
            .with_tooltip("ScreenLUT")
            .with_icon(picture(false)?)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        Some(Self {
            icon,
            shown: None,
            items: Vec::new(),
        })
    }

    /// What the user clicked since the last call.
    pub fn picks(&self) -> Vec<Pick> {
        let mut out = Vec::new();
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            let left = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            );
            if left {
                out.push(Pick::Open);
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let entry = self.items.iter().find(|(id, _)| *id == event.id);
            out.extend(entry.map(|(_, entry)| match entry.clone() {
                Entry::Open => Pick::Open,
                Entry::Toggle => Pick::Toggle,
                Entry::Auto => Pick::Auto,
                Entry::Filter(id) => Pick::Filter(id),
                Entry::Profile(id) => Pick::Profile(id),
                Entry::Hdr(key) => Pick::Hdr(key),
                Entry::Reset => Pick::Reset,
                Entry::Exit => Pick::Exit,
            }));
        }
        out
    }

    pub fn refresh(
        &mut self,
        settings: &Settings,
        filter: &FilterState,
        monitors: &[Monitor],
        library: &Library,
        line: &str,
    ) {
        // Favourites, or the first few when there are none
        let filters = library
            .entries()
            .iter()
            .filter(|e| {
                let all = settings.favourites.is_empty();
                e.usable && !e.is_hidden() && (all || settings.favourites.contains(&e.id))
            })
            .take(10)
            .map(|e| (e.id.clone(), e.name.clone()))
            .collect();
        let shown = Shown {
            on: filter.is_wanted(),
            auto: settings.auto.on,
            filter: settings.look_on(monitors.first()).filter.clone(),
            filters,
            profile: settings.profile.clone(),
            profiles: std::iter::once((MONITOR_DEFAULT.into(), "Monitor default".into()))
                .chain(
                    settings
                        .profiles
                        .iter()
                        .map(|p| (p.id.clone(), p.name.clone())),
                )
                .collect(),
            monitors: monitors
                .iter()
                .filter(|m| m.hdr_supported)
                .map(|m| (m.key.clone(), m.name.clone(), m.hdr))
                .collect(),
            tooltip: format!("ScreenLUT\n{line}").chars().take(120).collect(),
        };
        if self.shown.as_ref() == Some(&shown) {
            return;
        }
        let was_on = self.shown.as_ref().map(|s| s.on);
        if was_on != Some(shown.on) {
            let _ = self.icon.set_icon(picture(shown.on));
        }
        let _ = self.icon.set_tooltip(Some(&shown.tooltip));
        self.build(&shown);
        self.shown = Some(shown);
    }

    fn build(&mut self, shown: &Shown) {
        let menu = Menu::new();
        let mut items = Vec::new();
        let line = || PredefinedMenuItem::separator();
        let open = MenuItem::new("Open ScreenLUT", true, None);
        items.push((open.id().clone(), Entry::Open));
        let toggle = CheckMenuItem::new("Filter", true, shown.on, None);
        items.push((toggle.id().clone(), Entry::Toggle));
        let auto = CheckMenuItem::new("Another look for HDR", true, shown.auto, None);
        items.push((auto.id().clone(), Entry::Auto));
        let _ = menu.append_items(&[&open, &line(), &toggle]);

        let filters = Submenu::new("Filters", true);
        for (id, name) in &shown.filters {
            let item = CheckMenuItem::new(name, true, *id == shown.filter, None);
            items.push((item.id().clone(), Entry::Filter(id.clone())));
            let _ = filters.append(&item);
        }
        {
            let profiles = Submenu::new("Profiles", true);
            for (id, name) in &shown.profiles {
                let item = CheckMenuItem::new(name, true, shown.profile.as_ref() == Some(id), None);
                items.push((item.id().clone(), Entry::Profile(id.clone())));
                let _ = profiles.append(&item);
            }
            let _ = menu.append(&profiles);
        }
        let _ = menu.append_items(&[&filters, &auto]);
        if !shown.monitors.is_empty() {
            let _ = menu.append(&line());
        }
        for (key, name, on) in &shown.monitors {
            let item = CheckMenuItem::new(format!("HDR on {name}"), true, *on, None);
            items.push((item.id().clone(), Entry::Hdr(key.clone())));
            let _ = menu.append(&item);
        }
        let reset = MenuItem::new("Reset everything", true, None);
        items.push((reset.id().clone(), Entry::Reset));
        let exit = MenuItem::new("Exit", true, None);
        items.push((exit.id().clone(), Entry::Exit));
        let _ = menu.append_items(&[&line(), &reset, &line(), &exit]);
        self.icon.set_menu(Some(Box::new(menu)));
        self.items = items;
    }
}

/// A small screen: two colours while the filter is on, only an outline while it is off.
fn picture(on: bool) -> Option<Icon> {
    const SIZE: usize = 32;
    let mut pixels = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let screen = (2..30).contains(&x) && (5..23).contains(&y);
            let inner = (4..28).contains(&x) && (7..21).contains(&y);
            let corner = (x == 2 || x == 29) && (y == 5 || y == 22);
            let foot = (14..18).contains(&x) && (23..26).contains(&y)
                || (9..23).contains(&x) && (26..28).contains(&y);
            let right = x * 5 + y > 94;
            let colour = match (screen && !corner, inner, on, right) {
                (true, true, true, true) => [232, 170, 92],
                (true, true, true, false) => [63, 147, 160],
                (true, true, false, _) => continue,
                (true, false, ..) => [232, 238, 239],
                _ if foot => [232, 238, 239],
                _ => continue,
            };
            let at = (y * SIZE + x) * 4;
            pixels[at..at + 3].copy_from_slice(&colour);
            pixels[at + 3] = 255;
        }
    }
    Icon::from_rgba(pixels, SIZE as u32, SIZE as u32).ok()
}
