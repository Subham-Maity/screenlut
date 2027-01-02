//! A small picture with a filter on it, calculated without the graphics card. For previews.

use super::lut::Lut3d;
use super::tweak::Effects;
use super::{ops, scene, Rgb};

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 3]>,
}

/// One point of the softened picture for this many pixels
const CELL: usize = 4;

impl Picture {
    /// `None` when the number of pixels doesn't fit the size.
    pub fn new(width: usize, height: usize, pixels: Vec<[u8; 3]>) -> Option<Self> {
        (width > 0 && pixels.len() == width * height).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn sample(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: scene::paint(width, height),
        }
    }

    /// The same steps as in `sdr.hlsl`.
    pub fn filtered(&self, lut: &Lut3d, effects: &Effects, strength: f32) -> Self {
        let soft = (effects.clarity != 0.0).then(|| self.softened());
        let size = [self.width as f32, self.height as f32];
        let pixels = self.pixels.iter().enumerate().map(|(i, pixel)| {
            let (col, row) = (i % self.width, i / self.width);
            let plain = pixel.map(|v| v as f32 / 255.0);
            let mut c = lut.sample(plain);
            let y = ops::luma(plain);
            if let Some(soft) = &soft {
                let near = soft[row / CELL * self.width.div_ceil(CELL) + col / CELL];
                let more = effects.clarity * 0.8 * (y - near) * 4.0 * y * (1.0 - y);
                c = c.map(|v| v + more);
            }
            let shade = 1.0 - 0.6 * effects.vignette * corner([col as f32, row as f32], size);
            let noise = (scatter(i) - 0.5) * effects.grain * 0.26 * (y * (1.0 - y)).max(0.0).sqrt();
            c = c.map(|v| v * shade + noise);
            ops::mix(plain, c, strength).map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        });
        Self {
            pixels: pixels.collect(),
            ..*self
        }
    }

    /// Brightness of the picture, coarse and blurred.
    fn softened(&self) -> Vec<f32> {
        let (w, h) = (self.width.div_ceil(CELL), self.height.div_ceil(CELL));
        let mut sums = vec![(0.0, 0.0); w * h];
        for (i, pixel) in self.pixels.iter().enumerate() {
            let cell = &mut sums[i / self.width / CELL * w + i % self.width / CELL];
            cell.0 += ops::luma(pixel.map(|v| v as f32 / 255.0) as Rgb);
            cell.1 += 1.0;
        }
        let mut soft: Vec<f32> = sums.into_iter().map(|(sum, n)| sum / n).collect();
        for _ in 0..2 {
            for (step, along, across) in [(1, w, h), (w, h, w)] {
                let old = soft.clone();
                for line in 0..across {
                    let start = if step == 1 { line * w } else { line };
                    for at in 0..along {
                        let low = at.saturating_sub(2);
                        let high = (at + 2).min(along - 1);
                        let sum: f32 = (low..=high).map(|k| old[start + k * step]).sum();
                        soft[start + at * step] = sum / (high - low + 1) as f32;
                    }
                }
            }
        }
        soft
    }
}

fn corner(at: [f32; 2], size: [f32; 2]) -> f32 {
    let x = (at[0] + 0.5) / size[0] - 0.5;
    let y = ((at[1] + 0.5) / size[1] - 0.5) * 0.86;
    let t = (((x * x + y * y).sqrt() - 0.28) / 0.44).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The same even noise every time, 0 to 1.
fn scatter(i: usize) -> f32 {
    let mut v = (i as u32).wrapping_mul(0x9E37_79B9);
    v = (v ^ v >> 15).wrapping_mul(0x85EB_CA6B);
    (v ^ v >> 13) as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_filter_changes_nothing() {
        let p = Picture::sample(64, 36);
        let none = Effects::default();
        assert_eq!(p.filtered(&Lut3d::identity(), &none, 1.0), p);
        let dark = Lut3d::from_fn(5, |_| [0.0; 3]);
        assert_eq!(p.filtered(&dark, &none, 0.0), p);
        assert!(p
            .filtered(&dark, &none, 1.0)
            .pixels
            .iter()
            .all(|c| *c == [0; 3]));
    }

    #[test]
    fn effects_work_at_any_size() {
        let all = Effects {
            clarity: 1.0,
            vignette: 1.0,
            grain: 0.0,
        };
        for (w, h) in [(1, 1), (3, 5), (65, 37)] {
            let p = Picture::new(w, h, vec![[128; 3]; w * h]).unwrap();
            let out = p.filtered(&Lut3d::identity(), &all, 1.0);
            assert!(out.pixels[0][0] <= 128);
        }
        assert!(Picture::new(2, 2, vec![[0; 3]; 3]).is_none());
    }
}
