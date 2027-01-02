//! What the app does when something happened.

use super::app::{teller, App};
use super::{foreground, hotkeys, startup, LEAVE};
use crate::presets::Look;
use crate::state::Settings;
use std::collections::BTreeMap;

impl App {
    pub(super) fn turn(&mut self, on: bool) {
        if on {
            self.start_filter();
        } else {
            self.watchdog.stop();
        }
        self.settings.was_on = on;
        self.save_soon();
    }

    pub(super) fn start_filter(&mut self) {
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
        self.update_filter();
        self.save_soon();
    }

    /// Everything a profile holds: the filter, auto mode and the values inside the monitors.
    pub(super) fn use_profile(&mut self, id: &str) {
        let Some(profile) = self.settings.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let monitors = self.manager.monitors().to_vec();
        profile.load(&mut self.settings, &monitors);
        self.turn(profile.filter_on);
        let mut other_mode = None;
        for monitor in &monitors {
            if let Some(values) = profile.values_for(monitor) {
                self.manager.apply(&monitor.key, values);
                let saved_hdr = profile.monitors[&monitor.key].hdr;
                if saved_hdr != monitor.hdr {
                    other_mode =
                        Some((monitor.name.clone(), if saved_hdr { "HDR" } else { "SDR" }));
                }
            }
        }
        self.say(match other_mode {
            Some((name, mode)) => format!(
                "{} is in use. Its settings for {name} were saved in {mode}, so they were left out.",
                profile.name
            ),
            None => format!("{} is in use.", profile.name),
        });
        self.save_soon();
    }

    /// Takes over new settings and does only what they change.
    pub(super) fn change(&mut self, new: Settings) {
        let old = std::mem::replace(&mut self.settings, new);
        // The window doesn't know about this one
        self.settings.was_on = old.was_on;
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
        self.turn(false);
        self.settings.auto.on = false;
        self.settings.profile = None;
        self.pending = None;
        self.manager.restore(None);
        self.say("The filter is off and your original settings are coming back.".into());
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
