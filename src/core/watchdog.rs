//! Runs the filter process and ends it as soon as something is wrong with it.

use super::child::{Child, Job};
use super::Event;
use crate::filter::EXIT_DRIVER_RESET;
use crate::ipc::{FromFilter, Setup, ToFilter};
use crate::state::{FilterState, Trouble};
use std::time::{Duration, Instant};

/// Without a sign of life for this long, the filter counts as frozen.
const SILENCE: Duration = Duration::from_millis(600);
const START: Duration = Duration::from_secs(8);
/// After a second failure within this time the filter stays off.
const MEMORY: Duration = Duration::from_secs(600);

pub struct Watchdog {
    child: Option<Child>,
    /// Counts the processes, so that late messages of an old one are ignored
    number: u64,
    setup: Setup,
    heard: Instant,
    started: bool,
    last_failure: Option<Instant>,
    pub state: FilterState,
}

impl Default for Watchdog {
    fn default() -> Self {
        Self {
            child: None,
            number: 0,
            setup: Setup::default(),
            heard: Instant::now(),
            started: false,
            last_failure: None,
            state: FilterState::Off,
        }
    }
}

impl Watchdog {
    pub fn is_running(&self) -> bool {
        self.child.is_some()
    }

    pub fn start(
        &mut self,
        job: &Job,
        setup: Setup,
        tell: impl Fn(Event) + Clone + Send + 'static,
    ) {
        self.end();
        self.number += 1;
        let number = self.number;
        let gone = tell.clone();
        let child = job.spawn(
            &["--role", "filter"],
            move |message| tell(Event::Filter(number, message)),
            move || gone(Event::FilterGone(number)),
        );
        match child {
            Ok(child) => {
                child.send(&ToFilter::Setup(Box::new(setup.clone())));
                self.child = Some(child);
                self.setup = setup;
                self.heard = Instant::now();
                self.started = false;
                self.state = FilterState::Starting;
            }
            Err(e) => {
                self.state =
                    FilterState::Stopped(Trouble::Other(format!("The filter can't start: {e}")))
            }
        }
    }

    /// Passes changed settings on. True when the process has to be started again for them.
    pub fn update(&mut self, setup: Setup) -> bool {
        let Some(child) = &self.child else {
            return false;
        };
        if setup == self.setup {
            return false;
        }
        if setup.basic != self.setup.basic || setup.method != self.setup.method {
            return true;
        }
        child.send(&ToFilter::Setup(Box::new(setup.clone())));
        self.setup = setup;
        false
    }

    pub fn stop(&mut self) {
        self.end();
        self.state = FilterState::Off;
    }

    pub fn pause(&mut self, program: String) {
        self.end();
        self.state = FilterState::Paused(program);
    }

    fn end(&mut self) {
        if let Some(mut child) = self.child.take() {
            if self.setup.basic {
                // The colours of the whole screen belong to this process until it lets go of them
                child.send(&ToFilter::Stop);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(250));
                    child.kill();
                });
            } else {
                child.kill();
            }
        }
    }

    fn fail(&mut self, trouble: Trouble) {
        self.end();
        self.last_failure = Some(Instant::now());
        self.state = FilterState::Stopped(trouble);
    }

    /// True when the filter should be started once more.
    fn fail_or_retry(&mut self, trouble: Trouble) -> bool {
        let again = self.last_failure.is_none_or(|t| t.elapsed() > MEMORY);
        self.fail(trouble);
        again
    }

    pub fn message(&mut self, number: u64, message: FromFilter) {
        if number != self.number || self.child.is_none() {
            return;
        }
        self.heard = Instant::now();
        self.started = true;
        match message {
            FromFilter::Beat => {}
            FromFilter::Stats(stats) => self.state = FilterState::On(stats),
            FromFilter::Slow => self.fail(Trouble::Slow),
            // The process ends by itself and its exit code decides what happens next
            FromFilter::DriverReset => {}
            FromFilter::Failed(text) => self.fail(Trouble::Other(text)),
        }
    }

    /// The process is gone. True when it should be started once more.
    pub fn gone(&mut self, number: u64) -> bool {
        if number != self.number {
            return false;
        }
        let Some(mut child) = self.child.take() else {
            return false;
        };
        match child.exit_code() {
            Some(EXIT_DRIVER_RESET) => self.fail_or_retry(Trouble::DriverReset),
            _ => self.fail_or_retry(Trouble::Stuck),
        }
    }

    /// Called several times a second. True when the filter should be started once more.
    pub fn tick(&mut self) -> bool {
        let most = if self.started { SILENCE } else { START };
        if self.child.is_some() && self.heard.elapsed() > most {
            return self.fail_or_retry(Trouble::Stuck);
        }
        false
    }
}
