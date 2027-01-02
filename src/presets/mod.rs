//! Filters: the starters inside the app, an optional pack next to it, and the user's own.

pub mod library;
pub mod pack;
pub mod seal;
pub mod user;

pub use library::{Entry, Kind, Library, Ready};

use crate::color::tweak::Tweaks;
use serde::{Deserialize, Serialize};

/// A filter and its settings. The filters of the app only have a strength. Of the user's own ones
/// these are all settings, which differ from the saved ones until they are saved.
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
    /// Made by the user. These keep their settings in a file.
    pub fn is_mine(&self) -> bool {
        self.filter.starts_with("mine-")
    }

    /// The settings belong to an own filter, so changing them is no other choice.
    pub fn is_same_choice(&self, other: &Look) -> bool {
        self.filter == other.filter && (self.is_mine() || self == other)
    }

    pub fn limited(mut self) -> Self {
        self.strength = self.strength.clamp(0, 100);
        self.tweaks = self.tweaks.limited();
        self
    }
}
