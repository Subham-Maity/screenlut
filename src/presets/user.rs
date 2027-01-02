//! The user's own presets: one small file each, which is also the format for sharing.

use super::{library::NEUTRAL, pack, Look};
use crate::color::tweak::Tweaks;
use crate::color::{cube, lut::Lut3d};
use crate::files;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "screenlut";
const FORMAT: &str = "screenlut-preset";
const LONGEST_NAME: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    format: String,
    pub name: String,
    /// The filter it starts from. Of a built-in filter only this ID is ever saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// An imported table instead of a filter of this app
    #[serde(default, skip_serializing_if = "Option::is_none")]
    table: Option<String>,
    #[serde(default = "full")]
    pub strength: i32,
    #[serde(default)]
    pub tweaks: Tweaks,
}

fn full() -> i32 {
    100
}

impl Preset {
    pub fn new(name: &str, look: &Look) -> Result<Self, String> {
        Ok(Self {
            format: FORMAT.into(),
            name: clean_name(name)?,
            base: Some(look.filter.clone()),
            table: None,
            strength: look.strength,
            tweaks: look.tweaks,
        })
    }

    /// The same filter with other settings.
    pub fn with(mut self, look: &Look) -> Self {
        (self.strength, self.tweaks) = (look.strength, look.tweaks);
        self
    }

    pub fn named(mut self, name: &str) -> Result<Self, String> {
        self.name = clean_name(name)?;
        Ok(self)
    }

    pub fn from_table(name: &str, lut: &Lut3d) -> Result<Self, String> {
        Ok(Self {
            format: FORMAT.into(),
            name: clean_name(name)?,
            base: None,
            table: Some(to_hex(&pack::to_bytes(lut))),
            strength: 100,
            tweaks: Tweaks::default(),
        })
    }

    pub fn parse(text: &[u8]) -> Result<Self, String> {
        let mut preset: Preset =
            serde_json::from_slice(text).map_err(|_| "This is not a ScreenLUT preset.")?;
        if preset.format != FORMAT || preset.base.is_some() == preset.table.is_some() {
            return Err("This is not a ScreenLUT preset.".into());
        }
        if preset.table.is_some() && preset.lut().is_none() {
            return Err("The table in this preset is damaged.".into());
        }
        preset.name = clean_name(&preset.name)?;
        preset.strength = preset.strength.clamp(0, 100);
        preset.tweaks = preset.tweaks.limited();
        Ok(preset)
    }

    /// Only the settings of the user, without a trace of the filter below them.
    pub fn only_settings(mut self) -> Self {
        self.base = Some(NEUTRAL.into());
        self
    }

    pub fn lut(&self) -> Option<Lut3d> {
        pack::from_bytes(&from_hex(self.table.as_deref()?)?)
    }

    pub fn has_table(&self) -> bool {
        self.table.is_some()
    }

    /// The list of filters doesn't need the large part.
    pub fn without_table(mut self) -> Self {
        self.table = None;
        self
    }
}

pub fn clean_name(name: &str) -> Result<String, String> {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(LONGEST_NAME).collect();
    if name.is_empty() {
        return Err("Give it a name first.".into());
    }
    Ok(name)
}

fn path_of(id: &str) -> Option<PathBuf> {
    let plain = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (plain && id.starts_with("mine-")).then(|| files::presets().join(format!("{id}.json")))
}

pub fn load(id: &str) -> Option<Preset> {
    Preset::parse(&std::fs::read(path_of(id)?).ok()?).ok()
}

/// Every preset of the user, sorted by name.
pub fn list() -> Vec<(String, Preset)> {
    let mut out: Vec<(String, Preset)> = std::fs::read_dir(files::presets())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|file| {
            let id = file.path().file_stem()?.to_str()?.to_string();
            let preset = load(&id)?;
            Some((id, preset))
        })
        .collect();
    out.sort_by_key(|(_, p)| p.name.to_lowercase());
    out
}

/// Saves it as a new preset and gives its ID.
pub fn add(preset: &Preset) -> Result<String, String> {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let id = (0..1000)
        .map(|i| format!("mine-{:x}", time + i))
        .find(|id| path_of(id).is_some_and(|p| !p.exists()))
        .ok_or("The preset can't be saved.")?;
    replace(&id, preset)?;
    Ok(id)
}

pub fn replace(id: &str, preset: &Preset) -> Result<(), String> {
    let path = path_of(id).ok_or("Only your own presets can be changed.")?;
    files::save(&path, preset).map_err(|e| format!("The preset can't be saved: {e}"))
}

pub fn rename(id: &str, name: &str) -> Result<(), String> {
    replace(id, &load(id).ok_or("The filter is gone.")?.named(name)?)
}

/// Keeps the settings of a look in the filter it belongs to.
pub fn store(look: &Look) -> Result<(), String> {
    let preset = load(&look.filter).ok_or("The filter is gone.")?;
    replace(&look.filter, &preset.with(look))
}

pub fn delete(id: &str) -> Result<(), String> {
    let path = path_of(id).ok_or("Only your own presets can be deleted.")?;
    std::fs::remove_file(path).map_err(|e| format!("The preset can't be deleted: {e}"))
}

/// `Library::to_share` says what may be in the file.
pub fn export(preset: &Preset, to: &Path) -> Result<(), String> {
    files::save(to, preset).map_err(|e| format!("The file can't be saved: {e}"))
}

/// Takes a shared preset or a `.cube` table.
pub fn import(path: &Path) -> Result<String, String> {
    let data = files::read_limited(path, cube::MAX_BYTES)?;
    let ending = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let preset = if ending.eq_ignore_ascii_case("cube") {
        let lut = cube::parse(&String::from_utf8_lossy(&data))?;
        let name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("Imported");
        Preset::from_table(name, &lut)?
    } else {
        Preset::parse(&data)?
    };
    add(&preset)
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| (b as char).to_digit(16);
    let text = text.as_bytes();
    let (pairs, rest) = text.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|[a, b]| Some((digit(*a)? * 16 + digit(*b)?) as u8))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tweaked_filter_saves_only_its_id_and_the_changes() {
        let look = Look {
            filter: "some-filter".into(),
            strength: 80,
            tweaks: Tweaks {
                grain: 5,
                ..Default::default()
            },
        };
        let text = serde_json::to_string(&Preset::new(" Mine\n ", &look).unwrap()).unwrap();
        assert_eq!(
            text,
            r#"{"format":"screenlut-preset","name":"Mine","base":"some-filter","strength":80,"tweaks":{"grain":5}}"#
        );
    }

    #[test]
    fn a_table_survives() {
        let lut = Lut3d::from_fn(5, |c| [c[2], c[1], c[0]]);
        let preset = Preset::from_table("Swap", &lut).unwrap();
        let again = Preset::parse(&serde_json::to_vec(&preset).unwrap()).unwrap();
        assert!((again.lut().unwrap().sample([1.0, 0.5, 0.0])[2] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn strange_files_are_refused() {
        for text in [
            "{}",
            r#"{"format":"other","name":"a","base":"b"}"#,
            r#"{"format":"screenlut-preset","name":"a"}"#,
            r#"{"format":"screenlut-preset","name":" ","base":"b"}"#,
            r#"{"format":"screenlut-preset","name":"a","table":"00zz"}"#,
        ] {
            assert!(Preset::parse(text.as_bytes()).is_err(), "{text}");
        }
        assert!(path_of("mine-../../x").is_none());
        assert!(path_of("teal-and-amber").is_none());
    }
}
