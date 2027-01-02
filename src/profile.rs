//! A profile remembers a whole setup under one name, for example for one film: the filter, the
//! settings inside each monitor, and auto mode.

use crate::display::{Control, Feature, Link, Monitor};
use crate::presets::{user::clean_name, Look};
use crate::state::{Auto, Settings};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The profile that is always there: no filter, and every monitor as its owner set it.
pub const MONITOR_DEFAULT: &str = "monitor-default";

/// The values inside one monitor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub name: String,
    /// Monitors keep other values for HDR, so these only fit the same kind of picture
    pub hdr: bool,
    pub values: BTreeMap<Feature, i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub filter_on: bool,
    pub look: Look,
    /// Monitors with a look of their own
    pub own: BTreeMap<String, Look>,
    /// Monitors without the filter
    pub skip: Vec<String>,
    pub auto: Auto,
    /// Monitors that are not in here stay as they are
    pub monitors: BTreeMap<String, Screen>,
}

/// The volume belongs to the moment and not to a film.
fn belongs(feature: &Feature) -> bool {
    feature.in_monitor() && *feature != Feature::Volume
}

fn values(monitor: &Monitor) -> BTreeMap<Feature, i32> {
    let wanted = |(f, c): (&Feature, &Control)| belongs(f).then_some((*f, c.value));
    monitor.controls.iter().filter_map(wanted).collect()
}

impl Profile {
    /// Everything as it is right now, as a new profile.
    pub fn new(
        name: &str,
        settings: &Settings,
        monitors: &[Monitor],
        on: bool,
    ) -> Result<Self, String> {
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let mut profile = Self {
            id: format!("profile-{:x}", time.as_micros()),
            name: clean_name(name)?,
            ..Default::default()
        };
        profile.save(settings, monitors, on);
        Ok(profile)
    }

    /// Takes over everything as it is right now. What a monitor can't tell at the moment stays.
    pub fn save(&mut self, settings: &Settings, monitors: &[Monitor], on: bool) {
        self.filter_on = on;
        self.look = settings.look.clone();
        self.own = settings.own.clone();
        self.skip = settings.skip.clone();
        self.auto = settings.auto.clone();
        for m in monitors {
            if settings.leave.contains(&m.key) {
                self.monitors.remove(&m.key);
            } else if m.link == Link::Ready && !m.controls.is_empty() {
                let screen = Screen {
                    name: m.name.clone(),
                    hdr: m.hdr,
                    values: values(m),
                };
                self.monitors.insert(m.key.clone(), screen);
            }
        }
    }

    pub fn looks_mut(&mut self) -> impl Iterator<Item = &mut Look> {
        [
            &mut self.look,
            &mut self.auto.sdr.look,
            &mut self.auto.hdr.look,
        ]
        .into_iter()
        .chain(self.own.values_mut())
    }

    /// The look most people will see: auto mode has its own ones.
    pub fn main_look(&self) -> &Look {
        if self.auto.on {
            &self.auto.sdr.look
        } else {
            &self.look
        }
    }

    /// The part of it that is not inside a monitor.
    pub fn load(&self, settings: &mut Settings, monitors: &[Monitor]) {
        settings.profile = Some(self.id.clone());
        settings.look = self.look.clone();
        settings.own = self.own.clone();
        settings.skip = self.skip.clone();
        settings.auto = self.auto.clone();
        settings.profile_on.clear();
        settings.leave = monitors
            .iter()
            .filter(|m| !self.monitors.contains_key(&m.key))
            .map(|m| m.key.clone())
            .collect();
    }

    /// Only what it says about one monitor. The others keep what they have.
    pub fn put_on(&self, settings: &mut Settings, key: &str) {
        settings.skip.retain(|k| k != key);
        if !self.filter_on || self.skip.iter().any(|k| k == key) {
            settings.own.remove(key);
            settings.skip.push(key.into());
        } else {
            settings.own.insert(key.into(), self.look_on(key).clone());
        }
        if self.monitors.contains_key(key) {
            settings.leave.retain(|k| k != key);
        }
        settings.profile_on.insert(key.into(), self.id.clone());
    }

    fn look_on(&self, key: &str) -> &Look {
        self.own.get(key).unwrap_or_else(|| self.main_look())
    }

    /// What one monitor gets. Auto mode has its own brightness and contrast, and they win.
    pub fn values_for(&self, monitor: &Monitor) -> Option<Vec<(Feature, i32)>> {
        let screen = self.monitors.get(&monitor.key)?;
        let mut values = screen.values.clone();
        if screen.hdr != monitor.hdr {
            values.clear();
        }
        if self.auto.on {
            values.extend(self.auto.values(monitor.hdr));
        }
        Some(values.into_iter().collect())
    }

    /// Is something different now? The filter being on or off doesn't count: that is no edit.
    pub fn is_changed(&self, settings: &Settings, monitors: &[Monitor]) -> bool {
        !self.what_changed(settings, monitors).is_empty()
    }

    /// The same question, answered in words.
    pub fn what_changed(&self, settings: &Settings, monitors: &[Monitor]) -> Vec<&'static str> {
        let filter = !self.look.is_same_choice(&settings.look)
            || !self.has_same_own(settings)
            || self.skip != settings.skip
            || !self.auto.is_same_choice(&settings.auto);
        let inside = monitors.iter().any(|m| self.differs_on(settings, m));
        [(filter, "the filter"), (inside, "the monitor settings")]
            .into_iter()
            .filter_map(|(yes, what)| yes.then_some(what))
            .collect()
    }

    fn has_same_own(&self, settings: &Settings) -> bool {
        let same =
            |(a, b): ((&String, &Look), (&String, &Look))| a.0 == b.0 && a.1.is_same_choice(b.1);
        self.own.len() == settings.own.len() && self.own.iter().zip(&settings.own).all(same)
    }

    fn differs_on(&self, settings: &Settings, m: &Monitor) -> bool {
        let left_alone = settings.leave.contains(&m.key);
        let Some(screen) = self.monitors.get(&m.key) else {
            return !left_alone && m.link == Link::Ready;
        };
        if left_alone {
            return true;
        }
        let wanted = self.values_for(m).unwrap_or_default();
        screen.hdr == m.hdr
            && m.link == Link::Ready
            && wanted.iter().any(|(f, value)| {
                let now = m.controls.get(f);
                now.is_some_and(|c| !c.locked && c.value != *value)
            })
    }
}

impl Settings {
    pub fn current_profile(&self) -> Option<&Profile> {
        let id = self.profile.as_ref()?;
        self.profiles.iter().find(|p| p.id == *id)
    }

    pub fn profile_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|p| p.id == id)
    }

    /// The profile that only this monitor uses, as long as its look is still the same.
    pub fn profile_on(&self, key: &str) -> Option<&Profile> {
        let id = self.profile_on.get(key)?;
        let profile = self.profiles.iter().find(|p| p.id == *id)?;
        let same = match self.own.get(key) {
            Some(look) => look.is_same_choice(profile.look_on(key)),
            None => self.skip.iter().any(|k| k == key),
        };
        same.then_some(profile)
    }

    /// Nothing of the user is in the way of the monitors' own picture.
    pub fn is_plain(&self, monitors: &[Monitor], on: bool) -> bool {
        // After a reset the monitors need a moment to take their old values back
        let at_rest = self.profile.as_deref() == Some(MONITOR_DEFAULT);
        !on && !self.auto.on && (at_rest || !monitors.iter().any(|m| m.changed))
    }

    /// Everything except the monitors, which put their own values back.
    pub fn make_plain(&mut self) {
        self.profile = Some(MONITOR_DEFAULT.into());
        self.own.clear();
        self.skip.clear();
        self.leave.clear();
        self.profile_on.clear();
        self.auto.on = false;
    }

    /// What is set up right now, to bring it back after a reset.
    pub fn now_as_profile(&self, monitors: &[Monitor], on: bool) -> Profile {
        let mut now = Profile {
            id: self.profile.clone().unwrap_or_default(),
            name: "Your last setup".into(),
            ..Default::default()
        };
        now.save(self, monitors, on);
        now
    }

    /// The one after the current one, for the hotkey.
    pub fn next_profile(&self) -> Option<&Profile> {
        let now = (self.profiles.iter()).position(|p| Some(&p.id) == self.profile.as_ref());
        self.profiles
            .get(now.map_or(0, |i| (i + 1) % self.profiles.len()))
    }

    pub fn delete_profile(&mut self, id: &str) {
        self.profiles.retain(|p| p.id != id);
        self.profile_on.retain(|_, p| p != id);
        for place in [&mut self.profile, &mut self.start_profile] {
            if place.as_deref() == Some(id) {
                *place = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(key: &str, brightness: i32) -> Monitor {
        let control = |value| Control {
            value,
            max: 100,
            locked: false,
        };
        Monitor {
            key: key.into(),
            link: Link::Ready,
            controls: [
                (Feature::Brightness, control(brightness)),
                (Feature::Volume, control(30)),
            ]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_profile_remembers_all_three_parts() {
        let monitors = [monitor("a", 40), monitor("b", 70)];
        let mut settings = Settings::default();
        settings.look.filter = "warm-evening".into();
        settings.auto.hdr.look.strength = 33;
        settings.leave = vec!["b".into()];
        let film = Profile::new(" Film night ", &settings, &monitors, true).unwrap();
        assert_eq!(film.name, "Film night");
        assert!(!film.is_changed(&settings, &monitors));
        assert_eq!(
            film.values_for(&monitors[0]).unwrap(),
            [(Feature::Brightness, 40)]
        );
        assert!(film.values_for(&monitors[1]).is_none());

        let mut other = Settings::default();
        film.load(&mut other, &monitors);
        assert_eq!(other.look.filter, "warm-evening");
        assert_eq!(other.auto.hdr.look.strength, 33);
        assert_eq!(other.leave, ["b"]);
        assert!(!film.is_changed(&other, &[monitor("a", 40), monitor("b", 5)]));
        assert!(film.is_changed(&other, &[monitor("a", 41), monitor("b", 70)]));
    }

    #[test]
    fn saving_keeps_a_monitor_that_is_not_connected() {
        let mut settings = Settings::default();
        let both = [monitor("a", 40), monitor("b", 70)];
        let mut film = Profile::new("x", &settings, &both, true).unwrap();
        film.save(&settings, &both[..1], true);
        assert!(film.monitors.contains_key("b"));
        settings.leave = vec!["a".into()];
        film.save(&settings, &both, true);
        assert!(!film.monitors.contains_key("a"));
    }

    #[test]
    fn auto_mode_and_hdr_are_respected() {
        let mut settings = Settings::default();
        settings.auto.on = true;
        settings.auto.hdr.brightness = Some(90);
        let mut m = monitor("a", 40);
        let film = Profile::new("x", &settings, std::slice::from_ref(&m), true).unwrap();
        assert_eq!(film.values_for(&m).unwrap(), [(Feature::Brightness, 40)]);
        m.hdr = true;
        assert_eq!(film.values_for(&m).unwrap(), [(Feature::Brightness, 90)]);
    }

    #[test]
    fn a_profile_can_be_used_on_one_monitor_only() {
        let monitors = [monitor("a", 40), monitor("b", 70)];
        let mut settings = Settings::default();
        settings.look.filter = "warm-evening".into();
        let film = Profile::new("Film", &settings, &monitors, true).unwrap();
        let mut now = Settings {
            skip: vec!["b".into()],
            profiles: vec![film.clone()],
            ..Default::default()
        };
        film.put_on(&mut now, "b");
        assert_eq!(now.own["b"].filter, "warm-evening");
        assert!(now.skip.is_empty() && now.look == Look::default());
        assert_eq!(now.profile_on("b").unwrap().name, "Film");
        assert!(now.profile_on("a").is_none());
        // Changed by hand, so it is not that profile any more
        now.own.get_mut("b").unwrap().strength = 3;
        assert!(now.profile_on("b").is_none());

        let off = Profile {
            filter_on: false,
            ..film
        };
        off.put_on(&mut now, "b");
        assert!(now.own.is_empty() && now.skip == ["b"]);
    }

    #[test]
    fn a_reset_can_be_undone() {
        let monitors = [monitor("a", 40)];
        let mut s = Settings::default();
        assert!(s.is_plain(&monitors, false) && !s.is_plain(&monitors, true));
        s.look.filter = "warm-evening".into();
        s.skip.push("a".into());
        s.auto.on = true;
        let before = s.clone();
        let last = s.now_as_profile(&monitors, true);
        s.make_plain();
        assert!(s.is_plain(&monitors, false) && s.skip.is_empty());
        last.load(&mut s, &monitors);
        assert!(s.skip == before.skip && s.auto == before.auto && last.filter_on);
    }

    #[test]
    fn the_hotkey_goes_round() {
        let mut s = Settings::default();
        assert!(s.next_profile().is_none());
        for id in ["1", "2"] {
            s.profiles.push(Profile {
                id: id.into(),
                ..Default::default()
            });
        }
        assert_eq!(s.next_profile().unwrap().id, "1");
        s.profile = Some("2".into());
        s.start_profile = Some("2".into());
        assert_eq!(s.next_profile().unwrap().id, "1");
        s.delete_profile("2");
        assert_eq!((s.profile, s.start_profile), (None, None));
    }
}
