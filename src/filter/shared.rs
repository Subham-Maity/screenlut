//! What the main thread of the filter process and its workers know of each other.

use crate::ipc::{Phase, Setup, Stats};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// What the main thread and the workers share.
pub struct Shared {
    pub setup: Mutex<Arc<Setup>>,
    pub version: AtomicU64,
    pub stop: AtomicBool,
    started: Instant,
}

impl Shared {
    pub fn new(setup: Setup) -> Self {
        Self {
            setup: Mutex::new(Arc::new(setup)),
            version: AtomicU64::new(1),
            stop: AtomicBool::new(false),
            started: Instant::now(),
        }
    }

    pub fn change(&self, setup: Setup) {
        *self.setup.lock().unwrap() = Arc::new(setup);
        self.version.fetch_add(1, Relaxed);
    }

    pub fn time(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
}

/// One worker as the main thread sees it.
pub struct Worker {
    pub beat: AtomicU64,
    pub stats: Mutex<Stats>,
}

impl Worker {
    pub fn new(display: &str) -> Self {
        Self {
            beat: AtomicU64::new(0),
            stats: Mutex::new(Stats {
                display: display.into(),
                ..Default::default()
            }),
        }
    }

    /// Frozen for too long? Starting and waiting may take longer than drawing.
    pub fn is_stuck(&self, shared: &Shared) -> bool {
        let most = match self.stats.lock().unwrap().phase {
            Phase::Failed => return false,
            Phase::Starting | Phase::Waiting => 6000,
            // A busy graphics card can take a moment, and starting again would be seen
            _ => 1500,
        };
        shared.time().saturating_sub(self.beat.load(Relaxed)) > most
    }

    pub fn set(&self, phase: Phase) {
        self.stats.lock().unwrap().phase = phase;
    }
}
