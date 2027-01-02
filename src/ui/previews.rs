//! Small pictures of every filter, and the large preview that follows every change.

use super::live::{self, Live};
use crate::color::picture::Picture;
use crate::presets::{Library, Look};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

const SMALL: [usize; 2] = [240, 135];
const LARGE: [usize; 2] = [560, 315];
/// The name of the small picture without any filter
pub const PLAIN: &str = "";

/// What the preview shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Source {
    #[default]
    Sample,
    Own,
    /// A display such as `\\.\DISPLAY1`
    Live(String),
}

pub struct Previews {
    pub source: Source,
    picture: Arc<Picture>,
    /// Counts the pictures, to notice a new one
    number: u64,
    live: Option<Live>,
    tiles: HashMap<String, TextureHandle>,
    inbox: Option<Receiver<(String, ColorImage)>>,
    large: Option<(Look, u64, [TextureHandle; 2])>,
}

impl Default for Previews {
    fn default() -> Self {
        Self {
            source: Source::Sample,
            picture: Arc::new(Picture::sample(LARGE[0], LARGE[1])),
            number: 0,
            live: None,
            tiles: HashMap::new(),
            inbox: None,
            large: None,
        }
    }
}

fn image(p: &Picture) -> ColorImage {
    ColorImage::from_rgb([p.width, p.height], p.pixels.as_flattened())
}

fn filtered(library: &Library, look: &Look, picture: &Picture) -> Option<ColorImage> {
    let ready = library.prepare(look)?;
    Some(image(&picture.filtered(
        &ready.lut,
        &ready.effects,
        ready.strength,
    )))
}

impl Previews {
    /// Paints everything again, because filters were added or changed.
    pub fn refresh(&mut self) {
        self.inbox = None;
        self.large = None;
    }

    fn show(&mut self, source: Source, picture: Picture) {
        self.source = source;
        self.live = None;
        self.picture = Arc::new(picture);
        self.number += 1;
    }

    pub fn show_sample(&mut self) {
        self.show(Source::Sample, Picture::sample(LARGE[0], LARGE[1]));
    }

    /// False when the file is no picture.
    pub fn show_file(&mut self, path: &Path) -> bool {
        let Some(picture) = live::open(path) else {
            return false;
        };
        self.show(Source::Own, picture);
        true
    }

    pub fn show_live(&mut self, display: &str, ctx: &egui::Context) {
        self.source = Source::Live(display.into());
        self.live = Some(Live::new(display, ctx));
    }

    /// `None` until the picture is ready.
    pub fn tile(
        &mut self,
        ctx: &egui::Context,
        library: &Library,
        id: &str,
    ) -> Option<&TextureHandle> {
        if self.inbox.is_none() {
            let (send, inbox) = channel();
            self.inbox = Some(inbox);
            let (library, ctx) = (library.clone(), ctx.clone());
            std::thread::spawn(move || {
                let scene = Picture::sample(SMALL[0], SMALL[1]);
                let _ = send.send((PLAIN.into(), image(&scene)));
                for entry in library.entries().iter().filter(|e| e.usable) {
                    let look = Look {
                        filter: entry.id.clone(),
                        strength: 100,
                        ..Default::default()
                    };
                    if let Some(image) = filtered(&library, &look, &scene) {
                        if send.send((entry.id.clone(), image)).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                }
            });
        }
        for (id, image) in self.inbox.iter().flat_map(|i| i.try_iter()) {
            let texture = ctx.load_texture(&id, image, TextureOptions::LINEAR);
            self.tiles.insert(id, texture);
        }
        self.tiles.get(id)
    }

    /// The picture without and with the filter, its strength and its changes.
    pub fn large(
        &mut self,
        ctx: &egui::Context,
        library: &Library,
        look: &Look,
    ) -> Option<[TextureHandle; 2]> {
        if let Some(picture) = self.live.as_mut().and_then(|l| l.poll(ctx)) {
            self.picture = Arc::new(picture);
            self.number += 1;
        }
        let (old, number) = (self.large.take(), self.number);
        if let Some((l, n, textures)) = old {
            if l == *look && n == number {
                self.large = Some((l, n, textures));
            }
        }
        if self.large.is_none() {
            let after = filtered(library, look, &self.picture)?;
            let load = |name: &str, image| ctx.load_texture(name, image, TextureOptions::LINEAR);
            let textures = [load("before", image(&self.picture)), load("after", after)];
            self.large = Some((look.clone(), number, textures));
        }
        self.large.as_ref().map(|(_, _, t)| t.clone())
    }
}
