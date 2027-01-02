//! The "Basic look" without any capture: Windows changes the colours itself, with one matrix.
//! It can do tint, contrast and saturation, and it always covers every display.

use crate::color::basic;
use crate::ipc::{FromFilter, Phase, Setup, Stats, ToFilter};
use crate::presets::Library;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use windows::Win32::UI::Magnification::*;

pub fn run(first: Setup, inbox: &Receiver<ToFilter>, tell: &mut dyn FnMut(FromFilter)) {
    if let Err(problem) = show(first, inbox, tell) {
        tell(FromFilter::Failed(problem));
    }
}

fn show(
    first: Setup,
    inbox: &Receiver<ToFilter>,
    tell: &mut dyn FnMut(FromFilter),
) -> Result<(), String> {
    let unavailable = || "The basic look isn't available on this PC.".to_string();
    if !unsafe { MagInitialize() }.as_bool() {
        return Err(unavailable());
    }
    let _end = Uninitialize;
    let plain = MAGCOLOREFFECT {
        transform: basic::for_windows(&basic::IDENTITY),
    };
    let mut now = plain;
    unsafe {
        let _ = MagGetFullscreenColorEffect(&mut now);
    }
    if now
        .transform
        .iter()
        .zip(plain.transform)
        .any(|(a, b)| (a - b).abs() > 0.001)
    {
        return Err("Windows Magnifier or a colour filter is already changing the screen. Turn it off first.".into());
    }
    apply(&first)?;
    let stats = Stats {
        phase: Phase::Running,
        ..Default::default()
    };
    tell(FromFilter::Stats(vec![stats]));
    loop {
        match inbox.recv_timeout(Duration::from_millis(150)) {
            Ok(ToFilter::Setup(setup)) => apply(&setup)?,
            Ok(ToFilter::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        tell(FromFilter::Beat);
    }
    unsafe {
        let _ = MagSetFullscreenColorEffect(&plain);
    }
    Ok(())
}

fn apply(setup: &Setup) -> Result<(), String> {
    let look = Library::load()
        .prepare(&setup.sdr)
        .ok_or("This filter can't be loaded. Pick another one.")?;
    let everywhere = if setup.nowhere { 0.0 } else { look.strength };
    let matrix = basic::with_strength(&basic::fit(&look.lut), everywhere);
    let effect = MAGCOLOREFFECT {
        transform: basic::for_windows(&matrix),
    };
    if unsafe { MagSetFullscreenColorEffect(&effect) }.as_bool() {
        Ok(())
    } else {
        Err("Windows didn't accept the basic look.".into())
    }
}

struct Uninitialize;

impl Drop for Uninitialize {
    fn drop(&mut self) {
        unsafe {
            let _ = MagUninitialize();
        }
    }
}
