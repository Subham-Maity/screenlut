//! Monitors: HDR, SDR brightness and the settings inside the monitor.

mod ddc;
pub mod feature;
mod hdr;
mod laptop;
pub mod manager;
pub mod originals;
mod queue;
mod targets;
mod wire;

pub use feature::Feature;
pub use manager::Manager;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Control {
    pub value: i32,
    pub max: i32,
    /// The monitor ignored the last change, for example because it locks this in HDR
    pub locked: bool,
}

/// How far talking to the monitor has come.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Link {
    #[default]
    NotAsked,
    Reading,
    Ready,
    /// No answer: many TVs, docks and adapters don't support it
    None,
    /// The PC stopped while this monitor was read, so it is left alone
    Avoided,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Monitor {
    /// Stays the same for the same monitor on the same connection
    pub key: String,
    pub name: String,
    /// `\\.\DISPLAY1`
    pub display: String,
    pub primary: bool,
    pub laptop: bool,
    pub width: u32,
    pub height: u32,
    pub refresh: f32,
    pub hdr_supported: bool,
    pub hdr: bool,
    /// In nits, and only while HDR is on
    pub white: Option<i32>,
    pub link: Link,
    pub controls: BTreeMap<Feature, Control>,
    /// ScreenLUT has changed something that can be put back
    pub changed: bool,
}

/// The brightness of white in SDR programs while HDR is on.
pub fn white_nits(display: &str) -> Option<f32> {
    let target = targets::list().into_iter().find(|t| t.display == display)?;
    hdr::white_nits(&target)
}
