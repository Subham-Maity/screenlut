//! The window. It only exists while it is open and asks `core` for everything that lasts.

mod demo;
mod dialogs;
mod icons;
mod pages;
mod parts;
mod previews;
mod theme;
mod update;
mod view;

use crate::ipc;
use crate::state::headline;
use crate::state::{FilterState, ToUi, Trouble};
use eframe::egui;
use pages::Page;
use parts::*;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use theme::pal;
use view::View;

pub fn run(page: Option<String>, demo: bool) -> i32 {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ScreenLUT")
            .with_icon(icon())
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([780.0, 520.0]),
        ..Default::default()
    };
    let page = page.and_then(|p| Page::from_name(&p)).unwrap_or(Page::Home);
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

type Entry = (Page, &'static str, UiIcon);

const GROUPS: &[(&str, &[Entry])] = &[
    (
        "",
        &[
            (Page::Home, "Home", UiIcon::Home),
            (Page::Filters, "Filters", UiIcon::Film),
        ],
    ),
    (
        "Settings",
        &[
            (Page::Monitors, "Monitors", UiIcon::Monitor),
            (Page::Auto, "Auto mode", UiIcon::Wand),
            (Page::Hotkeys, "Hotkeys", UiIcon::Keyboard),
        ],
    ),
    (
        "More",
        &[
            (Page::Check, "Check this PC", UiIcon::Check),
            (Page::App, "App and updates", UiIcon::Sliders),
        ],
    ),
];

impl Window {
    fn new(cc: &eframe::CreationContext<'_>, page: Page, demo: bool) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let mut view = View::new(page, demo);
        let mut inbox = None;
        if demo {
            view.take(demo::snapshot());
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

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let t = pal(ui);
        ui.horizontal(|ui| {
            draw_icon_inline(ui, 20.0, t.accent, UiIcon::Film);
            ui.label(heavy("ScreenLUT", 18.0).color(t.accent));
        });
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        for (group, pages) in GROUPS {
            if !group.is_empty() {
                ui.add_space(9.0);
                ui.label(egui::RichText::new(*group).size(12.0).color(t.mute));
            }
            for (page, name, icon) in *pages {
                let selected = self.view.page == *page;
                let size = egui::vec2(ui.available_width(), 35.0);
                let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                if selected || resp.hovered() || resp.has_focus() {
                    let fill = if selected {
                        t.raised
                    } else {
                        t.hover.gamma_multiply(0.6)
                    };
                    ui.painter().rect_filled(rect, 9.0, fill);
                }
                let middle = rect.center().y;
                paint_icon(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(rect.left() + 20.0, middle),
                        egui::vec2(16.0, 16.0),
                    ),
                    if selected { t.accent } else { t.mute },
                    *icon,
                );
                let font = if selected {
                    egui::FontId::new(13.5, theme::bold())
                } else {
                    egui::FontId::proportional(13.5)
                };
                ui.painter().text(
                    egui::pos2(rect.left() + 38.0, middle),
                    egui::Align2::LEFT_CENTER,
                    name,
                    font,
                    if selected { t.text } else { t.soft },
                );
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Tab, true, selected, *name)
                });
                if resp.clicked() {
                    self.view.open(*page);
                }
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if icon_only(ui, UiIcon::Info, "How it works").clicked() {
                    self.view.guide = true;
                }
                let dark = self.view.settings.dark;
                let (icon, what) = if dark {
                    (UiIcon::Sun, "Light colours")
                } else {
                    (UiIcon::Moon, "Dark colours")
                };
                if icon_only(ui, icon, what).clicked() {
                    self.view.settings.dark = !dark;
                }
                if icon_only(ui, UiIcon::Tray, "Hide in the tray").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.add_space(2.0);
            let line = headline(&self.view.snap, &self.view.library);
            ui.add(egui::Label::new(egui::RichText::new(line).size(12.0).color(t.mute)).truncate());
            let (color, text) = match &self.view.snap.filter {
                FilterState::On(_) => (t.good, "On"),
                FilterState::Starting | FilterState::Paused(_) => (t.accent, "Waiting"),
                FilterState::Stopped(_) => (t.danger, "Stopped"),
                FilterState::Off => (t.mute, "Off"),
            };
            status_dot(ui, color, text);
        });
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
                Trouble::Slow => ("This PC is too slow for the full filter at this size.".to_string(), true),
                Trouble::DriverReset => {
                    ("The graphics driver was reset, so the filter is off. The picture is normal again.".into(), false)
                }
                Trouble::Stuck => ("The filter stopped answering and was turned off.".into(), false),
                Trouble::Other(text) => (text.clone(), false),
            };
            notice(ui, &text, |ui| {
                if basic && button(ui, "Use the basic look", Kind::Primary).clicked() {
                    v.settings.basic = true;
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
        if !v.settings.welcomed {
            card(ui, |ui| {
                card_title(ui, "Welcome");
                let t = pal(ui);
                for text in [
                    "Pick a filter and it covers everything on your screen, in any video player.",
                    "Protected video, such as Netflix, can't be filtered. The filter steps aside there.",
                    "Turn the filter off in online games with anti-cheat. An overlay can look suspicious to them.",
                    "Screenshots and recordings show the normal picture, without the filter.",
                ] {
                    ui.label(egui::RichText::new(text).color(t.soft));
                }
                let panic = v.settings.hotkeys.panic.clone();
                ui.label(
                    heavy(format!("{panic} puts everything back at any time."), 13.5).color(t.text),
                );
                ui.add_space(4.0);
                if button(ui, "Show me the filters", Kind::Primary).clicked() {
                    v.settings.welcomed = true;
                    v.open(Page::Filters);
                }
            });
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
                    if let Some(page) = page.and_then(|p| Page::from_name(&p)) {
                        self.view.open(page);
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
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default_margins()
            .frame(
                egui::Frame::new()
                    .fill(t.ink)
                    .inner_margin(egui::Margin::symmetric(24, 18)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(format!("{:?}", self.view.page))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Room for the scroll bar, and no endless lines on a wide screen
                        ui.set_width((ui.available_width() - 10.0).min(1240.0));
                        self.notices(ui);
                        pages::show(ui, &mut self.view);
                        ui.add_space(24.0);
                    });
            });
        let ctx = ui.ctx().clone();
        self.guide(&ctx);
        self.show_toast(&ctx);
        self.view.flush();
    }
}
