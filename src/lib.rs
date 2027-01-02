//! ScreenLUT: a cinematic colour filter for the whole screen, with monitor and HDR control.
//!
//! One program, three roles. `core` stays in the tray and decides everything. It starts `filter`
//! while a filter is on and `ui` while the window is open, and it can end either at any time.

pub mod color;
pub mod core;
pub mod display;
pub mod files;
pub mod filter;
pub mod ipc;
mod net;
pub mod presets;
pub mod profile;
pub mod state;
pub mod ui;
pub mod update;
pub mod upgrade;
