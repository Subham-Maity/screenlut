//! Work on filters. An own filter keeps its settings in one place, and everything that uses it
//! follows. Changes on top of a filter of the app are saved as an own filter, which only knows the
//! name of that filter and the changes.

use super::view::View;
use crate::presets::library::{Library, NEUTRAL};
use crate::presets::{user, Look};
use eframe::egui::{self, Modal};

/// What the user clicked while changes of a filter were not saved.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Filter(String),
    Profile(String),
}

impl View {
    /// The filter on the screen has other settings than the saved ones.
    pub fn is_filter_changed(&self) -> bool {
        let known = self.library.find(&self.look().filter).is_some();
        !self.is_bare() && known && !self.library.is_saved(self.look())
    }

    /// Every filter in use whose changes would be lost.
    fn unsaved(&self) -> Vec<Look> {
        let s = &self.settings;
        let auto = [&s.auto.sdr.look, &s.auto.hdr.look];
        let shared = if s.auto.on { &auto[..] } else { &[&s.look] };
        let all = std::iter::once(self.look()).chain(shared.iter().copied());
        let mut out: Vec<Look> = Vec::new();
        for look in all.chain(s.own.values()) {
            // Two screens can have different changes on top of one filter of the app
            let known = (out.iter()).any(|o| o.filter == look.filter && (o.is_mine() || o == look));
            let here = self.library.find(&look.filter).is_some();
            if here && !known && !self.library.is_saved(look) {
                out.push(look.clone());
            }
        }
        out
    }

    /// A click on a filter. Asks first when changes of another one would be lost.
    pub fn choose(&mut self, id: &str) {
        if self.is_filter_changed() && self.look().filter != id {
            self.step = Some(Step::Filter(id.into()));
        } else {
            self.pick(id);
        }
    }

    /// The same for a click on a profile.
    pub fn choose_profile(&mut self, id: &str) {
        if self.unsaved().is_empty() {
            self.use_profile(id, None);
        } else {
            self.step = Some(Step::Profile(id.into()));
        }
    }

    /// False when a file could not be written. Then the changes are still there.
    pub fn save_filters(&mut self) -> bool {
        let all = self.unsaved();
        for look in &all {
            let done = match look.is_mine() {
                true => user::store(look).map(|()| self.settings.sync(look)),
                false => self.keep_as_own(look),
            };
            if let Err(problem) = done {
                self.say = Some(problem);
                return false;
            }
        }
        if !all.is_empty() {
            self.presets_changed();
        }
        true
    }

    /// Turns changes on top of a filter of the app into an own filter, wherever they are used.
    fn keep_as_own(&mut self, look: &Look) -> Result<(), String> {
        let filter = match self.library.same_as(look) {
            Some(id) => id,
            None => {
                let name = self.name_for_own(&look.filter);
                let id = user::add(&self.library.copy(look, &name)?)?;
                self.library = Library::load();
                id
            }
        };
        let own = Look {
            filter,
            ..look.clone()
        };
        for l in self.settings.looks_mut().filter(|l| *l == look) {
            *l = own.clone();
        }
        Ok(())
    }

    /// A free name for an own filter on top of this one.
    pub fn name_for_own(&self, id: &str) -> String {
        let name = self.library.name(id);
        self.library.free_name(&format!("My {name}"))
    }

    pub fn save_filter(&mut self) {
        let name = self.library.name(&self.look().filter).to_string();
        if self.save_filters() {
            self.say = Some(format!("{name} is saved."));
        }
    }

    pub fn undo_filter(&mut self) {
        if !self.look().is_mine() {
            // The strength of a filter of the app is no change of it
            self.look_mut().tweaks = Default::default();
        } else if let Some(entry) = self.library.find(&self.look().filter) {
            *self.look_mut() = entry.look();
        }
    }

    /// A new filter that begins with the normal picture.
    pub fn create(&mut self, name: &str) -> bool {
        let look = Look {
            filter: NEUTRAL.into(),
            strength: 100,
            ..Default::default()
        };
        // What is on the screen now may still have changes
        self.save_filters() && self.add(&look, name)
    }

    /// The filter on the screen as a new one. The old one stays as it was saved.
    pub fn copy(&mut self, name: &str) -> bool {
        let look = self.look().clone();
        self.add(&look, name)
    }

    fn add(&mut self, look: &Look, name: &str) -> bool {
        let new = (self.library.copy(look, name)).and_then(|preset| user::add(&preset));
        match new {
            Ok(id) => {
                self.presets_changed();
                self.pick(&id);
                let name = self.library.name(&id);
                self.say = Some(format!("{name} is yours now. Change what you like."));
                true
            }
            Err(problem) => {
                self.say = Some(problem);
                false
            }
        }
    }

    pub fn rename_filter(&mut self, id: &str, name: &str) -> bool {
        match user::rename(id, name) {
            Ok(()) => self.presets_changed(),
            Err(problem) => {
                self.say = Some(problem);
                return false;
            }
        }
        true
    }

    /// Profiles with this filter go back to the filter it was made from.
    pub fn delete_filter(&mut self, id: &str) {
        if let Err(problem) = user::delete(id) {
            self.say = Some(problem);
            return;
        }
        let instead = match self.library.base(id).and_then(|b| self.library.find(b)) {
            Some(base) => base.look(),
            None => Look::default(),
        };
        for look in self.settings.looks_mut().filter(|l| l.filter == id) {
            *look = instead.clone();
        }
        self.settings.favourites.retain(|f| f != id);
        self.presets_changed();
    }

    /// The names of the profiles that use this filter.
    pub fn used_in(&self, id: &str) -> Vec<&str> {
        let uses = |p: &&crate::profile::Profile| {
            p.main_look().filter == id || p.own.values().any(|l| l.filter == id)
        };
        let all = self.settings.profiles.iter().filter(uses);
        all.map(|p| p.name.as_str()).collect()
    }
}

/// The question before changes of a filter would be lost.
pub fn question(ctx: &egui::Context, v: &mut View) {
    use super::parts::{button, heavy, hint, Kind};
    let Some(step) = v.step.clone() else { return };
    let names: Vec<String> = (v.unsaved().iter())
        .map(|l| v.library.name(&l.filter).to_string())
        .collect();
    let own = v.unsaved().iter().all(Look::is_mine);
    let (about, save) = match own {
        true => (
            "You changed its settings and didn't save them.",
            "Save filter",
        ),
        false => (
            "They are saved as your own filter, under My filters.",
            "Save as my filter",
        ),
    };
    let mut go = false;
    let t = super::theme::of(ctx);
    let frame = egui::Frame::popup(&ctx.global_style())
        .fill(t.panel)
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(20, 16));
    let modal = Modal::new(egui::Id::unique("unsaved")).frame(frame);
    let answer = modal.show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(heavy(
            format!(
                "Save the changes {} {}?",
                if own { "to" } else { "on" },
                names.join(" and ")
            ),
            16.0,
        ));
        hint(ui, about);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if button(ui, save, Kind::Primary).clicked() {
                go = v.save_filters();
            }
            if button(ui, "Don't save", Kind::Normal).clicked() {
                v.undo_filter();
                go = true;
            }
            if button(ui, "Cancel", Kind::Normal).clicked() {
                v.step = None;
            }
        });
    });
    if answer.should_close() {
        v.step = None;
    }
    if go {
        v.step = None;
        match step {
            Step::Filter(id) => v.pick(&id),
            Step::Profile(id) => v.use_profile(&id, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{demo, pages::Page};

    fn view() -> View {
        let mut v = View::new((Page::Setup, Default::default()), true);
        v.library.add_own(demo::own());
        v.take(demo::snapshot());
        v
    }

    #[test]
    fn a_filter_opens_with_its_own_settings() {
        let mut v = view();
        v.pick("mine-demo");
        let saved = v.library.find("mine-demo").unwrap().look();
        assert!(saved.tweaks != Default::default());
        assert_eq!(*v.look(), saved);
        assert!(!v.is_filter_changed());
        v.look_mut().tweaks.contrast = 33;
        assert!(v.is_filter_changed());
        v.undo_filter();
        assert_eq!(*v.look(), saved);
    }

    #[test]
    fn nothing_is_lost_without_a_question() {
        let mut v = view();
        v.pick("mine-demo");
        v.look_mut().strength = 11;
        v.choose("warm-evening");
        assert_eq!(v.step, Some(Step::Filter("warm-evening".into())));
        assert_eq!(v.look().filter, "mine-demo");
        v.step = None;
        v.choose_profile("profile-0");
        assert_eq!(v.step, Some(Step::Profile("profile-0".into())));
        v.step = None;
        v.undo_filter();
        v.choose("warm-evening");
        assert_eq!(v.look().filter, "warm-evening");
        assert_eq!(v.step, None);
    }

    #[test]
    fn a_saved_filter_is_the_same_in_every_profile() {
        let mut v = view();
        v.pick("mine-demo");
        v.save_profile("profile-0");
        v.settings.profile = Some("profile-0".into());
        v.look_mut().tweaks.warmth = 44;
        // The change belongs to the filter and not to the profile
        let p = v.settings.current_profile().unwrap();
        assert!(!p.is_changed(&v.settings, &v.snap.monitors));
        let look = v.look().clone();
        v.settings.sync(&look);
        assert_eq!(v.settings.profiles[0].look.tweaks.warmth, 44);
        assert!(v.used_in("mine-demo").contains(&"Every day"));
    }
}
