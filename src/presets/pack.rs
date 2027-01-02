//! More built-in filters, which a release build puts into the program.
//!
//! The app works without them. They are not encrypted and the app doesn't claim that: anyone who
//! reads this code can read them. Layout: magic, length of the list, the list as JSON, then one table of
//! 16-bit numbers per entry.

use crate::color::lut::{Lut3d, SIZE};
use crate::color::tweak::Effects;
use serde::{Deserialize, Serialize};

const MAGIC: &[u8; 8] = b"SLPACK1\n";
const VALUES: usize = SIZE * SIZE * SIZE * 3;
const TABLE: usize = VALUES * 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub about: String,
    /// The strength it starts with, in percent
    pub strength: i32,
    #[serde(flatten)]
    pub effects: Effects,
}

/// Empty in a build from the public code.
pub fn inside() -> &'static [u8] {
    include_bytes!(concat!(env!("OUT_DIR"), "/filters.pack"))
}

/// The list of filters, each with the place of its table.
pub fn list(data: &[u8]) -> Result<Vec<(Item, usize)>, String> {
    const DAMAGED: &str = "The filter pack is damaged.";
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let rest = data.strip_prefix(MAGIC).ok_or(DAMAGED)?;
    let (length, rest) = rest.split_first_chunk::<4>().ok_or(DAMAGED)?;
    let length = u32::from_le_bytes(*length) as usize;
    let text = rest.get(..length).ok_or(DAMAGED)?;
    let items: Vec<Item> = serde_json::from_slice(text).map_err(|_| DAMAGED)?;
    if rest.len() != length + items.len() * TABLE {
        return Err(DAMAGED.into());
    }
    let start = MAGIC.len() + 4 + length;
    Ok(items
        .into_iter()
        .enumerate()
        .map(|(i, item)| (item, start + i * TABLE))
        .collect())
}

pub fn table(data: &[u8], place: usize) -> Option<Lut3d> {
    from_bytes(data.get(place..place + TABLE)?)
}

pub fn build(items: &[(Item, Lut3d)]) -> Vec<u8> {
    let list: Vec<&Item> = items.iter().map(|i| &i.0).collect();
    let text = serde_json::to_vec(&list).expect("plain data");
    let mut out = MAGIC.to_vec();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text);
    for (_, lut) in items {
        out.extend(to_bytes(lut));
    }
    out
}

pub fn to_bytes(lut: &Lut3d) -> Vec<u8> {
    lut.resampled()
        .data()
        .iter()
        .flatten()
        .flat_map(|v| ((v.clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes())
        .collect()
}

pub fn from_bytes(bytes: &[u8]) -> Option<Lut3d> {
    if bytes.len() != TABLE {
        return None;
    }
    let value = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]) as f32 / 65535.0;
    let data = (0..VALUES / 3).map(|i| [value(i * 6), value(i * 6 + 2), value(i * 6 + 4)]);
    Lut3d::new(SIZE, data.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_can_be_read_again() {
        let item = |id: &str| Item {
            id: id.into(),
            name: "Name".into(),
            about: "About".into(),
            strength: 80,
            effects: Effects {
                clarity: 0.25,
                ..Default::default()
            },
        };
        let dark = Lut3d::from_fn(SIZE, |c| c.map(|v| v * 0.5));
        let data = build(&[(item("one"), Lut3d::identity()), (item("two"), dark)]);
        let items = list(&data).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].0.effects.clarity, 0.25);
        let lut = table(&data, items[1].1).unwrap();
        assert!((lut.sample([1.0; 3])[0] - 0.5).abs() < 1e-3);

        assert!(list(&data[..data.len() - 1]).is_err());
        assert!(list(b"SLPACK1\n\xff\xff\xff\xff").is_err());
        assert!(list(b"").unwrap().is_empty());
    }

    #[test]
    fn the_filters_inside_this_build_work() {
        let data = inside();
        for (item, place) in list(data).unwrap() {
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
            assert!(item.id.chars().all(plain) && !item.name.is_empty());
            assert!(table(data, place).is_some());
        }
    }
}
