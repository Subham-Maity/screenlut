//! Changes that only touch one colour of the picture, such as the green of leaves.

use super::{ops, Rgb};
use serde::{Deserialize, Serialize};

pub const NAMES: [&str; 6] = ["Red", "Yellow", "Green", "Cyan", "Blue", "Magenta"];

/// Each from -100 to 100.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct One {
    /// Towards the previous or the next colour of the list
    pub shade: i32,
    pub strength: i32,
    pub light: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Six(pub [One; 6]);

impl Six {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Greys never change. A colour between two of the six gets a part of both.
    pub fn apply(&self, c: Rgb) -> Rgb {
        let most = c[0].max(c[1]).max(c[2]);
        let span = most - c[0].min(c[1]).min(c[2]);
        if span < 1e-5 || self.is_default() {
            return c;
        }
        // 0 is red, 1 yellow, 2 green and so on
        let place = if most == c[0] {
            ((c[1] - c[2]) / span).rem_euclid(6.0)
        } else if most == c[1] {
            (c[2] - c[0]) / span + 2.0
        } else {
            (c[0] - c[1]) / span + 4.0
        };
        let part = place.fract();
        let first = place as usize % 6;
        let (a, b) = (self.0[first], self.0[(first + 1) % 6]);
        let mixed = |f: fn(One) -> i32| (f(a) as f32 * (1.0 - part) + f(b) as f32 * part) / 100.0;

        // Hardly coloured pixels are mostly noise, so they move less
        let sure = (span * 8.0).min(1.0);
        let turned = turn(c, mixed(|o| o.shade) * sure * 30f32.to_radians());
        let c = ops::saturation(turned, 1.0 + mixed(|o| o.strength) * sure);
        let light = mixed(|o| o.light) * 0.45 * span;
        c.map(|v| v * (1.0 + light) + 0.25 * light * v * (1.0 - v))
    }
}

/// Turns a colour around the grey line. The sum of the three stays the same.
fn turn(c: Rgb, angle: f32) -> Rgb {
    let (sin, cos) = angle.sin_cos();
    let mean = (c[0] + c[1] + c[2]) / 3.0;
    let side = sin / 3f32.sqrt();
    [0, 1, 2].map(|i| {
        let (next, after) = (c[(i + 1) % 3], c[(i + 2) % 3]);
        mean + (c[i] - mean) * cos + (after - next) * side
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_chosen_colour_changes() {
        let mut six = Six::default();
        six.0[2].strength = -100;
        let leaf = six.apply([0.2, 0.6, 0.2]);
        assert!(leaf[1] - leaf[0] < 0.01, "{leaf:?}");
        assert_eq!(six.apply([0.5; 3]), [0.5; 3]);
        let coat = [0.7, 0.2, 0.2];
        for (a, b) in six.apply(coat).iter().zip(coat) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn shades_turn_towards_the_next_colour() {
        let mut six = Six::default();
        six.0[0].shade = 100;
        let c = six.apply([0.8, 0.1, 0.1]);
        assert!(c[1] > c[2], "red turns towards yellow: {c:?}");
    }
}
