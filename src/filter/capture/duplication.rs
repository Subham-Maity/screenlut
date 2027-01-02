//! Desktop Duplication: no border, follows the refresh rate, and tells about protected video.

use super::keep::Keeper;
use super::{Capture, Next};
use crate::filter::gpu::{is_reset, Gpu, Output};
use crate::ipc::Method;
use windows::core::{Interface, Result, HRESULT};
use windows::Win32::Foundation::{E_ACCESSDENIED, RECT};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub struct Duplication {
    source: IDXGIOutputDuplication,
    rotation: DXGI_MODE_ROTATION,
    keeper: Keeper,
}

/// The lock screen, a permission prompt or a change of resolution is in the way.
pub fn is_temporary(code: HRESULT) -> bool {
    [
        E_ACCESSDENIED,
        DXGI_ERROR_ACCESS_LOST,
        DXGI_ERROR_ACCESS_DENIED,
        DXGI_ERROR_SESSION_DISCONNECTED,
        DXGI_ERROR_MODE_CHANGE_IN_PROGRESS,
        DXGI_ERROR_NOT_CURRENTLY_AVAILABLE,
    ]
    .contains(&code)
}

impl Duplication {
    pub fn open(gpu: &Gpu, output: &Output, hdr: bool) -> Result<Self> {
        let formats: &[DXGI_FORMAT] = if hdr {
            &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM]
        } else {
            &[DXGI_FORMAT_B8G8R8A8_UNORM]
        };
        let source = unsafe {
            match output.output.cast::<IDXGIOutput5>() {
                Ok(new) => match new.DuplicateOutput1(&gpu.device, 0, formats) {
                    Ok(source) => source,
                    // After a reset the older way would open and give only black pictures
                    Err(e) if is_temporary(e.code()) || is_reset(e.code()) => return Err(e),
                    Err(_) => output
                        .output
                        .cast::<IDXGIOutput1>()?
                        .DuplicateOutput(&gpu.device)?,
                },
                Err(_) => output
                    .output
                    .cast::<IDXGIOutput1>()?
                    .DuplicateOutput(&gpu.device)?,
            }
        };
        let rotation = unsafe { source.GetDesc() }.Rotation;
        Ok(Self {
            source,
            rotation,
            keeper: Keeper::new(gpu)?,
        })
    }

    /// Did anything besides the mouse pointer change? The very first answer has no time either, and
    /// its picture is still empty. Showing it would be a black flash.
    fn changed(info: &DXGI_OUTDUPL_FRAME_INFO) -> bool {
        info.LastPresentTime != 0
    }

    /// Our overlay always changes as a whole. Smaller areas must come from another window.
    fn whole_screen(&self, info: &DXGI_OUTDUPL_FRAME_INFO) -> bool {
        let count = info.TotalMetadataBufferSize as usize / size_of::<RECT>() + 1;
        let mut rects = vec![RECT::default(); count];
        let bytes = (count * size_of::<RECT>()) as u32;
        let mut used = 0;
        let size = unsafe {
            let read = self
                .source
                .GetFrameDirtyRects(bytes, rects.as_mut_ptr(), &mut used);
            if read.is_err() {
                return true;
            }
            self.source.GetDesc().ModeDesc
        };
        let used = used as usize / size_of::<RECT>();
        if used > rects.len() {
            return true;
        }
        // On a turned monitor the areas are turned and the size isn't, or the other way round
        let all = size.Width as i64 * size.Height as i64;
        let area = |r: &RECT| (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
        // An old driver may give no areas at all
        used == 0 || rects[..used].iter().any(|r| area(r) >= all)
    }
}

impl Capture for Duplication {
    fn next(&mut self, wait_ms: u32, ours: bool) -> Result<Next> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource = None;
        match unsafe {
            self.source
                .AcquireNextFrame(wait_ms, &mut info, &mut resource)
        } {
            Ok(()) => {}
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(Next::Nothing),
            Err(e) if is_temporary(e.code()) => return Ok(Next::Lost),
            Err(e) => return Err(e),
        }
        let protected = info.ProtectedContentMaskedOut.as_bool();
        let result = match &resource {
            Some(resource) if Self::changed(&info) => {
                let compare = ours && self.whole_screen(&info);
                resource
                    .cast()
                    .and_then(|picture| self.keeper.keep(&picture, compare))
                    .map(|new| match new {
                        true => Next::Picture {
                            time: info.LastPresentTime,
                            missed: info.AccumulatedFrames.saturating_sub(1),
                            protected,
                        },
                        false => Next::Nothing,
                    })
            }
            _ => Ok(Next::Nothing),
        };
        drop(resource);
        let released = unsafe { self.source.ReleaseFrame() };
        if released.is_err_and(|e| is_temporary(e.code())) {
            return Ok(Next::Lost);
        }
        result
    }

    fn texture(&self) -> Option<&ID3D11Texture2D> {
        self.keeper.texture()
    }

    fn rotation(&self) -> DXGI_MODE_ROTATION {
        self.rotation
    }

    fn method(&self) -> Method {
        Method::Duplication
    }
}
