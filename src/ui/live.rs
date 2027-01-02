//! Pictures for the preview: a file of the user, or what a monitor shows right now.
//! Nothing is saved, and nothing leaves this window.

use crate::color::picture::Picture;
use eframe::egui;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, Result, HSTRING};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

/// The longer side of a preview
const LONG: usize = 560;
/// The preview doesn't have to be smooth, and the screen is large
const PAUSE: Duration = Duration::from_millis(200);

fn fitted(width: usize, height: usize) -> (usize, usize) {
    let long = width.max(height).max(1);
    let scale = |v: usize| (v * LONG.min(long) / long).max(1);
    (scale(width), scale(height))
}

/// Windows itself reads the file, so every common kind of picture works.
pub fn open(path: &Path) -> Option<Picture> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        read(path).ok().flatten()
    }
}

unsafe fn read(path: &Path) -> Result<Option<Picture>> {
    let factory: IWICImagingFactory =
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let file = factory.CreateDecoderFromFilename(
        &HSTRING::from(path),
        None,
        GENERIC_READ,
        WICDecodeMetadataCacheOnDemand,
    )?;
    let frame = file.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    frame.GetSize(&mut w, &mut h)?;
    let (width, height) = fitted(w as usize, h as usize);
    let small = factory.CreateBitmapScaler()?;
    small.Initialize(
        &frame,
        width as u32,
        height as u32,
        WICBitmapInterpolationModeFant,
    )?;
    let plain = factory.CreateFormatConverter()?;
    plain.Initialize(
        &small,
        &GUID_WICPixelFormat24bppRGB,
        WICBitmapDitherTypeNone,
        None,
        0.0,
        WICBitmapPaletteTypeCustom,
    )?;
    let mut bytes = vec![0u8; width * height * 3];
    plain.CopyPixels(std::ptr::null(), width as u32 * 3, &mut bytes)?;
    Ok(Picture::new(
        width,
        height,
        bytes.as_chunks::<3>().0.to_vec(),
    ))
}

/// Looks at one monitor again and again, but only while the preview is really painted.
pub struct Live {
    ask: Sender<()>,
    answers: Receiver<Option<Picture>>,
    waiting: bool,
    last: Instant,
}

impl Live {
    pub fn new(display: &str, ctx: &egui::Context) -> Self {
        let (ask, asked) = channel::<()>();
        let (send, answers) = channel();
        let (display, ctx) = (display.to_string(), ctx.clone());
        std::thread::spawn(move || {
            while asked.recv().is_ok() {
                if send.send(grab(&display)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        let _ = ask.send(());
        Self {
            ask,
            answers,
            waiting: true,
            last: Instant::now(),
        }
    }

    /// A new picture, if there is one.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Picture> {
        let answer = self.answers.try_recv().ok();
        if answer.is_some() {
            self.waiting = false;
        }
        if !self.waiting && self.last.elapsed() >= PAUSE {
            self.waiting = self.ask.send(()).is_ok();
            self.last = Instant::now();
        }
        ctx.request_repaint_after(PAUSE);
        answer.flatten()
    }
}

/// The picture without the filter, because the filter's window is left out of captures.
fn grab(display: &str) -> Option<Picture> {
    unsafe {
        let screen = CreateDCW(w!("DISPLAY"), &HSTRING::from(display), None, None);
        if screen.is_invalid() {
            return None;
        }
        let (w, h) = (
            GetDeviceCaps(Some(screen), HORZRES),
            GetDeviceCaps(Some(screen), VERTRES),
        );
        let (width, height) = fitted(w.max(1) as usize, h.max(1) as usize);
        let header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Rows from the top
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let memory = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(memory), &header, DIB_RGB_COLORS, &mut bits, None, 0);
        let mut picture = None;
        if let Ok(bitmap) = bitmap {
            let old = SelectObject(memory, bitmap.into());
            SetStretchBltMode(memory, COLORONCOLOR);
            let size = (width as i32, height as i32);
            let done = StretchBlt(
                memory,
                0,
                0,
                size.0,
                size.1,
                Some(screen),
                0,
                0,
                w,
                h,
                SRCCOPY,
            );
            let _ = GdiFlush();
            if done.as_bool() && !bits.is_null() {
                let bytes = std::slice::from_raw_parts(bits as *const [u8; 4], width * height);
                let pixels = bytes.iter().map(|[b, g, r, _]| [*r, *g, *b]).collect();
                picture = Picture::new(width, height, pixels);
            }
            SelectObject(memory, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(memory);
        let _ = DeleteDC(screen);
        picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_the_preview() {
        assert_eq!(fitted(3840, 2160), (560, 315));
        assert_eq!(fitted(300, 200), (300, 200));
        assert_eq!(fitted(10, 100_000), (1, 560));
        let icon = open(Path::new("assets/icon.png")).unwrap();
        assert!(icon.width <= LONG && icon.width == icon.height);
        assert!(open(Path::new("Cargo.toml")).is_none());
    }
}
