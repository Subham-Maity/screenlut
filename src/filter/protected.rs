//! Notices protected video. Nothing here tries to see through the protection: the filter only
//! steps aside, so that the user sees the film instead of a black picture.
//!
//! Windows says when something was left out of a picture, but our own overlay counts as well. So
//! the answer only means something while the overlay is hidden, and hiding it can be seen. That is
//! why it only happens when a black field looks like a video, stays in its place, and belongs to a
//! program that can show protected video. A film with black bars in a player never causes it.

use super::black::{Area, Seen};
use super::window::{Front, Kind};
use crate::ipc::Phase;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What to do with the overlay right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    Show,
    /// Hide it for a moment to ask Windows
    Peek,
    Aside(Phase),
}

/// A protected window leaves at least this much black in the capture
const BLACK_WINDOW: f32 = 0.05;
/// Nearly nothing else is on the screen
const ALL_BLACK: f32 = 0.93;
/// Where Windows gives no sign, this much black for this long is one. Films rarely do that.
const ALL_BLACK_TIME: Duration = Duration::from_secs(5);

/// The black field has to stay in its place for this long before the first look, and later ones
const STILL: [Duration; 2] = [Duration::from_millis(1500), Duration::from_secs(4)];
/// Pictures right after hiding can still be about the overlay
const SETTLE: Duration = Duration::from_millis(60);
const PEEK: Duration = Duration::from_millis(220);

/// Without a new sign of protected video for this long, and with enough pictures, it is over
const OVER: Duration = Duration::from_secs(3);
const OVER_PICTURES: u32 = 30;
/// A video that is paused or still loading gives no signs, so one look isn't always enough
const MORE_LOOKS: [Duration; 2] = [Duration::from_secs(15), Duration::from_secs(60)];
/// In a window that had protected video before, it surely comes back
const LOOK_AGAIN: Duration = Duration::from_secs(5);
/// How many windows are remembered
const MEMORY: usize = 64;

#[derive(Default)]
pub struct Judge {
    hidden_since: Option<Instant>,
    was_shown: bool,
    /// The last sign of protected video, while the overlay stays away because of it
    sign: Option<Instant>,
    pictures_since: u32,
    /// The black field, and since when it is in its place
    field: Option<(Area, Instant)>,
    /// The window in that field. It is asked for once per field.
    front: Option<Front>,
    all_black_since: Option<Instant>,
    peek_until: Option<Instant>,
    looked: HashMap<u64, Looked>,
}

/// What is known about one window.
#[derive(Clone, Copy)]
struct Looked {
    at: Instant,
    times: usize,
    protected: bool,
}

pub struct Sight {
    pub now: Instant,
    /// Is the overlay on the screen?
    pub visible: bool,
    /// What Windows said about the newest picture, if there is one
    pub flag: Option<bool>,
    pub seen: Option<Seen>,
}

impl Judge {
    /// `window` names the window at a point, from 0 to 1 over the display. It is only asked when
    /// it matters.
    pub fn look(&mut self, s: Sight, window: impl FnOnce((f32, f32)) -> Front) -> Advice {
        self.read_flag(&s);
        let share = s.seen.map_or(1.0, |seen| seen.share);
        // Small excluded windows, such as a password field, don't matter
        if self.sign.is_some() && share >= BLACK_WINDOW {
            if let Some(front) = self.front {
                self.remember(front.number, s.now, true);
            }
            self.peek_until = None;
            return Advice::Aside(Phase::Protected);
        }
        self.sign = None;
        if self.peek_until.is_some_and(|until| s.now < until) {
            return Advice::Peek;
        }
        self.peek_until = None;
        let Some(seen) = s.seen else {
            return Advice::Show;
        };
        let Some(field) = seen.field else {
            self.field = None;
            self.front = None;
            self.all_black_since = None;
            return Advice::Show;
        };
        let since = match self.field {
            Some((old, since)) if old.is_like(&field) => since,
            _ => {
                self.front = None;
                self.field = Some((field, s.now));
                s.now
            }
        };
        if s.now - since < STILL[0] {
            return Advice::Show;
        }
        let front = *self.front.get_or_insert_with(|| window(field.middle()));
        if front.closed {
            (self.sign, self.pictures_since) = (Some(s.now), 0);
            return Advice::Aside(Phase::Protected);
        }
        if front.kind == Kind::Player {
            return Advice::Show;
        }
        if seen.share >= ALL_BLACK {
            let since = *self.all_black_since.get_or_insert(s.now);
            if s.now - since >= ALL_BLACK_TIME {
                return Advice::Aside(Phase::Black);
            }
        } else {
            self.all_black_since = None;
        }
        if !s.visible || !self.may_look(&front, s.now, s.now - since) {
            return Advice::Show;
        }
        self.remember(front.number, s.now, false);
        self.peek_until = Some(s.now + PEEK);
        Advice::Peek
    }

    fn may_look(&self, front: &Front, now: Instant, still: Duration) -> bool {
        let Some(last) = self.looked.get(&front.number) else {
            return true;
        };
        let pause = match (last.protected, front.kind) {
            (true, _) => Some(LOOK_AGAIN),
            (_, Kind::Streams) => MORE_LOOKS.get(last.times - 1).copied(),
            _ => None,
        };
        still >= STILL[1] && pause.is_some_and(|pause| now - last.at >= pause)
    }

    fn remember(&mut self, window: u64, now: Instant, protected: bool) {
        if self.looked.len() >= MEMORY && !self.looked.contains_key(&window) {
            let oldest = self
                .looked
                .iter()
                .min_by_key(|(_, l)| l.at)
                .map(|(w, _)| *w);
            oldest.and_then(|w| self.looked.remove(&w));
        }
        let entry = self.looked.entry(window).or_insert(Looked {
            at: now,
            times: 0,
            protected,
        });
        entry.protected |= protected;
        entry.at = now;
        entry.times += !protected as usize;
        entry.times = entry.times.max(1);
    }

    fn read_flag(&mut self, s: &Sight) {
        if s.visible {
            self.hidden_since = None;
            self.was_shown = true;
            return;
        }
        let since = *self.hidden_since.get_or_insert(s.now);
        if self.was_shown && s.now - since < SETTLE {
            return;
        }
        match s.flag {
            Some(true) => (self.sign, self.pictures_since) = (Some(s.now), 0),
            Some(false) => self.pictures_since += 1,
            None => {}
        }
        let old = self.sign.is_some_and(|sign| s.now - sign > OVER);
        if old && self.pictures_since >= OVER_PICTURES {
            self.sign = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: Area = Area {
        left: 10,
        top: 6,
        right: 50,
        bottom: 28,
    };

    struct Screen {
        judge: Judge,
        start: Instant,
        visible: bool,
        kind: Kind,
    }

    impl Screen {
        fn new(kind: Kind) -> Self {
            Self {
                judge: Judge::default(),
                start: Instant::now(),
                visible: false,
                kind,
            }
        }

        /// The flag as Windows gives it: also set by our own overlay.
        fn at(&mut self, ms: u64, protected: bool, share: f32, field: Option<Area>) -> Advice {
            let kind = self.kind;
            let advice = self.judge.look(
                Sight {
                    now: self.start + Duration::from_millis(ms),
                    visible: self.visible,
                    flag: Some(protected || self.visible),
                    seen: Some(Seen { share, field }),
                },
                |_| Front {
                    number: 1,
                    closed: false,
                    kind,
                },
            );
            self.visible = advice == Advice::Show;
            advice
        }
    }

    #[test]
    fn a_film_with_black_bars_never_loses_its_filter() {
        for kind in [Kind::Player, Kind::Streams, Kind::Other] {
            let mut screen = Screen::new(kind);
            for ms in (0..120_000).step_by(10) {
                assert_eq!(screen.at(ms, false, 0.4, None), Advice::Show);
            }
        }
    }

    #[test]
    fn dark_scenes_in_a_player_never_lose_it_either() {
        let mut screen = Screen::new(Kind::Player);
        for ms in (0..60_000).step_by(10) {
            assert_eq!(screen.at(ms, false, 0.97, Some(VIDEO)), Advice::Show);
        }
    }

    #[test]
    fn a_dark_scene_that_moves_is_no_video_field() {
        let mut screen = Screen::new(Kind::Streams);
        for ms in (0..60_000u64).step_by(10) {
            let moved = Area {
                left: 10 + (ms / 1000 % 2) as usize * 4,
                ..VIDEO
            };
            assert_eq!(screen.at(ms, false, 0.5, Some(moved)), Advice::Show);
        }
    }

    #[test]
    fn a_black_page_costs_one_look_and_in_a_browser_three() {
        for (kind, looks) in [(Kind::Other, 1), (Kind::Streams, 3)] {
            let mut screen = Screen::new(kind);
            let peeks = (0..180_000)
                .step_by(10)
                .filter(|ms| screen.at(*ms, false, 0.4, Some(VIDEO)) == Advice::Peek)
                .count();
            assert_eq!(peeks, looks * 22);
        }
    }

    #[test]
    fn protected_video_in_a_window_is_found_and_left() {
        let mut screen = Screen::new(Kind::Streams);
        let aside = Advice::Aside(Phase::Protected);
        for ms in (0..1000).step_by(10) {
            assert_eq!(screen.at(ms, false, 0.0, None), Advice::Show);
        }
        // Only the pictures in which the video itself changes carry the sign
        for ms in (1000..4000).step_by(10) {
            screen.at(ms, ms % 40 == 0, 0.4, Some(VIDEO));
        }
        for ms in (4000..7000).step_by(10) {
            assert_eq!(screen.at(ms, ms % 40 == 0, 0.4, Some(VIDEO)), aside);
        }
        assert_eq!(screen.at(7000, false, 0.0, None), Advice::Show);
    }

    #[test]
    fn a_paused_protected_video_is_found_again() {
        let mut screen = Screen::new(Kind::Streams);
        for ms in (0..4000).step_by(10) {
            screen.at(ms, true, 0.4, Some(VIDEO));
        }
        for ms in (4000..20_000).step_by(10) {
            screen.at(ms, false, 0.4, Some(VIDEO));
        }
        for ms in (20_000..28_000).step_by(10) {
            screen.at(ms, true, 0.4, Some(VIDEO));
        }
        let aside = Advice::Aside(Phase::Protected);
        assert_eq!(screen.at(28_000, true, 0.4, Some(VIDEO)), aside);
    }

    #[test]
    fn a_black_screen_without_a_sign_is_left_alone() {
        let mut screen = Screen::new(Kind::Streams);
        // The flag says nothing here, as with the second way to capture
        for ms in (0..9000).step_by(10) {
            screen.at(ms, false, 1.0, Some(VIDEO));
        }
        let black = Advice::Aside(Phase::Black);
        assert_eq!(screen.at(9000, false, 1.0, Some(VIDEO)), black);
        assert_eq!(screen.at(9010, false, 0.2, None), Advice::Show);
    }

    #[test]
    fn a_small_excluded_window_changes_nothing() {
        let mut screen = Screen::new(Kind::Other);
        for ms in (0..3000).step_by(10) {
            assert_eq!(screen.at(ms, true, 0.01, None), Advice::Show);
        }
    }
}
