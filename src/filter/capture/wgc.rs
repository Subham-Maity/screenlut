//! Windows.Graphics.Capture: the second choice, for PCs where Desktop Duplication fails.

use super::{Capture, Next};
use crate::filter::gpu::{Gpu, Shape, SHOWN};
use crate::ipc::Method;
use windows::core::{factory, IInspectable, Interface, Result};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

pub struct GraphicsCapture {
    gpu_device: ID3D11Device,
    context: ID3D11DeviceContext,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    arrived: HANDLE,
    copy: Option<ID3D11Texture2D>,
}

impl GraphicsCapture {
    pub fn open(gpu: &Gpu, shape: &Shape) -> Result<Self> {
        unsafe {
            // Fails harmlessly when this thread already did it
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let item: GraphicsCaptureItem = interop.CreateForMonitor(shape.monitor)?;
            let size = item.Size()?;
            let dxgi: IDXGIDevice = gpu.device.cast()?;
            let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;
            let format = if shape.hdr {
                DirectXPixelFormat::R16G16B16A16Float
            } else {
                DirectXPixelFormat::B8G8R8A8UIntNormalized
            };
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, format, 2, size)?;
            let arrived = CreateEventW(None, false, false, None)?;
            let handle = arrived.0 as isize;
            pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(
                move |_, _| {
                    let _ = SetEvent(HANDLE(handle as *mut _));
                    Ok(())
                },
            ))?;
            let session = pool.CreateCaptureSession(&item)?;
            // Each of these needs a newer Windows than the one before. Without them it still works.
            let _ = session.SetIsCursorCaptureEnabled(false);
            let _ = session.SetIsBorderRequired(false);
            let _ = session.SetMinUpdateInterval(TimeSpan { Duration: 10_000 });
            session.StartCapture()?;
            Ok(Self {
                gpu_device: gpu.device.clone(),
                context: gpu.context.clone(),
                pool,
                session,
                size,
                arrived,
                copy: None,
            })
        }
    }
}

impl Capture for GraphicsCapture {
    fn next(&mut self, wait_ms: u32) -> Result<Next> {
        unsafe {
            if WaitForSingleObject(self.arrived, wait_ms) != WAIT_OBJECT_0 {
                return Ok(Next::Nothing);
            }
            let mut newest = None;
            let mut count = 0;
            while let Ok(frame) = self.pool.TryGetNextFrame() {
                newest = Some(frame);
                count += 1;
            }
            let Some(frame) = newest else {
                return Ok(Next::Nothing);
            };
            if frame.ContentSize()? != self.size {
                return Ok(Next::Lost);
            }
            let surface: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
            let picture: ID3D11Texture2D = surface.GetInterface()?;
            if self.copy.is_none() {
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                picture.GetDesc(&mut desc);
                desc.BindFlags = SHOWN;
                desc.MiscFlags = 0;
                desc.CPUAccessFlags = 0;
                desc.Usage = D3D11_USAGE_DEFAULT;
                self.gpu_device.CreateTexture2D(&desc, None, Some(&mut self.copy))?;
            }
            if let Some(copy) = &self.copy {
                self.context.CopyResource(copy, &picture);
            }
            // This time is in units of 100 ns on the same clock as the performance counter
            let time = frame.SystemRelativeTime()?.Duration;
            Ok(Next::Picture {
                time: (time as i128 * crate::filter::timing::frequency() as i128 / 10_000_000) as i64,
                missed: count - 1,
                protected: false,
            })
        }
    }

    fn texture(&self) -> Option<&ID3D11Texture2D> {
        self.copy.as_ref()
    }

    fn rotation(&self) -> DXGI_MODE_ROTATION {
        DXGI_MODE_ROTATION_IDENTITY
    }

    fn method(&self) -> Method {
        Method::GraphicsCapture
    }
}

impl Drop for GraphicsCapture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
        unsafe {
            let _ = CloseHandle(self.arrived);
        }
    }
}
