//! A filter written as a few numbers instead of a table. The starter filters are made this way.

use super::lut::{Lut3d, SIZE};
use super::{ops, Rgb};
use serde::{Deserialize, Serialize};

fn half() -> f32 {
    0.5
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub about: String,
    /// Stops of light
    #[serde(default)]
    pub exposure: f32,
    /// -1 to 1
    #[serde(default)]
    pub warmth: f32,
    /// -1 green to 1 magenta
    #[serde(default)]
    pub tint: f32,
    /// -1 to 1
    #[serde(default)]
    pub contrast: f32,
    /// The brightness that contrast leaves alone
    #[serde(default = "half")]
    pub pivot: f32,
    /// 1 is unchanged, 0 is black and white
    #[serde(default = "one")]
    pub saturation: f32,
    /// Harsh, silvery contrast with little colour, 0 to 1
    #[serde(default)]
    pub silver: f32,
    /// How far black is lifted
    #[serde(default)]
    pub fade: f32,
    /// Colours added to dark, middle and bright parts
    #[serde(default)]
    pub shadows: Rgb,
    #[serde(default)]
    pub middle: Rgb,
    #[serde(default)]
    pub highlights: Rgb,
    /// Effects that are not colour, in percent
    #[serde(default)]
    pub clarity: f32,
    #[serde(default)]
    pub vignette: f32,
    #[serde(default)]
    pub grain: f32,
}

impl Recipe {
    pub fn apply(&self, c: Rgb) -> Rgb {
        let mut c = ops::exposure(c, self.exposure);
        c = ops::balance(c, self.warmth, self.tint);
        c = ops::contrast(c, self.contrast, self.pivot);
        if self.silver > 0.0 {
            let y = ops::luma(c);
            let hard = ops::contrast(ops::mix(c, [y; 3], 0.55), 0.8, 0.45);
            c = ops::mix(c, hard, self.silver);
        }
        c = ops::saturation(c, self.saturation);
        let y = ops::luma(c).clamp(0.0, 1.0);
        // True black gets no colour, so the bars above and below a film stay black
        let dark = (1.0 - y) * (1.0 - y) * (y * 7.0).min(1.0);
        let mid = 4.0 * y * (1.0 - y);
        let bright = y * y;
        c = [0, 1, 2].map(|i| {
            c[i] + self.shadows[i] * dark + self.middle[i] * mid + self.highlights[i] * bright
        });
        ops::clamp(ops::fade(c, self.fade))
    }

    pub fn lut(&self) -> Lut3d {
        Lut3d::from_fn(SIZE, |c| self.apply(c))
    }
}
