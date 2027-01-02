//! Talks to the monitor itself over DDC/CI.
//!
//! The list of capabilities is never read: with some monitors that stops the whole PC. Each known
//! setting is asked for directly instead.

use super::feature::{Values, FACTS};
use super::originals::Store;
use super::targets::Target;
use super::wire::{answers, read, read_twice, write, Handles, PAUSE};
use super::{laptop, Control, Feature};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;

#[derive(Debug)]
pub enum Job {
    Read,
    Set(Feature, i32),
    Restore(Vec<(Feature, i32)>),
    /// Everything a profile wants
    Apply(Vec<(Feature, i32)>),
    /// Windows gave the display another name
    Moved(Target),
}

pub enum Answer {
    /// Everything this monitor supports. Empty when it doesn't answer.
    Controls(BTreeMap<Feature, Control>),
    Control(Feature, Control),
    Problem(String),
}

/// A slider sends many values. Only the one it stops at is written.
const QUIET: Duration = Duration::from_millis(300);
/// Some monitors say nothing for several seconds after a change, or just now and then.
const PATIENCE: Duration = Duration::from_secs(20);

/// One of these runs per monitor, because each answer takes a while and some never come.
/// While `hold` is set, the screens are off or waking up and nothing is sent to them.
pub fn run(
    target: Target,
    store: Arc<Mutex<Store>>,
    hold: Arc<AtomicBool>,
    jobs: Receiver<Job>,
    tell: impl Fn(Answer),
) {
    let mut line = Line {
        target,
        store,
        hold,
        tell,
        known: BTreeMap::new(),
    };
    let mut waiting: BTreeMap<Feature, i32> = BTreeMap::new();
    loop {
        let job = if waiting.is_empty() {
            jobs.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            jobs.recv_timeout(QUIET)
        };
        match job {
            Ok(Job::Read) => line.read_all(),
            Ok(Job::Moved(target)) => line.target = target,
            Ok(Job::Set(feature, value)) => {
                waiting.insert(feature, value);
            }
            Ok(Job::Restore(values)) => {
                waiting.clear();
                line.restore(&values);
            }
            Ok(Job::Apply(values)) => {
                waiting.clear();
                line.apply(&values);
            }
            Err(RecvTimeoutError::Timeout) => {
                for (feature, value) in std::mem::take(&mut waiting) {
                    line.set(feature, value);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

struct Line<T: Fn(Answer)> {
    target: Target,
    store: Arc<Mutex<Store>>,
    hold: Arc<AtomicBool>,
    tell: T,
    known: BTreeMap<Feature, Control>,
}

impl<T: Fn(Answer)> Line<T> {
    /// Waits until the screens are really there.
    fn rest(&self) {
        while self.hold.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn read_all(&mut self) {
        let found = loop {
            self.rest();
            if let Some(found) = self.read_once() {
                break found;
            }
        };
        if found.is_empty() && !self.known.is_empty() {
            // It did answer before, so it is only silent for now
            (self.tell)(Answer::Problem(self.silent()));
        } else {
            self.known = found;
        }
        (self.tell)(Answer::Controls(self.known.clone()));
    }

    /// `None` when the screens went off in the middle of it.
    fn read_once(&self) -> Option<BTreeMap<Feature, Control>> {
        let mut found = BTreeMap::new();
        if self.target.laptop {
            if let Some(value) = laptop::brightness() {
                let control = Control {
                    value,
                    max: 100,
                    locked: false,
                };
                found.insert(Feature::Brightness, control);
            }
        } else if let Some(handles) = Handles::open(&self.target.display) {
            // Without the trace on disk nothing would stop a second crash
            if self.store.lock().unwrap().start_reading(&self.target.key) {
                if let Some(monitor) = handles.only().filter(|m| answers(m)) {
                    found = self.ask_everything(&monitor);
                }
                if self.hold.load(Relaxed) {
                    self.store.lock().unwrap().stop_reading(&self.target.key);
                    return None;
                }
            } else {
                (self.tell)(Answer::Problem(format!(
                    "{} was not read, because nothing can be saved on this PC right now.",
                    self.target.name
                )));
            }
            self.store.lock().unwrap().stop_reading(&self.target.key);
        }
        if found.contains_key(&Feature::Temperature) {
            // The same thing twice, and the maker's own one knows the right names
            found.remove(&Feature::Preset);
        }
        if found.contains_key(&Feature::Mode) {
            found.remove(&Feature::StandardMode);
        }
        Some(found)
    }

    fn silent(&self) -> String {
        format!("{} doesn't answer right now.", self.target.name)
    }

    /// Waits for a monitor that has answered before. False when it stays silent.
    fn wait(&self) -> bool {
        if self.target.laptop {
            return true;
        }
        self.rest();
        let start = Instant::now();
        loop {
            let handles = Handles::open(&self.target.display);
            if (handles.as_ref().and_then(Handles::only)).is_some_and(|m| answers(&m)) {
                return true;
            }
            if start.elapsed() > PATIENCE {
                return false;
            }
            std::thread::sleep(PAUSE * 5);
        }
    }

    /// The same as `now`, for when the answer matters.
    fn now_for_sure(&self, feature: Feature) -> Option<i32> {
        self.now(feature).or_else(|| {
            self.wait();
            self.now(feature)
        })
    }

    fn ask_everything(&self, monitor: &HANDLE) -> BTreeMap<Feature, Control> {
        let mut found = BTreeMap::new();
        // The path of a monitor starts with the three letters of its maker
        let mine = |maker: Option<&str>| {
            maker.is_none_or(|m| self.target.key.contains(&format!("DISPLAY#{m}")))
        };
        for fact in FACTS.iter().filter(|f| mine(f.maker)) {
            if self.hold.load(Relaxed) {
                break;
            }
            if let Some(control) = read_twice(monitor, fact.feature) {
                found.insert(fact.feature, control);
            }
            // All of them take seconds, so the first ones are shown early
            if self.known.is_empty() && found.len() == 6 {
                (self.tell)(Answer::Controls(found.clone()));
            }
        }
        found
    }

    fn now(&self, feature: Feature) -> Option<i32> {
        self.rest();
        if self.target.laptop {
            return laptop::brightness();
        }
        let handles = Handles::open(&self.target.display)?;
        read(&handles.only()?, feature).map(|c| c.value)
    }

    fn write(&self, feature: Feature, value: i32) -> bool {
        self.rest();
        if self.target.laptop {
            return feature == Feature::Brightness && laptop::set_brightness(value);
        }
        let Some(handles) = Handles::open(&self.target.display) else {
            return false;
        };
        handles.only().is_some_and(|m| write(&m, feature, value))
    }

    fn set(&mut self, feature: Feature, value: i32) {
        let Some(control) = self.known.get(&feature).copied() else {
            return;
        };
        let value = match feature.fact().map(|f| f.values) {
            Some(Values::Scale) => value.clamp(0, control.max),
            _ => value,
        };
        let Some(now) = self.now_for_sure(feature) else {
            (self.tell)(Answer::Problem(self.silent()));
            (self.tell)(Answer::Control(feature, control));
            return;
        };
        if now != value {
            let mut old = vec![(feature, now)];
            if feature.changes_others() {
                old.extend(self.others(feature));
            }
            let saved = (self.store.lock().unwrap()).before_changes(&self.target.key, &old);
            if let Err(problem) = saved {
                (self.tell)(Answer::Problem(problem));
                (self.tell)(Answer::Control(feature, control));
                return;
            }
            self.write(feature, value);
        }
        self.check(feature, control.max, value);
        if now != value && feature.changes_others() {
            self.read_all();
        }
    }

    /// Settings that may move together with this one and have no saved value yet.
    fn others(&self, feature: Feature) -> Vec<(Feature, i32)> {
        let missing = |f: &Feature| {
            let store = self.store.lock().unwrap();
            *f != feature && !f.stands_alone() && !store.is_noted(&self.target.key, *f)
        };
        let features = self.known.keys().copied().filter(missing);
        features
            .filter_map(|f| self.now(f).map(|value| (f, value)))
            .collect()
    }

    /// The monitor has the last word.
    fn check(&mut self, feature: Feature, max: i32, wanted: i32) {
        let mut value = self.now_for_sure(feature);
        if value != Some(wanted) {
            std::thread::sleep(PAUSE * 3);
            value = self.now(feature);
        }
        let value = value.unwrap_or(wanted);
        let control = Control {
            value,
            max,
            locked: value != wanted,
        };
        self.known.insert(feature, control);
        (self.tell)(Answer::Control(feature, control));
    }

    /// Sets many values at once, after saving every old one.
    fn apply(&mut self, values: &[(Feature, i32)]) {
        if self.known.is_empty() {
            self.read_all();
        }
        if self.known.is_empty() {
            return;
        }
        if !self.wait() {
            (self.tell)(Answer::Problem(self.silent()));
            return;
        }
        let mut wanted: Vec<(Feature, i32)> = Vec::new();
        for (feature, value) in values {
            if let Some(control) = self.known.get(feature) {
                let scale = feature.fact().is_some_and(|f| f.values == Values::Scale);
                let value = if scale {
                    (*value).clamp(0, control.max)
                } else {
                    *value
                };
                wanted.push((*feature, value));
            }
        }
        // Only what is different is touched, and nothing whose old value isn't known
        let mut old = Vec::new();
        wanted.retain(|(feature, value)| match self.now_for_sure(*feature) {
            Some(now) => {
                if now != *value {
                    old.push((*feature, now));
                }
                true
            }
            None => false,
        });
        if old.is_empty() {
            self.read_all();
            return;
        }
        if let Some((feature, _)) = old.iter().find(|(f, _)| f.changes_others()).copied() {
            // Settings that are right now can still be moved by this one
            for (feature, now) in self.others(feature) {
                if old.iter().all(|(f, _)| *f != feature) {
                    old.push((feature, now));
                }
            }
        }
        let saved = (self.store.lock().unwrap()).before_changes(&self.target.key, &old);
        if let Err(problem) = saved {
            (self.tell)(Answer::Problem(problem));
            return;
        }
        self.write_all(&wanted);
        let refused = wanted
            .iter()
            .filter(|(feature, value)| self.now(*feature) != Some(*value))
            .count();
        if refused > 0 {
            (self.tell)(Answer::Problem(format!(
                "{} didn't take {refused} of the saved settings. Its picture mode or HDR can lock them.",
                self.target.name
            )));
        }
        self.read_all();
    }

    /// One setting can move another one that is right already, so everything is checked again.
    fn write_all(&self, values: &[(Feature, i32)]) {
        for _ in 0..3 {
            if !self.wait() {
                break;
            }
            let mut moved = false;
            for (feature, value) in values {
                if self.now(*feature) != Some(*value) {
                    moved = true;
                    self.write(*feature, *value);
                }
            }
            if !moved {
                break;
            }
            std::thread::sleep(PAUSE * 3);
        }
    }

    fn restore(&mut self, values: &[(Feature, i32)]) {
        let mut open = values.to_vec();
        open.retain(|(f, _)| f.in_monitor());
        self.write_all(&open);
        open.retain(|(feature, value)| {
            let back = self.now(*feature) == Some(*value);
            if back {
                (self.store.lock().unwrap()).restored(&self.target.key, *feature);
            }
            !back
        });
        if !open.is_empty() {
            (self.tell)(Answer::Problem(format!(
                "{} didn't take all its old values back. Use \"Reset everything\" again in a moment, with HDR off.",
                self.target.name
            )));
        }
        self.read_all();
    }
}

#[cfg(test)]
mod tests {
    use super::super::feature::{gamma_of, with_gamma};
    use super::*;

    /// Changes real monitors for about a second and puts everything back:
    /// `SCREENLUT_LIVE=<empty folder> cargo test live -- --ignored --nocapture`
    #[test]
    #[ignore = "writes to the connected monitors"]
    fn live_changes_go_in_and_come_back() {
        let folder = std::env::var("SCREENLUT_LIVE").expect("SCREENLUT_LIVE names a folder");
        let store = Arc::new(Mutex::new(Store::in_folder(
            folder.into(),
            std::time::UNIX_EPOCH,
        )));
        let all: Vec<_> = super::super::targets::list()
            .into_iter()
            .map(|target| (target, store.clone()))
            .map(|(target, store)| std::thread::spawn(move || live(target, store)))
            .collect();
        let failed: Vec<_> = all.into_iter().flat_map(|t| t.join().unwrap()).collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }

    fn live(target: Target, store: Arc<Mutex<Store>>) -> Vec<String> {
        let mut failed = Vec::new();
        let name = target.name.clone();
        let key = target.key.clone();
        let mut line = Line {
            hold: Arc::default(),
            target,
            store: store.clone(),
            tell: |_| {},
            known: BTreeMap::new(),
        };
        line.read_all();
        let before = line.known.clone();
        println!("{name}: {} settings", before.len());
        if before.is_empty() && !line.target.laptop {
            failed.push(format!("{name} gave no answer"));
        }
        for (feature, c) in &before {
            println!("  {feature:?} {} of {}", c.value, c.max);
        }
        let other = |c: &Control, step| match c.value >= step {
            true => c.value - step,
            false => c.value + step,
        };
        let all: &[Feature] = &[
            Feature::Brightness,
            Feature::Gamma,
            Feature::BlackBoost,
            Feature::Overdrive,
            Feature::BlueLight,
        ];
        // Elsewhere only the one setting that every monitor has
        let some = if key.contains("#ACR") { all } else { &all[..1] };
        for feature in some {
            let Some(old) = before.get(feature) else {
                continue;
            };
            let new = match feature {
                Feature::Brightness => other(old, 5),
                Feature::Gamma if gamma_of(old.value) == Some(220) => with_gamma(old.value, 240),
                Feature::Gamma => with_gamma(old.value, 220),
                _ => other(old, 1),
            };
            line.set(*feature, new);
            let got = line.now_for_sure(*feature);
            std::thread::sleep(Duration::from_secs(1));
            let saved = store.lock().unwrap().to_restore(&key, true);
            line.restore(&saved);
            let back = line.now_for_sure(*feature);
            println!(
                "  {feature:?}: {} -> {new}, got {got:?}, back {back:?}",
                old.value
            );
            if got != Some(new) || back != Some(old.value) {
                failed.push(format!("{name} {feature:?}"));
            }
        }
        // The way of a profile: several values at once, and back
        let some: Vec<_> = [Feature::Brightness, Feature::Gamma]
            .iter()
            .filter(|f| some.contains(f) && before.contains_key(f))
            .map(|f| match (f, before[f]) {
                (Feature::Brightness, c) => (*f, other(&c, 5)),
                (_, c) if gamma_of(c.value) == Some(220) => (*f, with_gamma(c.value, 240)),
                (_, c) => (*f, with_gamma(c.value, 220)),
            })
            .collect();
        line.apply(&some);
        for (feature, value) in &some {
            if line.now_for_sure(*feature) != Some(*value) {
                failed.push(format!("{name}: a profile can't set {feature:?}"));
            }
        }
        println!("  profile {some:?}");
        let saved = store.lock().unwrap().to_restore(&key, true);
        line.restore(&saved);
        for (feature, old) in &before {
            let now = line.known.get(feature).map(|c| c.value);
            if now != Some(old.value) {
                failed.push(format!(
                    "{name} {feature:?} was {} and is {now:?}",
                    old.value
                ));
            }
        }
        failed
    }
}
