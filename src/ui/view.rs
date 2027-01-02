//! What the window remembers, and its line to `core`.

use super::pages::setup::{Part, Tab};
use super::pages::Page;
use super::parts::{button, Kind};
use super::previews::Previews;
use super::update::Update;
use crate::display::Link;
use crate::ipc;
use crate::presets::{user::clean_name, Library, Look};
use crate::profile::Profile;
use crate::state::{Action, FilterState, FromUi, Settings, Snapshot};
use eframe::egui;

pub struct View {
    pub page: Page,
    pub tab: Tab,
    /// The open part of the filter tab
    pub part: Part,
    /// The monitor whose own look is being changed, instead of the shared one
    pub target: Option<String>,
    /// Where the preview changes from before to after, 0 to 1
    pub divider: f32,
    /// There is room for the preview next to the settings
    pub side_preview: bool,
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
    /// The same for a profile
    pub naming_profile: Option<(Option<String>, String)>,
    pub recording: Option<Action>,
    pub new_program: String,
}

impl View {
    pub fn new((page, tab): (Page, Tab), demo: bool) -> Self {
        let mut view = Self {
            page,
            tab,
            part: Part::default(),
            target: None,
            divider: 0.5,
            side_preview: true,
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
            naming_profile: None,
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
        self.naming_profile = None;
        if self.recording.take().is_some() {
            self.send(FromUi::PauseHotkeys(false));
        }
        // A profile needs the values of the monitors, whichever tab is open
        if page == Page::Setup {
            self.send(FromUi::ReadControls { again: false });
        }
    }

    pub fn open_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.confirm = None;
        self.naming = None;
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
        let own = (self.target.as_ref()).and_then(|key| self.settings.own.get(key));
        own.unwrap_or_else(|| self.settings.look_for(self.hdr()))
    }

    pub fn look_mut(&mut self) -> &mut Look {
        let hdr = self.hdr();
        match &self.target {
            Some(key) if self.settings.own.contains_key(key) => {
                self.settings.own.get_mut(key).expect("just looked")
            }
            _ => self.settings.look_for_mut(hdr),
        }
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

    /// `core` does the work, because it talks to the monitors.
    pub fn use_profile(&mut self, id: &str) {
        self.flush();
        self.target = None;
        self.naming_profile = None;
        self.confirm = None;
        if self.demo {
            let profile = self.settings.profiles.iter().find(|p| p.id == id).cloned();
            if let Some(profile) = profile {
                profile.load(&mut self.settings, &self.snap.monitors);
            }
        }
        self.send(FromUi::Profile(id.into()));
    }

    pub fn save_profile(&mut self, id: &str) {
        let (now, on) = (self.settings.clone(), self.snap.filter.is_wanted());
        if let Some(profile) = self.settings.profile_mut(id) {
            profile.save(&now, &self.snap.monitors, on);
            self.say = Some(self.saved());
        }
    }

    pub fn new_profile(&mut self, name: &str) -> Result<(), String> {
        let on = self.snap.filter.is_wanted();
        let profile = Profile::new(name, &self.settings, &self.snap.monitors, on)?;
        self.settings.profile = Some(profile.id.clone());
        self.settings.profiles.push(profile);
        self.say = Some(self.saved());
        Ok(())
    }

    pub fn rename_profile(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = clean_name(name)?;
        if let Some(profile) = self.settings.profile_mut(id) {
            profile.name = name;
        }
        Ok(())
    }

    /// Says so when a monitor could not be part of it.
    fn saved(&self) -> String {
        let silent: Vec<&str> = (self.snap.monitors.iter())
            .filter(|m| m.link != Link::Ready && !self.settings.leave.contains(&m.key))
            .map(|m| m.name.as_str())
            .collect();
        if silent.is_empty() {
            "Saved: filter, monitors and auto mode.".into()
        } else {
            format!(
                "Saved, but without the settings inside {}. It hasn't answered yet.",
                silent.join(" and ")
            )
        }
    }

    pub fn presets_changed(&mut self) {
        self.library = Library::load();
        self.previews.refresh();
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

    /// Asks a question that `confirmed` then shows.
    pub fn ask(&mut self, key: &str) {
        self.confirm = Some(key.into());
    }

    pub fn is_asking(&self, key: &str) -> bool {
        self.confirm.as_deref() == Some(key)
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
