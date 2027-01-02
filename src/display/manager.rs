//! Keeps the list of monitors up to date for `core`. Nothing in here waits: slow work runs on one
//! thread for Windows and one per monitor, and the answers come back as messages.

use super::ddc::{self, Answer};
use super::originals::Store;
use super::queue::Job;
use super::targets::{self, Target};
use super::{hdr, Feature, Link, Monitor};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// An answer from one of the threads. `core` hands it to `Manager::take`.
pub enum Report {
    Found(Vec<(Target, Option<hdr::State>, Option<i32>)>),
    Monitor(String, Answer),
    Problem(String),
}

enum WindowsJob {
    Refresh,
    Set(Target, Feature, i32),
    Restore(Target, Vec<(Feature, i32)>),
}

type Tell = Arc<dyn Fn(Report) + Send + Sync>;

struct Line {
    target: Target,
    jobs: Sender<Job>,
}

pub struct Manager {
    monitors: Vec<Monitor>,
    /// Monitors that are off or not connected right now, with everything that is known about them
    away: BTreeMap<String, Monitor>,
    lines: BTreeMap<String, Line>,
    windows: Sender<WindowsJob>,
    store: Arc<Mutex<Store>>,
    tell: Tell,
    /// The window or auto mode needs the values inside the monitors
    wanted: bool,
    /// No monitor is asked or changed while this is set
    hold: Arc<AtomicBool>,
}

impl Manager {
    /// `tell` is called from other threads.
    pub fn new(tell: impl Fn(Report) + Send + Sync + 'static) -> Self {
        let tell: Tell = Arc::new(tell);
        let store = Arc::new(Mutex::new(Store::open()));
        let (windows, jobs) = channel();
        let (send, keep) = (Arc::clone(&tell), Arc::clone(&store));
        std::thread::spawn(move || windows_thread(&jobs, &keep, &send));
        let manager = Self {
            monitors: Vec::new(),
            away: BTreeMap::new(),
            lines: BTreeMap::new(),
            windows,
            store,
            tell,
            wanted: false,
            hold: Arc::default(),
        };
        manager.refresh();
        manager
    }

    pub fn monitors(&self) -> &[Monitor] {
        &self.monitors
    }

    /// For screens that are off or waking up. What is asked for meanwhile waits.
    pub fn hold(&self, on: bool) {
        self.hold.store(on, Relaxed);
    }

    pub fn refresh(&self) {
        let _ = self.windows.send(WindowsJob::Refresh);
    }

    /// Reads the values inside every monitor that wasn't asked yet.
    pub fn read_controls(&mut self, again: bool) {
        self.wanted = true;
        for monitor in &mut self.monitors {
            let busy = monitor.link == Link::Reading || monitor.link == Link::Avoided;
            if busy || (monitor.link != Link::NotAsked && !again) {
                continue;
            }
            if let Some(line) = self.lines.get(&monitor.key) {
                monitor.link = Link::Reading;
                let _ = line.jobs.send(Job::Read);
            }
        }
    }

    /// The user wants to try a monitor again that was left alone.
    pub fn try_again(&mut self, key: &str) {
        self.store.lock().unwrap().stop_avoiding(key);
        if let Some(monitor) = self.monitors.iter_mut().find(|m| m.key == key) {
            monitor.link = Link::NotAsked;
        }
        self.read_controls(false);
    }

    pub fn set(&mut self, key: &str, feature: Feature, value: i32) {
        let Some(line) = self.lines.get(key) else {
            return;
        };
        if matches!(feature, Feature::Hdr | Feature::White) {
            let _ = self
                .windows
                .send(WindowsJob::Set(line.target.clone(), feature, value));
        } else {
            let _ = line.jobs.send(Job::Set(feature, value));
        }
        // The window shows the new value at once. The answer of the monitor corrects it if needed.
        if let Some(monitor) = self.monitors.iter_mut().find(|m| m.key == key) {
            match feature {
                Feature::White => monitor.white = Some(value),
                Feature::Hdr => {}
                _ => {
                    if let Some(control) = monitor.controls.get_mut(&feature) {
                        control.value = value;
                    }
                }
            }
        }
    }

    /// Gives a monitor the values of a profile.
    pub fn apply(&mut self, key: &str, values: Vec<(Feature, i32)>) {
        let monitor = self.monitors.iter_mut().find(|m| m.key == key);
        let (Some(line), Some(monitor)) = (self.lines.get(key), monitor) else {
            return;
        };
        if values.is_empty() || matches!(monitor.link, Link::Avoided | Link::None) {
            return;
        }
        for (feature, value) in &values {
            if let Some(control) = monitor.controls.get_mut(feature) {
                control.value = *value;
            }
        }
        let _ = line.jobs.send(Job::Apply(values));
        if monitor.link == Link::NotAsked {
            monitor.link = Link::Reading;
            let _ = line.jobs.send(Job::Read);
        }
    }

    /// Puts the original values back, on one monitor or on all.
    pub fn restore(&mut self, key: Option<&str>) {
        for m in &self.monitors {
            let line = self
                .lines
                .get(&m.key)
                .filter(|_| key.is_none_or(|k| k == m.key));
            if let Some(line) = line {
                let values = self.store.lock().unwrap().to_restore(&m.key, m.hdr);
                if values.is_empty() {
                    // A profile may still be on its way into the monitor
                    let _ = line.jobs.send(Job::Restore(values));
                } else {
                    self.put_back(line, values);
                }
            }
        }
    }

    /// Would `restore` switch HDR?
    pub fn restores_hdr(&self, key: Option<&str>) -> bool {
        let store = self.store.lock().unwrap();
        let here = self.monitors.iter();
        here.filter(|m| key.is_none_or(|k| k == m.key)).any(|m| {
            let values = store.to_restore(&m.key, m.hdr);
            values.contains(&(Feature::Hdr, !m.hdr as i32))
        })
    }

    /// A connected monitor still has values of ours.
    pub fn is_changed(&self) -> bool {
        let store = self.store.lock().unwrap();
        self.monitors
            .iter()
            .any(|m| store.is_changed(&m.key, m.hdr))
    }

    fn put_back(&self, line: &Line, values: Vec<(Feature, i32)>) {
        if values.is_empty() {
            return;
        }
        let _ = self
            .windows
            .send(WindowsJob::Restore(line.target.clone(), values.clone()));
        let _ = line.jobs.send(Job::Restore(values));
    }

    /// Values of a run that crashed, as far as they can be put back now. The SDR brightness of
    /// HDR has to wait until HDR is on, and a monitor until it is connected.
    fn left_over(&self) -> Vec<(String, Vec<(Feature, i32)>)> {
        let mut list = self.store.lock().unwrap().left_over();
        for (key, values) in &mut list {
            let monitor = self.monitors.iter().find(|m| m.key == *key);
            let here = monitor.is_some() || self.monitors.is_empty();
            let hdr = monitor.is_some_and(|m| m.hdr);
            values.retain(|(f, _)| here && (hdr || *f != Feature::White));
        }
        list.retain(|(_, values)| !values.is_empty());
        list
    }

    pub fn has_left_over(&self) -> bool {
        !self.left_over().is_empty()
    }

    /// The answer to "Your monitor settings were not put back last time".
    pub fn answer_left_over(&mut self, restore: bool) {
        if !restore {
            self.store.lock().unwrap().forget_left_over();
            return;
        }
        for (key, values) in self.left_over() {
            if let Some(line) = self.lines.get(&key) {
                self.put_back(line, values);
            }
        }
    }

    pub fn accept(&mut self, key: &str) {
        self.store.lock().unwrap().accept(key);
        self.mark_changed();
    }

    pub fn normal_end(&self) {
        self.store.lock().unwrap().normal_end();
    }

    /// For the end of Windows: HDR off on every monitor, right here and now.
    pub fn hdr_off_now(&self) {
        for target in targets::list() {
            if hdr::state(&target).is_some_and(|s| s.on) {
                let _ = hdr::set(&target, false);
            }
        }
    }

    /// Takes an answer of a thread. Gives a text when the user should know about a problem.
    pub fn take(&mut self, report: Report) -> Option<String> {
        let mut problem = None;
        match report {
            Report::Found(found) => self.found(found),
            Report::Problem(text) => problem = Some(text),
            Report::Monitor(key, answer) => {
                let here = self.monitors.iter_mut().find(|m| m.key == key);
                let monitor = here.or_else(|| self.away.get_mut(&key));
                match (answer, monitor) {
                    (Answer::Problem(text), _) => problem = Some(text),
                    (Answer::Controls(controls), Some(m)) => {
                        m.link = if controls.is_empty() {
                            Link::None
                        } else {
                            Link::Ready
                        };
                        m.controls = controls;
                    }
                    (Answer::Control(feature, control), Some(m)) => {
                        m.controls.insert(feature, control);
                    }
                    _ => {}
                }
            }
        }
        self.mark_changed();
        problem
    }

    fn mark_changed(&mut self) {
        let store = self.store.lock().unwrap();
        for monitor in &mut self.monitors {
            monitor.changed = store.is_changed(&monitor.key, monitor.hdr);
        }
    }

    fn found(&mut self, found: Vec<(Target, Option<hdr::State>, Option<i32>)>) {
        if found.is_empty() {
            // Only for a moment, while the displays change
            return;
        }
        let mut monitors = Vec::new();
        for old in std::mem::take(&mut self.monitors) {
            self.away.insert(old.key.clone(), old);
        }
        for (i, (target, state, white)) in found.into_iter().enumerate() {
            let mut monitor = self.away.remove(&target.key).unwrap_or_default();
            let hdr = state.is_some_and(|s| s.on);
            if monitor.hdr != hdr && monitor.link == Link::Ready {
                // Many monitors keep separate values for HDR
                monitor.link = Link::NotAsked;
            }
            if !self.lines.contains_key(&target.key) {
                let avoided = self.store.lock().unwrap().is_avoided(&target.key);
                monitor.link = if avoided {
                    Link::Avoided
                } else {
                    Link::NotAsked
                };
                self.lines
                    .insert(target.key.clone(), self.line(target.clone()));
            } else if let Some(line) = self.lines.get_mut(&target.key) {
                if line.target.display != target.display {
                    let _ = line.jobs.send(Job::Moved(target.clone()));
                }
                line.target = target.clone();
            }
            monitor.key = target.key;
            monitor.name = target.name;
            monitor.display = target.display;
            monitor.primary = i == 0;
            monitor.laptop = target.laptop;
            (monitor.width, monitor.height) = (target.width, target.height);
            monitor.refresh = target.refresh;
            monitor.hdr_supported = state.is_some_and(|s| s.supported);
            monitor.hdr = hdr;
            monitor.white = white;
            monitors.push(monitor);
        }
        self.monitors = monitors;
        if self.wanted {
            self.read_controls(false);
        }
    }

    fn line(&self, target: Target) -> Line {
        let (jobs, inbox) = channel();
        let (store, tell) = (Arc::clone(&self.store), Arc::clone(&self.tell));
        let (key, for_thread) = (target.key.clone(), target.clone());
        let hold = Arc::clone(&self.hold);
        std::thread::spawn(move || {
            ddc::run(for_thread, store, hold, inbox, |answer| {
                tell(Report::Monitor(key.clone(), answer))
            });
        });
        Line { target, jobs }
    }
}

fn windows_thread(jobs: &Receiver<WindowsJob>, store: &Mutex<Store>, tell: &Tell) {
    while let Ok(job) = jobs.recv() {
        let mut result = Ok(());
        match job {
            WindowsJob::Refresh => {}
            WindowsJob::Set(target, feature, mut value) => {
                // Only the last value of a moving slider
                let mut later = Vec::new();
                while let Ok(next) = jobs.recv_timeout(Duration::from_millis(30)) {
                    match next {
                        WindowsJob::Set(t, f, v) if t.key == target.key && f == feature => {
                            value = v
                        }
                        other => {
                            later.push(other);
                            break;
                        }
                    }
                }
                result = change(&target, feature, value, store);
                for job in later {
                    if let (WindowsJob::Set(t, f, v), Ok(())) = (&job, &result) {
                        result = change(t, *f, *v, store);
                    } else if let WindowsJob::Restore(t, values) = &job {
                        result = restore(t, values, store);
                    }
                }
            }
            WindowsJob::Restore(target, values) => result = restore(&target, &values, store),
        }
        if let Err(problem) = result {
            tell(Report::Problem(problem));
        }
        let found = targets::list().into_iter().map(|t| {
            let state = hdr::state(&t);
            let on = state.is_some_and(|s| s.on);
            let white = on
                .then(|| hdr::white_nits(&t))
                .flatten()
                .map(|n| n.round() as i32);
            (t, state, white)
        });
        tell(Report::Found(found.collect()));
    }
}

fn now(target: &Target, feature: Feature) -> Option<i32> {
    match feature {
        Feature::Hdr => hdr::state(target).map(|s| s.on as i32),
        // While HDR is off, Windows gives a number that means nothing
        Feature::White => hdr::state(target)
            .filter(|s| s.on)
            .and_then(|_| hdr::white_nits(target))
            .map(|n| n.round() as i32),
        _ => None,
    }
}

fn write(target: &Target, feature: Feature, value: i32) -> Result<(), String> {
    match feature {
        Feature::Hdr => hdr::set(target, value != 0),
        Feature::White => hdr::set_white_nits(target, value),
        _ => Ok(()),
    }
}

fn change(
    target: &Target,
    feature: Feature,
    value: i32,
    store: &Mutex<Store>,
) -> Result<(), String> {
    let old = now(target, feature)
        .ok_or("Windows doesn't tell the current value, so nothing was changed.")?;
    if old == value {
        return Ok(());
    }
    store
        .lock()
        .unwrap()
        .before_change(&target.key, feature, old)?;
    write(target, feature, value)
}

fn restore(target: &Target, values: &[(Feature, i32)], store: &Mutex<Store>) -> Result<(), String> {
    // The SDR brightness can only be changed while HDR is still on, so it goes first
    let mut result = Ok(());
    for (feature, value) in values.iter().rev().filter(|(f, _)| !f.in_monitor()) {
        let done = if now(target, *feature) == Some(*value) {
            Ok(())
        } else {
            write(target, *feature, *value)
        };
        match done {
            Ok(()) => store.lock().unwrap().restored(&target.key, *feature),
            Err(problem) => result = Err(problem),
        }
    }
    result
}
