//! Settings, and what `core` and the window tell each other.

use crate::display::{Feature, Monitor};
use crate::files;
use crate::ipc::{Anchor, Method, Phase, Quality, Setup, Stats};
use crate::presets::{Library, Look};
use crate::profile::Profile;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// What auto mode uses for one kind of picture.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    pub look: Look,
    /// Set inside the monitor when the mode changes. `None` leaves it alone.
    pub brightness: Option<i32>,
    pub contrast: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Auto {
    pub on: bool,
    pub sdr: Mode,
    pub hdr: Mode,
}

impl Auto {
    /// The same, apart from settings that belong to an own filter.
    pub fn is_same_choice(&self, other: &Auto) -> bool {
        let same = |a: &Mode, b: &Mode| {
            a.look.is_same_choice(&b.look)
                && (a.brightness, a.contrast) == (b.brightness, b.contrast)
        };
        self.on == other.on && same(&self.sdr, &other.sdr) && same(&self.hdr, &other.hdr)
    }

    /// What it sets inside a monitor for this kind of picture.
    pub fn values(&self, hdr: bool) -> impl Iterator<Item = (Feature, i32)> {
        let mode = if hdr { &self.hdr } else { &self.sdr };
        [
            (Feature::Brightness, mode.brightness),
            (Feature::Contrast, mode.contrast),
        ]
        .into_iter()
        .filter_map(|(f, value)| Some((f, value?)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Filter,
    Next,
    Panic,
    Profile,
}

impl Action {
    pub const ALL: [Action; 4] = [Action::Filter, Action::Next, Action::Panic, Action::Profile];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub filter: String,
    pub next: String,
    pub panic: String,
    pub profile: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            filter: "Ctrl+Alt+F".into(),
            next: "Ctrl+Alt+N".into(),
            panic: "Ctrl+Alt+Shift+Backspace".into(),
            profile: "Ctrl+Alt+P".into(),
        }
    }
}

impl Hotkeys {
    pub fn get(&self, action: Action) -> &str {
        match action {
            Action::Filter => &self.filter,
            Action::Next => &self.next,
            Action::Panic => &self.panic,
            Action::Profile => &self.profile,
        }
    }

    pub fn get_mut(&mut self, action: Action) -> &mut String {
        match action {
            Action::Filter => &mut self.filter,
            Action::Next => &mut self.next,
            Action::Panic => &mut self.panic,
            Action::Profile => &mut self.profile,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub start_with_windows: bool,
    /// Turn the filter on again when the app starts, if it was on
    pub resume: bool,
    pub was_on: bool,
    pub welcomed: bool,
    pub look: Look,
    /// How looks are saved, see `upgrade`
    pub looks: u32,
    /// Monitors with a look of their own, which also wins over auto mode
    pub own: BTreeMap<String, Look>,
    pub favourites: Vec<String>,
    /// Only read, from before there were qualities
    #[serde(skip_serializing)]
    pub(crate) basic: bool,
    pub quality: Quality,
    /// The automatic quality has found out that only the basic one works here
    pub weak: bool,
    /// Keys of monitors without the filter
    pub skip: Vec<String>,
    pub auto: Auto,
    /// Keys of monitors whose own settings the profile and auto mode leave alone
    pub leave: Vec<String>,
    pub profiles: Vec<Profile>,
    /// The profile in use
    pub profile: Option<String>,
    /// Monitors that were given a profile for themselves
    pub profile_on: BTreeMap<String, String>,
    /// The setup from before the last reset
    pub last: Option<Box<Profile>>,
    /// The profile that the app starts with
    pub start_profile: Option<String>,
    pub hdr_off_at_shutdown: bool,
    pub anchor: Anchor,
    pub method: Method,
    pub hotkeys: Hotkeys,
    /// Ask GitHub for a new version once a day. Off until the user wants it.
    pub look_for_updates: bool,
    /// The day of the last question, counted from 1970
    pub looked_on_day: u64,
    /// Programs that turn the filter off while they are in front, such as `game.exe`
    pub pause_for: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: true,
            start_with_windows: false,
            resume: false,
            was_on: false,
            welcomed: false,
            look: Look::default(),
            looks: 0,
            own: BTreeMap::new(),
            favourites: Vec::new(),
            basic: false,
            quality: Quality::default(),
            weak: false,
            skip: Vec::new(),
            auto: Auto::default(),
            leave: Vec::new(),
            profiles: Vec::new(),
            profile: None,
            profile_on: BTreeMap::new(),
            last: None,
            start_profile: None,
            hdr_off_at_shutdown: false,
            anchor: Anchor::default(),
            method: Method::default(),
            hotkeys: Hotkeys::default(),
            look_for_updates: false,
            looked_on_day: 0,
            pause_for: Vec::new(),
        }
    }
}

fn path() -> PathBuf {
    files::home().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        files::load::<Settings>(&path())
            .unwrap_or_default()
            .limited()
    }

    pub fn save(&self) -> std::io::Result<()> {
        files::save(&path(), self)
    }

    fn limited(mut self) -> Self {
        if std::mem::take(&mut self.basic) {
            self.quality = Quality::Basic;
        }
        for look in self.looks_mut() {
            *look = std::mem::take(look).limited();
        }
        self
    }

    /// Every look, in use or saved.
    pub fn looks_mut(&mut self) -> impl Iterator<Item = &mut Look> {
        let saved = self.profiles.iter_mut().chain(self.last.as_deref_mut());
        [&mut self.look]
            .into_iter()
            .chain([&mut self.auto.sdr.look, &mut self.auto.hdr.look])
            .chain(self.own.values_mut())
            .chain(saved.flat_map(Profile::looks_mut))
    }

    /// A saved filter has the same settings wherever it is used.
    pub fn sync(&mut self, saved: &Look) {
        for look in self.looks_mut().filter(|l| l.filter == saved.filter) {
            *look = saved.clone();
        }
    }

    /// The look that is used for this kind of picture.
    pub fn look_for(&self, hdr: bool) -> &Look {
        match (self.auto.on, hdr) {
            (false, _) => &self.look,
            (true, false) => &self.auto.sdr.look,
            (true, true) => &self.auto.hdr.look,
        }
    }

    pub fn look_for_mut(&mut self, hdr: bool) -> &mut Look {
        match (self.auto.on, hdr) {
            (false, _) => &mut self.look,
            (true, false) => &mut self.auto.sdr.look,
            (true, true) => &mut self.auto.hdr.look,
        }
    }

    /// The look of one monitor, with its own one first.
    pub fn look_on(&self, monitor: Option<&Monitor>) -> &Look {
        monitor
            .and_then(|m| self.own.get(&m.key))
            .unwrap_or_else(|| self.look_for(monitor.is_some_and(|m| m.hdr)))
    }

    pub fn look_on_mut(&mut self, monitor: Option<&Monitor>) -> &mut Look {
        match monitor {
            Some(m) if self.own.contains_key(&m.key) => {
                self.own.get_mut(&m.key).expect("just looked")
            }
            _ => self.look_for_mut(monitor.is_some_and(|m| m.hdr)),
        }
    }

    /// The quality that is really used.
    pub fn quality_now(&self) -> Quality {
        match self.quality {
            Quality::Automatic if self.weak => Quality::Basic,
            quality => quality,
        }
    }

    /// What the filter process needs of all this.
    pub fn setup(&self, monitors: &[Monitor], split: bool) -> Setup {
        Setup {
            sdr: self.look_for(false).clone(),
            hdr: self.look_for(true).clone(),
            skip: monitors
                .iter()
                .filter(|m| self.skip.contains(&m.key))
                .map(|m| m.display.clone())
                .collect(),
            own: monitors
                .iter()
                .filter_map(|m| Some((m.display.clone(), self.own.get(&m.key)?.clone())))
                .collect(),
            anchor: self.anchor,
            method: self.method,
            split,
            quality: self.quality_now(),
            nowhere: !monitors.is_empty() && monitors.iter().all(|m| self.skip.contains(&m.key)),
        }
    }
}

/// Why the filter turned itself off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Trouble {
    Slow,
    DriverReset,
    /// It stopped answering
    Stuck,
    Other(String),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub enum FilterState {
    #[default]
    Off,
    Starting,
    On(Vec<Stats>),
    /// A program from the user's list is in front
    Paused(String),
    /// The screens are off, or have just come back
    Asleep,
    Stopped(Trouble),
}

impl FilterState {
    /// Is the filter wanted right now, even if something is in the way for a moment?
    pub fn is_wanted(&self) -> bool {
        matches!(
            self,
            FilterState::Starting
                | FilterState::On(_)
                | FilterState::Paused(_)
                | FilterState::Asleep
        )
    }
}

/// Everything the window shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The last settings of the window that `core` has taken over
    pub seq: u64,
    pub settings: Settings,
    pub filter: FilterState,
    pub split: bool,
    pub monitors: Vec<Monitor>,
    /// Hotkeys that another program already uses
    pub taken: Vec<Action>,
    /// Monitor settings were not put back last time
    pub left_over: bool,
    /// A short message with a number, so that the same text can appear twice
    pub message: (u64, String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ToUi {
    Snapshot(Box<Snapshot>),
    /// Come to the front, on a certain page if one is given
    Show(Option<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FromUi {
    Settings {
        seq: u64,
        settings: Box<Settings>,
    },
    Filter(bool),
    Split(bool),
    Set {
        monitor: String,
        feature: Feature,
        value: i32,
    },
    /// Use one of the saved profiles, everywhere or on one monitor
    Profile {
        id: String,
        on: Option<String>,
    },
    /// One monitor, or everything and the filter too
    Restore(Option<String>),
    /// The old values of one monitor, while its filter stays
    OldValues(String),
    /// Undo the last reset
    BringBack,
    Accept(String),
    TryAgain(String),
    ReadControls {
        again: bool,
    },
    LeftOver {
        restore: bool,
    },
    /// While a new hotkey is pressed, the old ones must not do anything
    PauseHotkeys(bool),
    /// Presets were added, changed or deleted
    PresetsChanged,
    /// End, and let this checked file take the place of the program
    Install(PathBuf),
    Exit,
}

/// What is going on, in one sentence. Also used by the window.
pub fn headline(s: &Snapshot, library: &Library) -> String {
    let main = s.monitors.first();
    let hdr = main.is_some_and(|m| m.hdr);
    let look = s.settings.look_on(main);
    match &s.filter {
        FilterState::Off if hdr => "HDR is on, filter off".into(),
        FilterState::Off => "Filter off".into(),
        FilterState::Starting => "Filter is starting".into(),
        FilterState::On(stats) if stats.iter().any(|m| m.phase == Phase::Protected) => {
            "Protected video, filter hidden".into()
        }
        FilterState::On(_) => format!(
            "{} at {}% strength",
            library.name(&look.filter),
            look.strength
        ),
        FilterState::Paused(program) => format!("Paused for {program}"),
        FilterState::Asleep => "Waiting for the screens".into(),
        FilterState::Stopped(_) => "Filter stopped".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_odd_settings_still_load() {
        let s: Settings =
            serde_json::from_str(r#"{"dark":false,"look":{"strength":900},"gone":1}"#).unwrap();
        let s = s.limited();
        assert!(!s.dark);
        assert_eq!(s.look.strength, 100);
        assert_eq!(s.hotkeys, Hotkeys::default());
    }

    #[test]
    fn settings_of_the_first_version_stay() {
        let text = r#"{"dark":true,"start_with_windows":true,"resume":false,"was_on":true,
            "welcomed":true,"look":{"filter":"warm-evening","strength":85,
            "tweaks":{"contrast":12}},"favourites":["soft-fade"],"basic":true,"skip":["screen"],
            "auto":{"on":true,"sdr":{"look":{"filter":"cool-night","strength":40,"tweaks":{}},
            "brightness":60,"contrast":null},"hdr":{"look":{"filter":"fresh-day","strength":50,
            "tweaks":{}},"brightness":null,"contrast":null}},"hdr_off_at_shutdown":true,
            "anchor":"Film","method":"Automatic","hotkeys":{"filter":"Ctrl+Alt+F",
            "next":"Ctrl+Alt+M","panic":"Ctrl+Alt+Shift+Backspace"},"pause_for":["game.exe"]}"#;
        let s = serde_json::from_str::<Settings>(text).unwrap().limited();
        assert_eq!(
            (s.look.filter.as_str(), s.look.strength),
            ("warm-evening", 85)
        );
        assert_eq!(s.look.tweaks.contrast, 12);
        assert_eq!(s.skip.len() + s.favourites.len() + s.pause_for.len(), 3);
        assert!(s.auto.on && s.auto.sdr.look.filter == "cool-night");
        assert_eq!(s.hotkeys.next, "Ctrl+Alt+M");
        assert_eq!(s.hotkeys.profile, Hotkeys::default().profile);
        assert!(s.profiles.is_empty() && s.start_profile.is_none());
        assert_eq!(s.quality, Quality::Basic);
        // The next version only finds the new field
        assert!(!serde_json::to_string(&s).unwrap().contains("basic\""));
    }

    #[test]
    fn a_monitor_can_have_its_own_look() {
        let mut s = Settings::default();
        let monitor = Monitor {
            key: "k".into(),
            display: "d".into(),
            ..Default::default()
        };
        s.own.insert(
            "k".into(),
            Look {
                strength: 5,
                ..Default::default()
            },
        );
        assert_eq!(s.look_on(Some(&monitor)).strength, 5);
        assert_eq!(s.look_on(None).strength, 70);
        assert_eq!(s.setup(&[monitor], false).look("d", true).strength, 5);
        assert_eq!(s.setup(&[], false).look("d", true).strength, 70);
    }

    #[test]
    fn a_weak_pc_gets_the_basic_quality_until_the_user_decides() {
        let mut s = Settings {
            weak: true,
            ..Default::default()
        };
        assert_eq!(s.setup(&[], false).quality, Quality::Basic);
        s.quality = Quality::Full;
        assert_eq!(s.setup(&[], false).quality, Quality::Full);
        let monitor = Monitor {
            key: "k".into(),
            ..Default::default()
        };
        assert!(!s.setup(&[], false).nowhere);
        s.skip.push("k".into());
        assert!(s.setup(&[monitor], false).nowhere);
    }

    #[test]
    fn auto_mode_picks_its_own_looks() {
        let mut s = Settings::default();
        s.auto.hdr.look.filter = "x".into();
        assert_ne!(s.setup(&[], false).hdr.filter, "x");
        s.auto.on = true;
        assert_eq!(s.setup(&[], false).hdr.filter, "x");
    }
}
