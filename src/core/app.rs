//! All decisions in one place. Everything that happens arrives here on the main thread.

use super::child::{Child, Job};
use super::foreground::{self, Watch};
use super::tray::{Pick, Tray};
use super::watchdog::Watchdog;
use super::{hotkeys, startup, Event, FRONT, SAVE, SETTLE, TICK, WAKE};
use crate::display::{Feature, Manager, Monitor};
use crate::presets::{Library, Look};
use crate::state::*;
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct App {
    window: HWND,
    settings: Settings,
    library: Library,
    watchdog: Watchdog,
    manager: Manager,
    tray: Option<Tray>,
    ui: Option<Child>,
    ui_number: u64,
    /// The last message to the window, so that the same one isn't sent twice
    ui_knows: Option<Snapshot>,
    seq: u64,
    split: bool,
    taken: Vec<Action>,
    message: (u64, String),
    /// HDR of each monitor the last time, to notice when it changes
    modes: BTreeMap<String, bool>,
    displays: Vec<String>,
    front: Option<Watch>,
    events: Receiver<Event>,
    send: Sender<Event>,
    /// The last field: everything else ends before the job ends its programs
    job: Job,
}

/// Lets other threads post events and wakes the main thread for them.
fn teller(window: HWND, send: &Sender<Event>) -> impl Fn(Event) + Clone + Send + 'static {
    let send = send.clone();
    let window = window.0 as isize;
    move |event| {
        if send.send(event).is_ok() {
            unsafe {
                let _ = PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

impl App {
    pub fn new(window: HWND) -> windows::core::Result<Self> {
        let (send, events) = channel();
        let shared = std::sync::Mutex::new(teller(window, &send));
        let manager = Manager::new(move |report| (shared.lock().unwrap())(Event::Display(report)));
        Ok(Self {
            window,
            settings: Settings::load(),
            library: Library::load(),
            watchdog: Watchdog::default(),
            manager,
            tray: Tray::new(),
            ui: None,
            ui_number: 0,
            ui_knows: None,
            seq: 0,
            split: false,
            taken: Vec::new(),
            message: (0, String::new()),
            modes: BTreeMap::new(),
            displays: Vec::new(),
            front: None,
            events,
            send,
            job: Job::new()?,
        })
    }

    pub fn start(&mut self) {
        self.taken = hotkeys::register(self.window, &self.settings.hotkeys);
        if self.settings.start_with_windows {
            startup::set(true);
        }
        self.watch_front();
        if self.settings.resume && self.settings.was_on {
            self.turn(true);
        }
        self.tell();
    }

    // What happens

    pub fn read_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Filter(number, message) => {
                    self.watchdog.message(number, message);
                }
                Event::FilterGone(number) => {
                    if self.watchdog.gone(number) {
                        self.start_filter();
                    }
                }
                Event::Ui(number, command) if number == self.ui_number => self.command(command),
                Event::UiGone(number) if number == self.ui_number => {
                    self.ui = None;
                    self.ui_knows = None;
                    self.split(false);
                    self.taken = hotkeys::register(self.window, &self.settings.hotkeys);
                }
                Event::Ui(..) | Event::UiGone(_) => {}
                Event::Display(report) => {
                    if let Some(problem) = self.manager.take(report) {
                        self.say(problem);
                    }
                    self.monitors_changed();
                }
            }
        }
        self.after_change();
    }

    pub fn read_tray(&mut self) {
        let picks = self.tray.as_ref().map(Tray::picks).unwrap_or_default();
        if picks.is_empty() {
            return;
        }
        for pick in picks {
            match pick {
                Pick::Open => self.open_window(None),
                Pick::Toggle => self.turn(!self.watchdog.state.is_wanted()),
                Pick::Auto => {
                    let mut settings = self.settings.clone();
                    settings.auto.on = !settings.auto.on;
                    self.change(settings);
                }
                Pick::Filter(id) => {
                    self.pick(&id);
                    self.turn(true);
                }
                Pick::Hdr(key) => {
                    let on = self.manager.monitors().iter().any(|m| m.key == key && m.hdr);
                    self.manager.set(&key, Feature::Hdr, !on as i32);
                }
                Pick::Reset => self.reset_everything(),
                Pick::Exit => self.leave(),
            }
        }
        self.after_change();
    }

    pub fn hotkey(&mut self, id: usize) {
        match Action::ALL.get(id) {
            Some(Action::Filter) => self.turn(!self.watchdog.state.is_wanted()),
            Some(Action::Next) => {
                let now = self.settings.look_for(self.main_hdr()).filter.clone();
                if let Some(id) = self.library.next(&now, &self.settings.favourites).map(|e| e.id.clone()) {
                    self.pick(&id);
                }
            }
            Some(Action::Panic) => self.reset_everything(),
            None => {}
        }
        self.after_change();
    }

    pub fn timer(&mut self, id: usize) {
        match id {
            TICK => {
                if self.watchdog.tick() {
                    self.start_filter();
                }
                self.after_change();
            }
            SETTLE => {
                self.stop_timer(SETTLE);
                self.manager.refresh();
            }
            SAVE => {
                self.stop_timer(SAVE);
                let _ = self.settings.save();
            }
            _ => {}
        }
    }

    pub fn front_changed(&mut self) {
        let program = foreground::program().unwrap_or_default();
        let listed = self.settings.pause_for.iter().any(|p| p.eq_ignore_ascii_case(&program));
        if listed && self.watchdog.is_running() {
            self.watchdog.pause(program);
        } else if !listed && matches!(self.watchdog.state, FilterState::Paused(_)) {
            self.start_filter();
        }
        self.after_change();
    }

    /// Windows shuts down and gives us a few seconds.
    pub fn windows_ends(&mut self) {
        self.watchdog.stop();
        let _ = self.settings.save();
        if self.settings.hdr_off_at_shutdown {
            unsafe {
                let _ = ShutdownBlockReasonCreate(self.window, w!("Turning HDR off"));
                self.manager.hdr_off_now();
                let _ = ShutdownBlockReasonDestroy(self.window);
            }
        }
        self.manager.normal_end();
    }

    fn command(&mut self, command: FromUi) {
        match command {
            FromUi::Settings { seq, settings } => {
                self.seq = seq;
                self.change(*settings);
            }
            FromUi::Filter(on) => self.turn(on),
            FromUi::Split(on) => self.split(on),
            FromUi::Set { monitor, feature, value } => self.manager.set(&monitor, feature, value),
            FromUi::Restore(Some(monitor)) => self.manager.restore(Some(&monitor)),
            FromUi::Restore(None) => self.reset_everything(),
            FromUi::Accept(monitor) => self.manager.accept(&monitor),
            FromUi::TryAgain(monitor) => self.manager.try_again(&monitor),
            FromUi::ReadControls { again } => self.manager.read_controls(again),
            FromUi::LeftOver { restore } => self.manager.answer_left_over(restore),
            FromUi::PauseHotkeys(true) => hotkeys::unregister(self.window),
            FromUi::PauseHotkeys(false) => {
                self.taken = hotkeys::register(self.window, &self.settings.hotkeys);
            }
            FromUi::PresetsChanged => {
                self.library = Library::load();
                // The filter reads presets by itself, but a changed one has the same ID
                if self.watchdog.is_running() {
                    self.start_filter();
                }
            }
            FromUi::Exit => self.leave(),
        }
    }

    // What the app does

    fn turn(&mut self, on: bool) {
        if on {
            self.start_filter();
        } else {
            self.watchdog.stop();
        }
        self.settings.was_on = on;
        self.save_soon();
    }

    fn start_filter(&mut self) {
        let setup = self.settings.setup(self.manager.monitors(), self.split);
        self.displays = self.display_names();
        self.watchdog.start(&self.job, setup, teller(self.window, &self.send));
        self.front_changed_quietly();
    }

    /// A listed program can already be in front when the filter is turned on.
    fn front_changed_quietly(&mut self) {
        let program = foreground::program().unwrap_or_default();
        if self.settings.pause_for.iter().any(|p| p.eq_ignore_ascii_case(&program)) {
            self.watchdog.pause(program);
        }
    }

    fn split(&mut self, on: bool) {
        self.split = on;
        self.update_filter();
    }

    fn update_filter(&mut self) {
        let setup = self.settings.setup(self.manager.monitors(), self.split);
        if self.watchdog.update(setup) {
            self.start_filter();
        }
    }

    fn pick(&mut self, id: &str) {
        let Some(entry) = self.library.find(id) else { return };
        let look = Look {
            filter: entry.id.clone(),
            strength: entry.strength,
            tweaks: Default::default(),
        };
        *self.settings.look_for_mut(self.main_hdr()) = look;
        self.update_filter();
        self.save_soon();
    }

    /// Takes over new settings and does only what they change.
    fn change(&mut self, new: Settings) {
        let old = std::mem::replace(&mut self.settings, new);
        // The window doesn't know about this one
        self.settings.was_on = old.was_on;
        if old.hotkeys != self.settings.hotkeys {
            self.taken = hotkeys::register(self.window, &self.settings.hotkeys);
        }
        if old.start_with_windows != self.settings.start_with_windows
            && !startup::set(self.settings.start_with_windows)
        {
            self.say("Windows didn't accept the change for starting with Windows.".into());
        }
        if old.pause_for != self.settings.pause_for {
            self.watch_front();
        }
        if old.auto != self.settings.auto {
            let mut same_looks = self.settings.auto.clone();
            same_looks.sdr.look = old.auto.sdr.look.clone();
            same_looks.hdr.look = old.auto.hdr.look.clone();
            if same_looks != old.auto {
                self.apply_auto_values(None);
            }
        }
        self.update_filter();
        self.save_soon();
    }

    /// The panic hotkey and "Reset everything". The filter goes first and never waits for a monitor.
    fn reset_everything(&mut self) {
        self.turn(false);
        self.settings.auto.on = false;
        self.manager.restore(None);
        self.say("The filter is off and your original settings are back.".into());
    }

    fn monitors_changed(&mut self) {
        let modes: BTreeMap<String, bool> =
            self.manager.monitors().iter().map(|m| (m.key.clone(), m.hdr)).collect();
        if modes != self.modes {
            let changed: Vec<String> = modes
                .iter()
                .filter(|(key, hdr)| self.modes.get(*key) != Some(hdr))
                .map(|(key, _)| key.clone())
                .collect();
            self.modes = modes;
            for key in changed {
                self.apply_auto_values(Some(&key));
            }
        }
        if self.watchdog.is_running() {
            if self.display_names() == self.displays {
                self.update_filter();
            } else {
                // A monitor came or went
                self.start_filter();
            }
        }
    }

    /// Sets the brightness and contrast that belong to SDR or HDR, on one monitor or on all.
    fn apply_auto_values(&mut self, only: Option<&str>) {
        if !self.settings.auto.on {
            return;
        }
        let mut wanted = Vec::new();
        for monitor in self.manager.monitors() {
            if only.is_some_and(|key| key != monitor.key) {
                continue;
            }
            let mode = if monitor.hdr { &self.settings.auto.hdr } else { &self.settings.auto.sdr };
            for (feature, value) in [(Feature::Brightness, mode.brightness), (Feature::Contrast, mode.contrast)] {
                if let Some(value) = value {
                    wanted.push((monitor.key.clone(), feature, value));
                }
            }
        }
        if !wanted.is_empty() {
            self.manager.read_controls(false);
        }
        for (key, feature, value) in wanted {
            // The thread of the monitor reads first and then writes, in this order
            self.manager.set(&key, feature, value);
        }
    }

    // Around it

    fn display_names(&self) -> Vec<String> {
        self.manager.monitors().iter().map(|m| m.display.clone()).collect()
    }

    fn main_hdr(&self) -> bool {
        self.manager.monitors().first().is_some_and(|m| m.hdr)
    }

    fn watch_front(&mut self) {
        self.front = None;
        if !self.settings.pause_for.is_empty() {
            self.front = Some(Watch::new(self.window, FRONT));
        }
    }

    fn say(&mut self, text: String) {
        self.message = (self.message.0 + 1, text);
    }

    fn save_soon(&self) {
        unsafe {
            SetTimer(Some(self.window), SAVE, 800, None);
        }
    }

    fn stop_timer(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.window), id);
        }
    }

    pub fn open_window(&mut self, page: Option<String>) {
        if let Some(ui) = &self.ui {
            unsafe {
                let _ = AllowSetForegroundWindow(ui.id());
            }
            ui.send(&ToUi::Show(page));
            return;
        }
        self.ui_number += 1;
        let number = self.ui_number;
        let tell = teller(self.window, &self.send);
        let gone = tell.clone();
        let mut args = vec!["--role", "ui"];
        if let Some(page) = &page {
            args.extend(["--page", page]);
        }
        let child = self.job.spawn(
            &args,
            move |command| tell(Event::Ui(number, command)),
            move || gone(Event::UiGone(number)),
        );
        if let Ok(child) = child {
            unsafe {
                let _ = AllowSetForegroundWindow(child.id());
            }
            self.ui = Some(child);
            self.manager.refresh();
            self.tell();
        }
    }

    /// Keeps the timer, the tray and the window in step with what just happened.
    fn after_change(&mut self) {
        // Ticking all the time would cost power for nothing
        if self.watchdog.is_running() {
            unsafe {
                SetTimer(Some(self.window), TICK, 200, None);
            }
        } else {
            self.stop_timer(TICK);
        }
        self.tell();
    }

    fn tell(&mut self) {
        let snapshot = Snapshot {
            seq: self.seq,
            settings: self.settings.clone(),
            filter: self.watchdog.state.clone(),
            split: self.split,
            monitors: self.manager.monitors().to_vec(),
            taken: self.taken.clone(),
            left_over: self.manager.has_left_over(),
            message: self.message.clone(),
        };
        if let Some(tray) = &mut self.tray {
            let line = headline(&snapshot, &self.library);
            tray.refresh(&self.settings, &snapshot.filter, &snapshot.monitors, &self.library, &line);
        }
        if let Some(ui) = &self.ui {
            if self.ui_knows.as_ref() != Some(&snapshot) {
                ui.send(&ToUi::Snapshot(Box::new(snapshot.clone())));
                self.ui_knows = Some(snapshot);
            }
        }
    }

    fn leave(&mut self) {
        self.watchdog.stop();
        let _ = self.settings.save();
        self.manager.normal_end();
        if let Some(mut ui) = self.ui.take() {
            ui.kill();
        }
        if self.settings.basic {
            // The basic look gets a moment to give the colours back
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        unsafe { PostQuitMessage(0) };
    }
}

/// What is going on, in one sentence. Also used by the window.
pub fn headline(s: &Snapshot, library: &Library) -> String {
    let hdr = s.monitors.first().is_some_and(|m: &Monitor| m.hdr);
    let look = s.settings.look_for(hdr);
    match &s.filter {
        FilterState::Off if hdr => "HDR is on, filter off".into(),
        FilterState::Off => "Filter off".into(),
        FilterState::Starting => "Filter is starting".into(),
        FilterState::On(stats) if stats.iter().any(|m| m.phase == crate::ipc::Phase::Protected) => {
            "Protected video, filter hidden".into()
        }
        FilterState::On(_) => format!("{} at {}% strength", library.name(&look.filter), look.strength),
        FilterState::Paused(program) => format!("Paused for {program}"),
        FilterState::Stopped(_) => "Filter stopped".into(),
    }
}
