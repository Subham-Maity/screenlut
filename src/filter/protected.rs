//! Notices protected video. Nothing here tries to see through the protection: the filter only
//! steps aside, so that the user sees the film instead of a black picture.

use super::gpu::{Gpu, DRAWN};
use super::renderer::{read_rows, Renderer, Scene};
use crate::ipc::Phase;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8_UNORM;

const SIZE: (u32, u32) = (64, 36);
/// How often a normal picture is looked at
const PAUSE: Duration = Duration::from_millis(250);
/// This much of the picture has to be completely black
const BLACK_SHARE: f32 = 0.8;
const BLACK_TIME: Duration = Duration::from_secs(1);

/// Looks at a tiny copy of the picture, without ever waiting for the graphics card.
pub struct BlackWatch {
    target: ID3D11RenderTargetView,
    texture: ID3D11Texture2D,
    copy: ID3D11Texture2D,
    asked: bool,
    last: Instant,
    share: Option<f32>,
    rule: BlackRule,
}

impl BlackWatch {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let texture = gpu.texture(SIZE.0, SIZE.1, DXGI_FORMAT_R8_UNORM, DRAWN)?;
        Ok(Self {
            target: gpu.target(&texture)?,
            copy: gpu.readable(SIZE.0, SIZE.1, DXGI_FORMAT_R8_UNORM)?,
            texture,
            asked: false,
            last: Instant::now(),
            share: None,
            rule: BlackRule::default(),
        })
    }

    pub fn picture(
        &mut self,
        renderer: &mut Renderer,
        picture: &ID3D11Texture2D,
        scene: &Scene,
    ) -> Result<()> {
        // While the filter is hidden, every picture counts: it should be back at once
        if self.asked || (!self.rule.hidden && self.last.elapsed() < PAUSE) {
            return Ok(());
        }
        renderer.draw_probe(picture, &self.target, scene, SIZE)?;
        unsafe {
            renderer
                .gpu()
                .context
                .CopyResource(&self.copy, &self.texture)
        };
        self.asked = true;
        self.last = Instant::now();
        Ok(())
    }

    /// True while the filter should step aside.
    pub fn is_black(&mut self, gpu: &Gpu) -> bool {
        if self.asked {
            let (row, rows) = (SIZE.0 as usize, SIZE.1 as usize);
            let flags = D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32;
            if let Ok(pixels) = read_rows(gpu, &self.copy, row, rows, flags) {
                self.asked = false;
                let black = pixels.iter().filter(|p| **p == 0).count();
                let share = black as f32 / pixels.len() as f32;
                self.share = Some(share);
                self.rule.look(share, Instant::now());
            }
        }
        self.rule.hidden
    }

    /// How much of the picture is black, from 0 to 1. `None` until the first look.
    pub fn share(&self) -> Option<f32> {
        self.share
    }
}

/// A film that fades to black looks the same. That does no harm: hiding the filter over a black
/// picture can't be seen, and it is back with the first picture that isn't black.
#[derive(Default)]
struct BlackRule {
    since: Option<Instant>,
    hidden: bool,
}

impl BlackRule {
    fn look(&mut self, share: f32, now: Instant) {
        if share < BLACK_SHARE {
            self.since = None;
            self.hidden = false;
        } else {
            let since = *self.since.get_or_insert(now);
            self.hidden |= now - since >= BLACK_TIME;
        }
    }
}

/// What to do with the overlay right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    Show,
    /// Hide it for a moment to ask Windows again
    Peek,
    Aside(Phase),
}

/// A protected window leaves at least this much black in the capture
const BLACK_WINDOW: f32 = 0.05;
/// This much black is worth a look behind the overlay
const SUSPICIOUS: f32 = 0.12;
const SUSPICIOUS_TIME: Duration = Duration::from_secs(1);
/// Pictures right after hiding can still be about the overlay
const SETTLE: Duration = Duration::from_millis(60);
const PEEK: Duration = Duration::from_millis(220);

/// Without a new sign of protected video for this long, and with enough pictures, it is over
const OVER: Duration = Duration::from_secs(3);
const OVER_PICTURES: u32 = 30;
/// A video that is paused or still loading gives no signs, so one look isn't always enough
const MORE_LOOKS: [Duration; 2] = [Duration::from_secs(10), Duration::from_secs(40)];
/// In a window that had protected video before, it surely comes back
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// Windows says when something was left out of a picture, but our own overlay counts as well. So
/// the answer only means something while the overlay is hidden. When a large black area appears in
/// another window or film than before, the overlay goes away for a moment and looks.
#[derive(Default)]
pub struct Judge {
    hidden_since: Option<Instant>,
    was_shown: bool,
    /// The last sign of protected video, while the overlay stays away because of it
    sign: Option<Instant>,
    pictures_since: u32,
    dark_since: Option<Instant>,
    peek_until: Option<Instant>,
    looked: Option<Looked>,
}

/// What is known about the window in front.
struct Looked {
    window: u64,
    at: Instant,
    times: usize,
    protected: bool,
}

/// The window in front.
#[derive(Debug, Clone, Copy)]
pub struct Front {
    pub number: u64,
    /// It asks Windows to keep it out of captures
    pub closed: bool,
}

pub struct Sight {
    pub now: Instant,
    /// Is the overlay on the screen?
    pub visible: bool,
    /// What Windows said about the newest picture, if there is one
    pub flag: Option<bool>,
    pub share: Option<f32>,
    pub black: bool,
}

impl Judge {
    /// `front` names the window in front. It is only asked when it matters.
    pub fn look(&mut self, s: Sight, front: impl FnOnce() -> Front) -> Advice {
        self.read_flag(&s);
        // Small excluded windows, such as a password field, don't matter
        if self.sign.is_some() && s.share.is_none_or(|share| share >= BLACK_WINDOW) {
            if s.share.is_some() && !self.looked.as_ref().is_some_and(|l| l.protected) {
                self.looked = Some(Looked {
                    window: front().number,
                    at: s.now,
                    times: 1,
                    protected: true,
                });
            }
            self.peek_until = None;
            return Advice::Aside(Phase::Protected);
        }
        self.sign = None;
        if s.black {
            return Advice::Aside(Phase::Black);
        }
        if self.peek_until.is_some_and(|until| s.now < until) {
            return Advice::Peek;
        }
        self.peek_until = None;
        if s.share.is_none_or(|share| share < SUSPICIOUS) {
            self.dark_since = None;
            return Advice::Show;
        }
        let since = *self.dark_since.get_or_insert(s.now);
        if !s.visible || s.now - since < SUSPICIOUS_TIME {
            return Advice::Show;
        }
        self.dark_since = None;
        let front = front();
        let (mut times, mut protected) = (0, false);
        if let Some(last) = self.looked.as_ref().filter(|l| l.window == front.number) {
            let pause = match last.protected {
                true => Some(LOOK_AGAIN),
                false => MORE_LOOKS.get(last.times - 1).copied(),
            };
            if !front.closed && pause.is_none_or(|pause| s.now - last.at < pause) {
                return Advice::Show;
            }
            (times, protected) = (last.times, last.protected);
        }
        self.looked = Some(Looked {
            window: front.number,
            at: s.now,
            times: times + 1,
            protected,
        });
        if front.closed {
            (self.sign, self.pictures_since) = (Some(s.now), 0);
            return Advice::Aside(Phase::Protected);
        }
        self.peek_until = Some(s.now + PEEK);
        Advice::Peek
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

/// A number for the window in front: another film in the same browser has another title. The title
/// itself isn't kept.
pub fn window_in_front() -> Front {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let mut title = [0u16; 256];
    let mut area = RECT::default();
    let mut number = DefaultHasher::new();
    let mut affinity = 0;
    unsafe {
        let window = GetForegroundWindow();
        let length = GetWindowTextW(window, &mut title) as usize;
        let _ = GetWindowRect(window, &mut area);
        let _ = GetWindowDisplayAffinity(window, &mut affinity);
        (window.0 as usize, &title[..length]).hash(&mut number);
    }
    (area.left, area.top, area.right, area.bottom).hash(&mut number);
    Front {
        number: number.finish(),
        closed: affinity != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lasting_black_hides_the_filter() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut rule = BlackRule::default();
        rule.look(1.0, at(0));
        rule.look(0.3, at(400));
        rule.look(1.0, at(800));
        rule.look(1.0, at(1500));
        assert!(!rule.hidden);
        rule.look(0.95, at(1900));
        assert!(rule.hidden);
        rule.look(0.5, at(1917));
        assert!(!rule.hidden);
    }

    struct Screen {
        judge: Judge,
        start: Instant,
        visible: bool,
    }

    impl Screen {
        fn new() -> Self {
            Self {
                judge: Judge::default(),
                start: Instant::now(),
                visible: false,
            }
        }

        /// The flag as Windows gives it: also set by our own overlay.
        fn at(&mut self, ms: u64, protected: bool, share: f32, front: u64) -> Advice {
            let advice = self.judge.look(
                Sight {
                    now: self.start + Duration::from_millis(ms),
                    visible: self.visible,
                    flag: Some(protected || self.visible),
                    share: Some(share),
                    black: share > 0.8,
                },
                || Front {
                    number: front,
                    closed: false,
                },
            );
            self.visible = advice == Advice::Show;
            advice
        }
    }

    #[test]
    fn our_own_overlay_is_not_protected_video() {
        let mut screen = Screen::new();
        for ms in (0..5000).step_by(10) {
            assert_eq!(screen.at(ms, false, 0.01, 1), Advice::Show);
        }
    }

    #[test]
    fn black_bars_cost_three_short_looks_per_film() {
        let mut screen = Screen::new();
        let peeks = (0..60_000)
            .step_by(10)
            .filter(|ms| screen.at(*ms, false, 0.25, 1) == Advice::Peek)
            .count();
        assert_eq!(peeks, 3 * 22);
        assert!((60_000..63_000)
            .step_by(10)
            .any(|ms| screen.at(ms, false, 0.25, 2) == Advice::Peek));
    }

    #[test]
    fn protected_video_in_a_window_is_found_and_left() {
        let mut screen = Screen::new();
        let aside = Advice::Aside(Phase::Protected);
        for ms in (0..1000).step_by(10) {
            assert_eq!(screen.at(ms, false, 0.0, 1), Advice::Show);
        }
        // Only the pictures in which the video itself changes carry the sign
        for ms in (1000..3000).step_by(10) {
            screen.at(ms, ms % 40 == 0, 0.4, 1);
        }
        for ms in (3000..6000).step_by(10) {
            assert_eq!(screen.at(ms, ms % 40 == 0, 0.4, 1), aside);
        }
        assert_eq!(screen.at(6000, false, 0.0, 1), Advice::Show);
    }

    #[test]
    fn a_paused_protected_video_is_found_again() {
        let mut screen = Screen::new();
        for ms in (0..3000).step_by(10) {
            screen.at(ms, true, 0.4, 1);
        }
        for ms in (3000..20_000).step_by(10) {
            screen.at(ms, false, 0.4, 1);
        }
        for ms in (20_000..27_000).step_by(10) {
            screen.at(ms, true, 0.4, 1);
        }
        let aside = Advice::Aside(Phase::Protected);
        assert_eq!(screen.at(27_000, true, 0.4, 1), aside);
    }

    #[test]
    fn a_small_excluded_window_changes_nothing() {
        let mut screen = Screen::new();
        for ms in (0..3000).step_by(10) {
            assert_eq!(screen.at(ms, true, 0.01, 1), Advice::Show);
        }
    }
}
