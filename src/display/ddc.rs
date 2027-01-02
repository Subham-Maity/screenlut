//! Talks to the monitor itself over DDC/CI.
//!
//! The list of capabilities is never read: with some monitors that stops the whole PC. Each known
//! setting is asked for directly instead.

use super::feature::{Fact, Values, FACTS};
use super::originals::Store;
use super::queue::{Job, Queue};
use super::targets::Target;
use super::wire::{answers, read, read_twice, write, Handles, PAUSE};
use super::{laptop, Control, Feature};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;

pub enum Answer {
    /// Everything this monitor supports. Empty when it doesn't answer.
    Controls(BTreeMap<Feature, Control>),
    Control(Feature, Control),
    Problem(String),
}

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
        queue: Queue::new(jobs),
        known: BTreeMap::new(),
        complete: false,
    };
    while let Some(job) = line.queue.next() {
        match job {
            Job::Read => line.read_all(),
            Job::Moved(target) => line.target = target,
            Job::Set(feature, value) => line.set(feature, value),
            Job::Restore(values) => line.restore(&values),
            Job::Apply(values) => line.apply(&values),
        }
    }
}

struct Line<T: Fn(Answer)> {
    target: Target,
    store: Arc<Mutex<Store>>,
    hold: Arc<AtomicBool>,
    tell: T,
    queue: Queue,
    known: BTreeMap<Feature, Control>,
    /// Every setting was read at least once
    complete: bool,
}

impl<T: Fn(Answer)> Line<T> {
    /// Waits until the screens are really there.
    fn rest(&self) {
        while self.hold.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Reads everything, unless the user wants something in the meantime. Then it is done later.
    fn read_all(&mut self) {
        let found = loop {
            self.rest();
            if let Some(found) = self.read_once() {
                break found;
            }
            if self.queue.is_urgent() {
                return self.queue.add(Job::Read);
            }
        };
        if found.is_empty() && !self.known.is_empty() {
            // It did answer before, so it is only silent for now
            (self.tell)(Answer::Problem(self.silent()));
        } else {
            self.known = found;
            self.complete = true;
        }
        (self.tell)(Answer::Controls(self.known.clone()));
    }

    /// Tells the window what was written. `moved` says that other settings may have changed too.
    fn finish(&mut self, moved: bool) {
        if moved || !self.complete {
            self.queue.add(Job::Read);
        }
        // With a new wish waiting, the window already shows what comes next
        if self.complete && !self.queue.is_urgent() {
            (self.tell)(Answer::Controls(self.known.clone()));
        }
    }

    /// `None` when something came in the middle of it.
    fn read_once(&mut self) -> Option<BTreeMap<Feature, Control>> {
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
                if self.hold.load(Relaxed) || self.queue.is_urgent() {
                    self.store.lock().unwrap().stop_reading(&self.target.key);
                    self.known.extend(found);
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

    fn ask_everything(&mut self, monitor: &HANDLE) -> BTreeMap<Feature, Control> {
        let mut found = BTreeMap::new();
        for fact in FACTS {
            if !self.is_for(fact) {
                continue;
            }
            if self.hold.load(Relaxed) || self.queue.is_urgent() {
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

    /// The numbers of one maker mean something else on other monitors. The path of a monitor starts
    /// with the three letters of its maker.
    fn is_for(&self, fact: &Fact) -> bool {
        let made_by = |m| self.target.key.contains(&format!("DISPLAY#{m}"));
        fact.maker.is_none_or(made_by)
    }

    /// A setting that is known, or is asked for now because reading isn't done yet.
    fn control(&mut self, feature: Feature) -> Option<Control> {
        // The same thing twice, and the maker's own one counts
        let better = match feature {
            Feature::Preset => Some(Feature::Temperature),
            Feature::StandardMode => Some(Feature::Mode),
            _ => None,
        };
        if better.is_some_and(|b| self.control(b).is_some()) {
            return None;
        }
        if let Some(control) = self.known.get(&feature) {
            return Some(*control);
        }
        let asked = self.complete || self.target.laptop;
        if asked || !feature.fact().is_some_and(|f| self.is_for(f)) {
            return None;
        }
        let handles = Handles::open(&self.target.display)?;
        let control = read_twice(&handles.only()?, feature)?;
        self.known.insert(feature, control);
        Some(control)
    }

    fn set(&mut self, feature: Feature, value: i32) {
        let Some(control) = self.control(feature) else {
            return;
        };
        let value = within(feature, control, value);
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
            self.queue.add(Job::Read);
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

    /// Sets many values at once, after saving every old one. What is known to be different goes
    /// first, so that the whole change is over in a moment. Everything is checked after that.
    fn apply(&mut self, values: &[(Feature, i32)]) {
        if !self.wait() {
            (self.tell)(Answer::Problem(self.silent()));
            return;
        }
        let mut wanted: Vec<(Feature, i32)> = Vec::new();
        for (feature, value) in values {
            if let Some(control) = self.control(*feature) {
                wanted.push((*feature, within(*feature, control, *value)));
            }
        }
        let different = |(f, v): &&(Feature, i32)| self.known.get(f).map(|c| c.value) != Some(*v);
        let first: Vec<_> = wanted.iter().filter(different).copied().collect();
        let mut moved = first.iter().any(|(f, _)| f.changes_others());
        if !self.save_and_write(&first) {
            return;
        }
        // The user may have used the buttons of the monitor, so the rest is looked at too
        let mut rest = Vec::new();
        for (feature, value) in &wanted {
            if self.queue.is_urgent() {
                return self.finish(true);
            }
            if self.now_for_sure(*feature).is_some_and(|now| now != *value) {
                rest.push((*feature, *value));
            }
        }
        if !rest.is_empty() {
            moved = true;
            if !self.save_and_write(&rest) {
                return;
            }
            self.write_all(&wanted);
        }
        let mut refused = 0;
        for (feature, value) in &rest {
            if self.now(*feature) != Some(*value) {
                refused += 1;
            }
        }
        if refused > 0 {
            (self.tell)(Answer::Problem(format!(
                "{} didn't take {refused} of the saved settings. Its picture mode or HDR can lock them.",
                self.target.name
            )));
        }
        self.finish(moved);
    }

    /// Nothing is written whose old value isn't known and saved. False when saving failed.
    fn save_and_write(&mut self, values: &[(Feature, i32)]) -> bool {
        let mut values = values.to_vec();
        let mut old = Vec::new();
        values.retain(|(feature, _)| {
            if self
                .store
                .lock()
                .unwrap()
                .is_noted(&self.target.key, *feature)
            {
                return true;
            }
            let now = self.now_for_sure(*feature);
            old.extend(now.map(|now| (*feature, now)));
            now.is_some()
        });
        if let Some((feature, _)) = values.iter().find(|(f, _)| f.changes_others()).copied() {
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
            return false;
        }
        for (feature, value) in values {
            if self.write(feature, value) {
                if let Some(control) = self.known.get_mut(&feature) {
                    control.value = value;
                }
            }
        }
        true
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
        // A profile may have written more since the reset was clicked
        let mut open = (self.store.lock().unwrap()).to_restore(&self.target.key, true);
        open.extend(
            values
                .iter()
                .filter(|(f, _)| !open.iter().any(|(o, _)| o == f))
                .copied()
                .collect::<Vec<_>>(),
        );
        open.retain(|(f, _)| f.in_monitor());
        if open.is_empty() {
            if self.complete {
                self.finish(false);
            }
            return;
        }
        self.write_all(&open);
        let moved = open.iter().any(|(f, _)| f.changes_others());
        open.retain(|(feature, value)| {
            let back = self.now(*feature) == Some(*value);
            if back {
                if let Some(control) = self.known.get_mut(feature) {
                    control.value = *value;
                }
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
        self.finish(moved || !open.is_empty());
    }
}

fn within(feature: Feature, control: Control, value: i32) -> i32 {
    match feature.fact().map(|f| f.values) {
        Some(Values::Scale) => value.clamp(0, control.max),
        _ => value,
    }
}

#[cfg(test)]
mod tests;
