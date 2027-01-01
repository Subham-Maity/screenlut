//! A small painted picture for previews: sky, sun, hills, water, skin and a few colours.
//! It is made from sums, so no photo and nobody's rights are needed.

use super::{ops, Rgb};

fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    ops::mix(a, b, t.clamp(0.0, 1.0))
}

/// 0 outside, 1 inside, with a soft edge.
fn inside(distance: f32, edge: f32) -> f32 {
    (0.5 - distance / edge).clamp(0.0, 1.0)
}

/// `x` and `y` run from 0 to 1, from the top left corner.
pub fn pixel(x: f32, y: f32) -> Rgb {
    let wide = (x - 0.5) * 1.78;
    let sky = blend([0.16, 0.30, 0.52], [0.93, 0.72, 0.52], (y / 0.62).powf(1.4));
    let sun = ((wide - 0.38).powi(2) + (y - 0.40).powi(2)).sqrt();
    let mut c = blend(sky, [1.0, 0.95, 0.80], inside(sun - 0.055, 0.02));
    c = blend(c, [1.0, 0.86, 0.62], 0.55 * (-sun * 7.0).exp());

    let far = 0.50 - 0.07 * (wide * 3.1 + 0.6).sin() - 0.02 * (wide * 9.0).sin();
    c = blend(c, [0.38, 0.42, 0.52], inside(far - y, 0.012));
    let near = 0.60 - 0.05 * (wide * 2.2 + 2.4).sin() - 0.012 * (wide * 17.0).cos();
    let grass = blend([0.24, 0.36, 0.20], [0.12, 0.20, 0.13], (y - near) * 5.0);
    c = blend(c, grass, inside(near - y, 0.01));

    if y > 0.76 {
        let wave = 0.5 + 0.5 * (y * 190.0 + (wide * 9.0).sin() * 2.0).sin();
        let water = blend([0.14, 0.26, 0.34], [0.10, 0.16, 0.24], (y - 0.76) * 4.0);
        let shine = (1.0 - (wide - 0.38).abs() * 4.0).max(0.0) * wave * 0.6;
        c = blend(
            c,
            blend(water, [0.98, 0.76, 0.52], shine),
            inside(0.765 - y, 0.01),
        );
    }

    // A person on the left, lit by the sun from the right
    let (hx, hy) = (wide + 0.40, y - 0.42);
    let body = ((hx / 0.25).powi(2) + ((y - 1.02) / 0.42).powi(2)).sqrt() - 1.0;
    let coat = blend([0.52, 0.16, 0.15], [0.26, 0.08, 0.10], 0.5 - hx * 3.0);
    c = blend(c, coat, inside(body, 0.02));
    let neck = (hx.abs() - 0.045).max((y - 0.56).abs() - 0.08);
    c = blend(c, [0.62, 0.42, 0.33], inside(neck, 0.01));
    let hair = ((hx / 0.125).powi(2) + ((hy + 0.025) / 0.175).powi(2)).sqrt() - 1.0;
    c = blend(c, [0.13, 0.09, 0.08], inside(hair, 0.06));
    let face = (((hx - 0.012) / 0.092).powi(2) + ((hy - 0.015) / 0.138).powi(2)).sqrt() - 1.0;
    let skin = blend([0.60, 0.40, 0.31], [0.93, 0.74, 0.62], 0.55 + hx * 5.0);
    blend(c, skin, inside(face, 0.06))
}

/// Rows from the top. Left of `split` (0 to 1) is the plain scene, the rest has the filter.
pub fn paint(width: usize, height: usize, split: f32, filter: impl Fn(Rgb) -> Rgb) -> Vec<[u8; 3]> {
    let mut out = Vec::with_capacity(width * height);
    for row in 0..height {
        for col in 0..width {
            let (x, y) = (
                (col as f32 + 0.5) / width as f32,
                (row as f32 + 0.5) / height as f32,
            );
            let plain = pixel(x, y);
            let c = if x < split { plain } else { filter(plain) };
            out.push(c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
        }
    }
    out
}
