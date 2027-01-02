//! Until version 0.4, a profile could hold a filter with changes that belonged to no filter. Now
//! every filter has its own settings, so such looks become filters of the user, with the same
//! colours.

use crate::files;
use crate::presets::{user, Library, Look};
use crate::state::Settings;

/// Since this version, a look with a filter of the user holds all of its settings, not only the
/// difference.
pub const LOOKS: u32 = 1;

/// Called once at the start, before anything is shown.
pub fn run(settings: &mut Settings, library: &mut Library) {
    if settings.looks >= LOOKS {
        return;
    }
    let old = files::home().join("settings.json");
    if old.exists() {
        let _ = std::fs::copy(&old, files::home().join("settings-before-0.4.json"));
    }
    convert(settings, library, user::add);
    let _ = settings.save();
}

fn convert(
    settings: &mut Settings,
    library: &mut Library,
    mut add: impl FnMut(&user::Preset) -> Result<String, String>,
) {
    for look in settings.looks_mut() {
        if let Some(entry) = library.find(&look.filter).filter(|_| look.is_mine()) {
            look.tweaks = entry.look().tweaks.plus(look.tweaks);
        }
    }
    let mut at_home = |look: &mut Look, name: &str| {
        if library.is_saved(look) {
            return;
        }
        if let Some(id) = library.same_as(look) {
            look.filter = id;
            return;
        }
        // Without a file, the look stays as it is. It still has the right colours.
        let Ok(preset) = library.copy(look, &library.free_name(name)) else {
            return;
        };
        if let Ok(id) = add(&preset) {
            library.add_own(vec![(id.clone(), preset)]);
            look.filter = id;
        }
    };
    for profile in &mut settings.profiles {
        let name = profile.name.clone();
        for look in profile.looks_mut() {
            at_home(look, &name);
        }
    }
    let now = settings.current_profile().map(|p| p.name.clone());
    let name = now.unwrap_or_else(|| "My filter".into());
    for look in settings.looks_mut() {
        // Changes to a filter of the user just wait to be saved
        if !look.is_mine() {
            at_home(look, &name);
        }
    }
    settings.looks = LOOKS;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::tweak::Tweaks;
    use crate::profile::Profile;

    fn look(filter: &str, strength: i32, contrast: i32) -> Look {
        Look {
            filter: filter.into(),
            strength,
            tweaks: Tweaks {
                contrast,
                ..Default::default()
            },
        }
    }

    fn colours(library: &Library, look: &Look) -> Vec<[f32; 3]> {
        let ready = library.prepare(look).unwrap();
        (0..50)
            .map(|i| i as f32 / 50.0)
            .map(|v| ready.lut.sample([v, 1.0 - v, v * v]))
            .chain([[ready.strength; 3]])
            .collect()
    }

    #[test]
    fn old_looks_become_filters_with_the_same_colours() {
        let mut library = Library::load();
        let mine = user::Preset::new("Work", &look("warm-evening", 65, -16)).unwrap();
        library.add_own(vec![("mine-1".into(), mine)]);
        let profile = |id: &str, name: &str, look| Profile {
            id: id.into(),
            name: name.into(),
            look,
            ..Default::default()
        };
        // What the old version would have shown
        let wanted = [
            colours(&library, &look("cool-night", 56, -44)),
            colours(&library, &look("warm-evening", 55, -26)),
        ];
        let mut s = Settings {
            look: look("mine-1", 55, -10),
            profile: Some("b".into()),
            profiles: vec![
                profile("a", "Series", look("cool-night", 56, -44)),
                profile("b", "Work", look("cool-night", 56, -44)),
                profile("c", "Plain", look("soft-fade", 30, 0)),
                profile("d", "Mine", look("mine-1", 55, -10)),
            ],
            ..Default::default()
        };
        let mut number = 1;
        convert(&mut s, &mut library, |_| {
            number += 1;
            Ok(format!("mine-{number}"))
        });
        // Two profiles with the same look share one filter
        assert_eq!(number, 3);
        assert_eq!(s.profiles[0].look.filter, "mine-2");
        assert_eq!(s.profiles[1].look, s.profiles[0].look);
        assert_eq!(library.name("mine-2"), "Series");
        assert_eq!(colours(&library, &s.profiles[0].look), wanted[0]);
        // Untouched filters of the app stay
        assert_eq!(s.profiles[2].look, look("soft-fade", 30, 0));
        // Another use of an own filter keeps its look, and the filter itself isn't changed
        assert_eq!(s.profiles[3].look.filter, "mine-3");
        assert_eq!(colours(&library, &s.profiles[3].look), wanted[1]);
        assert_eq!(library.find("mine-1").unwrap().strength, 65);
        // What is on the screen now is an unsaved change
        assert_eq!(s.look.filter, "mine-1");
        assert!(!library.is_saved(&s.look));
        assert_eq!(colours(&library, &s.look), wanted[1]);
    }

    /// With the real settings of this PC, which are only read:
    /// `SCREENLUT_SETTINGS=<settings.json> cargo test live_settings -- --ignored --nocapture`
    #[test]
    #[ignore = "needs the settings of a user"]
    fn live_settings_keep_their_colours() {
        let path = std::env::var("SCREENLUT_SETTINGS").expect("SCREENLUT_SETTINGS names a file");
        let mut s: Settings = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let mut library = Library::load();
        let before: Vec<_> = s
            .looks_mut()
            .map(|look| {
                let mut old = look.clone();
                if let Some(entry) = library.find(&look.filter).filter(|_| look.is_mine()) {
                    old.tweaks = entry.look().tweaks.plus(look.tweaks);
                }
                (library.find(&old.filter).is_some()).then(|| colours(&library, &old))
            })
            .collect();
        let mut new = 0;
        convert(&mut s, &mut library, |_| {
            new += 1;
            Ok(format!("mine-new{new}"))
        });
        let known = before.iter().filter(|b| b.is_some()).count();
        for (look, old) in s.looks_mut().zip(&before) {
            if let Some(old) = old {
                assert_eq!(colours(&library, look), *old);
            }
        }
        println!(
            "{} looks, {known} compared, {new} new filters",
            before.len()
        );
        for p in &s.profiles {
            println!("{}: {}", p.name, library.name(&p.look.filter));
        }
    }
}
