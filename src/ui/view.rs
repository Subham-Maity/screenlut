//! What the window remembers, and its line to `core`.

use super::own::Step;
use super::pages::setup::{Part, Tab};
use super::pages::Page;
use super::parts::{button, Kind};
use super::previews::Previews;
use super::update::Update;
use crate::display::{Link, Monitor};
use crate::ipc::{self, Phase, Quality};
use crate::presets::{user::clean_name, Library, Look};
use crate::profile::{Profile, MONITOR_DEFAULT};
use crate::state::{Action, FilterState, FromUi, Settings, Snapshot};
use eframe::egui;

/// A name that is being typed, and for what. Without an ID it is for something new.
#[derive(Debug, Default)]
pub struct Naming {
    pub id: Option<String>,
    /// The filter it was asked for. With another one on the screen the question is over.
    pub about: String,
    pub text: String,
}

pub struct View {
    pub page: Page,
    /// The column a narrow window shows
    pub tab: Tab,
    /// The part of the filter settings that is open at the start
    pub part: Part,
    /// The screen that is being changed. `None` means all of them.
    pub target: Option<String>,
    /// Where the preview changes from before to after, 0 to 1
    pub divider: f32,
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
    /// The name field for a filter
    pub naming: Option<Naming>,
    /// The same for a filter that begins with the normal picture
    pub new_filter: Option<String>,
    /// The same for a profile
    pub naming_profile: Option<Naming>,
    /// Waits until the user has decided about unsaved changes
    pub step: Option<Step>,
    /// The hotkey that is being pressed right now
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
            new_filter: None,
            naming_profile: None,
            step: None,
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
        let gone = |key: &String| !self.snap.monitors.iter().any(|m| m.key == *key);
        if self.target.as_ref().is_some_and(gone) {
            self.target = None;
        }
        // One screen that kept a look of its own from before
        if let [only] = &self.snap.monitors[..] {
            self.target = (self.settings.own.contains_key(&only.key)).then(|| only.key.clone());
        }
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

    /// The basic quality changes all screens together, whatever is chosen.
    pub fn is_basic(&self) -> bool {
        self.settings.quality_now() == Quality::Basic
    }

    pub fn has_many(&self) -> bool {
        self.snap.monitors.len() > 1
    }

    pub fn screen(&self) -> Option<&Monitor> {
        let key = self.target.as_ref()?;
        self.snap.monitors.iter().find(|m| m.key == *key)
    }

    /// The screen whose look is changed, if it can have one of its own.
    fn own_target(&self) -> Option<&String> {
        self.target.as_ref().filter(|_| !self.is_basic())
    }

    /// HDR on the chosen screen, or the main one, decides which look is shown and changed.
    pub fn hdr(&self) -> bool {
        let screen = self.screen().or(self.snap.monitors.first());
        screen.is_some_and(|m| m.hdr)
    }

    pub fn look(&self) -> &Look {
        let own = (self.own_target()).and_then(|key| self.settings.own.get(key));
        own.unwrap_or_else(|| self.settings.look_for(self.hdr()))
    }

    /// A change for one screen gives it a look of its own.
    pub fn look_mut(&mut self) -> &mut Look {
        let (hdr, now) = (self.hdr(), self.look().clone());
        match self.own_target().cloned() {
            Some(key) => self.settings.own.entry(key).or_insert(now),
            None => self.settings.look_for_mut(hdr),
        }
    }

    /// Is the filter away on the chosen screen, or on all of them?
    pub fn is_bare(&self) -> bool {
        let skipped = |key: &String| self.settings.skip.contains(key);
        !self.snap.filter.is_wanted() || self.own_target().is_some_and(skipped)
    }

    /// What one screen shows right now, in a few words.
    pub fn state_of(&self, m: &Monitor) -> String {
        let skipped = self.settings.skip.contains(&m.key);
        if !self.snap.filter.is_wanted() || (skipped && !self.is_basic()) {
            return "No filter".into();
        }
        if let FilterState::On(stats) = &self.snap.filter {
            let phase = stats.iter().find(|s| s.display == m.display);
            match phase.map(|s| s.phase) {
                Some(Phase::Protected) => return "Protected video, filter hidden".into(),
                Some(Phase::Failed) => return "Can't be filtered".into(),
                _ => {}
            }
        }
        let look = match self.is_basic() {
            true => self.settings.look_for(false),
            false => self.settings.look_on(Some(m)),
        };
        let name = self.library.name(&look.filter);
        match self.settings.profile_on(&m.key) {
            Some(profile) => format!("{}: {name}", profile.name),
            None => format!("{name}, {}%", look.strength),
        }
    }

    /// Picks a filter and turns it on, because that is what everybody expects from a click.
    pub fn pick(&mut self, id: &str) {
        let Some(entry) = self.library.find(id).filter(|e| e.usable) else {
            return;
        };
        let new = entry.look();
        let same = self.look().filter == id;
        let look = if same { self.look().clone() } else { new };
        let on = self.snap.filter.is_wanted();
        if let Some(key) = self.own_target().cloned() {
            if !on {
                // Only this screen was asked for
                let all = self.snap.monitors.iter().map(|m| m.key.clone());
                self.settings.skip = all.collect();
            }
            self.settings.skip.retain(|k| *k != key);
            self.settings.own.insert(key, look);
        } else {
            self.same_everywhere();
            *self.look_mut() = look;
        }
        if !on {
            self.turn(true);
        }
    }

    /// Every screen gets the shared look.
    pub fn same_everywhere(&mut self) {
        self.settings.own.clear();
        self.settings.skip.clear();
        self.settings.profile_on.clear();
    }

    /// The normal picture, on the chosen screen or on all of them.
    pub fn bare(&mut self) {
        let Some(key) = self.own_target().cloned() else {
            return self.turn(false);
        };
        let settings = &mut self.settings;
        settings.own.remove(&key);
        settings.profile_on.remove(&key);
        if !settings.skip.contains(&key) {
            settings.skip.push(key);
        }
        if (self.snap.monitors.iter()).all(|m| self.settings.skip.contains(&m.key)) {
            self.settings.skip.clear();
            self.turn(false);
        }
    }

    /// No filter, and every screen as its owner set it.
    pub fn is_plain(&self) -> bool {
        let on = self.snap.filter.is_wanted();
        self.settings.is_plain(&self.snap.monitors, on)
    }

    /// `core` does the work, because it talks to the monitors.
    pub fn use_profile(&mut self, id: &str, on: Option<String>) {
        self.flush();
        if on.is_none() {
            self.target = None;
        }
        self.naming_profile = None;
        self.confirm = None;
        if self.demo {
            let profile = self.settings.profiles.iter().find(|p| p.id == id).cloned();
            match (profile, &on) {
                (Some(profile), Some(key)) => profile.put_on(&mut self.settings, key),
                (Some(profile), None) => profile.load(&mut self.settings, &self.snap.monitors),
                _ => {}
            }
        }
        self.send(FromUi::Profile { id: id.into(), on });
    }

    pub fn reset(&mut self) {
        self.use_profile(MONITOR_DEFAULT, None);
        if self.demo {
            self.settings.make_plain();
            self.snap.filter = FilterState::Off;
        }
    }

    pub fn save_profile(&mut self, id: &str) {
        if !self.save_filters() {
            return;
        }
        let (now, on) = (self.settings.clone(), self.snap.filter.is_wanted());
        if let Some(profile) = self.settings.profile_mut(id) {
            profile.save(&now, &self.snap.monitors, on);
            self.say = Some(self.saved());
        }
    }

    /// Asks for the name of a new profile, with the filter's name as a suggestion.
    pub fn name_new_profile(&mut self) {
        let text = match self.is_bare() {
            true => String::new(),
            false => self.library.name(&self.look().filter).to_string(),
        };
        self.naming_profile = Some(Naming {
            text,
            ..Default::default()
        });
    }

    pub fn new_profile(&mut self, name: &str) -> bool {
        if !self.save_filters() {
            return false;
        }
        let on = self.snap.filter.is_wanted();
        let profile = match Profile::new(name, &self.settings, &self.snap.monitors, on) {
            Ok(profile) => profile,
            Err(problem) => {
                self.say = Some(problem);
                return false;
            }
        };
        self.settings.profile = Some(profile.id.clone());
        self.settings.profiles.push(profile);
        self.say = Some(self.saved());
        true
    }

    pub fn rename_profile(&mut self, id: &str, name: &str) -> bool {
        match clean_name(name) {
            Ok(name) => {
                if let Some(profile) = self.settings.profile_mut(id) {
                    profile.name = name;
                }
                true
            }
            Err(problem) => {
                self.say = Some(problem);
                false
            }
        }
    }

    /// Says so when a monitor could not be part of it.
    fn saved(&self) -> String {
        let silent: Vec<&str> = (self.snap.monitors.iter())
            .filter(|m| m.link != Link::Ready && !self.settings.leave.contains(&m.key))
            .map(|m| m.name.as_str())
            .collect();
        if silent.is_empty() {
            "Saved: the filter and the monitor settings.".into()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::demo;

    fn two_screens() -> View {
        let mut v = View::new((Page::Setup, Tab::default()), true);
        v.take(demo::snapshot());
        v
    }

    #[test]
    fn a_change_for_one_screen_leaves_the_other_alone() {
        let mut v = two_screens();
        let shared = v.settings.look.clone();
        v.target = Some("two".into());
        v.pick("warm-evening");
        v.look_mut().strength = 12;
        assert_eq!(v.settings.look, shared);
        assert_eq!(v.settings.own["two"].strength, 12);
        assert!(!v.settings.own.contains_key("one"));
        v.bare();
        assert!(v.is_bare() && v.snap.filter.is_wanted());
        assert_eq!(v.settings.skip, ["two"]);
        // All screens really means all of them
        v.target = None;
        v.pick("cool-night");
        assert!(v.settings.own.is_empty() && v.settings.skip.is_empty());
    }

    #[test]
    fn a_filter_for_one_screen_does_not_turn_the_other_one_on() {
        let mut v = two_screens();
        v.reset();
        assert!(v.is_plain() && v.is_bare());
        v.target = Some("two".into());
        v.pick("warm-evening");
        assert_eq!(v.settings.skip, ["one"]);
        assert!(!v.is_plain() && !v.is_bare());
    }

    #[test]
    fn the_basic_quality_has_one_look_for_all() {
        let mut v = two_screens();
        v.settings.quality = Quality::Basic;
        v.target = Some("two".into());
        v.pick("warm-evening");
        assert!(v.settings.own.is_empty());
        assert_eq!(v.settings.look.filter, "warm-evening");
    }

    #[test]
    fn a_screen_that_is_gone_is_not_changed() {
        let mut v = two_screens();
        v.target = Some("two".into());
        let mut snapshot = demo::snapshot();
        snapshot.monitors.truncate(1);
        v.take(snapshot);
        assert!(v.target.is_none());
    }
}
