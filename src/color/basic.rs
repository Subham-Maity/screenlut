//! The "Basic look": one matrix that comes as close to a filter as a matrix can.

use super::lut::Lut3d;
use super::Rgb;

/// For each output colour: red, green, blue and a constant.
pub type Matrix = [[f32; 4]; 3];

pub const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

/// Least squares over an even grid. Greys count more, because a tint on them is seen first.
pub fn fit(lut: &Lut3d) -> Matrix {
    const STEPS: usize = 13;
    let mut normal = [[0f64; 4]; 4];
    let mut right = [[0f64; 4]; 3];
    for b in 0..STEPS {
        for g in 0..STEPS {
            for r in 0..STEPS {
                let c: Rgb = [r, g, b].map(|v| v as f32 / (STEPS - 1) as f32);
                let out = lut.sample(c);
                let spread =
                    c.iter().fold(0f32, |a, v| a.max(*v)) - c.iter().fold(1f32, |a, v| a.min(*v));
                let weight = 1.0 + 12.0 * (-8.0 * spread as f64).exp();
                let row = [c[0] as f64, c[1] as f64, c[2] as f64, 1.0];
                for i in 0..4 {
                    for j in 0..4 {
                        normal[i][j] += weight * row[i] * row[j];
                    }
                    for k in 0..3 {
                        right[k][i] += weight * row[i] * out[k] as f64;
                    }
                }
            }
        }
    }
    right.map(|r| solve(normal, r).map(|v| v as f32))
}

/// Gaussian elimination with the largest pivot. The grid always gives a solvable system.
fn solve(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> [f64; 4] {
    for col in 0..4 {
        let best = (col..4)
            .max_by(|i, j| a[*i][col].abs().total_cmp(&a[*j][col].abs()))
            .unwrap_or(col);
        a.swap(col, best);
        b.swap(col, best);
        for row in col + 1..4 {
            let f = a[row][col] / a[col][col];
            for k in col..4 {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0; 4];
    for row in (0..4).rev() {
        let sum: f64 = (row + 1..4).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - sum) / a[row][row];
    }
    x
}

pub fn with_strength(m: &Matrix, strength: f32) -> Matrix {
    let mut out = IDENTITY;
    for (row, want) in out.iter_mut().zip(m) {
        for (v, w) in row.iter_mut().zip(want) {
            *v += (w - *v) * strength;
        }
    }
    out
}

/// The layout Windows wants: five rows of inputs, five columns of outputs.
pub fn for_windows(m: &Matrix) -> [f32; 25] {
    let mut out = [0.0; 25];
    for (column, row) in m.iter().enumerate() {
        for input in 0..3 {
            out[input * 5 + column] = row[input];
        }
        out[4 * 5 + column] = row[3];
    }
    out[3 * 5 + 3] = 1.0;
    out[4 * 5 + 4] = 1.0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &Matrix, b: &Matrix) -> bool {
        a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(a, b)| (a - b).abs() < 1e-3)
    }

    #[test]
    fn finds_a_matrix_that_exists() {
        assert!(close(&fit(&Lut3d::identity()), &IDENTITY));
        let want = [
            [0.7, 0.1, 0.1, 0.05],
            [0.0, 0.8, 0.1, 0.02],
            [0.1, 0.2, 0.5, 0.1],
        ];
        let lut = Lut3d::from_fn(17, |c| {
            [0, 1, 2].map(|i: usize| {
                let w: &[f32; 4] = &want[i];
                w[0] * c[0] + w[1] * c[1] + w[2] * c[2] + w[3]
            })
        });
        assert!(close(&fit(&lut), &want));
    }

    #[test]
    fn no_strength_means_no_change() {
        let m = [[0.0; 4]; 3];
        assert_eq!(with_strength(&m, 0.0), IDENTITY);
        let flat = for_windows(&IDENTITY);
        for (i, v) in flat.iter().enumerate() {
            assert_eq!(*v, if i % 6 == 0 { 1.0 } else { 0.0 });
        }
    }
}
