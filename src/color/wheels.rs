//! Colour wheels for dark, middle and bright parts, as colour editors have them.
//! A wheel adds the colour its point is dragged to. Opposite colours cancel each other.

use super::{ops, Rgb};
use serde::{Deserialize, Serialize};

/// The point runs from -100 to 100 in both directions, up is positive. 0 in the middle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wheel {
    pub x: i32,
    pub y: i32,
    /// Darker below 0, brighter above
    pub light: i32,
}

/// Where red is, in degrees from the right. The same place as in video editors.
const RED: f32 = 103.0;

const NAMES: [&str; 12] = [
    "Red", "Orange", "Yellow", "Lime", "Green", "Mint", "Cyan", "Azure", "Blue", "Violet",
    "Magenta", "Pink",
];

/// The colour of a direction on the wheel, as bright as possible.
pub fn hue_at(degrees: f32) -> Rgb {
    let h = (degrees - RED).rem_euclid(360.0) / 60.0;
    [0.0, 4.0, 2.0].map(|shift: f32| {
        let v = ((h + shift).rem_euclid(6.0) - 3.0).abs() - 1.0;
        v.clamp(0.0, 1.0)
    })
}

impl Wheel {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// How far the point is from the middle, 0 to 1.
    fn amount(&self) -> f32 {
        ((self.x * self.x + self.y * self.y) as f32)
            .sqrt()
            .min(100.0)
            / 100.0
    }

    fn degrees(&self) -> f32 {
        (self.y as f32).atan2(self.x as f32).to_degrees()
    }

    /// "Orange 24", or nothing when the point is in the middle.
    pub fn name(&self) -> Option<String> {
        let amount = (self.amount() * 100.0).round() as i32;
        let hue = (self.degrees() - RED).rem_euclid(360.0);
        let name = NAMES[(hue / 30.0).round() as usize % NAMES.len()];
        (amount > 0).then(|| format!("{name} {amount}"))
    }

    /// What is added to red, green and blue, each from -1 to 1. The brightness stays the same
    /// unless `light` is set.
    fn push(&self) -> Rgb {
        let hue = hue_at(self.degrees());
        let (amount, y) = (self.amount(), ops::luma(hue));
        let light = self.light as f32 / 100.0;
        hue.map(|v| ((v - y) * amount + light).clamp(-1.0, 1.0))
    }
}

/// All four wheels, in the order in which they work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wheels {
    #[serde(skip_serializing_if = "Wheel::is_default")]
    pub all: Wheel,
    #[serde(skip_serializing_if = "Wheel::is_default")]
    pub shadows: Wheel,
    #[serde(skip_serializing_if = "Wheel::is_default")]
    pub middle: Wheel,
    #[serde(skip_serializing_if = "Wheel::is_default")]
    pub highlights: Wheel,
}

impl Wheels {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn each_mut(&mut self) -> [&mut Wheel; 4] {
        [
            &mut self.shadows,
            &mut self.middle,
            &mut self.highlights,
            &mut self.all,
        ]
    }

    pub fn apply(&self, c: Rgb) -> Rgb {
        if self.is_default() {
            return c;
        }
        let mut c = ops::gains(c, self.all.push());
        let y = ops::luma(c).clamp(0.0, 1.0);
        // Black stays black, so the bars above and below a film get no colour
        for (wheel, part) in [
            (&self.shadows, 0.96 * y * (1.0 - y).powi(3)),
            (&self.middle, 0.88 * y * (1.0 - y)),
            (&self.highlights, 0.4 * y * y),
        ] {
            let push = wheel.push();
            c = [0, 1, 2].map(|i| c[i] + push[i] * part);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheel(x: i32, y: i32) -> Wheel {
        Wheel { x, y, light: 0 }
    }

    #[test]
    fn colours_are_where_editors_have_them() {
        // Red is at the top, a little to the left. Cyan is opposite.
        assert!(wheel(-10, 50).name().unwrap().starts_with("Red"));
        assert!(wheel(10, -50).name().unwrap().starts_with("Cyan"));
        assert_eq!(hue_at(RED), [1.0, 0.0, 0.0]);
        assert_eq!(hue_at(RED + 120.0), [0.0, 1.0, 0.0]);
        assert_eq!(Wheel::default().name(), None);
    }

    #[test]
    fn a_wheel_colours_its_own_part() {
        let t = Wheels {
            shadows: wheel(0, 100),
            ..Default::default()
        };
        let red = |v: f32| t.apply([v; 3])[0] - v;
        assert!(red(0.25) > 0.05);
        assert!(red(0.9) < 0.01);
        assert_eq!(t.apply([0.0; 3]), [0.0; 3]);
    }

    #[test]
    fn colour_alone_keeps_the_brightness() {
        for (x, y) in [(100, 0), (0, 100), (-70, 70), (0, -100)] {
            let t = Wheels {
                middle: wheel(x, y),
                ..Default::default()
            };
            assert!((ops::luma(t.apply([0.5; 3])) - 0.5).abs() < 1e-3);
        }
    }
}
