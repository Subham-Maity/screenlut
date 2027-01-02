//! The user's own changes on top of a filter. They are kept as numbers and never baked into a file.

use super::lut::Lut3d;
use super::six::Six;
use super::wheels::Wheels;
use super::{ops, Rgb};
use serde::{Deserialize, Serialize};

/// Every value runs from -100 to 100 and 0 means unchanged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tweaks {
    #[serde(skip_serializing_if = "zero")]
    pub brightness: i32,
    #[serde(skip_serializing_if = "zero")]
    pub contrast: i32,
    #[serde(skip_serializing_if = "zero")]
    pub gamma: i32,
    #[serde(skip_serializing_if = "zero")]
    pub highlights: i32,
    #[serde(skip_serializing_if = "zero")]
    pub shadows: i32,
    #[serde(skip_serializing_if = "zero")]
    pub whites: i32,
    #[serde(skip_serializing_if = "zero")]
    pub blacks: i32,
    #[serde(skip_serializing_if = "zero")]
    pub red: i32,
    #[serde(skip_serializing_if = "zero")]
    pub green: i32,
    #[serde(skip_serializing_if = "zero")]
    pub blue: i32,
    #[serde(skip_serializing_if = "zero")]
    pub saturation: i32,
    #[serde(skip_serializing_if = "zero")]
    pub warmth: i32,
    #[serde(skip_serializing_if = "zero")]
    pub tint: i32,
    #[serde(skip_serializing_if = "zero")]
    pub clarity: i32,
    #[serde(skip_serializing_if = "zero")]
    pub vignette: i32,
    #[serde(skip_serializing_if = "zero")]
    pub grain: i32,
    #[serde(skip_serializing_if = "Wheels::is_default")]
    pub wheels: Wheels,
    /// One colour at a time
    #[serde(skip_serializing_if = "Six::is_default")]
    pub six: Six,
}

fn zero(v: &i32) -> bool {
    *v == 0
}

impl Tweaks {
    pub fn all_mut(&mut self) -> Vec<&mut i32> {
        let mut all = vec![
            &mut self.brightness,
            &mut self.contrast,
            &mut self.gamma,
            &mut self.highlights,
            &mut self.shadows,
            &mut self.whites,
            &mut self.blacks,
            &mut self.red,
            &mut self.green,
            &mut self.blue,
            &mut self.saturation,
            &mut self.warmth,
            &mut self.tint,
            &mut self.clarity,
            &mut self.vignette,
            &mut self.grain,
        ];
        for wheel in self.wheels.each_mut() {
            all.extend([&mut wheel.x, &mut wheel.y, &mut wheel.light]);
        }
        for one in &mut self.six.0 {
            all.extend([&mut one.shade, &mut one.strength, &mut one.light]);
        }
        all
    }

    /// Values from a file can be anything.
    pub fn limited(mut self) -> Self {
        for v in self.all_mut() {
            *v = (*v).clamp(-100, 100);
        }
        self
    }

    /// One set of changes on top of another.
    pub fn plus(mut self, mut other: Tweaks) -> Self {
        for (a, b) in self.all_mut().into_iter().zip(other.all_mut()) {
            *a += *b;
        }
        self.limited()
    }

    pub fn apply(&self, c: Rgb) -> Rgb {
        let part = |v: i32| v as f32 / 100.0;
        let mut c = ops::exposure(c, part(self.brightness));
        c = ops::gains(c, [self.red, self.green, self.blue].map(part));
        c = ops::balance(c, part(self.warmth) * 0.6, part(self.tint) * 0.6);
        c = ops::gamma(c, part(self.gamma));
        c = ops::tones(c, part(self.shadows), part(self.highlights));
        c = ops::contrast(c, part(self.contrast) * 0.9, 0.45);
        c = ops::levels(c, part(self.blacks), part(self.whites));
        c = self.wheels.apply(c);
        c = ops::saturation(c, 1.0 + part(self.saturation));
        ops::clamp(self.six.apply(ops::clamp(c)))
    }

    /// True when a changed table is needed.
    pub fn changes_colour(&self) -> bool {
        let only_colour = Self {
            clarity: 0,
            vignette: 0,
            grain: 0,
            ..*self
        };
        only_colour != Self::default()
    }

    pub fn on(&self, lut: &Lut3d) -> Lut3d {
        if self.changes_colour() {
            lut.then(|c| self.apply(c))
        } else {
            lut.clone()
        }
    }
}

/// The effects a table can't hold, from 0 to 1. Clarity can be negative, which softens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub clarity: f32,
    pub vignette: f32,
    pub grain: f32,
}

impl Effects {
    pub fn with(self, t: &Tweaks) -> Self {
        let add = |base: f32, change: i32, low: f32| (base + change as f32 / 100.0).clamp(low, 1.0);
        Self {
            clarity: add(self.clarity, t.clarity, -1.0),
            vignette: add(self.vignette, t.vignette, 0.0),
            grain: add(self.grain, t.grain, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_change_keeps_the_picture() {
        let t = Tweaks::default();
        for c in [[0.0; 3], [0.2, 0.5, 0.9], [1.0; 3]] {
            for (a, b) in t.apply(c).iter().zip(c) {
                assert!((a - b).abs() < 1e-5);
            }
        }
        assert_eq!(serde_json::to_string(&t).unwrap(), "{}");
    }

    #[test]
    fn only_changed_values_are_saved() {
        let t = Tweaks {
            warmth: 12,
            ..Default::default()
        };
        assert_eq!(serde_json::to_string(&t).unwrap(), "{\"warmth\":12}");
    }

    #[test]
    fn values_from_a_file_are_limited() {
        let t: Tweaks = serde_json::from_str("{\"grain\":9000,\"tint\":-500}").unwrap();
        let t = t.limited();
        assert_eq!((t.grain, t.tint), (100, -100));
        let e = Effects {
            vignette: 0.5,
            ..Default::default()
        };
        assert_eq!(
            e.with(&Tweaks {
                vignette: -80,
                ..Default::default()
            })
            .vignette,
            0.0
        );
    }

    #[test]
    fn everything_stays_in_range() {
        for v in [-100, 100] {
            let mut t = Tweaks::default();
            t.all_mut().into_iter().for_each(|x| *x = v);
            for c in [[0.0; 3], [1.0; 3], [1.0, 0.0, 0.0], [0.3, 0.6, 0.1]] {
                assert!(t.apply(c).iter().all(|v| (0.0..=1.0).contains(v)));
            }
        }
    }

    #[test]
    fn a_grey_ramp_always_rises() {
        for which in 0..Tweaks::default().all_mut().len() {
            for v in [-100, 100] {
                let mut t = Tweaks::default();
                *t.all_mut()[which] = v;
                let ramp: Vec<Rgb> = (0..=64).map(|i| t.apply([i as f32 / 64.0; 3])).collect();
                for pair in ramp.windows(2) {
                    for i in 0..3 {
                        assert!(pair[1][i] >= pair[0][i] - 1e-5, "{which} {v}");
                    }
                }
            }
        }
    }
}
