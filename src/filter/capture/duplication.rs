//! Desktop Duplication: no border, follows the refresh rate, and tells about protected video.

use super::{Capture, Next};
use crate::filter::gpu::{Gpu, Output, SHOWN};
use crate::ipc::Method;
use windows::core::{Interface, Result, HRESULT};
use windows::Win32::Foundation::{E_ACCESSDENIED, RECT};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub struct Duplication {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    source: IDXGIOutputDuplication,
    rotation: DXGI_MODE_ROTATION,
    copy: Option<ID3D11Texture2D>,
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
                    Err(e) if is_temporary(e.code()) => return Err(e),
                    Err(_) => output.output.cast::<IDXGIOutput1>()?.DuplicateOutput(&gpu.device)?,
                },
                Err(_) => output.output.cast::<IDXGIOutput1>()?.DuplicateOutput(&gpu.device)?,
            }
        };
        let rotation = unsafe { source.GetDesc() }.Rotation;
        Ok(Self {
            device: gpu.device.clone(),
            context: gpu.context.clone(),
            source,
            rotation,
            copy: None,
        })
    }

    /// Our own overlay also makes Windows report a new picture. Without this check the filter
    /// would draw the same picture again and again on a still screen.
    fn really_changed(&self, info: &DXGI_OUTDUPL_FRAME_INFO) -> bool {
        if info.LastPresentTime == 0 {
            return false;
        }
        if self.copy.is_none() || info.TotalMetadataBufferSize == 0 {
            return true;
        }
        let size = info.TotalMetadataBufferSize;
        let (mut moved, mut dirty) = (0u32, 0u32);
        unsafe {
            let count = size as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>() + 1;
            let mut moves = vec![DXGI_OUTDUPL_MOVE_RECT::default(); count];
            let bytes = (count * size_of::<DXGI_OUTDUPL_MOVE_RECT>()) as u32;
            let first = self.source.GetFrameMoveRects(bytes, moves.as_mut_ptr(), &mut moved);
            let count = size as usize / size_of::<RECT>() + 1;
            let mut rects = vec![RECT::default(); count];
            let bytes = (count * size_of::<RECT>()) as u32;
            let second = self.source.GetFrameDirtyRects(bytes, rects.as_mut_ptr(), &mut dirty);
            first.is_err() || second.is_err() || moved + dirty > 0
        }
    }

    fn keep(&mut self, resource: &IDXGIResource) -> Result<()> {
        let picture: ID3D11Texture2D = resource.cast()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { picture.GetDesc(&mut desc) };
        if self.copy.is_none() {
            desc.BindFlags = SHOWN;
            desc.MiscFlags = 0;
            desc.CPUAccessFlags = 0;
            desc.Usage = D3D11_USAGE_DEFAULT;
            unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut self.copy))? };
        }
        if let Some(copy) = &self.copy {
            unsafe { self.context.CopyResource(copy, &picture) };
        }
        Ok(())
    }
}

impl Capture for Duplication {
    fn next(&mut self, wait_ms: u32) -> Result<Next> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource = None;
        match unsafe { self.source.AcquireNextFrame(wait_ms, &mut info, &mut resource) } {
            Ok(()) => {}
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(Next::Nothing),
            Err(e) if is_temporary(e.code()) => return Ok(Next::Lost),
            Err(e) => return Err(e),
        }
        let protected = info.ProtectedContentMaskedOut.as_bool();
        let result = match &resource {
            Some(resource) if self.really_changed(&info) => self.keep(resource).map(|()| Next::Picture {
                time: info.LastPresentTime,
                missed: info.AccumulatedFrames.saturating_sub(1),
                protected,
            }),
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
        self.copy.as_ref()
    }

    fn rotation(&self) -> DXGI_MODE_ROTATION {
        self.rotation
    }

    fn method(&self) -> Method {
        Method::Duplication
    }
}
