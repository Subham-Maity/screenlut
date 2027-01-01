//! Single questions and answers over DDC/CI.

use super::feature::{gamma_of, Place, Values};
use super::targets::handle_of;
use super::{Control, Feature};
use std::time::Duration;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::HANDLE;

/// What a monitor needs after a change
pub const PAUSE: Duration = Duration::from_millis(60);

pub struct Handles(Vec<PHYSICAL_MONITOR>);

impl Handles {
    pub fn open(display: &str) -> Option<Self> {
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
    pub fn only(&self) -> Option<HANDLE> {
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

/// The two things a monitor understands. Tests use a made-up one.
pub trait Wire {
    /// The value and its maximum
    fn get(&self, code: u8) -> Option<(u32, u32)>;
    fn set(&self, code: u8, value: u32) -> bool;
}

impl Wire for HANDLE {
    fn get(&self, code: u8) -> Option<(u32, u32)> {
        let (mut value, mut max) = (0u32, 0u32);
        let ok = unsafe {
            GetVCPFeatureAndVCPFeatureReply(*self, code, None, &mut value, Some(&mut max))
        };
        std::thread::sleep(Duration::from_millis(10));
        (ok != 0).then_some((value, max))
    }

    fn set(&self, code: u8, value: u32) -> bool {
        let ok = unsafe { SetVCPFeature(*self, code, value) } != 0;
        std::thread::sleep(PAUSE);
        ok
    }
}

/// The number that holds a setting. In a bank it only does after the setting was selected, and
/// another program can select something else at any time, so the monitor is asked again.
fn select(wire: &dyn Wire, place: Place) -> Option<u8> {
    match place {
        Place::Code(code) => Some(code),
        Place::Bank {
            select,
            index,
            data,
        } => {
            let chosen = || Some((wire.get(select)?.0 & 0xFF) as u8);
            for _ in 0..3 {
                if chosen()? == index {
                    return Some(data);
                }
                wire.set(select, index as u32);
            }
            (chosen()? == index).then_some(data)
        }
    }
}

pub fn read(wire: &dyn Wire, feature: Feature) -> Option<Control> {
    let fact = feature.fact()?;
    let (value, max) = wire.get(select(wire, fact.place)?)?;
    plausible(fact.values, value, max)
}

pub fn read_twice(wire: &dyn Wire, feature: Feature) -> Option<Control> {
    let mut last = read(wire, feature)?;
    for _ in 0..2 {
        let next = read(wire, feature);
        if next == Some(last) {
            return next;
        }
        last = next.unwrap_or(last);
    }
    None
}

/// Nearly every monitor has one of these. Without an answer the other questions only cost time.
pub fn answers(wire: &dyn Wire) -> bool {
    let asked = [Feature::Brightness, Feature::Contrast, Feature::Preset];
    (0..3).any(|round| {
        std::thread::sleep(PAUSE * 5 * round);
        asked.iter().any(|f| read(wire, *f).is_some())
    })
}

pub fn write(wire: &dyn Wire, feature: Feature, value: i32) -> bool {
    let code = feature.fact().and_then(|f| select(wire, f.place));
    code.is_some_and(|code| wire.set(code, value as u32))
}

/// Some monitors answer anything to everything.
fn plausible(values: Values, value: u32, max: u32) -> Option<Control> {
    let value = match values {
        // The high byte of a choice means nothing
        Values::Choice(_) | Values::Switch => value & 0xFF,
        _ => value,
    } as i32;
    let good = match values {
        Values::Choice(list) => list.iter().any(|(v, _)| *v == value),
        Values::Switch => value <= 1,
        Values::Gamma => gamma_of(value).is_some(),
        Values::Scale => (1..=10_000).contains(&max) && value <= max as i32,
    };
    good.then_some(Control {
        value,
        max: max as i32,
        locked: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn strange_answers_are_not_believed() {
        assert!(plausible(Values::Scale, 40, 100).is_some());
        assert!(plausible(Values::Scale, 40, 0).is_none());
        assert!(plausible(Values::Scale, 300, 100).is_none());
        assert!(plausible(Values::Scale, 0, 65535).is_none());
        let list = Values::Choice(&[(1, "one"), (11, "eleven")]);
        assert!(plausible(list, 0, 11).is_none());
        assert!(plausible(list, 11, 0).is_some());
        assert!(plausible(Values::Gamma, 140 << 8, 0).is_some());
        assert!(plausible(Values::Gamma, 140, 160).is_some());
        assert!(plausible(Values::Gamma, 5, 5).is_none());
        assert!(plausible(Values::Switch, 255, 6).is_none());
    }

    /// A monitor with two settings behind 0xE8, chosen by 0xE7.
    struct Fake {
        chosen: RefCell<u32>,
        values: RefCell<[u32; 3]>,
        /// Another program always selects this one
        stuck: bool,
    }

    impl Wire for Fake {
        fn get(&self, code: u8) -> Option<(u32, u32)> {
            let chosen = *self.chosen.borrow();
            match code {
                0xE7 => Some((chosen, 3)),
                0xE8 => Some((self.values.borrow()[chosen as usize], 4)),
                _ => None,
            }
        }

        fn set(&self, code: u8, value: u32) -> bool {
            match code {
                0xE7 if self.stuck => {}
                0xE7 => *self.chosen.borrow_mut() = value,
                _ => self.values.borrow_mut()[*self.chosen.borrow() as usize] = value,
            }
            true
        }
    }

    #[test]
    fn shared_numbers_never_mix_up_their_settings() {
        let mut fake = Fake {
            chosen: 2.into(),
            values: [1, 9, 4].into(),
            stuck: false,
        };
        let value = |f: &Fake, feature| read(f, feature).map(|c| c.value);
        assert_eq!(value(&fake, Feature::Temperature), Some(4));
        assert_eq!(value(&fake, Feature::BlueLight), Some(1));
        assert!(write(&fake, Feature::Temperature, 0));
        assert_eq!(*fake.values.borrow(), [1, 9, 0]);

        fake.stuck = true;
        assert!(!write(&fake, Feature::BlueLight, 3));
        assert_eq!(*fake.values.borrow(), [1, 9, 0]);
        assert_eq!(value(&fake, Feature::BlueLight), None);
        assert_eq!(value(&fake, Feature::Volume), None);
    }
}
