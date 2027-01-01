//! Small pictures of every filter, painted in the background.

use crate::color::ops;
use crate::color::scene;
use crate::presets::{Library, Look};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};

const SMALL: [usize; 2] = [320, 180];
const LARGE: [usize; 2] = [560, 315];

#[derive(Default)]
pub struct Previews {
    tiles: HashMap<String, TextureHandle>,
    inbox: Option<Receiver<(String, ColorImage)>>,
    large: Option<(Look, TextureHandle)>,
}

fn paint(library: &Library, look: &Look, size: [usize; 2], split: f32) -> Option<ColorImage> {
    let ready = library.prepare(look)?;
    let pixels = scene::paint(size[0], size[1], split, |c| {
        ops::mix(c, ready.lut.sample(c), ready.strength)
    });
    let bytes: Vec<u8> = pixels.into_iter().flatten().collect();
    Some(ColorImage::from_rgb(size, &bytes))
}

impl Previews {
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
                for entry in library.entries().iter().filter(|e| e.usable) {
                    let look = Look {
                        filter: entry.id.clone(),
                        strength: 100,
                        ..Default::default()
                    };
                    if let Some(image) = paint(&library, &look, SMALL, 0.0) {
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

    /// The chosen filter with its strength and changes.
    pub fn large(
        &mut self,
        ctx: &egui::Context,
        library: &Library,
        look: &Look,
    ) -> Option<&TextureHandle> {
        if self.large.as_ref().is_none_or(|(l, _)| l != look) {
            let image = paint(library, look, LARGE, 0.5)?;
            let texture = ctx.load_texture("chosen", image, TextureOptions::LINEAR);
            self.large = Some((look.clone(), texture));
        }
        self.large.as_ref().map(|(_, t)| t)
    }
}
