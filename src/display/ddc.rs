//! Talks to the monitor itself over DDC/CI.
//!
//! The list of capabilities is never read: with some monitors that stops the whole PC. Each known
//! setting is asked for directly instead. Factory resets, input and power are never touched.

use super::originals::Store;
use super::targets::{handle_of, Target};
use super::{laptop, Control, Feature};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::HANDLE;

#[derive(Debug)]
pub enum Job {
    Read,
    Set(Feature, i32),
    Restore(Vec<(Feature, i32)>),
}

pub enum Answer {
    /// Everything this monitor supports. Empty when it doesn't answer.
    Controls(BTreeMap<Feature, Control>),
    Control(Feature, Control),
    Problem(String),
}

/// A slider sends many values. Only the one it stops at is written.
const QUIET: Duration = Duration::from_millis(300);
const PAUSE: Duration = Duration::from_millis(60);

struct Handles(Vec<PHYSICAL_MONITOR>);

impl Handles {
    fn open(display: &str) -> Option<Self> {
        let monitor = handle_of(display)?;
        let mut count = 0;
        unsafe {
            GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).ok()?;
            let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
            GetPhysicalMonitorsFromHMONITOR(monitor, &mut list).ok()?;
            Some(Self(list))
        }
    }

    /// With two monitors showing the same picture nobody knows which one is which.
    fn only(&self) -> Option<HANDLE> {
        match self.0.as_slice() {
            [one] => Some(one.hPhysicalMonitor),
            _ => None,
        }
    }
}

impl Drop for Handles {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyPhysicalMonitors(&self.0);
        }
    }
}

fn read(monitor: HANDLE, feature: Feature) -> Option<Control> {
    let (mut value, mut max) = (0u32, 0u32);
    let ok = unsafe {
        GetVCPFeatureAndVCPFeatureReply(monitor, feature.code()?, None, &mut value, Some(&mut max))
    };
    std::thread::sleep(Duration::from_millis(10));
    plausible(feature, value, max).filter(|_| ok != 0)
}

/// Some monitors answer anything to everything.
fn plausible(feature: Feature, value: u32, max: u32) -> Option<Control> {
    let good = match feature {
        // A list of numbers, not a scale
        Feature::Preset => (1..=0xFF).contains(&(value & 0xFF)),
        // The high byte holds the gamma: 120 is 2.20
        Feature::Gamma => (50..=200).contains(&(value >> 8 & 0xFF)),
        _ => (1..=10_000).contains(&max) && value <= max,
    };
    good.then_some(Control {
        value: if feature == Feature::Preset {
            value & 0xFF
        } else {
            value
        } as i32,
        max: max as i32,
        locked: false,
    })
}

fn read_twice(monitor: HANDLE, feature: Feature) -> Option<Control> {
    let first = read(monitor, feature)?;
    (read(monitor, feature)? == first).then_some(first)
}

/// One of these runs per monitor, because each answer takes a while and some never come.
pub fn run(target: Target, store: Arc<Mutex<Store>>, jobs: Receiver<Job>, tell: impl Fn(Answer)) {
    let mut line = Line {
        target,
        store,
        tell,
        known: BTreeMap::new(),
    };
    let mut waiting: BTreeMap<Feature, i32> = BTreeMap::new();
    loop {
        let job = if waiting.is_empty() {
            jobs.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            jobs.recv_timeout(QUIET)
        };
        match job {
            Ok(Job::Read) => line.read_all(),
            Ok(Job::Set(feature, value)) => {
                waiting.insert(feature, value);
            }
            Ok(Job::Restore(values)) => {
                waiting.clear();
                line.restore(&values);
            }
            Err(RecvTimeoutError::Timeout) => {
                for (feature, value) in std::mem::take(&mut waiting) {
                    line.set(feature, value);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

struct Line<T: Fn(Answer)> {
    target: Target,
    store: Arc<Mutex<Store>>,
    tell: T,
    known: BTreeMap<Feature, Control>,
}

impl<T: Fn(Answer)> Line<T> {
    fn read_all(&mut self) {
        self.known.clear();
        if self.target.laptop {
            if let Some(value) = laptop::brightness() {
                self.known.insert(
                    Feature::Brightness,
                    Control {
                        value,
                        max: 100,
                        locked: false,
                    },
                );
            }
        } else if let Some(handles) = Handles::open(&self.target.display) {
            // Without the trace on disk nothing would stop a second crash
            let traced = self.store.lock().unwrap().start_reading(&self.target.key);
            if let (Some(monitor), true) = (handles.only(), traced) {
                for feature in Feature::IN_MONITOR {
                    if let Some(control) = read_twice(monitor, feature) {
                        self.known.insert(feature, control);
                    }
                }
            }
            self.store.lock().unwrap().stop_reading();
        }
        (self.tell)(Answer::Controls(self.known.clone()));
    }

    fn now(&self, feature: Feature) -> Option<i32> {
        if self.target.laptop {
            return laptop::brightness();
        }
        let handles = Handles::open(&self.target.display)?;
        read(handles.only()?, feature).map(|c| c.value)
    }

    fn write(&self, feature: Feature, value: i32) -> bool {
        if self.target.laptop {
            return feature == Feature::Brightness && laptop::set_brightness(value);
        }
        let Some(handles) = Handles::open(&self.target.display) else {
            return false;
        };
        let (Some(monitor), Some(code)) = (handles.only(), feature.code()) else {
            return false;
        };
        let ok = unsafe { SetVCPFeature(monitor, code, value as u32) } != 0;
        std::thread::sleep(PAUSE);
        ok
    }

    fn set(&mut self, feature: Feature, value: i32) {
        let Some(control) = self.known.get(&feature).copied() else {
            return;
        };
        let free = matches!(feature, Feature::Preset | Feature::Gamma);
        let value = if free {
            value
        } else {
            value.clamp(0, control.max)
        };
        let Some(now) = self.now(feature) else {
            (self.tell)(Answer::Problem(format!(
                "{} doesn't answer right now.",
                self.target.name
            )));
            (self.tell)(Answer::Control(feature, control));
            return;
        };
        if now != value {
            let saved = self
                .store
                .lock()
                .unwrap()
                .before_change(&self.target.key, feature, now);
            if let Err(problem) = saved {
                (self.tell)(Answer::Problem(problem));
                (self.tell)(Answer::Control(feature, control));
                return;
            }
            self.write(feature, value);
        }
        self.check(feature, control.max, value);
    }

    /// The monitor has the last word.
    fn check(&mut self, feature: Feature, max: i32, wanted: i32) {
        let mut value = self.now(feature);
        if value != Some(wanted) {
            std::thread::sleep(PAUSE * 3);
            value = self.now(feature);
        }
        let value = value.unwrap_or(wanted);
        let control = Control {
            value,
            max,
            locked: value != wanted,
        };
        self.known.insert(feature, control);
        (self.tell)(Answer::Control(feature, control));
    }

    fn restore(&mut self, values: &[(Feature, i32)]) {
        for (feature, value) in values {
            if feature.code().is_none() {
                continue;
            }
            let done = self.now(*feature) == Some(*value)
                || (self.write(*feature, *value) && self.now(*feature) == Some(*value));
            if done {
                self.store
                    .lock()
                    .unwrap()
                    .restored(&self.target.key, *feature);
            } else {
                (self.tell)(Answer::Problem(format!(
                    "{} didn't take its old value back. Try again when HDR is off.",
                    self.target.name
                )));
            }
        }
        self.read_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strange_answers_are_not_believed() {
        assert!(plausible(Feature::Brightness, 40, 100).is_some());
        assert!(plausible(Feature::Brightness, 40, 0).is_none());
        assert!(plausible(Feature::Brightness, 300, 100).is_none());
        assert!(plausible(Feature::Brightness, 0, 65535).is_none());
        assert!(plausible(Feature::Preset, 0, 11).is_none());
        assert!(plausible(Feature::Preset, 11, 0).is_some());
        assert!(plausible(Feature::Gamma, 140 << 8, 0).is_some());
        assert!(plausible(Feature::Gamma, 5, 5).is_none());
    }

    #[test]
    fn dangerous_codes_can_never_be_sent() {
        for feature in Feature::IN_MONITOR {
            let code = feature.code().unwrap();
            assert!(![0x04, 0x05, 0x06, 0x08, 0x0A, 0x60, 0xD6].contains(&code));
        }
    }
}
