//! Where is the picture completely black? Protected video is captured like that.

use super::gpu::{Gpu, DRAWN};
use super::renderer::{read_rows, Renderer, Scene};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8_UNORM;

const WIDTH: usize = 64;
const HEIGHT: usize = 36;
/// How often a normal picture is looked at
const PAUSE: Duration = Duration::from_millis(250);

/// A part of the picture, in fields of the small copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Area {
    fn size(&self) -> usize {
        (self.right - self.left) * (self.bottom - self.top)
    }

    /// A video is never as flat or as narrow as the black bars around a film.
    fn could_be_video(&self) -> bool {
        (self.right - self.left) * 10 >= WIDTH * 3 && (self.bottom - self.top) * 10 >= HEIGHT * 3
    }

    /// One field of difference is only rounding.
    pub fn is_like(&self, other: &Area) -> bool {
        self.left.abs_diff(other.left) <= 1
            && self.top.abs_diff(other.top) <= 1
            && self.right.abs_diff(other.right) <= 1
            && self.bottom.abs_diff(other.bottom) <= 1
    }

    /// The middle, from 0 to 1 in both directions.
    pub fn middle(&self) -> (f32, f32) {
        (
            (self.left + self.right) as f32 / 2.0 / WIDTH as f32,
            (self.top + self.bottom) as f32 / 2.0 / HEIGHT as f32,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// How much of the picture is black, from 0 to 1
    pub share: f32,
    /// A black field without a single bright point that is large enough for a video
    pub field: Option<Area>,
}

/// Looks at a tiny copy of the picture, without ever waiting for the graphics card.
pub struct BlackWatch {
    target: ID3D11RenderTargetView,
    texture: ID3D11Texture2D,
    copy: ID3D11Texture2D,
    asked: bool,
    last: Instant,
    seen: Option<Seen>,
}

impl BlackWatch {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let (width, height) = (WIDTH as u32, HEIGHT as u32);
        let texture = gpu.texture(width, height, DXGI_FORMAT_R8_UNORM, DRAWN)?;
        Ok(Self {
            target: gpu.target(&texture)?,
            copy: gpu.readable(width, height, DXGI_FORMAT_R8_UNORM)?,
            texture,
            asked: false,
            last: Instant::now(),
            seen: None,
        })
    }

    /// `often` is for while the filter is hidden: it should be back at once.
    pub fn picture(
        &mut self,
        renderer: &mut Renderer,
        picture: &ID3D11Texture2D,
        scene: &Scene,
        often: bool,
    ) -> Result<()> {
        if self.asked || (!often && self.last.elapsed() < PAUSE) {
            return Ok(());
        }
        let size = (WIDTH as u32, HEIGHT as u32);
        renderer.draw_probe(picture, &self.target, scene, size)?;
        unsafe {
            let context = &renderer.gpu().context;
            context.CopyResource(&self.copy, &self.texture);
        }
        self.asked = true;
        self.last = Instant::now();
        Ok(())
    }

    /// What the last look showed. `None` until the first one is ready.
    pub fn seen(&mut self, gpu: &Gpu) -> Option<Seen> {
        if self.asked {
            let flags = D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32;
            if let Ok(pixels) = read_rows(gpu, &self.copy, WIDTH, HEIGHT, flags) {
                self.asked = false;
                self.seen = Some(judge(&pixels));
            }
        }
        self.seen
    }
}

fn judge(pixels: &[u8]) -> Seen {
    let black = pixels.iter().filter(|p| **p == 0).count();
    Seen {
        share: black as f32 / pixels.len().max(1) as f32,
        field: largest_field(pixels),
    }
}

/// The largest black rectangle. Row by row: how many black fields stand above each other, and how
/// far does each such column reach to both sides?
fn largest_field(pixels: &[u8]) -> Option<Area> {
    let mut high = [0usize; WIDTH];
    let mut best: Option<Area> = None;
    for (y, row) in pixels.as_chunks::<WIDTH>().0.iter().enumerate() {
        for (h, p) in high.iter_mut().zip(row) {
            *h = if *p == 0 { *h + 1 } else { 0 };
        }
        for x in 0..WIDTH {
            let h = high[x];
            if h == 0 || (x > 0 && high[x - 1] == h) {
                continue;
            }
            let left = (0..x).rev().find(|i| high[*i] < h).map_or(0, |i| i + 1);
            let right = (x..WIDTH).find(|i| high[*i] < h).unwrap_or(WIDTH);
            let area = Area {
                left,
                top: y + 1 - h,
                right,
                bottom: y + 1,
            };
            if area.could_be_video() && best.is_none_or(|b| area.size() > b.size()) {
                best = Some(area);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(black: impl Fn(usize, usize) -> bool) -> Seen {
        let mut pixels = vec![255u8; WIDTH * HEIGHT];
        for (i, p) in pixels.iter_mut().enumerate() {
            if black(i % WIDTH, i / WIDTH) {
                *p = 0;
            }
        }
        judge(&pixels)
    }

    #[test]
    fn the_bars_around_a_film_are_no_video() {
        // Above and below, as in the cinema
        let wide = screen(|_, y| !(5..31).contains(&y));
        assert!(wide.share > 0.25 && wide.field.is_none());
        // Left and right, as in an old film
        assert!(screen(|x, _| !(10..54).contains(&x)).field.is_none());
        // A player in a window, with bars on all four sides
        let all = screen(|x, y| !(8..56).contains(&x) || !(5..31).contains(&y));
        assert!(all.field.is_none());
    }

    #[test]
    fn a_black_video_in_a_window_is_found() {
        let seen = screen(|x, y| (10..50).contains(&x) && (6..28).contains(&y));
        let field = seen.field.unwrap();
        assert_eq!(
            (field.left, field.top, field.right, field.bottom),
            (10, 6, 50, 28)
        );
        let (x, y) = field.middle();
        assert!((x - 0.47).abs() < 0.01 && (y - 0.47).abs() < 0.01);
    }

    #[test]
    fn one_bright_point_splits_a_dark_scene() {
        // Dark, but with lights everywhere, as at night
        assert!(screen(|x, y| x % 9 != 0 || y % 7 != 0).field.is_none());
        assert_eq!(screen(|_, _| true).share, 1.0);
    }
}
