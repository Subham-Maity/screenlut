//! What the three roles tell each other: one line of JSON per message, over the standard input and
//! output of the programs that `core` starts. Nobody else can connect to that.

use crate::presets::Look;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};

/// What counts as white when a filter made for SDR works on an HDR picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    /// 203 nits, the reference white of HDR video
    #[default]
    Film,
    /// The SDR brightness set in Windows
    Windows,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    /// Desktop Duplication, and the other one where that fails
    #[default]
    Automatic,
    Duplication,
    GraphicsCapture,
}

/// Everything the filter needs to know.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    pub sdr: Look,
    pub hdr: Look,
    /// Displays with a look of their own
    pub own: BTreeMap<String, Look>,
    /// Display names such as `\\.\DISPLAY1` that stay as they are
    pub skip: Vec<String>,
    pub anchor: Anchor,
    pub method: Method,
    /// Only the right half gets the filter
    pub split: bool,
    /// One colour matrix instead of the full filter
    pub basic: bool,
}

impl Setup {
    pub fn look(&self, display: &str, hdr: bool) -> &Look {
        let shared = if hdr { &self.hdr } else { &self.sdr };
        self.own.get(display).unwrap_or(shared)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ToFilter {
    Setup(Box<Setup>),
    Stop,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Starting,
    Running,
    /// Windows says that the picture holds protected video
    Protected,
    /// The captured picture is black, so the real one is shown
    Black,
    /// Lock screen, permission prompt or a change of resolution
    Waiting,
    /// Left out by the user
    Skipped,
    /// Capturing doesn't work on this display
    Failed,
}

/// How the filter is doing on one display, over the last second.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub display: String,
    pub phase: Phase,
    pub hdr: bool,
    pub method: Method,
    pub frames_per_second: f32,
    /// Since the filter was turned on
    pub frames: u64,
    pub dropped: u64,
    pub gpu_ms: f32,
    /// From the picture in Windows to our picture on the screen
    pub delay_ms: f32,
    /// Clarity was switched off to save time
    pub lighter: bool,
    pub problem: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FromFilter {
    /// Every worker is alive
    Beat,
    Stats(Vec<Stats>),
    /// This PC can't keep up with the full filter
    Slow,
    /// The graphics driver was reset
    DriverReset,
    /// Nothing can be shown, with a reason for the user
    Failed(String),
}

pub fn send<T: Serialize>(to: &mut impl Write, message: &T) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}

/// Calls `each` for every message until the other side is gone. Lines that make no sense are
/// skipped: after an update the two sides can differ for a moment.
pub fn read_all<T: DeserializeOwned>(from: impl BufRead, mut each: impl FnMut(T)) {
    for line in from.lines() {
        let Ok(line) = line else { return };
        if let Ok(message) = serde_json::from_str(&line) {
            each(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_and_noise_is_skipped() {
        let mut pipe = Vec::new();
        send(&mut pipe, &ToFilter::Setup(Box::default())).unwrap();
        pipe.extend(b"noise\n");
        send(&mut pipe, &ToFilter::Stop).unwrap();
        let mut seen = Vec::new();
        read_all(pipe.as_slice(), |m: ToFilter| seen.push(m));
        assert!(matches!(
            seen.as_slice(),
            [ToFilter::Setup(_), ToFilter::Stop]
        ));
    }
}
