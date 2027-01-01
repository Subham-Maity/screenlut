//! Small steps on one pixel. Values are sRGB-encoded, 0 to 1, unless the name says linear.

use super::Rgb;

pub fn decode(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn encode(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Brightness as the eye sees it, close enough on encoded values.
pub fn luma(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

pub fn clamp(c: Rgb) -> Rgb {
    c.map(|v| v.clamp(0.0, 1.0))
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// Stops of light, done in linear light like a camera does it.
pub fn exposure(c: Rgb, stops: f32) -> Rgb {
    if stops == 0.0 {
        return c;
    }
    let gain = stops.exp2();
    c.map(|v| encode(decode(v.max(0.0)) * gain).min(1.0))
}

/// Warmth moves between blue and orange, tint between green and magenta. Both from -1 to 1.
/// The brightness of a grey pixel stays the same.
pub fn balance(c: Rgb, warmth: f32, tint: f32) -> Rgb {
    if warmth == 0.0 && tint == 0.0 {
        return c;
    }
    let gain = [
        1.0 + 0.28 * warmth + 0.10 * tint,
        1.0 - 0.16 * tint,
        1.0 - 0.38 * warmth + 0.10 * tint,
    ];
    let level = luma(gain);
    [0, 1, 2].map(|i| encode(decode(c[i].max(0.0)) * gain[i] / level).min(1.0))
}

/// A soft S-curve around `pivot`. Black and white stay where they are.
/// `amount` from -1 to 1 always gives a rising curve.
pub fn contrast(c: Rgb, amount: f32, pivot: f32) -> Rgb {
    let k = amount.clamp(-1.0, 1.0) * 1.5;
    c.map(|v| v + k * v * (1.0 - v) * (v - pivot))
}

/// Brighter middle tones above 0, darker ones below. Black and white stay. From -1 to 1.
pub fn gamma(c: Rgb, amount: f32) -> Rgb {
    if amount == 0.0 {
        return c;
    }
    let power = (-amount * 0.8).exp2();
    c.map(|v| v.max(0.0).powf(power))
}

/// Opens or closes only the dark or only the bright part. Both from -1 to 1.
pub fn tones(c: Rgb, shadows: f32, highlights: f32) -> Rgb {
    c.map(|v| {
        let dark = v * (1.0 - v).powi(3);
        let bright = (1.0 - v) * v.powi(3);
        v + 0.9 * (shadows * dark + highlights * bright)
    })
}

/// Moves the darkest and the brightest point. Both from -1 to 1.
pub fn levels(c: Rgb, blacks: f32, whites: f32) -> Rgb {
    let low = 0.15 * blacks;
    let high = 1.0 + 0.2 * whites;
    c.map(|v| {
        // Below 0 the darkest greys become black. Above it black becomes grey.
        let v = if low < 0.0 {
            ((v + low) / (1.0 + low)).max(0.0)
        } else {
            low + v * (1.0 - low)
        };
        (v * high).min(1.0)
    })
}

/// Less or more of red, green and blue, in linear light. From -1 to 1.
pub fn gains(c: Rgb, amounts: Rgb) -> Rgb {
    if amounts == [0.0; 3] {
        return c;
    }
    [0, 1, 2].map(|i| encode(decode(c[i].max(0.0)) * (amounts[i] * 0.6).exp2()).min(1.0))
}

pub fn saturation(c: Rgb, amount: f32) -> Rgb {
    let y = luma(c);
    c.map(|v| y + (v - y) * amount)
}

/// Lifts black to `amount` and keeps white.
pub fn fade(c: Rgb, amount: f32) -> Rgb {
    c.map(|v| amount + v * (1.0 - amount))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_never_turn_back() {
        for amount in [-1.0, -0.5, 0.5, 1.0] {
            for pivot in [0.35, 0.5, 0.6] {
                let mut last = -1.0;
                for i in 0..=200 {
                    let v = contrast([i as f32 / 200.0; 3], amount, pivot)[0];
                    assert!(v >= last - 1e-5, "{amount} {pivot} turns back at {i}");
                    assert!((-1e-5..=1.0 + 1e-5).contains(&v));
                    last = v;
                }
            }
        }
    }

    #[test]
    fn encoding_goes_both_ways() {
        for i in 0..=100 {
            let v = i as f32 / 100.0;
            assert!((encode(decode(v)) - v).abs() < 1e-4);
        }
    }

    #[test]
    fn white_balance_keeps_the_brightness_of_grey() {
        let grey = decode(0.5);
        for (warmth, tint) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.5, -1.0)] {
            let c = balance([0.5; 3], warmth, tint).map(decode);
            assert!((luma(c) - grey).abs() < 0.002, "{warmth} {tint}");
        }
    }
}
