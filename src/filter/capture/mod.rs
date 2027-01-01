//! Pictures of a display, from one of two Windows interfaces.

mod duplication;
mod keep;
mod wgc;

use super::gpu::{Gpu, Output, Shape};
use crate::ipc::Method;
use windows::core::Result;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::Common::DXGI_MODE_ROTATION;

pub enum Next {
    /// The texture holds a new picture
    Picture {
        /// When Windows finished it, on the performance counter
        time: i64,
        /// Pictures that were replaced before we got to them
        missed: u32,
        /// Some window was left out. Our own overlay counts too.
        protected: bool,
    },
    Nothing,
    /// The display changed. Capturing has to start again.
    Lost,
}

pub trait Capture {
    /// Waits at most `wait_ms` for a new picture and copies it into `texture`. `ours` says that our
    /// overlay is on the screen, so that a change can be our own.
    fn next(&mut self, wait_ms: u32, ours: bool) -> Result<Next>;
    /// The last picture. It exists once `next` has given one.
    fn texture(&self) -> Option<&ID3D11Texture2D>;
    /// How the texture is turned against the desktop
    fn rotation(&self) -> DXGI_MODE_ROTATION;
    fn method(&self) -> Method;
}

pub fn open(gpu: &Gpu, output: &Output, shape: &Shape, wanted: Method) -> Result<Box<dyn Capture>> {
    let duplication = || duplication::Duplication::open(gpu, output, shape.hdr);
    let graphics = || wgc::GraphicsCapture::open(gpu, shape);
    match wanted {
        Method::Duplication => Ok(Box::new(duplication()?)),
        Method::GraphicsCapture => Ok(Box::new(graphics()?)),
        Method::Automatic => match duplication() {
            Ok(capture) => Ok(Box::new(capture)),
            // These pass by themselves, so a slower method wouldn't help
            Err(e) if duplication::is_temporary(e.code()) => Err(e),
            Err(first) => graphics()
                .map(|c| Box::new(c) as Box<dyn Capture>)
                .map_err(|_| first),
        },
    }
}

pub use duplication::is_temporary;
