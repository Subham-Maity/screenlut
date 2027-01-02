//! All decisions in one place. Everything that happens arrives here on the main thread.

use super::child::{Child, Job};
use super::foreground::{self, Watch};
use super::power::Rest;
use super::tray::{Pick, Tray};
use super::watchdog::Watchdog;
use super::{
    hotkeys, startup, Event, AWAKE, CALM, FRONT, LEAVE, SAVE, SETTLE, TICK, UNINSTALL, WAKE,
};
use crate::display::{Feature, Manager};
use crate::ipc::{FromFilter, Quality};
use crate::presets::Library;
use crate::profile::MONITOR_DEFAULT;
use crate::state::*;
use crate::{update, upgrade};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct App {
    pub(super) window: HWND,
    pub(super) settings: Settings,
    pub(super) library: Library,
    pub(super) watchdog: Watchdog,
    pub(super) manager: Manager,
    pub(super) tray: Option<Tray>,
    pub(super) ui: Option<Child>,
    pub(super) ui_number: u64,
    /// The last message to the window, so that the same one isn't sent twice
    pub(super) ui_knows: Option<Snapshot>,
    pub(super) seq: u64,
    pub(super) split: bool,
    pub(super) taken: Vec<Action>,
    pub(super) message: (u64, String),
    /// HDR of each monitor the last time, to notice when it changes
    pub(super) modes: BTreeMap<String, bool>,
    pub(super) displays: Vec<String>,
    /// How often `goodbye` has looked whether the monitors are done
    pub(super) farewells: u32,
    pub(super) front: Option<Watch>,
    /// The screens are off, or have just come back
    pub(super) rest: Rest,
    /// The profile for the start, which waits for the list of monitors
    pub(super) pending: Option<String>,
    pub(super) events: Receiver<Event>,
    pub(super) send: Sender<Event>,
    /// The last field: everything else ends before the job ends its programs
    pub(super) job: Job,
}

/// Lets other threads post events and wakes the main thread for them.
pub(super) fn teller(
    window: HWND,
    send: &Sender<Event>,
) -> impl Fn(Event) + Clone + Send + 'static {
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
        let (mut settings, mut library) = (Settings::load(), Library::load());
        upgrade::run(&mut settings, &mut library);
        let manager = Manager::new(move |report| (shared.lock().unwrap())(Event::Display(report)));
        Ok(Self {
            window,
            settings,
            library,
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
            farewells: 0,
            front: None,
            rest: Rest::default(),
            pending: None,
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
        std::thread::spawn(update::clean_up);
        let start = self.settings.start_profile.clone();
        if start.is_some() && !self.manager.has_left_over() {
            self.pending = start;
        } else if self.settings.resume && self.settings.was_on {
            self.turn(true);
        }
        self.tell();
    }

    // What happens

    pub fn read_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Filter(number, message) => {
                    let slow = matches!(message, FromFilter::Slow);
                    self.watchdog.message(number, message);
                    if slow {
                        self.too_slow();
                    }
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
                Pick::Profile(id) => self.use_profile(&id),
                Pick::Hdr(key) => {
                    let on = self
                        .manager
                        .monitors()
                        .iter()
                        .any(|m| m.key == key && m.hdr);
                    self.set(&key, Feature::Hdr, !on as i32);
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
                let now = (self.settings.look_on(self.manager.monitors().first()))
                    .filter
                    .clone();
                if let Some(id) = self
                    .library
                    .next(&now, &self.settings.favourites)
                    .map(|e| e.id.clone())
                {
                    self.pick(&id);
                }
            }
            Some(Action::Panic) => self.reset_everything(),
            Some(Action::Profile) => {
                if let Some(id) = self.settings.next_profile().map(|p| p.id.clone()) {
                    self.use_profile(&id);
                }
            }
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
            AWAKE => {
                self.stop_timer(AWAKE);
                self.awake();
                self.after_change();
            }
            CALM => {
                self.stop_timer(CALM);
                self.manager.hold(false);
            }
            SAVE => {
                self.stop_timer(SAVE);
                let _ = self.settings.save();
            }
            UNINSTALL => {
                self.stop_timer(UNINSTALL);
                self.goodbye();
            }
            LEAVE => {
                self.stop_timer(LEAVE);
                self.leave_when_restored();
            }
            _ => {}
        }
    }

    pub fn front_changed(&mut self) {
        let program = foreground::program().unwrap_or_default();
        let listed = self
            .settings
            .pause_for
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&program));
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
            FromUi::Set {
                monitor,
                feature,
                value,
            } => {
                if self.settings.profile.as_deref() == Some(MONITOR_DEFAULT) {
                    self.settings.profile = None;
                }
                self.set(&monitor, feature, value);
            }
            FromUi::Profile { id, on: None } => self.use_profile(&id),
            FromUi::Profile { id, on: Some(key) } => self.use_profile_on(&id, &key),
            FromUi::OldValues(monitor) => self.restore(Some(&monitor)),
            FromUi::BringBack => self.bring_back(),
            FromUi::Restore(Some(monitor)) => self.reset_one(&monitor),
            FromUi::Restore(None) => self.reset_everything(),
            FromUi::Accept(monitor) => self.manager.accept(&monitor),
            FromUi::TryAgain(monitor) => self.manager.try_again(&monitor),
            FromUi::ReadControls { again } => self.manager.read_controls(again),
            FromUi::LeftOver { restore } => {
                if restore && self.manager.restores_hdr(None) {
                    self.before_hdr();
                }
                self.manager.answer_left_over(restore);
            }
            FromUi::PauseHotkeys(true) => hotkeys::unregister(self.window),
            FromUi::PauseHotkeys(false) => {
                self.taken = hotkeys::register(self.window, &self.settings.hotkeys);
            }
            FromUi::PresetsChanged => {
                // The filter reads new presets by itself
                self.library = Library::load();
            }
            FromUi::Install(file) => match update::hand_over(&file) {
                Ok(()) => self.leave(),
                Err(problem) => self.say(problem),
            },
            FromUi::Exit => self.leave(),
        }
    }

    // Around it

    pub(super) fn display_names(&self) -> Vec<String> {
        self.manager
            .monitors()
            .iter()
            .map(|m| m.display.clone())
            .collect()
    }

    pub(super) fn watch_front(&mut self) {
        self.front = None;
        if !self.settings.pause_for.is_empty() {
            self.front = Some(Watch::new(self.window, FRONT));
        }
    }

    pub(super) fn say(&mut self, text: String) {
        self.message = (self.message.0 + 1, text);
    }

    pub(super) fn save_soon(&self) {
        self.timer_in(SAVE, 800);
    }

    pub fn timer_in(&self, id: usize, milliseconds: u32) {
        unsafe {
            SetTimer(Some(self.window), id, milliseconds, None);
        }
    }

    pub(super) fn stop_timer(&self, id: usize) {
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
    pub(super) fn after_change(&mut self) {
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
            tray.refresh(
                &self.settings,
                &snapshot.filter,
                &snapshot.monitors,
                &self.library,
                &line,
            );
        }
        if let Some(ui) = &self.ui {
            if self.ui_knows.as_ref() != Some(&snapshot) {
                ui.send(&ToUi::Snapshot(Box::new(snapshot.clone())));
                self.ui_knows = Some(snapshot);
            }
        }
    }

    pub fn leave(&mut self) {
        self.watchdog.stop();
        let _ = self.settings.save();
        self.manager.normal_end();
        if let Some(mut ui) = self.ui.take() {
            ui.kill();
        }
        if self.settings.quality_now() == Quality::Basic {
            // The basic look gets a moment to give the colours back
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        unsafe { PostQuitMessage(0) };
    }
}
