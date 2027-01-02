//! The window. It only exists while it is open and asks `core` for everything that lasts.

mod demo;
mod dialogs;
mod icons;
mod live;
mod pages;
mod parts;
mod previews;
mod sidebar;
mod theme;
mod update;
mod view;
mod wheel;

use crate::ipc::{self, Quality};
use crate::state::{FilterState, ToUi, Trouble};
use eframe::egui;
use pages::setup::{self, Tab};
use pages::Page;
use parts::*;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use update::Update;
use view::View;

pub fn run(page: Option<String>, demo: bool) -> i32 {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ScreenLUT")
            .with_icon(icon())
            .with_inner_size(if demo && demo::has("NARROW") {
                [780.0, 620.0]
            } else {
                [1240.0, 820.0]
            })
            .with_min_inner_size([780.0, 520.0]),
        ..Default::default()
    };
    let page = page.and_then(|p| Page::from_name(&p));
    let page = page.unwrap_or((Page::Setup, Tab::default()));
    let result = eframe::run_native(
        "ScreenLUT",
        options,
        Box::new(move |cc| Ok(Box::new(Window::new(cc, page, demo)))),
    );
    result.is_err() as i32
}

fn icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).unwrap_or_default()
}

struct Window {
    view: View,
    inbox: Option<Receiver<ToUi>>,
    dark: Option<bool>,
    toast: Option<(String, Instant)>,
    seen: u64,
}

impl Window {
    fn new(cc: &eframe::CreationContext<'_>, page: (Page, Tab), demo: bool) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let mut view = View::new(page, demo);
        let mut inbox = None;
        if demo {
            view.take(demo::snapshot());
            view.part = demo::part();
            view.target = demo::has("ONE").then(|| "two".into());
        } else {
            let (send, receive) = channel();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                ipc::read_all(std::io::stdin().lock(), |message: ToUi| {
                    let _ = send.send(message);
                    ctx.request_repaint();
                });
                // `core` has ended, so this window can't do anything any more
                std::process::exit(0);
            });
            inbox = Some(receive);
        }
        Self {
            view,
            inbox,
            dark: None,
            toast: None,
            seen: 0,
        }
    }

    /// Things that need an answer, above every page.
    fn notices(&mut self, ui: &mut egui::Ui) {
        let v = &mut self.view;
        if v.snap.left_over {
            notice(
                ui,
                "Your monitor settings were not put back last time. Restore them?",
                |ui| {
                    if button(ui, "Restore them", Kind::Primary).clicked() {
                        v.send(crate::state::FromUi::LeftOver { restore: true });
                    }
                    if button(ui, "Keep as they are", Kind::Normal).clicked() {
                        v.send(crate::state::FromUi::LeftOver { restore: false });
                    }
                },
            );
        }
        if let FilterState::Stopped(trouble) = v.snap.filter.clone() {
            let (text, basic) = match &trouble {
                Trouble::Slow => ("This PC is too slow for this quality.".to_string(), true),
                Trouble::DriverReset => {
                    ("The graphics driver was reset, so the filter is off. The picture is normal again.".into(), false)
                }
                Trouble::Stuck => ("The filter stopped answering and was turned off.".into(), false),
                Trouble::Other(text) => (text.clone(), false),
            };
            notice(ui, &text, |ui| {
                if basic && button(ui, "Use the basic quality", Kind::Primary).clicked() {
                    v.settings.quality = Quality::Basic;
                    v.flush();
                    v.turn(true);
                }
                if button(ui, "Try again", Kind::Normal).clicked() {
                    v.turn(true);
                }
                if button(ui, "Leave it off", Kind::Normal).clicked() {
                    v.turn(false);
                }
            });
        }
        if let FilterState::On(stats) = &v.snap.filter {
            let phase = |p: ipc::Phase| stats.iter().any(|s| s.phase == p);
            if phase(ipc::Phase::Protected) {
                notice(
                    ui,
                    "This video is protected, so the filter steps aside until it ends.",
                    |_| {},
                );
            }
            for s in stats.iter().filter(|s| s.phase == ipc::Phase::Failed) {
                let name = v
                    .snap
                    .monitors
                    .iter()
                    .find(|m| m.display == s.display)
                    .map_or("A monitor", |m| &m.name);
                notice(
                    ui,
                    &format!("{name} can't be filtered: {}", s.problem),
                    |_| {},
                );
            }
        }
    }

    /// A new version that the daily question has found.
    fn update_notice(&mut self, ui: &mut egui::Ui) {
        let v = &mut self.view;
        let (Update::Available(r) | Update::Ready(r, _) | Update::Loading(r, ..)) = &v.update
        else {
            return;
        };
        if v.page != Page::App {
            let text = format!("ScreenLUT {} is available", r.version());
            notice(ui, &text, |ui| pages::app::update_button(ui, v));
        }
    }

    /// Once a day, and only when the user has switched it on.
    fn look_for_update(&mut self, ctx: &egui::Context) {
        let v = &mut self.view;
        v.update.poll();
        let today = crate::update::today();
        if v.settings.look_for_updates && v.settings.looked_on_day != today && !v.demo {
            v.settings.looked_on_day = today;
            v.update.check(ctx);
        }
    }

    fn guide(&mut self, ctx: &egui::Context) {
        let mut open = self.view.guide;
        if !open {
            return;
        }
        let t = theme::of(ctx);
        egui::Window::new("How it works")
            .open(&mut open)
            .collapsible(false)
            .default_size([600.0, 520.0])
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (title, text) in pages::GUIDE {
                        card_title(ui, title);
                        ui.label(egui::RichText::new(*text).color(t.soft));
                        ui.add_space(12.0);
                    }
                });
            });
        self.view.guide = open;
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let (number, text) = &self.view.snap.message;
        if *number != self.seen {
            self.seen = *number;
            self.toast = Some((text.clone(), Instant::now()));
        }
        if let Some(text) = self.view.say.take() {
            self.toast = Some((text, Instant::now()));
        }
        let Some((text, since)) = &self.toast else {
            return;
        };
        const TIME: Duration = Duration::from_secs(5);
        if since.elapsed() >= TIME {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(TIME - since.elapsed());
        let t = theme::of(ctx);
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-22.0, -18.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(t.raised)
                    .stroke(egui::Stroke::new(1.0, t.accent))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::symmetric(16, 11))
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.label(egui::RichText::new(text).color(t.text));
                    });
            });
    }
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let Some(inbox) = &self.inbox else { return };
        while let Ok(message) = inbox.try_recv() {
            match message {
                ToUi::Snapshot(snapshot) => self.view.take(*snapshot),
                ToUi::Show(page) => {
                    if let Some((page, tab)) = page.and_then(|p| Page::from_name(&p)) {
                        self.view.open(page);
                        self.view.open_tab(tab);
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.dark != Some(self.view.settings.dark) {
            self.dark = Some(self.view.settings.dark);
            theme::apply(ui.ctx(), self.view.settings.dark);
        }
        let t = theme::of(ui.ctx());
        egui::Panel::left("sidebar")
            .resizable(false)
            .show_separator_line(false)
            .exact_size(222.0)
            .frame(
                egui::Frame::new()
                    .fill(t.panel)
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ui, |ui| sidebar::show(ui, &mut self.view));
        self.look_for_update(ui.ctx());
        let setup = self.view.page == Page::Setup;
        self.view.side_preview = ui.available_width() > 860.0;
        if setup && self.view.tab.has_preview() && self.view.side_preview {
            egui::Panel::right("preview")
                .resizable(false)
                .show_separator_line(false)
                .exact_size(310.0)
                .frame(
                    egui::Frame::new()
                        .fill(t.panel)
                        .inner_margin(egui::Margin::symmetric(16, 18)),
                )
                .show(ui, |ui| setup::preview_panel(ui, &mut self.view));
        }
        egui::CentralPanel::default_margins()
            .frame(
                egui::Frame::new()
                    .fill(t.ink)
                    .inner_margin(egui::Margin::symmetric(24, 18)),
            )
            .show(ui, |ui| {
                self.notices(ui);
                self.update_notice(ui);
                if setup {
                    setup::header(ui, &mut self.view);
                }
                let v = &mut self.view;
                egui::ScrollArea::vertical()
                    .id_salt(format!("{:?} {:?} {:?}", v.page, v.tab, v.part))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Room for the scroll bar, and no endless lines on a wide screen
                        ui.set_width((ui.available_width() - 10.0).min(1240.0));
                        pages::show(ui, v);
                        ui.add_space(24.0);
                    });
            });
        let ctx = ui.ctx().clone();
        self.guide(&ctx);
        self.show_toast(&ctx);
        self.view.flush();
    }
}
