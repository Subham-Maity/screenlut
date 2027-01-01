//! Filters: the starters inside the app, an optional pack next to it, and the user's own.

pub mod library;
pub mod pack;
pub mod user;

pub use library::{Entry, Kind, Library, Ready};

use crate::color::tweak::Tweaks;
use serde::{Deserialize, Serialize};

/// A filter and how it is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub filter: String,
    /// In percent
    pub strength: i32,
    pub tweaks: Tweaks,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            filter: "teal-and-amber".into(),
            strength: 70,
            tweaks: Tweaks::default(),
        }
    }
}

impl Look {
    pub fn limited(mut self) -> Self {
        self.strength = self.strength.clamp(0, 100);
        self.tweaks = self.tweaks.limited();
        self
    }
}
