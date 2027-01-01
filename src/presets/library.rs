//! All filters in one list. Tables are made or read only when they are needed.

use super::{pack, user, Look};
use crate::color::lut::Lut3d;
use crate::color::recipe::Recipe;
use crate::color::tweak::{Effects, Tweaks};
use std::path::PathBuf;

const STARTERS: &[&str] = &[
    include_str!("../../filters/starter/teal-and-amber.json"),
    include_str!("../../filters/starter/warm-evening.json"),
    include_str!("../../filters/starter/cool-night.json"),
    include_str!("../../filters/starter/deep-contrast.json"),
    include_str!("../../filters/starter/soft-fade.json"),
    include_str!("../../filters/starter/fresh-day.json"),
    include_str!("../../filters/starter/pale-steel.json"),
    include_str!("../../filters/starter/black-and-white.json"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Builtin,
    Starter,
    Mine,
}

#[derive(Debug, Clone)]
enum Source {
    Recipe(Box<Recipe>),
    Pack {
        path: PathBuf,
        place: u64,
    },
    /// A filter of this list with changes
    Based(String),
    /// A table inside the user's own preset file
    Table,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub about: String,
    pub kind: Kind,
    /// The strength it starts with
    pub strength: i32,
    /// False when it is based on a filter that this copy of the app doesn't have
    pub usable: bool,
    effects: Effects,
    tweaks: Tweaks,
    source: Source,
}

/// Everything the filter needs to draw.
#[derive(Debug, Clone)]
pub struct Ready {
    pub lut: Lut3d,
    pub effects: Effects,
    /// 0 to 1
    pub strength: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    entries: Vec<Entry>,
}

impl Library {
    pub fn load() -> Self {
        let mut entries = Vec::new();
        if let Some(path) = pack::beside_the_program() {
            for (item, place) in pack::list(&path).unwrap_or_default() {
                entries.push(Entry {
                    id: item.id,
                    name: item.name,
                    about: item.about,
                    kind: Kind::Builtin,
                    strength: 100,
                    usable: true,
                    effects: item.effects,
                    tweaks: Tweaks::default(),
                    source: Source::Pack {
                        path: path.clone(),
                        place,
                    },
                });
            }
        }
        for recipe in starters() {
            entries.push(Entry {
                id: recipe.id.clone(),
                name: recipe.name.clone(),
                about: recipe.about.clone(),
                kind: Kind::Starter,
                strength: 70,
                usable: true,
                effects: Effects {
                    clarity: recipe.clarity,
                    vignette: recipe.vignette,
                    grain: recipe.grain,
                },
                tweaks: Tweaks::default(),
                source: Source::Recipe(Box::new(recipe)),
            });
        }
        let mut library = Self { entries };
        library.add_own(user::list());
        library
    }

    fn add_own(&mut self, presets: Vec<(String, user::Preset)>) {
        for (id, preset) in presets {
            let base = preset.base.as_ref().and_then(|b| self.find(b));
            let about = match (&preset.base, base) {
                (Some(_), Some(b)) => format!("Based on {}", b.name),
                (Some(_), None) => "Its filter isn't in this copy of the app".to_string(),
                (None, _) => "Imported table".to_string(),
            };
            let entry = Entry {
                id,
                about,
                kind: Kind::Mine,
                strength: preset.strength,
                usable: preset.has_table() || base.is_some(),
                effects: base.map(|b| b.effects).unwrap_or_default(),
                tweaks: preset.tweaks,
                source: preset.base.clone().map_or(Source::Table, Source::Based),
                name: preset.without_table().name,
            };
            self.entries.push(entry);
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn name(&self, id: &str) -> &str {
        self.find(id).map_or("Unknown filter", |e| &e.name)
    }

    /// The next filter after `id` that works, for the hotkey. Favourites only, when there are any.
    pub fn next(&self, id: &str, favourites: &[String]) -> Option<&Entry> {
        let list: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| e.usable && (favourites.is_empty() || favourites.contains(&e.id)))
            .collect();
        let now = list.iter().position(|e| e.id == id);
        list.get(now.map_or(0, |i| (i + 1) % list.len().max(1)))
            .copied()
    }

    /// What a look would be saved as: never a preset on top of a preset.
    pub fn flattened(&self, look: &Look) -> Look {
        match self.find(&look.filter) {
            Some(Entry {
                source: Source::Based(base),
                tweaks,
                ..
            }) => Look {
                filter: base.clone(),
                strength: look.strength,
                tweaks: tweaks.plus(look.tweaks),
            },
            _ => look.clone(),
        }
    }

    fn table(&self, entry: &Entry) -> Option<Lut3d> {
        match &entry.source {
            Source::Recipe(recipe) => Some(recipe.lut()),
            Source::Pack { path, place } => pack::table(path, *place),
            Source::Table => user::load(&entry.id)?.lut(),
            Source::Based(base) => {
                let base = self.find(base).filter(|b| b.kind != Kind::Mine)?;
                self.table(base)
            }
        }
    }

    pub fn prepare(&self, look: &Look) -> Option<Ready> {
        let entry = self.find(&look.filter)?;
        let tweaks = entry.tweaks.plus(look.tweaks);
        Some(Ready {
            lut: tweaks.on(&self.table(entry)?),
            effects: entry.effects.with(&tweaks),
            strength: look.strength.clamp(0, 100) as f32 / 100.0,
        })
    }
}

fn starters() -> impl Iterator<Item = Recipe> {
    STARTERS
        .iter()
        .map(|text| serde_json::from_str(text).expect("checked by a test"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::ops::luma;

    #[test]
    fn starters_are_complete_and_gentle() {
        let all: Vec<Recipe> = starters().collect();
        assert_eq!(all.len(), STARTERS.len());
        for recipe in all {
            let plain = recipe
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '-');
            assert!(plain && !recipe.name.is_empty() && !recipe.about.is_empty());
            // Dark bars stay dark, white stays bright, and brighter never turns darker
            assert!(luma(recipe.apply([0.0; 3])) < 0.06, "{}", recipe.id);
            assert!(luma(recipe.apply([1.0; 3])) > 0.9, "{}", recipe.id);
            let mut last = -1.0;
            for i in 0..=64 {
                let y = luma(recipe.apply([i as f32 / 64.0; 3]));
                assert!(y >= last - 1e-4, "{} turns back at {i}", recipe.id);
                last = y;
            }
        }
    }

    #[test]
    fn presets_build_on_filters() {
        let look = Look {
            filter: "soft-fade".into(),
            strength: 40,
            tweaks: Tweaks {
                warmth: 10,
                ..Default::default()
            },
        };
        let mut library = Library::load();
        let own = user::Preset::new("Mine", &look).unwrap();
        let lost = user::Preset::new(
            "Lost",
            &Look {
                filter: "gone".into(),
                ..look.clone()
            },
        )
        .unwrap();
        library.add_own(vec![("mine-1".into(), own), ("mine-2".into(), lost)]);
        assert!(!library.find("mine-2").unwrap().usable);
        assert!(library
            .prepare(&Look {
                filter: "mine-2".into(),
                ..look.clone()
            })
            .is_none());

        let again = Look {
            filter: "mine-1".into(),
            ..look
        };
        assert_eq!(library.flattened(&again).filter, "soft-fade");
        assert_eq!(library.flattened(&again).tweaks.warmth, 20);
        assert!(library.prepare(&again).is_some());
        assert_eq!(
            library.next("gone", &["mine-1".into()]).unwrap().id,
            "mine-1"
        );
    }
}
