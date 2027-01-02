//! The filter process. It only runs while a filter is on, and ending it is always safe: its
//! windows disappear with it and the normal picture is back.

mod above;
mod basic;
mod black;
mod blind;
mod capture;
pub mod gpu;
mod overlay;
mod protected;
pub mod renderer;
mod shared;
mod timing;
pub mod window;
mod worker;

use crate::ipc::{self, FromFilter, Quality, ToFilter};
use shared::{Shared, Worker};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

/// How `core` tells a planned end from trouble.
pub const EXIT_DRIVER_RESET: i32 = 3;
pub const EXIT_STUCK: i32 = 4;

const BEAT: Duration = Duration::from_millis(150);

pub fn run() -> i32 {
    let (send, inbox) = channel();
    std::thread::spawn(move || {
        ipc::read_all(std::io::stdin().lock(), |message: ToFilter| {
            let _ = send.send(message);
        });
        // `core` is gone, so nobody could turn the filter off any more
        std::process::exit(0);
    });
    let mut tell = |message: FromFilter| {
        let _ = ipc::send(&mut std::io::stdout().lock(), &message);
    };
    let Ok(ToFilter::Setup(first)) = inbox.recv_timeout(Duration::from_secs(5)) else {
        return 1;
    };
    if first.quality == Quality::Basic {
        basic::run(*first, &inbox, &mut tell);
        return 0;
    }
    full(Shared::new(*first), &inbox, &mut tell)
}

fn full(shared: Shared, inbox: &Receiver<ToFilter>, tell: &mut dyn FnMut(FromFilter)) -> i32 {
    let shared = Arc::new(shared);
    let outputs = gpu::outputs().unwrap_or_default();
    if outputs.is_empty() {
        tell(FromFilter::Failed(
            "Windows gives no display that can be filtered.".into(),
        ));
        return 1;
    }
    let (send, events) = channel();
    let mut workers = Vec::new();
    for output in outputs {
        let me = Arc::new(Worker::new(&output.name));
        workers.push(Arc::clone(&me));
        let (name, shared, send) = (output.name, Arc::clone(&shared), send.clone());
        std::thread::spawn(move || {
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            }
            worker::run(name, shared, me, send);
        });
    }

    let mut reported = Instant::now();
    loop {
        match inbox.recv_timeout(BEAT) {
            Ok(ToFilter::Setup(setup)) => {
                // Only the newest one counts while a slider moves
                let newest = inbox.try_iter().fold(ToFilter::Setup(setup), |_, m| m);
                match newest {
                    ToFilter::Setup(setup) => shared.change(*setup),
                    ToFilter::Stop => break,
                }
            }
            Ok(ToFilter::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        for event in events.try_iter() {
            let reset = matches!(event, FromFilter::DriverReset);
            tell(event);
            if reset {
                return EXIT_DRIVER_RESET;
            }
        }
        if workers.iter().any(|w| w.is_stuck(&shared)) {
            return EXIT_STUCK;
        }
        tell(FromFilter::Beat);
        if reported.elapsed() >= Duration::from_millis(500) {
            reported = Instant::now();
            tell(FromFilter::Stats(
                workers
                    .iter()
                    .map(|w| w.stats.lock().unwrap().clone())
                    .collect(),
            ));
        }
    }
    shared.stop.store(true, Relaxed);
    std::thread::sleep(Duration::from_millis(60));
    0
}
