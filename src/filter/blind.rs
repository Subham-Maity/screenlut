//! Is the capture black although the screen isn't? That happened after HDR was switched: every
//! picture was empty, and the filter covered the whole screen with nothing. So a screen that stays
//! black is looked at a second time, in the oldest way that Windows has.

use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::*;

const WIDTH: usize = 64;
const HEIGHT: usize = 36;
/// How much of the picture has to be black, and for how long
const ALL: f32 = 0.999;
const TIME: Duration = Duration::from_secs(2);
/// A dark film can be right, so later looks are rare
const AGAIN: Duration = Duration::from_secs(10);
/// This bright, from 0 to 255, and this many points: there is something
const BRIGHT: u8 = 24;
const ENOUGH: usize = WIDTH * HEIGHT / 100;

#[derive(Default)]
pub struct Blind {
    black_since: Option<Instant>,
    looked: Option<Instant>,
}

impl Blind {
    /// Completely black, and nobody has compared it with the screen yet.
    pub fn is_unsure(&self) -> bool {
        self.black_since.is_some() && self.looked.is_none()
    }

    /// True when the capture has to be opened again. `bright` counts the bright points of the real
    /// screen and is only asked when it matters.
    pub fn is(&mut self, now: Instant, share: f32, bright: impl FnOnce() -> usize) -> bool {
        if share < ALL {
            *self = Self::default();
            return false;
        }
        let since = *self.black_since.get_or_insert(now);
        if now - since < TIME || self.looked.is_some_and(|at| now - at < AGAIN) {
            return false;
        }
        self.looked = Some(now);
        bright() >= ENOUGH
    }
}

/// Our own overlay is left out here too, and protected video is black as well.
pub fn bright_points(area: RECT) -> usize {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: WIDTH as i32,
            biHeight: HEIGHT as i32,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let mut count = 0;
        if let Ok(bitmap) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(memory, bitmap.into());
            SetStretchBltMode(memory, COLORONCOLOR);
            let copied = StretchBlt(
                memory,
                0,
                0,
                WIDTH as i32,
                HEIGHT as i32,
                Some(screen),
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                SRCCOPY,
            );
            let _ = GdiFlush();
            if copied.as_bool() {
                let points = std::slice::from_raw_parts(bits.cast::<[u8; 4]>(), WIDTH * HEIGHT);
                let bright = |p: &&[u8; 4]| p[..3].iter().any(|c| *c > BRIGHT);
                count = points.iter().filter(bright).count();
            }
            SelectObject(memory, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_black_capture_of_a_bright_screen_is_blind() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut blind = Blind::default();
        assert!(!blind.is(at(0), 1.0, || unreachable!()));
        assert!(!blind.is(at(1900), 1.0, || unreachable!()));
        assert!(blind.is_unsure());
        // A dark film: the screen is black too, and nobody looks again for a while
        assert!(!blind.is(at(2000), 1.0, || 0));
        assert!(!blind.is_unsure());
        assert!(!blind.is(at(9000), 1.0, || unreachable!()));
        assert!(blind.is(at(12_000), 1.0, || WIDTH * HEIGHT));
        // One bright part in the capture is enough to trust it
        assert!(!blind.is(at(30_000), 0.9, || unreachable!()));
        assert!(!blind.is(at(31_000), 1.0, || unreachable!()));
    }
}
