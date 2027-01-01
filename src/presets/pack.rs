//! A file with more built-in filters, `filters.slpack`, next to the program.
//!
//! The app works without it. It is not encrypted and doesn't claim to be: anyone who reads this
//! code can read the file. Layout: magic, length of the list, the list as JSON, then one table of
//! 16-bit numbers per entry.

use crate::color::lut::{Lut3d, SIZE};
use crate::color::tweak::Effects;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"SLPACK1\n";
const VALUES: usize = SIZE * SIZE * SIZE * 3;
const TABLE: usize = VALUES * 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub about: String,
    #[serde(flatten)]
    pub effects: Effects,
}

pub fn beside_the_program() -> Option<PathBuf> {
    let path = std::env::current_exe()
        .ok()?
        .with_file_name("filters.slpack");
    path.is_file().then_some(path)
}

/// The list of filters, each with the place of its table in the file.
pub fn list(path: &Path) -> Result<Vec<(Item, u64)>, String> {
    let read = |e: std::io::Error| format!("The filter pack can't be read: {e}");
    let mut file = File::open(path).map_err(read)?;
    let size = file.metadata().map_err(read)?.len();
    let mut head = [0u8; 12];
    file.read_exact(&mut head).map_err(read)?;
    if &head[..8] != MAGIC {
        return Err("The filter pack is from another version.".into());
    }
    let length = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as u64;
    if length > 1024 * 1024 || 12 + length > size {
        return Err("The filter pack is damaged.".into());
    }
    let mut text = vec![0u8; length as usize];
    file.read_exact(&mut text).map_err(read)?;
    let items: Vec<Item> =
        serde_json::from_slice(&text).map_err(|_| "The filter pack is damaged.".to_string())?;
    if 12 + length + (items.len() * TABLE) as u64 != size {
        return Err("The filter pack is damaged.".into());
    }
    Ok(items
        .into_iter()
        .enumerate()
        .map(|(i, item)| (item, 12 + length + (i * TABLE) as u64))
        .collect())
}

pub fn table(path: &Path, place: u64) -> Option<Lut3d> {
    let mut file = File::open(path).ok()?;
    file.seek(SeekFrom::Start(place)).ok()?;
    let mut bytes = vec![0u8; TABLE];
    file.read_exact(&mut bytes).ok()?;
    from_bytes(&bytes)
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
        let folder = crate::files::scratch("pack");
        let path = folder.join("test.slpack");
        let item = |id: &str| Item {
            id: id.into(),
            name: "Name".into(),
            about: "About".into(),
            effects: Effects {
                clarity: 0.25,
                ..Default::default()
            },
        };
        let dark = Lut3d::from_fn(SIZE, |c| c.map(|v| v * 0.5));
        let data = build(&[(item("one"), Lut3d::identity()), (item("two"), dark)]);
        std::fs::write(&path, &data).unwrap();
        let items = list(&path).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].0.effects.clarity, 0.25);
        let lut = table(&path, items[1].1).unwrap();
        assert!((lut.sample([1.0; 3])[0] - 0.5).abs() < 1e-3);

        std::fs::write(&path, &data[..data.len() - 1]).unwrap();
        assert!(list(&path).is_err());
        std::fs::write(&path, b"SLPACK1\n\xff\xff\xff\xff").unwrap();
        assert!(list(&path).is_err());
    }
}
