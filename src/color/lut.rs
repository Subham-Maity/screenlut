//! A 3D look-up table: for every input colour, the colour that replaces it.

use super::Rgb;

/// Points per side used everywhere inside the app.
pub const SIZE: usize = 33;

#[derive(Debug, Clone, PartialEq)]
pub struct Lut3d {
    size: usize,
    /// Red changes fastest, then green, then blue.
    data: Vec<Rgb>,
}

impl Lut3d {
    pub fn new(size: usize, data: Vec<Rgb>) -> Option<Self> {
        let fits = (2..=65).contains(&size) && data.len() == size * size * size;
        let finite = data.iter().flatten().all(|v| v.is_finite());
        (fits && finite).then_some(Self { size, data })
    }

    pub fn from_fn(size: usize, f: impl Fn(Rgb) -> Rgb) -> Self {
        let top = (size - 1) as f32;
        let mut data = Vec::with_capacity(size * size * size);
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    data.push(f([r as f32 / top, g as f32 / top, b as f32 / top]));
                }
            }
        }
        Self { size, data }
    }

    pub fn identity() -> Self {
        Self::from_fn(SIZE, |c| c)
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn data(&self) -> &[Rgb] {
        &self.data
    }

    /// The colour for `c`, read between the eight points around it with four of them.
    pub fn sample(&self, c: Rgb) -> Rgb {
        let top = (self.size - 1) as f32;
        let mut low = [0usize; 3];
        let mut part = [0f32; 3];
        for i in 0..3 {
            let v = if c[i].is_nan() {
                0.0
            } else {
                c[i].clamp(0.0, 1.0) * top
            };
            low[i] = (v as usize).min(self.size - 2);
            part[i] = v - low[i] as f32;
        }
        let at = |r: usize, g: usize, b: usize| {
            self.data[(low[0] + r) + self.size * ((low[1] + g) + self.size * (low[2] + b))]
        };
        // Walks from the dark corner to the bright one, the largest step first
        let [r, g, b] = part;
        let (one, two, a, mid, z) = if r >= g {
            if g >= b {
                (at(1, 0, 0), at(1, 1, 0), r, g, b)
            } else if r >= b {
                (at(1, 0, 0), at(1, 0, 1), r, b, g)
            } else {
                (at(0, 0, 1), at(1, 0, 1), b, r, g)
            }
        } else if b >= g {
            (at(0, 0, 1), at(0, 1, 1), b, g, r)
        } else if b >= r {
            (at(0, 1, 0), at(0, 1, 1), g, b, r)
        } else {
            (at(0, 1, 0), at(1, 1, 0), g, r, b)
        };
        let (dark, bright) = (at(0, 0, 0), at(1, 1, 1));
        [0, 1, 2]
            .map(|i| dark[i] * (1.0 - a) + one[i] * (a - mid) + two[i] * (mid - z) + bright[i] * z)
    }

    /// The same table with `SIZE` points per side.
    pub fn resampled(&self) -> Self {
        if self.size == SIZE {
            self.clone()
        } else {
            Self::from_fn(SIZE, |c| self.sample(c))
        }
    }

    /// This table, followed by another step.
    pub fn then(&self, f: impl Fn(Rgb) -> Rgb) -> Self {
        Self {
            size: self.size,
            data: self.data.iter().map(|c| f(*c)).collect(),
        }
    }

    /// Ready for a texture with four half floats per point.
    pub fn half_floats(&self) -> Vec<u16> {
        self.data
            .iter()
            .flat_map(|c| [half(c[0]), half(c[1]), half(c[2]), half(1.0)])
            .collect()
    }
}

/// An f32 as a 16-bit float, rounded to the nearest. Tiny values become 0.
pub fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let power = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let fraction = bits & 0x007f_ffff;
    if power <= 0 {
        if power < -10 {
            return sign;
        }
        let whole = fraction | 0x0080_0000;
        let shift = (14 - power) as u32;
        let rounded = (whole + (1 << (shift - 1))) >> shift;
        return sign | rounded as u16;
    }
    if power >= 31 {
        return sign | 0x7bff;
    }
    // A carry out of the fraction raises the power by one, which is what rounding needs
    sign | (((power as u32) << 10) + ((fraction + 0x1000) >> 13)).min(0x7bff) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhalf(h: u16) -> f32 {
        let power = ((h >> 10) & 31) as i32;
        let fraction = (h & 1023) as f32 / 1024.0;
        let size = if power == 0 {
            fraction * 2f32.powi(-14)
        } else {
            (1.0 + fraction) * 2f32.powi(power - 15)
        };
        if h & 0x8000 != 0 {
            -size
        } else {
            size
        }
    }

    #[test]
    fn identity_changes_nothing() {
        let lut = Lut3d::identity();
        for r in 0..=51 {
            for g in 0..=17 {
                for b in 0..=51 {
                    let c = [r as f32 / 51.0, g as f32 / 17.0, b as f32 / 51.0];
                    let out = lut.sample(c);
                    for i in 0..3 {
                        assert!((out[i] - c[i]).abs() < 1.0 / 2000.0);
                    }
                }
            }
        }
    }

    #[test]
    fn order_of_the_axes_is_right() {
        let lut = Lut3d::from_fn(5, |[r, g, b]| [b, r, g]);
        for c in [
            [0.1, 0.5, 0.9],
            [0.9, 0.1, 0.5],
            [0.5, 0.9, 0.1],
            [0.2, 0.9, 0.6],
        ] {
            let out = lut.sample(c);
            for (got, want) in out.iter().zip([c[2], c[0], c[1]]) {
                assert!((got - want).abs() < 1e-5, "{c:?} -> {out:?}");
            }
        }
    }

    #[test]
    fn half_floats_are_close() {
        for i in -200..=400 {
            let v = i as f32 / 200.0;
            assert!(
                (unhalf(half(v)) - v).abs() <= v.abs() / 2000.0 + 1e-6,
                "{v}"
            );
        }
        assert_eq!(half(1.0), 0x3c00);
        assert_eq!(half(0.0), 0);
        assert!(unhalf(half(1e9)) > 60000.0);
    }

    #[test]
    fn broken_tables_are_refused() {
        assert!(Lut3d::new(2, vec![[0.0; 3]; 7]).is_none());
        assert!(Lut3d::new(2, vec![[f32::NAN; 3]; 8]).is_none());
        assert!(Lut3d::new(1, vec![[0.0; 3]; 1]).is_none());
        assert!(Lut3d::new(2, vec![[0.0; 3]; 8]).is_some());
    }
}
