//! Old values on disk, always before the first change.
//!
//! `originals.json` has the values from before ScreenLUT ever changed them, for "Reset everything".
//! `journal.json` has the values from before this run. It is removed at a normal end, so finding it
//! at the start means that the app or the PC crashed.

use super::Feature;
use crate::files;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

type Values = BTreeMap<Feature, i32>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Original {
    value: i32,
    /// ScreenLUT has changed it, and it was not put back since
    changed: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    monitors: BTreeMap<String, BTreeMap<Feature, Original>>,
    /// Monitors that are not read any more, because the PC stopped the last time
    avoid: Vec<String>,
}

#[derive(Debug)]
pub struct Store {
    folder: PathBuf,
    saved: Saved,
    journal: BTreeMap<String, Values>,
    left_over: BTreeMap<String, Values>,
    /// Monitors that are being read right now
    reading: BTreeSet<String>,
}

impl Store {
    pub fn open() -> Self {
        let running = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        let booted = SystemTime::now() - Duration::from_millis(running);
        Self::in_folder(files::home(), booted)
    }

    pub(super) fn in_folder(folder: PathBuf, booted: SystemTime) -> Self {
        let mut saved: Saved = files::load(&folder.join("originals.json")).unwrap_or_default();
        let marker = folder.join("reading.txt");
        if let Ok(keys) = std::fs::read_to_string(&marker) {
            // If only the app was ended, the monitor did nothing wrong
            let written = std::fs::metadata(&marker).and_then(|m| m.modified());
            if written.is_ok_and(|time| time < booted) {
                for key in keys.lines().filter(|k| !k.is_empty()) {
                    if !saved.avoid.iter().any(|k| k == key) {
                        saved.avoid.push(key.into());
                    }
                }
                let _ = files::save(&folder.join("originals.json"), &saved);
            }
            let _ = std::fs::remove_file(&marker);
        }
        Self {
            left_over: files::load(&folder.join("journal.json")).unwrap_or_default(),
            journal: BTreeMap::new(),
            reading: BTreeSet::new(),
            saved,
            folder,
        }
    }

    fn save(&self) -> Result<(), String> {
        files::save(&self.folder.join("originals.json"), &self.saved)
            .and_then(|()| {
                let path = self.folder.join("journal.json");
                if self.journal.is_empty() && self.left_over.is_empty() {
                    match std::fs::remove_file(path) {
                        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                        _ => Ok(()),
                    }
                } else {
                    let mut all = self.left_over.clone();
                    for (key, values) in &self.journal {
                        for (feature, value) in values {
                            all.entry(key.clone())
                                .or_default()
                                .entry(*feature)
                                .or_insert(*value);
                        }
                    }
                    files::save(&path, &all)
                }
            })
            .map_err(|e| format!("The old value can't be saved, so nothing was changed: {e}"))
    }

    /// Has to succeed before anything is written to a monitor.
    pub fn before_change(&mut self, key: &str, feature: Feature, now: i32) -> Result<(), String> {
        self.before_changes(key, &[(feature, now)])
    }

    /// The same for a change that moves other settings with it.
    pub fn before_changes(&mut self, key: &str, now: &[(Feature, i32)]) -> Result<(), String> {
        let mut new = false;
        for (feature, value) in now {
            new |= self.note(key, *feature, *value);
        }
        if new {
            self.save()
        } else {
            Ok(())
        }
    }

    /// The old value is known already, on disk too.
    pub fn is_noted(&self, key: &str, feature: Feature) -> bool {
        let changed = |m: &BTreeMap<Feature, Original>| m.get(&feature).is_some_and(|o| o.changed);
        self.saved.monitors.get(key).is_some_and(changed)
            && (self.journal.get(key)).is_some_and(|j| j.contains_key(&feature))
    }

    fn note(&mut self, key: &str, feature: Feature, now: i32) -> bool {
        let original = self
            .saved
            .monitors
            .entry(key.into())
            .or_default()
            .entry(feature)
            .or_insert(Original {
                value: now,
                changed: false,
            });
        let first = !original.changed;
        if first {
            // Nothing of ours is active, so what the monitor has now is what the user wants back
            *original = Original {
                value: now,
                changed: true,
            };
        }
        let values = self.journal.entry(key.into()).or_default();
        let new = !values.contains_key(&feature);
        values.entry(feature).or_insert(now);
        first || new
    }

    /// What "Reset everything" puts back, in the right order. The SDR brightness of HDR can only
    /// be changed while HDR is on.
    pub fn to_restore(&self, key: &str, hdr: bool) -> Vec<(Feature, i32)> {
        let values = self.saved.monitors.get(key);
        values
            .into_iter()
            .flatten()
            .filter(|(f, o)| o.changed && (hdr || **f != Feature::White))
            .map(|(f, o)| (*f, o.value))
            .collect()
    }

    pub fn is_changed(&self, key: &str, hdr: bool) -> bool {
        !self.to_restore(key, hdr).is_empty()
    }

    pub fn restored(&mut self, key: &str, feature: Feature) {
        if let Some(original) = self
            .saved
            .monitors
            .get_mut(key)
            .and_then(|m| m.get_mut(&feature))
        {
            original.changed = false;
        }
        for list in [&mut self.journal, &mut self.left_over] {
            if let Some(values) = list.get_mut(key) {
                values.remove(&feature);
                if values.is_empty() {
                    list.remove(key);
                }
            }
        }
        let _ = self.save();
    }

    /// "Use the current values as original": nothing counts as changed any more.
    pub fn accept(&mut self, key: &str) {
        self.saved.monitors.remove(key);
        self.journal.remove(key);
        self.left_over.remove(key);
        let _ = self.save();
    }

    /// Values that were not put back after a crash.
    pub fn left_over(&self) -> Vec<(String, Vec<(Feature, i32)>)> {
        self.left_over
            .iter()
            .map(|(key, values)| (key.clone(), values.iter().map(|(f, v)| (*f, *v)).collect()))
            .collect()
    }

    pub fn forget_left_over(&mut self) {
        self.left_over.clear();
        let _ = self.save();
    }

    /// The app ends normally. What the user set stays, and nothing has to be offered next time.
    pub fn normal_end(&mut self) {
        self.journal.clear();
        let _ = self.save();
    }

    /// A few monitors can stop the whole PC when they are read. This leaves a trace for that case.
    pub fn start_reading(&mut self, key: &str) -> bool {
        self.reading.insert(key.into());
        self.mark_reading()
    }

    pub fn stop_reading(&mut self, key: &str) {
        self.reading.remove(key);
        self.mark_reading();
    }

    /// Several monitors can be read at the same time, each on its own thread.
    fn mark_reading(&self) -> bool {
        let marker = self.folder.join("reading.txt");
        if self.reading.is_empty() {
            return std::fs::remove_file(marker).is_ok();
        }
        let keys: Vec<&str> = self.reading.iter().map(String::as_str).collect();
        files::write_atomic(&marker, keys.join("\n").as_bytes()).is_ok()
    }

    pub fn is_avoided(&self, key: &str) -> bool {
        self.saved.avoid.iter().any(|k| k == key)
    }

    pub fn stop_avoiding(&mut self, key: &str) {
        self.saved.avoid.retain(|k| k != key);
        let _ = self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_that_move_together_are_kept_together() {
        let mut store = Store::in_folder(files::scratch("together"), before());
        store.before_change("a", Feature::Brightness, 55).unwrap();
        let all = [
            (Feature::BlueLight, 0),
            (Feature::Brightness, 30),
            (Feature::Temperature, 4),
        ];
        assert!(!store.is_noted("a", Feature::Temperature));
        store.before_changes("a", &all).unwrap();
        assert!(store.is_noted("a", Feature::Temperature));
        // Low blue light moves the other two, so it goes back first
        assert_eq!(
            store.to_restore("a", true),
            vec![
                (Feature::BlueLight, 0),
                (Feature::Temperature, 4),
                (Feature::Brightness, 55)
            ]
        );
    }

    #[test]
    fn the_first_value_survives_every_change() {
        let folder = files::scratch("originals");
        let mut store = Store::in_folder(folder.clone(), before());
        store.before_change("a", Feature::Brightness, 70).unwrap();
        store.before_change("a", Feature::Brightness, 30).unwrap();
        store.before_change("a", Feature::Hdr, 0).unwrap();
        assert!(folder.join("journal.json").exists());
        store.normal_end();
        assert!(!folder.join("journal.json").exists());

        // A later run changes it again and crashes
        let mut store = Store::in_folder(folder.clone(), before());
        assert!(store.left_over().is_empty());
        store.before_change("a", Feature::Brightness, 30).unwrap();
        drop(store);

        let mut store = Store::in_folder(folder, before());
        assert_eq!(
            store.left_over(),
            vec![("a".into(), vec![(Feature::Brightness, 30)])]
        );
        assert_eq!(
            store.to_restore("a", true),
            vec![(Feature::Hdr, 0), (Feature::Brightness, 70)]
        );
        store.restored("a", Feature::Brightness);
        store.restored("a", Feature::Hdr);
        assert!(!store.is_changed("a", true) && store.left_over().is_empty());

        // The user changed the monitor by hand in between: that is the new original
        store.before_change("a", Feature::Brightness, 55).unwrap();
        assert_eq!(store.to_restore("a", true), vec![(Feature::Brightness, 55)]);
    }

    #[test]
    fn a_monitor_that_stopped_the_pc_is_avoided() {
        let folder = files::scratch("avoid");
        let open = |booted| Store::in_folder(folder.clone(), booted);
        let mut store = open(before());
        assert!(store.start_reading("bad") && store.start_reading("also bad"));
        store.start_reading("good");
        store.stop_reading("good");
        assert!(!store.is_avoided("bad"));
        drop(store);
        let after = SystemTime::now() + Duration::from_secs(60);
        let mut store = open(after);
        assert!(store.is_avoided("bad") && store.is_avoided("also bad"));
        assert!(!store.is_avoided("good"));
        store.stop_avoiding("bad");
        assert!(!open(after).is_avoided("bad"));
    }

    #[test]
    fn ending_only_the_app_blames_no_monitor() {
        let folder = files::scratch("blame");
        let mut store = Store::in_folder(folder.clone(), before());
        store.start_reading("good");
        drop(store);
        assert!(!Store::in_folder(folder, before()).is_avoided("good"));
    }

    fn before() -> SystemTime {
        SystemTime::now() - Duration::from_secs(3600)
    }
}
