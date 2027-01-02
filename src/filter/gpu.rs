//! Displays, the graphics card behind each of them, and small Direct3D helpers.

use windows::core::{Interface, Result, HRESULT};
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::HMONITOR;

#[derive(Clone)]
pub struct Output {
    pub adapter: IDXGIAdapter1,
    pub output: IDXGIOutput,
    /// `\\.\DISPLAY1`
    pub name: String,
}

/// What a display looks like right now. It can change while the filter runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub area: RECT,
    pub monitor: HMONITOR,
    pub hdr: bool,
    pub peak_nits: f32,
}

impl Output {
    pub fn shape(&self) -> Result<Shape> {
        unsafe {
            let plain = self.output.GetDesc()?;
            let mut shape = Shape {
                area: plain.DesktopCoordinates,
                monitor: plain.Monitor,
                hdr: false,
                peak_nits: 0.0,
            };
            if let Ok(desc) = self
                .output
                .cast::<IDXGIOutput6>()
                .and_then(|o| o.GetDesc1())
            {
                shape.hdr = desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
                shape.peak_nits = desc.MaxLuminance;
            }
            Ok(shape)
        }
    }
}

pub fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// Windows marks a factory as old as soon as a display changes, also for HDR. Asking costs nothing.
pub fn factory() -> Result<IDXGIFactory1> {
    unsafe { CreateDXGIFactory1() }
}

/// The newest description of one display. An old one doesn't follow changes.
pub fn output(name: &str) -> Result<Option<Output>> {
    Ok(outputs()?.into_iter().find(|o| o.name == name))
}

/// Every display that shows the desktop, with the card that owns it. The factory has to be a new
/// one each time: an old one doesn't see changes.
pub fn outputs() -> Result<Vec<Output>> {
    let mut found = Vec::new();
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        for a in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(a) else {
                break;
            };
            for o in 0.. {
                let Ok(output) = adapter.EnumOutputs(o) else {
                    break;
                };
                let desc = output.GetDesc()?;
                if desc.AttachedToDesktop.as_bool() {
                    found.push(Output {
                        adapter: adapter.clone(),
                        output,
                        name: text(&desc.DeviceName),
                    });
                }
            }
        }
    }
    Ok(found)
}

/// Names of the graphics cards, for the page about this PC.
pub fn cards() -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return found;
        };
        for a in 0.. {
            let Ok(desc) = factory.EnumAdapters1(a).and_then(|a| a.GetDesc1()) else {
                break;
            };
            let name = text(&desc.Description).trim().to_string();
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 && !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}

#[derive(Clone)]
pub struct Gpu {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
}

impl Gpu {
    /// On the card that owns the display. Capturing fails on any other one.
    pub fn on(adapter: &IDXGIAdapter1) -> Result<Self> {
        Self::create(Some(adapter))
    }

    /// Microsoft's software renderer, for tests on PCs without a graphics card.
    pub fn software() -> Result<Self> {
        Self::create(None)
    }

    fn create(adapter: Option<&IDXGIAdapter1>) -> Result<Self> {
        let (mut device, mut context) = (None, None);
        let kind = if adapter.is_some() {
            D3D_DRIVER_TYPE_UNKNOWN
        } else {
            D3D_DRIVER_TYPE_WARP
        };
        unsafe {
            D3D11CreateDevice(
                adapter
                    .map(|a| a.cast::<IDXGIAdapter>())
                    .transpose()?
                    .as_ref(),
                kind,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let gpu = Self {
            device: made(device)?,
            context: made(context)?,
        };
        // Pictures are finished in the order they are drawn, one at a time
        let dxgi: IDXGIDevice1 = gpu.device.cast()?;
        unsafe {
            let _ = dxgi.SetMaximumFrameLatency(1);
        }
        Ok(gpu)
    }

    /// True when the graphics is part of the processor: less power, and both get warm together.
    pub fn shares_memory(&self) -> bool {
        let mut facts = D3D11_FEATURE_DATA_D3D11_OPTIONS2::default();
        let asked = unsafe {
            self.device.CheckFeatureSupport(
                D3D11_FEATURE_D3D11_OPTIONS2,
                (&raw mut facts).cast(),
                size_of_val(&facts) as u32,
            )
        };
        asked.is_ok() && facts.UnifiedMemoryArchitecture.as_bool()
    }

    pub fn texture(
        &self,
        width: u32,
        height: u32,
        format: DXGI_FORMAT,
        bind: u32,
    ) -> Result<ID3D11Texture2D> {
        self.any_texture(width, height, format, bind, D3D11_USAGE_DEFAULT, 0)
    }

    /// A texture the processor can read.
    pub fn readable(
        &self,
        width: u32,
        height: u32,
        format: DXGI_FORMAT,
    ) -> Result<ID3D11Texture2D> {
        self.any_texture(
            width,
            height,
            format,
            0,
            D3D11_USAGE_STAGING,
            D3D11_CPU_ACCESS_READ.0 as u32,
        )
    }

    fn any_texture(
        &self,
        width: u32,
        height: u32,
        format: DXGI_FORMAT,
        bind: u32,
        usage: D3D11_USAGE,
        access: u32,
    ) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: access,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe {
            self.device
                .CreateTexture2D(&desc, None, Some(&mut texture))?
        };
        made(texture)
    }

    pub fn view(&self, texture: &impl Interface) -> Result<ID3D11ShaderResourceView> {
        let mut view = None;
        let resource: ID3D11Resource = texture.cast()?;
        unsafe {
            self.device
                .CreateShaderResourceView(&resource, None, Some(&mut view))?
        };
        made(view)
    }

    pub fn target(&self, texture: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
        let mut view = None;
        unsafe {
            self.device
                .CreateRenderTargetView(texture, None, Some(&mut view))?
        };
        made(view)
    }
}

pub const SHOWN: u32 = D3D11_BIND_SHADER_RESOURCE.0 as u32;
pub const DRAWN: u32 = D3D11_BIND_RENDER_TARGET.0 as u32;

/// Direct3D fills an `Option`, which is only empty when the call failed.
pub fn made<T>(value: Option<T>) -> Result<T> {
    value.ok_or_else(|| windows::Win32::Foundation::E_FAIL.into())
}

/// The driver was reset or the card is gone: nothing made with this device works any more.
pub fn is_reset(code: HRESULT) -> bool {
    [
        DXGI_ERROR_DEVICE_REMOVED,
        DXGI_ERROR_DEVICE_RESET,
        DXGI_ERROR_DEVICE_HUNG,
        DXGI_ERROR_DRIVER_INTERNAL_ERROR,
    ]
    .contains(&code)
}
