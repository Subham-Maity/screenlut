//! Screens that go off and on again, and sleep.
//!
//! A monitor that wakes up is busy finding its picture again. Everything that talks to it in that
//! moment, or draws on it, can get in the way. So the filter and all questions to the monitors
//! stop when the screens go off, and only start some seconds after they are back. Switching HDR is
//! the same for a monitor, so it is treated in the same way.

use super::app::App;
use super::{AWAKE, CALM, SETTLE};
use crate::state::FilterState;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemServices::GUID_SESSION_DISPLAY_STATUS;
use windows::Win32::UI::WindowsAndMessaging::*;

/// From the screens being back to the filter
const FILTER_AFTER: u32 = 4000;
/// And from then to the first question to a monitor
const MONITORS_AFTER: u32 = 5000;
/// Changes of the displays make the waiting longer, but not forever
const MOST: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    Screens(bool),
    Sleeps,
    Resumes,
}

/// What a WM_POWERBROADCAST says, if it matters here.
pub unsafe fn read(w: WPARAM, l: LPARAM) -> Option<News> {
    match w.0 as u32 {
        PBT_APMSUSPEND => Some(News::Sleeps),
        PBT_APMRESUMEAUTOMATIC => Some(News::Resumes),
        PBT_POWERSETTINGCHANGE if l.0 != 0 => {
            let setting = &*(l.0 as *const POWERBROADCAST_SETTING);
            // 0 is off, 1 is on and 2 is dimmed
            (setting.PowerSetting == GUID_SESSION_DISPLAY_STATUS)
                .then(|| News::Screens(setting.Data[0] != 0))
        }
        _ => None,
    }
}

pub struct Watch(Option<HPOWERNOTIFY>);

impl Watch {
    pub fn new(window: HWND) -> Self {
        let to = HANDLE(window.0);
        Self(unsafe {
            RegisterPowerSettingNotification(
                to,
                &GUID_SESSION_DISPLAY_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
            .ok()
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            unsafe {
                let _ = UnregisterPowerSettingNotification(handle);
            }
        }
    }
}

/// Are the screens there, and since when?
#[derive(Debug, Default)]
pub struct Rest {
    screens_off: bool,
    suspended: bool,
    /// Set from the moment they are back until everything runs again
    waking: Option<Instant>,
    pub asleep: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    Sleep,
    Wake,
}

impl Rest {
    fn hear(&mut self, news: News, now: Instant) -> Step {
        match news {
            News::Screens(on) => self.screens_off = !on,
            News::Sleeps => self.suspended = true,
            News::Resumes => self.suspended = false,
        }
        if self.screens_off || self.suspended {
            self.waking = None;
            if !std::mem::replace(&mut self.asleep, true) {
                return Step::Sleep;
            }
        } else if self.asleep && self.waking.is_none() {
            self.waking = Some(now);
            return Step::Wake;
        }
        Step::Nothing
    }

    /// HDR is about to be switched. True when everything has to stop for it.
    fn hear_hdr(&mut self, now: Instant) -> bool {
        if !self.asleep {
            (self.asleep, self.waking) = (true, Some(now));
            return true;
        }
        // The screens are off, or something else has just stopped everything
        false
    }

    /// The displays are still moving, so a little more time is good.
    fn may_wait_longer(&self, now: Instant) -> bool {
        self.waking.is_some_and(|since| now - since < MOST)
    }
}

impl App {
    pub fn power(&mut self, news: News) {
        match self.rest.hear(news, Instant::now()) {
            Step::Nothing => return,
            Step::Sleep => {
                for timer in [SETTLE, AWAKE, CALM] {
                    self.stop_timer(timer);
                }
                self.manager.hold(true);
                if self.watchdog.state.is_wanted() {
                    self.watchdog.sleep();
                }
            }
            Step::Wake => self.timer_in(AWAKE, FILTER_AFTER),
        }
        self.after_change();
    }

    pub fn displays_moved(&mut self, really: bool) {
        if !self.rest.asleep {
            if really {
                // HDR may have been switched in Windows. The monitor needs a moment without questions.
                self.manager.hold(true);
                self.timer_in(CALM, MONITORS_AFTER);
            }
            self.timer_in(SETTLE, 1000);
        } else if really && self.rest.may_wait_longer(Instant::now()) {
            self.timer_in(AWAKE, FILTER_AFTER);
        }
    }

    /// Comes before every switch of HDR. With the filter on, the switch gave a black screen that
    /// stayed, and it could crash the graphics driver.
    pub(super) fn before_hdr(&mut self) {
        if !self.rest.hear_hdr(Instant::now()) {
            if self.rest.waking.is_some() {
                self.timer_in(AWAKE, FILTER_AFTER);
            }
            return;
        }
        for timer in [SETTLE, CALM] {
            self.stop_timer(timer);
        }
        self.manager.hold(true);
        if self.watchdog.is_running() {
            self.watchdog.sleep();
        }
        self.timer_in(AWAKE, FILTER_AFTER);
    }

    /// The screens have been back for a while: first the filter, then the monitors.
    pub(super) fn awake(&mut self) {
        self.rest.asleep = false;
        self.rest.waking = None;
        self.manager.refresh();
        if self.watchdog.state == FilterState::Asleep {
            self.start_filter();
        }
        self.timer_in(CALM, MONITORS_AFTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_starts_before_the_screens_are_back() {
        let mut rest = Rest::default();
        let now = Instant::now();
        // Windows tells the state once at the start
        assert_eq!(rest.hear(News::Screens(true), now), Step::Nothing);
        assert_eq!(rest.hear(News::Screens(false), now), Step::Sleep);
        assert_eq!(rest.hear(News::Sleeps, now), Step::Nothing);
        // Awake for an update at night, with the screens off
        assert_eq!(rest.hear(News::Resumes, now), Step::Nothing);
        assert!(rest.asleep && !rest.may_wait_longer(now));
        assert_eq!(rest.hear(News::Screens(true), now), Step::Wake);
        assert!(rest.asleep && rest.may_wait_longer(now));
        assert!(!rest.may_wait_longer(now + MOST));
        assert_eq!(rest.hear(News::Screens(true), now), Step::Nothing);
        // Off again before everything has started
        assert_eq!(rest.hear(News::Screens(false), now), Step::Nothing);
        assert_eq!(rest.hear(News::Screens(true), now), Step::Wake);
    }

    #[test]
    fn a_switch_of_hdr_is_a_short_rest() {
        let mut rest = Rest::default();
        let now = Instant::now();
        assert!(rest.hear_hdr(now));
        assert!(rest.asleep && rest.may_wait_longer(now));
        // A second click doesn't make it longer
        assert!(!rest.hear_hdr(now));
        // The monitor goes dark for a moment, and Windows may say so
        assert_eq!(rest.hear(News::Screens(false), now), Step::Nothing);
        assert_eq!(rest.hear(News::Screens(true), now), Step::Wake);
    }

    #[test]
    fn a_resume_without_news_of_the_screens_is_enough() {
        let mut rest = Rest::default();
        let now = Instant::now();
        assert_eq!(rest.hear(News::Sleeps, now), Step::Sleep);
        assert_eq!(rest.hear(News::Resumes, now), Step::Wake);
    }
}
