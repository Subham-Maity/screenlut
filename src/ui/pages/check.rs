//! What this PC can do, and how the filter is doing right now.

use crate::filter::gpu;
use crate::ipc::{Method, Phase, Stats};
use crate::state::FilterState;
use crate::ui::demo;
use crate::ui::parts::*;
use crate::ui::theme::pal;
use crate::ui::view::View;
use eframe::egui::{RichText, Ui};
use std::sync::OnceLock;

/// Windows has no harmless way to ask this that also works in every version, except the registry.
fn windows_version() -> &'static (String, u32) {
    static VERSION: OnceLock<(String, u32)> = OnceLock::new();
    VERSION.get_or_init(|| {
        let build: u32 = registry("CurrentBuildNumber")
            .and_then(|b| b.parse().ok())
            .unwrap_or(0);
        let name = if build >= 22000 {
            "Windows 11"
        } else {
            "Windows 10"
        };
        let version = registry("DisplayVersion").unwrap_or_default();
        (format!("{name} {version}, build {build}"), build)
    })
}

fn registry(name: &str) -> Option<String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::System::Registry::*;
    let mut text = [0u16; 64];
    let mut size = size_of_val(&text) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.ok().ok()?;
    Some(gpu::text(&text))
}

fn cards() -> &'static [String] {
    static CARDS: OnceLock<Vec<String>> = OnceLock::new();
    CARDS.get_or_init(gpu::cards)
}

fn method(m: Method) -> &'static str {
    match m {
        Method::Automatic => "Automatic",
        Method::Duplication => "Desktop Duplication",
        Method::GraphicsCapture => "Graphics Capture",
    }
}

fn phase(s: &Stats) -> &'static str {
    match s.phase {
        Phase::Starting => "Starting",
        Phase::Running => "The filter is running",
        Phase::Protected => "Protected video, filter hidden",
        Phase::Black => "The picture is black, filter hidden",
        Phase::Waiting => "Waiting for Windows",
        Phase::Skipped => "Left out by you",
        Phase::Failed => "Capturing doesn't work here",
    }
}

pub fn page(ui: &mut Ui, v: &mut View) {
    let report = report(v);
    title_row(
        ui,
        "Check this PC",
        "What works here, and how well.",
        |ui| {
            if button(ui, "Copy report", Kind::Normal)
                .on_hover_text("For a bug report. No names or files of yours.")
                .clicked()
            {
                ui.ctx().copy_text(report);
                v.say = Some("The report is copied.".into());
            }
        },
    );
    card(ui, |ui| {
        let t = pal(ui);
        let real = windows_version();
        let example = demo::pc();
        let (name, build) = if v.demo { &example.0 } else { real };
        let cards = if v.demo { &example.1[..] } else { cards() };
        card_title(ui, "This PC");
        let enough = *build >= 19041;
        status_dot(ui, if enough { t.good } else { t.danger }, name);
        if !enough {
            hint(
                ui,
                "The full filter needs Windows 10 version 2004 or newer.",
            );
        }
        for card in cards {
            status_dot(ui, t.good, card);
        }
        if cards.is_empty() {
            status_dot(
                ui,
                t.danger,
                "No graphics card was found, so the full filter can't run",
            );
        }
        for m in &v.snap.monitors {
            let hdr = match (m.hdr_supported, m.hdr) {
                (_, true) => "HDR is on",
                (true, _) => "HDR is possible",
                _ => "SDR only",
            };
            status_dot(ui, t.good, &format!("{}: {hdr}", m.name));
        }
    });
    numbers(ui, v);
    card(ui, |ui| {
        card_title(ui, "How the filter works here");
        toggle_setting(
            ui,
            "Basic look",
            "For slow PCs. No delay, but only tint, contrast and saturation, and always on all monitors.",
            &mut v.settings.basic,
        );
        setting(
            ui,
            "Capture",
            "Try the other one when the filter stutters or stays away.",
            |ui| {
                for m in [
                    Method::GraphicsCapture,
                    Method::Duplication,
                    Method::Automatic,
                ] {
                    if chip(ui, method(m), v.settings.method == m).clicked() {
                        v.settings.method = m;
                    }
                }
            },
        );
    });
    card(ui, |ui| {
        card_title(ui, "Good to know");
        let t = pal(ui);
        for text in [
            "Protected video, such as Netflix, is black for every other program. The filter steps aside there.",
            "Turn the filter off in online games with anti-cheat.",
            "On NVIDIA cards G-SYNC can switch off while the filter is on.",
            "Screenshots and recordings show the picture without the filter.",
        ] {
            ui.label(RichText::new(text).color(t.soft));
        }
    });
}

fn numbers(ui: &mut Ui, v: &View) {
    let FilterState::On(stats) = &v.snap.filter else {
        card(ui, |ui| {
            card_title(ui, "Right now");
            hint(
                ui,
                "Turn the filter on and play a film to see numbers here.",
            );
        });
        return;
    };
    for s in stats.iter().filter(|s| !s.display.is_empty()) {
        card(ui, |ui| {
            let t = pal(ui);
            let name = v
                .snap
                .monitors
                .iter()
                .find(|m| m.display == s.display)
                .map_or(&s.display, |m| &m.name);
            card_title(ui, name);
            let good = matches!(s.phase, Phase::Running | Phase::Skipped);
            status_dot(ui, if good { t.good } else { t.accent }, phase(s));
            if s.phase == Phase::Failed {
                hint(ui, s.problem.clone());
                return;
            }
            let row = |ui: &mut Ui, title: &str, about: &str, value: String| {
                setting(ui, title, about, |ui| {
                    ui.label(heavy(value, 14.0).color(t.text));
                });
            };
            row(
                ui,
                "New pictures",
                "A still screen needs none.",
                format!("{:.0} per second", s.frames_per_second),
            );
            let share = 100.0 * s.dropped as f32 / (s.frames + s.dropped).max(1) as f32;
            row(
                ui,
                "Missed pictures",
                "Since the filter was turned on.",
                format!("{} ({share:.2}%)", s.dropped),
            );
            if s.gpu_ms > 0.0 {
                row(
                    ui,
                    "Graphics card",
                    "Time for one picture.",
                    format!("{:.2} ms", s.gpu_ms),
                );
            }
            if s.delay_ms > 0.0 {
                row(
                    ui,
                    "Delay",
                    "From Windows to the screen.",
                    format!("{:.1} ms", s.delay_ms),
                );
            }
            row(ui, "Capture", "", method(s.method).into());
            if s.lighter {
                hint(ui, "Clarity is off to keep the picture smooth.");
            }
        });
    }
}

/// Only facts about the PC. Names of monitors are models, not people.
fn report(v: &View) -> String {
    let mut out = format!(
        "ScreenLUT {}\n{}\n",
        env!("CARGO_PKG_VERSION"),
        windows_version().0
    );
    for card in cards() {
        out += &format!("{card}\n");
    }
    for m in &v.snap.monitors {
        out += &format!(
            "{} {}x{} {:.0} Hz, HDR possible: {}, on: {}, controls: {}\n",
            m.name,
            m.width,
            m.height,
            m.refresh,
            m.hdr_supported,
            m.hdr,
            m.controls.len()
        );
    }
    if let FilterState::On(stats) = &v.snap.filter {
        for s in stats {
            out += &format!(
                "{}: {}, {}, {:.0} fps, {} of {} missed, {:.2} ms, delay {:.1} ms\n",
                s.display,
                phase(s),
                method(s.method),
                s.frames_per_second,
                s.dropped,
                s.frames,
                s.gpu_ms,
                s.delay_ms
            );
        }
    }
    out
}
