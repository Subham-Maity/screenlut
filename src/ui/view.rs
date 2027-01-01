//! What the window remembers, and its line to `core`.

use super::pages::Page;
use super::parts::{button, Kind};
use super::previews::Previews;
use super::update::Update;
use crate::ipc;
use crate::presets::{Library, Look};
use crate::state::{Action, FilterState, FromUi, Settings, Snapshot};
use eframe::egui;

pub struct View {
    pub page: Page,
    /// The last word of `core`
    pub snap: Snapshot,
    /// What the pages change. `flush` sends it when it differs.
    pub settings: Settings,
    sent: Settings,
    seq: u64,
    /// Made-up values, so nothing about this PC may be shown
    pub demo: bool,
    pub library: Library,
    pub previews: Previews,
    pub update: Update,
    /// A message for the corner of the window
    pub say: Option<String>,
    pub guide: bool,
    /// The button that waits for a second click
    confirm: Option<String>,
    /// The name field for saving or renaming, and for which preset
    pub naming: Option<(Option<String>, String)>,
    /// The hotkey that is being pressed right now
    pub recording: Option<Action>,
    pub new_program: String,
}

impl View {
    pub fn new(page: Page, demo: bool) -> Self {
        let mut view = Self {
            page,
            snap: Snapshot::default(),
            settings: Settings::default(),
            sent: Settings::default(),
            seq: 0,
            demo,
            library: Library::load(),
            previews: Previews::default(),
            update: Update::default(),
            say: None,
            guide: false,
            confirm: None,
            naming: None,
            recording: None,
            new_program: String::new(),
        };
        view.open(page);
        view
    }

    pub fn open(&mut self, page: Page) {
        self.page = page;
        self.confirm = None;
        self.naming = None;
        if self.recording.take().is_some() {
            self.send(FromUi::PauseHotkeys(false));
        }
        if matches!(page, Page::Monitors | Page::Auto) {
            self.send(FromUi::ReadControls { again: false });
        }
    }

    pub fn send(&self, message: FromUi) {
        if !self.demo {
            let _ = ipc::send(&mut std::io::stdout().lock(), &message);
        }
    }

    /// News from `core`. Its settings only count when it already knows all changes made here.
    pub fn take(&mut self, snapshot: Snapshot) {
        if snapshot.seq >= self.seq {
            self.seq = snapshot.seq;
            self.settings = snapshot.settings.clone();
            self.sent = snapshot.settings.clone();
        }
        self.snap = snapshot;
    }

    pub fn flush(&mut self) {
        if self.settings != self.sent {
            self.seq += 1;
            self.sent = self.settings.clone();
            self.send(FromUi::Settings {
                seq: self.seq,
                settings: Box::new(self.settings.clone()),
            });
        }
    }

    pub fn turn(&mut self, on: bool) {
        self.flush();
        self.send(FromUi::Filter(on));
        if self.demo || on {
            self.snap.filter = if on {
                FilterState::Starting
            } else {
                FilterState::Off
            };
        }
    }

    /// HDR on the main monitor decides which look is shown and changed.
    pub fn hdr(&self) -> bool {
        self.snap.monitors.first().is_some_and(|m| m.hdr)
    }

    pub fn look(&self) -> &Look {
        self.settings.look_for(self.hdr())
    }

    pub fn look_mut(&mut self) -> &mut Look {
        let hdr = self.hdr();
        self.settings.look_for_mut(hdr)
    }

    /// Picks a filter and turns it on, because that is what everybody expects from a click.
    pub fn pick(&mut self, id: &str) {
        let Some(entry) = self.library.find(id).filter(|e| e.usable) else {
            return;
        };
        let strength = entry.strength;
        if self.look().filter != id {
            *self.look_mut() = Look {
                filter: id.into(),
                strength,
                ..Default::default()
            };
        }
        if !self.snap.filter.is_wanted() {
            self.turn(true);
        }
    }

    pub fn presets_changed(&mut self) {
        self.library = Library::load();
        self.previews = Previews::default();
        self.flush();
        self.send(FromUi::PresetsChanged);
    }

    pub fn star(&mut self, id: &str) {
        let list = &mut self.settings.favourites;
        match list.iter().position(|f| f == id) {
            Some(at) => {
                list.remove(at);
            }
            None => list.push(id.into()),
        }
    }

    pub fn is_star(&self, id: &str) -> bool {
        self.settings.favourites.iter().any(|f| f == id)
    }

    /// Two clicks for things that can't be undone. True on the second one.
    pub fn confirmed(&mut self, ui: &mut egui::Ui, key: &str, text: &str, sure: &str) -> bool {
        if self.confirm.as_deref() != Some(key) {
            if button(ui, text, Kind::Normal).clicked() {
                self.confirm = Some(key.into());
            }
            return false;
        }
        let yes = button(ui, sure, Kind::Danger).clicked();
        if yes || button(ui, "Cancel", Kind::Normal).clicked() {
            self.confirm = None;
        }
        yes
    }
}
