//! The whole way of a user through the main page, clicked by the names on the buttons.
//! No window is shown, and the files go to a folder of this test run.

use super::own::Step;
use super::pages::{self, Page};
use super::view::View;
use super::{demo, own, sidebar, theme};
use crate::presets::Look;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, vec2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

/// Left edges of the columns are found by their headings, so this only has to be roomy.
const SIZE: egui::Vec2 = vec2(1500.0, 2400.0);

struct Hand {
    ctx: egui::Context,
    v: View,
    seen: Vec<(Role, String, Rect)>,
}

impl Hand {
    fn new() -> Self {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, true);
        ctx.enable_accesskit();
        let mut v = View::new((Page::Setup, Default::default()), true);
        v.take(demo::snapshot());
        v.pick("teal-and-amber");
        let mut hand = Self {
            ctx,
            v,
            seen: Vec::new(),
        };
        hand.wait();
        hand
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let v = &mut self.v;
        let mut out = self.ctx.run_ui(input, |ui| {
            egui::Panel::left("sidebar")
                .exact_size(222.0)
                .show(ui, |ui| sidebar::show(ui, v));
            egui::CentralPanel::default_margins().show(ui, |ui| pages::show(ui, v));
            own::question(ui.ctx(), v);
        });
        out.textures_delta.clear();
        let Some(tree) = out.platform_output.accesskit_update else {
            return;
        };
        self.seen = (tree.nodes.iter())
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                let (a, z) = ((b.x0 as f32, b.y0 as f32), (b.x1 as f32, b.y1 as f32));
                let name = n.label().or(n.value()).unwrap_or_default().to_string();
                Some((n.role(), name, Rect::from_min_max(a.into(), z.into())))
            })
            .collect();
    }

    fn wait(&mut self) {
        for _ in 0..4 {
            self.frame(vec![]);
        }
    }

    fn all(&self, name: &str) -> Vec<Rect> {
        let same = self.seen.iter().filter(|s| s.1 == name);
        same.map(|s| s.2).collect()
    }

    fn sees(&self, name: &str) -> bool {
        !self.all(name).is_empty()
    }

    fn press(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(at),
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }

    /// The last thing with this name is the one on top.
    fn click(&mut self, name: &str) {
        let places = self.all(name);
        let at = places.last().unwrap_or_else(|| {
            let names: Vec<_> = self.seen.iter().map(|s| &s.1).collect();
            panic!("no {name:?} in {names:?}")
        });
        let at = at.center();
        self.press(at, true);
        self.press(at, false);
        self.wait();
    }

    /// For names that the profile at the top has too.
    fn click_in_settings(&mut self, name: &str) {
        let (left, right) = self.column();
        let inside = |r: &Rect| r.left() >= left && r.right() <= right && r.top() > 200.0;
        let at = self.all(name).into_iter().find(inside).expect("a button");
        self.press(at.center(), true);
        self.press(at.center(), false);
        self.wait();
    }

    /// Pulls a slider of the filter. `to` is between 0 and 1.
    fn pull(&mut self, name: &str, to: f32) {
        let (left, right) = self.column();
        let inside = |r: &Rect| r.left() >= left && r.right() <= right;
        let same = |s: &&(Role, String, Rect)| s.0 == Role::Slider && s.1 == name;
        let mut sliders = self.seen.iter().filter(same).map(|s| s.2);
        let slider = sliders.find(inside).expect("a slider");
        self.press(slider.center(), true);
        let x = slider.left() + slider.width() * to;
        self.press(Pos2::new(x, slider.center().y), false);
        self.wait();
    }

    /// From the left edge of the filter settings to the monitor settings.
    fn column(&self) -> (f32, f32) {
        let left = self.all("Filter settings")[0].left() - 30.0;
        (left, self.all("Monitor settings")[0].left() - 30.0)
    }

    fn enter(&mut self) {
        self.frame(vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        self.wait();
    }

    fn look(&self) -> Look {
        self.v.look().clone()
    }

    fn file(&self, id: &str) -> Look {
        self.v.library.find(id).expect("a filter").look()
    }
}

#[test]
fn from_a_new_filter_to_a_profile_and_back() {
    let mut h = Hand::new();

    // Changes on top of a filter of the app, and back
    assert!(!h.sees("Save as my filter"));
    h.pull("Contrast", 0.9);
    assert_eq!(h.look().filter, "teal-and-amber");
    assert!(h.look().tweaks.contrast > 50);
    h.click("Undo");
    assert_eq!(h.look(), h.file("teal-and-amber"));

    // The name field belongs to one filter and is gone with the next one
    h.pull("Contrast", 0.9);
    h.click("Save as my filter");
    assert!(h.sees("Cancel"));
    h.click("Cool Night");
    assert_eq!(h.v.step, Some(Step::Filter("cool-night".into())));
    h.click("Don't save");
    assert_eq!(h.look().filter, "cool-night");
    assert!(!h.sees("Cancel"));

    // The version of the user is a filter of its own, made without leaving the page
    h.pull("Gamma", 0.6);
    h.click("Save as my filter");
    h.enter();
    let mine = h.look().filter;
    assert!(h.look().is_mine(), "{mine}");
    assert!(h.sees("My Cool Night") && !h.sees("Save filter"));
    assert_eq!(h.file("cool-night").tweaks, Default::default());

    // Its changes are kept in the filter
    h.pull("Contrast", 0.9);
    let contrast = h.look().tweaks.contrast;
    assert!(contrast > 50, "{contrast}");
    assert_eq!(h.file(&mine).tweaks.contrast, 0);
    h.click("Save filter");
    assert_eq!(h.file(&mine).tweaks.contrast, contrast);
    assert!(!h.sees("Save filter"));

    // A profile with it, and a later change of the filter reaches the profile
    h.click("New profile");
    h.enter();
    let saved = h.v.settings.current_profile().unwrap().clone();
    assert_eq!((&saved.name[..], &saved.look), ("My Cool Night", &h.look()));
    h.pull("Gamma", 0.2);
    h.click("Save filter");
    let profile = h.v.settings.current_profile().unwrap();
    assert!(profile.look.tweaks.gamma < -40);
    assert_eq!(profile.look, h.look());
    assert!(h.sees("This profile is saved."));

    // Nothing is lost without a question
    let kept = h.look();
    h.pull("Gamma", 0.8);
    let changed = h.look();
    assert!(changed != kept);
    h.click("Warm Evening");
    assert_eq!(h.v.step, Some(Step::Filter("warm-evening".into())));
    h.click("Cancel");
    assert_eq!((h.look(), h.v.step.is_none()), (changed, true));
    h.click("Warm Evening");
    h.click("Don't save");
    assert_eq!(h.look().filter, "warm-evening");
    assert_eq!(h.file(&mine), kept);

    // A click on the filter brings its settings back
    h.click("My Cool Night");
    assert_eq!(h.look(), kept);

    // A new filter begins with nothing, and deleting it needs two clicks
    h.click("New filter");
    h.enter();
    let new = h.look().filter;
    assert_eq!(h.v.library.base(&new), Some("neutral"));
    assert_eq!(
        (h.look().tweaks, h.look().strength),
        (Default::default(), 100)
    );
    h.click_in_settings("Delete");
    assert_eq!(h.look().filter, new);
    h.click("Delete this filter");
    assert!(h.v.library.find(&new).is_none());
    assert!(!h.look().is_mine());

    // Deleting a filter that a profile uses says so, and the profile goes on without it
    h.click("My Cool Night");
    h.click_in_settings("Delete");
    assert!(h
        .seen
        .iter()
        .any(|s| s.1.contains("will go back to the filter")));
    h.click("Delete this filter");
    assert_eq!(
        h.v.settings.profiles.last().unwrap().look.filter,
        "cool-night"
    );
    // A profile never holds loose changes: they become a filter on the way
    h.click("Fresh Day");
    h.pull("Contrast", 0.3);
    h.click("New profile");
    h.enter();
    let profile = h.v.settings.current_profile().unwrap().clone();
    assert!(profile.look.is_mine());
    assert_eq!(h.v.library.name(&profile.look.filter), "My Fresh Day");
    assert_eq!(
        (&profile.look, &h.file(&profile.look.filter)),
        (&h.look(), &h.look())
    );
    assert!(h.sees("This profile is saved."));
    let _ = std::fs::remove_dir_all(crate::files::home());
}
