//! Made-up values for pictures of the pages. Nothing here touches a monitor.

use crate::display::{Control, Feature, Link, Monitor};
use crate::ipc::{Method, Phase, Stats};
use crate::state::{FilterState, Settings, Snapshot};

fn monitor(name: &str, display: &str, primary: bool, refresh: f32) -> Monitor {
    let control = |value, max| Control {
        value,
        max,
        locked: false,
    };
    Monitor {
        key: display.into(),
        name: name.into(),
        display: display.into(),
        primary,
        width: if primary { 2560 } else { 1920 },
        height: if primary { 1440 } else { 1080 },
        refresh,
        hdr_supported: primary,
        link: Link::Ready,
        controls: [
            (Feature::Brightness, control(62, 100)),
            (Feature::Contrast, control(50, 100)),
            (Feature::Red, control(100, 100)),
            (Feature::Green, control(96, 100)),
            (Feature::Blue, control(92, 100)),
            (Feature::Preset, control(5, 11)),
            (Feature::Gamma, control(120, 160)),
            (Feature::Sharpness, control(5, 10)),
            (Feature::BlackRed, control(50, 100)),
            (Feature::BlackGreen, control(50, 100)),
            (Feature::BlackBlue, control(50, 100)),
            (Feature::SaturationRed, control(50, 100)),
            (Feature::HueRed, control(50, 100)),
            (Feature::Volume, control(80, 100)),
        ]
        .into(),
        changed: primary,
        ..Default::default()
    }
}

/// The version of Windows, its build, and the graphics cards.
pub fn pc() -> ((String, u32), Vec<String>) {
    let windows = "Windows 11 25H2, build 26200".to_string();
    ((windows, 26200), vec!["Example graphics card".into()])
}

pub fn snapshot() -> Snapshot {
    let stats = |display: &str, fps, frames| Stats {
        display: display.into(),
        phase: Phase::Running,
        method: Method::Duplication,
        frames_per_second: fps,
        frames,
        ..Default::default()
    };
    let light = std::env::var_os("SCREENLUT_DEMO_LIGHT").is_some();
    let mut settings = Settings {
        welcomed: std::env::var_os("SCREENLUT_DEMO_WELCOME").is_none(),
        dark: !light,
        favourites: ["teal-and-amber", "warm-evening", "black-and-white"]
            .map(String::from)
            .into(),
        ..Default::default()
    };
    settings.auto.on = std::env::var_os("SCREENLUT_DEMO_AUTO").is_some();
    settings.auto.sdr.look.filter = "warm-evening".into();
    settings.auto.sdr.brightness = Some(60);
    settings.auto.hdr.look.strength = 50;
    settings.pause_for = vec!["game.exe".into()];
    Snapshot {
        settings,
        filter: FilterState::On(vec![stats("one", 24.0, 51_840), stats("two", 0.0, 312)]),
        monitors: vec![
            monitor("Living room screen", "one", true, 144.0),
            monitor("Second screen", "two", false, 60.0),
        ],
        ..Default::default()
    }
}
