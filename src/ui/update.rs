//! What the window shows about updates. Nothing goes online before the user asks for it, with a
//! click or with the switch for the daily question.

use crate::update::{self, Release};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use windows::core::{w, HSTRING};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const PAGE: &str = "https://github.com/Subham-Maity/screenlut/releases/latest";

#[derive(Default)]
pub enum Update {
    #[default]
    NotChecked,
    Checking(Receiver<Result<Option<Release>, String>>),
    Newest,
    Available(Release),
    Loading(Release, f32, Receiver<Step>),
    Ready(Release, PathBuf),
    Failed(String),
}

pub enum Step {
    Part(f32),
    Done(Result<PathBuf, String>),
}

impl Update {
    pub fn check(&mut self, ctx: &eframe::egui::Context) {
        let (send, receive) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(update::find());
            ctx.request_repaint();
        });
        *self = Update::Checking(receive);
    }

    pub fn load(&mut self, ctx: &eframe::egui::Context) {
        let Update::Available(release) = self else {
            return;
        };
        let (send, receive) = channel();
        let (ctx, wanted) = (ctx.clone(), release.clone());
        std::thread::spawn(move || {
            let result = update::download(&wanted, |part| {
                let _ = send.send(Step::Part(part));
                ctx.request_repaint();
            });
            let _ = send.send(Step::Done(result));
            ctx.request_repaint();
        });
        *self = Update::Loading(release.clone(), 0.0, receive);
    }

    pub fn poll(&mut self) {
        let next = match self {
            Update::Checking(answer) => answer.try_recv().ok().map(|answer| match answer {
                Ok(Some(release)) => Update::Available(release),
                Ok(None) => Update::Newest,
                Err(problem) => Update::Failed(problem),
            }),
            Update::Loading(release, shown, steps) => {
                let mut end = None;
                while let Ok(step) = steps.try_recv() {
                    match step {
                        Step::Part(part) => *shown = part,
                        Step::Done(Ok(file)) => end = Some(Update::Ready(release.clone(), file)),
                        Step::Done(Err(problem)) => end = Some(Update::Failed(problem)),
                    }
                }
                end
            }
            _ => None,
        };
        if let Some(next) = next {
            *self = next;
        }
    }
}

pub fn open_page() {
    open(PAGE);
}

/// Opens a web page or a folder with the program Windows uses for it.
pub fn open(what: &str) {
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(what),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}
