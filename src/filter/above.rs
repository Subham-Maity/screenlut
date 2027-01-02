//! Menus, tooltips and suggestions open above the filter and would be seen without it. Windows
//! tells about every new one, so the filter can go above it with the next picture.

use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Two programs that both want to be the highest would fight forever.
const MOST_A_SECOND: u32 = 20;
/// A list of windows that changes while it is read must not hold up the filter.
const MOST_WINDOWS: usize = 500;

thread_local! {
    static CHANGED: Cell<bool> = const { Cell::new(false) };
}

/// Lives on the thread of the filter window, which has to read its messages.
pub struct Above {
    hooks: [HWINEVENTHOOK; 2],
    limit: Limit,
}

unsafe extern "system" fn heard(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // Lists and buttons report too, but only windows can cover the filter
    if object == OBJID_WINDOW.0 || object == OBJID_CLIENT.0 {
        CHANGED.set(true);
    }
}

impl Above {
    pub fn new() -> Self {
        let listen = |from, to| unsafe {
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            SetWinEventHook(from, to, None, Some(heard), 0, 0, flags)
        };
        Self {
            hooks: [
                listen(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                listen(EVENT_OBJECT_SHOW, EVENT_OBJECT_REORDER),
            ],
            limit: Limit::new(Instant::now()),
        }
    }

    /// A window of another program came above `window`.
    pub fn is_covered(&mut self, window: HWND) -> bool {
        CHANGED.replace(false) && is_below_another(window) && self.limit.allows(Instant::now())
    }
}

impl Drop for Above {
    fn drop(&mut self) {
        for hook in self.hooks {
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

fn is_below_another(window: HWND) -> bool {
    unsafe {
        let own = GetCurrentProcessId();
        let mut next = window;
        for _ in 0..MOST_WINDOWS {
            let Ok(higher) = GetWindow(next, GW_HWNDPREV) else {
                return false;
            };
            let mut process = 0;
            GetWindowThreadProcessId(higher, Some(&mut process));
            // The filter of the other monitor is one of our own
            if process != own && IsWindowVisible(higher).as_bool() {
                return true;
            }
            next = higher;
        }
    }
    false
}

struct Limit {
    since: Instant,
    count: u32,
}

impl Limit {
    fn new(now: Instant) -> Self {
        Self {
            since: now,
            count: 0,
        }
    }

    fn allows(&mut self, now: Instant) -> bool {
        if now.duration_since(self.since) > Duration::from_secs(1) {
            *self = Self::new(now);
        }
        self.count += 1;
        self.count <= MOST_A_SECOND
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fight_for_the_highest_place_ends() {
        let start = Instant::now();
        let mut limit = Limit::new(start);
        let at = |ms| start + Duration::from_millis(ms);
        let raised = (0..1000).filter(|ms| limit.allows(at(*ms))).count();
        assert_eq!(raised, MOST_A_SECOND as usize);
        assert!(limit.allows(at(1100)));
    }
}
