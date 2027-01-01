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
            rule: BlackRule::default(),
        })
    }

    pub fn picture(&mut self, renderer: &mut Renderer, picture: &ID3D11Texture2D, scene: &Scene) -> Result<()> {
        // While the filter is hidden, every picture counts: it should be back at once
        if self.asked || (!self.rule.hidden && self.last.elapsed() < PAUSE) {
            return Ok(());
        }
        renderer.draw_probe(picture, &self.target, scene, SIZE)?;
        unsafe { renderer.gpu().context.CopyResource(&self.copy, &self.texture) };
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
                self.rule.look(black as f32 / pixels.len() as f32, Instant::now());
            }
        }
        self.rule.hidden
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

/// Windows tells directly, or the picture is black.
pub fn reason(flag: bool, black: bool) -> Option<Phase> {
    match (flag, black) {
        (true, _) => Some(Phase::Protected),
        (_, true) => Some(Phase::Black),
        _ => None,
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
}
