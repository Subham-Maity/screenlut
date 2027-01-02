//! Made-up values for pictures of the pages. Nothing here touches a monitor.

use super::pages::setup::Part;
use crate::display::{Control, Feature, Link, Monitor};
use crate::ipc::{Method, Phase, Stats};
use crate::presets::{user::Preset, Library, Look};
use crate::profile::Profile;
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

/// A filter of the user.
pub fn own() -> Vec<(String, Preset)> {
    let mut look = Look {
        filter: "teal-and-amber".into(),
        strength: 85,
        ..Default::default()
    };
    let t = &mut look.tweaks;
    (t.contrast, t.shadows, t.warmth) = (14, 22, -8);
    let wheels = &mut t.wheels;
    (wheels.shadows.x, wheels.shadows.y) = (18, -34);
    (wheels.middle.x, wheels.middle.y) = (-14, 12);
    (wheels.highlights.x, wheels.highlights.y) = (-30, 26);
    wheels.highlights.light = 6;
    let preset = Preset::new("Wizard night", &look).expect("a good name");
    vec![("mine-demo".into(), preset)]
}

/// The open part of the filter settings, for the pictures.
pub fn part() -> Part {
    match std::env::var("SCREENLUT_DEMO_PART").as_deref() {
        Ok("wheels") => Part::Wheels,
        Ok("single") => Part::Single,
        Ok("detail") => Part::Detail,
        Ok("colour") => Part::Colour,
        _ => Part::Light,
    }
}

/// A switch for one of the pictures.
pub fn has(name: &str) -> bool {
    std::env::var_os(format!("SCREENLUT_DEMO_{name}")).is_some()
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
    let light = has("LIGHT");
    let mut settings = Settings {
        welcomed: !has("WELCOME"),
        dark: !light,
        favourites: ["teal-and-amber", "warm-evening", "black-and-white"]
            .map(String::from)
            .into(),
        ..Default::default()
    };
    settings.auto.on = has("AUTO");
    settings.auto.sdr.look.filter = "warm-evening".into();
    settings.auto.sdr.brightness = Some(60);
    settings.auto.hdr.look.strength = 50;
    settings.pause_for = vec!["game.exe".into()];
    let monitors = vec![
        monitor("Living room screen", "one", true, 144.0),
        monitor("Second screen", "two", false, 60.0),
    ];
    // The filters of the author are only in a release
    let mut library = Library::load();
    library.add_own(own());
    let pick = |wanted: &str, other: &str| {
        let found = library.find(wanted).is_some();
        let filter = if found { wanted } else { other }.to_string();
        let mut look = library.find(&filter).expect("always there").look();
        look.strength = 85;
        look
    };
    for (name, look) in [
        ("Every day", pick("subham-fav-15", "fresh-day")),
        ("Wizard film night", pick("mine-demo", "")),
        ("Old black and white films", pick("", "black-and-white")),
    ] {
        settings.look = look;
        let profile = Profile::new(name, &settings, &monitors, true).expect("a good name");
        settings.profiles.push(profile);
    }
    for (i, p) in settings.profiles.iter_mut().enumerate() {
        p.id = format!("profile-{i}");
    }
    settings.start_profile = Some("profile-0".into());
    settings.profiles[1].clone().load(&mut settings, &monitors);
    if has("LOCKED") {
        settings.look = pick("subham-fav-3", "warm-evening");
    }
    if has("CHANGED") || has("QUESTION") {
        settings.look.tweaks.saturation = 12;
    }
    let mut filter = FilterState::On(vec![stats("one", 24.0, 51_840), stats("two", 0.0, 312)]);
    if has("ONE") {
        settings
            .own
            .insert("two".into(), pick("subham-fav-7", "cool-night"));
    }
    if has("PLAIN") {
        filter = FilterState::Off;
        settings.make_plain();
    }
    Snapshot {
        settings,
        filter,
        monitors,
        ..Default::default()
    }
}
