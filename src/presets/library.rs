//! All filters in one list. Tables are made or read only when they are needed.

use super::{pack, user, Look};
use crate::color::lut::Lut3d;
use crate::color::recipe::Recipe;
use crate::color::tweak::{Effects, Tweaks};

const STARTERS: &[&str] = &[
    include_str!("../../filters/starter/teal-and-amber.json"),
    include_str!("../../filters/starter/warm-evening.json"),
    include_str!("../../filters/starter/cool-night.json"),
    include_str!("../../filters/starter/deep-contrast.json"),
    include_str!("../../filters/starter/soft-fade.json"),
    include_str!("../../filters/starter/fresh-day.json"),
    include_str!("../../filters/starter/pale-steel.json"),
    include_str!("../../filters/starter/black-and-white.json"),
    include_str!("../../filters/starter/neutral.json"),
];

/// The filter that changes nothing
pub const NEUTRAL: &str = "neutral";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Builtin,
    Starter,
    Mine,
}

#[derive(Debug, Clone)]
enum Source {
    Recipe(Box<Recipe>),
    /// The number of its table
    Pack(usize),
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

impl Entry {
    /// The filter with its own settings.
    pub fn look(&self) -> Look {
        Look {
            filter: self.id.clone(),
            strength: self.strength,
            tweaks: self.tweaks,
        }
    }

    /// Only a beginning for own filters, and nothing to pick.
    pub fn is_hidden(&self) -> bool {
        self.id == NEUTRAL
    }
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
        for (number, item) in pack::list().into_iter().enumerate() {
            entries.push(Entry {
                id: item.id,
                name: item.name,
                about: item.about,
                kind: Kind::Builtin,
                strength: item.strength,
                usable: true,
                effects: item.effects,
                tweaks: Tweaks::default(),
                source: Source::Pack(number),
            });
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

    pub(crate) fn add_own(&mut self, presets: Vec<(String, user::Preset)>) {
        for (id, preset) in presets {
            let base = preset.base.as_ref().and_then(|b| self.find(b));
            let about = match (&preset.base, base) {
                (Some(id), _) if id == NEUTRAL => "Made from scratch".to_string(),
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
            .filter(|e| e.usable && !e.is_hidden())
            .filter(|e| favourites.is_empty() || favourites.contains(&e.id))
            .collect();
        let now = list.iter().position(|e| e.id == id);
        list.get(now.map_or(0, |i| (i + 1) % list.len().max(1)))
            .copied()
    }

    /// Are these the saved settings of its filter?
    pub fn is_saved(&self, look: &Look) -> bool {
        match self.find(&look.filter) {
            Some(entry) if entry.kind == Kind::Mine => entry.look() == *look,
            _ => look.tweaks == Tweaks::default(),
        }
    }

    /// The filter an own one was made from.
    pub fn base(&self, id: &str) -> Option<&str> {
        match &self.find(id)?.source {
            Source::Based(base) => Some(base),
            _ => None,
        }
    }

    /// An own filter that looks the same.
    pub fn same_as(&self, look: &Look) -> Option<String> {
        let base = |e: &Entry| match &e.source {
            Source::Based(base) => base.clone(),
            _ => e.id.clone(),
        };
        let wanted = base(self.find(&look.filter)?);
        let same = |e: &&Entry| {
            let own = e.look();
            e.kind == Kind::Mine
                && base(e) == wanted
                && (own.strength, own.tweaks) == (look.strength, look.tweaks)
        };
        self.entries.iter().find(same).map(|e| e.id.clone())
    }

    /// The look as a new filter of the user, never one on top of another one.
    pub fn copy(&self, look: &Look, name: &str) -> Result<user::Preset, String> {
        let entry = self.find(&look.filter).ok_or("The filter is gone.")?;
        match &entry.source {
            Source::Table => user::load(&entry.id)
                .ok_or("The filter is gone.")?
                .with(look)
                .named(name),
            Source::Based(base) => {
                let filter = base.clone();
                user::Preset::new(
                    name,
                    &Look {
                        filter,
                        ..look.clone()
                    },
                )
            }
            _ => user::Preset::new(name, look),
        }
    }

    /// The built-in filter below an own one. It never goes into a file for others.
    pub fn kept_back(&self, id: &str) -> Option<&Entry> {
        let base = self.find(self.base(id)?)?;
        (base.kind == Kind::Builtin).then_some(base)
    }

    /// What an exported file holds. On top of a built-in filter these are only the user's own
    /// settings: with its ID, everyone who opens the file would get that filter too.
    pub fn to_share(&self, id: &str) -> Result<user::Preset, String> {
        let preset = user::load(id).ok_or("Only your own presets can be exported.")?;
        Ok(match self.kept_back(id) {
            Some(_) => preset.only_settings(),
            None => preset,
        })
    }

    /// Two filters with one name can't be told apart.
    pub fn free_name(&self, name: &str) -> String {
        let taken = |n: &str| {
            let mut own = self.entries.iter().filter(|e| e.kind == Kind::Mine);
            own.any(|e| e.name.eq_ignore_ascii_case(n))
        };
        std::iter::once(name.to_string())
            .chain((2..).map(|i| format!("{name} {i}")))
            .find(|n| !taken(n))
            .unwrap_or_default()
    }

    fn table(&self, entry: &Entry) -> Option<Lut3d> {
        match &entry.source {
            Source::Recipe(recipe) => Some(recipe.lut()),
            Source::Pack(number) => pack::table(*number),
            Source::Table => user::load(&entry.id)?.lut(),
            Source::Based(base) => {
                let base = self.find(base).filter(|b| b.kind != Kind::Mine)?;
                self.table(base)
            }
        }
    }

    pub fn prepare(&self, look: &Look) -> Option<Ready> {
        let entry = self.find(&look.filter)?;
        let tweaks = look.tweaks.limited();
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
        assert!(library.is_saved(&again));
        let copy = library.copy(&again, "Copy").unwrap();
        assert_eq!(copy.base.as_deref(), Some("soft-fade"));
        assert_eq!(copy.tweaks.warmth, 10);
        assert_eq!(library.same_as(&again).as_deref(), Some("mine-1"));
        assert_eq!(library.free_name("mine"), "mine 2");
        assert!(library.prepare(&again).is_some());
        assert_eq!(
            library.next("gone", &["mine-1".into()]).unwrap().id,
            "mine-1"
        );
    }

    #[test]
    fn a_shared_file_never_leads_to_a_built_in_filter() {
        let look = |strength| Look {
            filter: "cool-night".into(),
            strength,
            tweaks: Tweaks {
                contrast: 12,
                ..Default::default()
            },
        };
        let mut library = Library::load();
        let id = user::add(&user::Preset::new("Shared", &look(60)).unwrap()).unwrap();
        library.add_own(vec![(id.clone(), user::load(&id).unwrap())]);
        let text = |l: &Library| serde_json::to_string(&l.to_share(&id).unwrap()).unwrap();
        // A starter filter is public, so the file may name it
        assert!(text(&library).contains("cool-night"));
        let base = (library.entries.iter_mut()).find(|e| e.id == "cool-night");
        base.unwrap().kind = Kind::Builtin;
        assert_eq!(
            text(&library),
            r#"{"format":"screenlut-preset","name":"Shared","base":"neutral","strength":60,"tweaks":{"contrast":12}}"#
        );
        // On this PC the filter still works as before
        assert_eq!(library.base(&id), Some("cool-night"));
        user::delete(&id).unwrap();
    }
}
