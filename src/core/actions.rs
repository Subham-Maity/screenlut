//! What the app does when something happened.

use super::app::{teller, App};
use super::{foreground, hotkeys, startup, LEAVE};
use crate::display::{Feature, Monitor};
use crate::ipc::Quality;
use crate::presets::Look;
use crate::profile::{Profile, MONITOR_DEFAULT};
use crate::state::Settings;
use std::collections::BTreeMap;

impl App {
    pub(super) fn set(&mut self, key: &str, feature: Feature, value: i32) {
        let is_on = |m: &&Monitor| m.key == key && m.hdr;
        let hdr = self.manager.monitors().iter().find(is_on).is_some();
        if feature == Feature::Hdr && hdr != (value != 0) {
            self.before_hdr();
        }
        self.manager.set(key, feature, value);
    }

    pub(super) fn restore(&mut self, key: Option<&str>) {
        if self.manager.restores_hdr(key) {
            self.before_hdr();
        }
        self.manager.restore(key);
    }

    pub(super) fn turn(&mut self, on: bool) {
        if on && self.watchdog.is_running() {
            // Starting it again would show the normal colours for a moment
            self.update_filter();
        } else if on {
            self.start_filter();
        } else {
            self.watchdog.stop();
        }
        self.settings.was_on = on;
        self.save_soon();
    }

    pub(super) fn start_filter(&mut self) {
        if self.rest.asleep {
            return self.watchdog.sleep();
        }
        let setup = self.settings.setup(self.manager.monitors(), self.split);
        self.displays = self.display_names();
        self.watchdog
            .start(&self.job, setup, teller(self.window, &self.send));
        self.front_changed_quietly();
    }

    /// A listed program can already be in front when the filter is turned on.
    pub(super) fn front_changed_quietly(&mut self) {
        let program = foreground::program().unwrap_or_default();
        if self
            .settings
            .pause_for
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&program))
        {
            self.watchdog.pause(program);
        }
    }

    pub(super) fn split(&mut self, on: bool) {
        self.split = on;
        self.update_filter();
    }

    pub(super) fn update_filter(&mut self) {
        let setup = self.settings.setup(self.manager.monitors(), self.split);
        if self.watchdog.update(setup) {
            self.start_filter();
        }
    }

    pub(super) fn pick(&mut self, id: &str) {
        let Some(entry) = self.library.find(id) else {
            return;
        };
        let look = Look {
            filter: entry.id.clone(),
            strength: entry.strength,
            tweaks: Default::default(),
        };
        let main = self.manager.monitors().first();
        *self.settings.look_on_mut(main) = look;
        if let Some(m) = main {
            self.settings.skip.retain(|k| *k != m.key);
        }
        self.update_filter();
        self.save_soon();
    }

    /// Everything a profile holds: the filter, auto mode and the values inside the monitors.
    pub(super) fn use_profile(&mut self, id: &str) {
        if id == MONITOR_DEFAULT {
            return self.reset_everything();
        }
        let Some(profile) = self.settings.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        self.load(&profile);
    }

    fn load(&mut self, profile: &Profile) {
        let monitors = self.manager.monitors().to_vec();
        profile.load(&mut self.settings, &monitors);
        self.turn(profile.filter_on);
        let other_mode = monitors
            .iter()
            .filter(|m| !self.give_values(profile, m))
            .last();
        self.say(match other_mode {
            Some(m) => left_out(&profile.name, m),
            None => format!("{} is in use.", profile.name),
        });
        self.save_soon();
    }

    /// False when the saved values belong to the other kind of picture, SDR or HDR.
    fn give_values(&mut self, profile: &Profile, monitor: &Monitor) -> bool {
        let Some(values) = profile.values_for(monitor) else {
            return true;
        };
        self.manager.apply(&monitor.key, values);
        profile.monitors[&monitor.key].hdr == monitor.hdr
    }

    /// A profile on one monitor only. The others stay as they are.
    pub(super) fn use_profile_on(&mut self, id: &str, key: &str) {
        let monitors = self.manager.monitors().to_vec();
        let Some(monitor) = monitors.iter().find(|m| m.key == key) else {
            return;
        };
        if monitors.len() == 1 {
            return self.use_profile(id);
        }
        if id == MONITOR_DEFAULT {
            return self.reset_one(key);
        }
        let Some(profile) = self.settings.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        if !self.watchdog.state.is_wanted() {
            // Only this one was asked for
            self.settings.skip = monitors.iter().map(|m| m.key.clone()).collect();
        }
        profile.put_on(&mut self.settings, key);
        self.turn(true);
        let (name, screen) = (&profile.name, &monitor.name);
        let text = if !self.give_values(&profile, monitor) {
            left_out(name, monitor)
        } else if profile.monitors.contains_key(key) || profile.monitors.is_empty() {
            format!("{name} is in use on {screen}.")
        } else {
            format!("{name} is in use on {screen}. Its monitor settings belong to another screen, so only the filter was used.")
        };
        self.say(text);
        self.save_soon();
    }

    /// Takes over new settings and does only what they change.
    pub(super) fn change(&mut self, new: Settings) {
        let old = std::mem::replace(&mut self.settings, new);
        // The window doesn't know about this one
        self.settings.was_on = old.was_on;
        self.settings.last = old.last;
        if old.quality != self.settings.quality {
            self.settings.weak = false;
        }
        if old.hotkeys != self.settings.hotkeys {
            self.taken = hotkeys::register(self.window, &self.settings.hotkeys);
        }
        if old.start_with_windows != self.settings.start_with_windows
            && !startup::set(self.settings.start_with_windows)
        {
            self.say("Windows didn't accept the change for starting with Windows.".into());
        }
        if old.pause_for != self.settings.pause_for {
            self.watch_front();
        }
        if old.auto != self.settings.auto {
            let mut same_looks = self.settings.auto.clone();
            same_looks.sdr.look = old.auto.sdr.look.clone();
            same_looks.hdr.look = old.auto.hdr.look.clone();
            if same_looks != old.auto {
                self.apply_auto_values(None);
            }
        }
        self.update_filter();
        self.save_soon();
    }

    /// The panic hotkey and "Reset everything". The filter goes first and never waits for a monitor.
    pub(super) fn reset_everything(&mut self) {
        let on = self.watchdog.state.is_wanted();
        self.turn(false);
        let monitors = self.manager.monitors();
        if !self.settings.is_plain(monitors, on) {
            self.settings.last = Some(Box::new(self.settings.now_as_profile(monitors, on)));
        }
        self.settings.make_plain();
        self.pending = None;
        self.restore(None);
        self.say("Everything is back to normal: no filter, and your own monitor settings.".into());
        self.save_soon();
    }

    /// The same for one monitor.
    pub(super) fn reset_one(&mut self, key: &str) {
        if self.manager.monitors().len() < 2 {
            return self.reset_everything();
        }
        let settings = &mut self.settings;
        settings.own.remove(key);
        settings.profile_on.remove(key);
        if !settings.skip.iter().any(|k| k == key) {
            settings.skip.push(key.into());
        }
        self.restore(Some(key));
        self.update_filter();
        let name = self.name_of(key);
        self.say(format!(
            "{name} is back to normal. The other screens stay as they are."
        ));
        self.save_soon();
    }

    /// The setup from before the last reset.
    pub(super) fn bring_back(&mut self) {
        let Some(last) = self.settings.last.take() else {
            return;
        };
        self.load(&last);
        if self.settings.current_profile().is_none() {
            self.settings.profile = None;
        }
        self.say("Your last setup is back.".into());
    }

    fn name_of(&self, key: &str) -> String {
        let found = self.manager.monitors().iter().find(|m| m.key == key);
        found.map_or_else(|| "The monitor".into(), |m| m.name.clone())
    }

    /// Not even the light quality was fast enough. Windows itself can still change the colours.
    pub(super) fn too_slow(&mut self) {
        if self.settings.quality == Quality::Automatic {
            self.settings.weak = true;
            self.start_filter();
            self.say("This PC was too slow, so ScreenLUT now uses the basic quality. You can change that in the settings.".into());
            self.save_soon();
        }
    }

    /// This is the first start after an update. What was on before is on again.
    pub fn after_update(&mut self, well: bool) {
        if self.settings.was_on && !self.watchdog.state.is_wanted() && self.pending.is_none() {
            self.turn(true);
        }
        self.say(if well {
            format!("ScreenLUT {} is installed.", env!("CARGO_PKG_VERSION"))
        } else {
            "The update didn't work. Your old version is still here. You can download the new one from GitHub.".into()
        });
        self.open_window(None);
    }

    /// The program is being uninstalled.
    pub fn goodbye(&mut self) {
        self.reset_everything();
        self.settings.start_with_windows = false;
        startup::set(false);
        self.farewells = 0;
        self.timer_in(LEAVE, 500);
    }

    /// The monitors get up to 25 seconds to take their old values back.
    pub(super) fn leave_when_restored(&mut self) {
        self.farewells += 1;
        if self.farewells < 50 && self.manager.is_changed() {
            self.timer_in(LEAVE, 500);
        } else {
            self.leave();
        }
    }

    pub(super) fn monitors_changed(&mut self) {
        let modes: BTreeMap<String, bool> = self
            .manager
            .monitors()
            .iter()
            .map(|m| (m.key.clone(), m.hdr))
            .collect();
        if modes != self.modes {
            let changed: Vec<String> = modes
                .iter()
                .filter(|(key, hdr)| self.modes.get(*key) != Some(hdr))
                .map(|(key, _)| key.clone())
                .collect();
            self.modes = modes;
            for key in changed {
                self.apply_auto_values(Some(&key));
            }
        }
        if let Some(id) = (self.pending).take_if(|_| !self.manager.monitors().is_empty()) {
            self.use_profile(&id);
        }
        if self.watchdog.is_running() {
            if self.display_names() == self.displays {
                self.update_filter();
            } else {
                // A monitor came or went
                self.start_filter();
            }
        }
    }

    /// Sets the brightness and contrast that belong to SDR or HDR, on one monitor or on all.
    pub(super) fn apply_auto_values(&mut self, only: Option<&str>) {
        if !self.settings.auto.on {
            return;
        }
        let mut wanted = Vec::new();
        for monitor in self.manager.monitors() {
            let left_alone = self.settings.leave.contains(&monitor.key);
            if left_alone || only.is_some_and(|key| key != monitor.key) {
                continue;
            }
            for (feature, value) in self.settings.auto.values(monitor.hdr) {
                wanted.push((monitor.key.clone(), feature, value));
            }
        }
        if !wanted.is_empty() {
            self.manager.read_controls(false);
        }
        for (key, feature, value) in wanted {
            // The thread of the monitor reads first and then writes, in this order
            self.manager.set(&key, feature, value);
        }
    }
}

fn left_out(profile: &str, m: &Monitor) -> String {
    let (saved, now) = if m.hdr {
        ("SDR", "HDR")
    } else {
        ("HDR", "SDR")
    };
    format!(
        "{profile} is in use. Its settings for {} were saved in {saved} and the screen is in {now}, so they were left out.",
        m.name
    )
}
