//! Reads `.cube` files. They come from the internet, so nothing in them is trusted.

use super::lut::Lut3d;
use super::Rgb;

/// Larger files are refused before they are read.
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Titles and comments are dropped: they can hold names and folders of other people.
pub fn parse(text: &str) -> Result<Lut3d, String> {
    let mut size = None;
    let (mut low, mut high) = ([0.0f32; 3], [1.0f32; 3]);
    let mut data: Vec<Rgb> = Vec::new();
    for (number, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let number = number + 1;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or_default();
        match first {
            "TITLE" => {}
            "LUT_1D_SIZE" => {
                return Err("This is a 1D table. ScreenLUT needs a 3D one.".into());
            }
            "LUT_3D_SIZE" => {
                let n: usize = words
                    .next()
                    .and_then(|w| w.parse().ok())
                    .ok_or_else(|| bad(number))?;
                if !(2..=65).contains(&n) {
                    return Err(format!("The table size is {n}. It can be 2 to 65."));
                }
                size = Some(n);
                data.reserve(n * n * n);
            }
            "DOMAIN_MIN" => low = three(words).ok_or_else(|| bad(number))?,
            "DOMAIN_MAX" => high = three(words).ok_or_else(|| bad(number))?,
            "LUT_3D_INPUT_RANGE" => {
                let mut next = || words.next().and_then(number_in);
                let (a, b) = (
                    next().ok_or_else(|| bad(number))?,
                    next().ok_or_else(|| bad(number))?,
                );
                (low, high) = ([a; 3], [b; 3]);
            }
            _ if first.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) => {
                let Some(n) = size else {
                    return Err("The file has no LUT_3D_SIZE line before its values.".into());
                };
                if data.len() == n * n * n {
                    return Err("The file has more values than its size allows.".into());
                }
                data.push(three(line.split_whitespace()).ok_or_else(|| bad(number))?);
            }
            // Other keywords exist in some programs and mean nothing here
            _ => {}
        }
    }
    let size = size.ok_or("This is not a 3D .cube file.")?;
    if data.len() != size * size * size {
        return Err(format!(
            "The file has {} values, but its size needs {}.",
            data.len(),
            size * size * size
        ));
    }
    if (0..3).any(|i| high[i] - low[i] < 1e-6) {
        return Err("The input range of the file is empty.".into());
    }
    let lut = Lut3d::new(size, data).ok_or("The file has values that are not numbers.")?;
    if low == [0.0; 3] && high == [1.0; 3] {
        return Ok(lut.resampled());
    }
    Ok(Lut3d::from_fn(super::lut::SIZE, |c| {
        lut.sample([0, 1, 2].map(|i| (c[i] - low[i]) / (high[i] - low[i])))
    }))
}

fn bad(line: usize) -> String {
    format!("Line {line} of the file can't be read.")
}

fn number_in(word: &str) -> Option<f32> {
    word.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn three<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Rgb> {
    let out = [
        number_in(words.next()?)?,
        number_in(words.next()?)?,
        number_in(words.next()?)?,
    ];
    words.next().is_none().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small(head: &str) -> String {
        let mut text = format!("TITLE \"x\"\r\n# note\r\n{head}LUT_3D_SIZE 2\r\n");
        for i in 0..8 {
            text += &format!("{} {} {}\r\n", i & 1, (i >> 1) & 1, (i >> 2) & 1);
        }
        text
    }

    #[test]
    fn reads_a_file_with_windows_line_ends() {
        let lut = parse(&small("")).unwrap();
        let out = lut.sample([0.2, 0.5, 0.8]);
        assert!((out[0] - 0.2).abs() < 1e-3 && (out[2] - 0.8).abs() < 1e-3);
    }

    #[test]
    fn respects_the_input_range() {
        let lut = parse(&small("DOMAIN_MAX 2 2 2\n")).unwrap();
        assert!((lut.sample([1.0; 3])[0] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn refuses_broken_files() {
        for text in [
            "",
            "hello",
            "LUT_1D_SIZE 4\n0 0 0",
            "LUT_3D_SIZE 900\n",
            "LUT_3D_SIZE 2\n0 0 0\n",
            "0 0 0\nLUT_3D_SIZE 2",
            &small("").replace("1 1 1", "nan 1 1"),
            &small("").replace("1 1 1", "1 1"),
            &(small("") + "0 0 0\n"),
            &small("DOMAIN_MAX 0 0 0\n"),
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }
}
