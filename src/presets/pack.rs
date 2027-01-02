//! More built-in filters, which a release build puts into the program. The app works without them.
//!
//! The file with them is plain and stays on the PC of the developer: magic, length of the list, the
//! list as JSON, then one table of 16-bit numbers per entry. Inside the program it is locked, see
//! `seal.rs`.

use super::seal::{self, MAGIC, TABLE};
use crate::color::lut::{Lut3d, SIZE};
use crate::color::tweak::Effects;
use serde::{Deserialize, Serialize};

const VALUES: usize = SIZE * SIZE * SIZE * 3;
const _: () = assert!(TABLE == VALUES * 2);

include!(concat!(env!("OUT_DIR"), "/key.rs"));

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
static INSIDE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/filters.pack"));

/// The filters in this program. Their place in the list is the number of their table.
pub fn list() -> Vec<Item> {
    read_list(&key(), INSIDE).unwrap_or_default()
}

pub fn table(number: usize) -> Option<Lut3d> {
    from_bytes(&seal::open_table(&key(), INSIDE, number)?)
}

fn read_list(key: &[u8; 32], sealed: &[u8]) -> Option<Vec<Item>> {
    let (text, tables) = seal::open_list(key, sealed)?;
    let items: Vec<Item> = serde_json::from_slice(&text).ok()?;
    (items.len() == tables).then_some(items)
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
        let plain = build(&[(item("one"), Lut3d::identity()), (item("two"), dark)]);
        let key = [7; 32];
        let data = seal::seal(&key, &plain).unwrap();
        let items = read_list(&key, &data).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].effects.clarity, 0.25);
        let lut = from_bytes(&seal::open_table(&key, &data, 1).unwrap()).unwrap();
        assert!((lut.sample([1.0; 3])[0] - 0.5).abs() < 1e-3);
        assert!(seal::open_table(&key, &data, 2).is_none());

        // Nothing readable is left, and the wrong key or a changed byte opens nothing
        let has = |part: &[u8]| data.windows(part.len()).any(|w| w == part);
        assert!(!has(b"About") && !has(MAGIC) && !has(&plain[plain.len() - 32..]));
        assert!(read_list(&[8; 32], &data).is_none());
        let mut broken = data.clone();
        broken[40] ^= 1;
        assert!(read_list(&key, &broken).is_none());
        assert!(read_list(&key, &data[..data.len() - 1]).is_none());

        assert!(seal::seal(&key, &plain[..plain.len() - 1]).is_none());
        assert_eq!(seal::seal(&key, b""), Some(Vec::new()));
    }

    /// Also true for a release build with the filters of the author.
    #[test]
    fn the_key_is_not_written_down_in_the_program() {
        let program = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let key = key();
        for part in key.chunks(8) {
            assert!(!program.windows(8).any(|w| w == part));
        }
    }

    #[test]
    fn the_filters_inside_this_build_work() {
        assert_eq!(list().is_empty(), INSIDE.is_empty());
        for (number, item) in list().iter().enumerate() {
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
            assert!(item.id.chars().all(plain) && !item.name.is_empty());
            assert!(table(number).is_some());
        }
    }
}
