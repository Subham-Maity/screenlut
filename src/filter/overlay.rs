//! The window that shows the filtered picture. Clicks go through it and captures don't see it.

use super::above::Above;
use super::gpu::{made, Gpu};
use std::sync::Once;
use windows::core::{w, Error, Interface, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("ScreenLUT.Overlay");

pub struct Overlay {
    window: HWND,
    swap: IDXGISwapChain1,
    target: ID3D11RenderTargetView,
    /// Windows signals this when it wants the next picture
    ready: HANDLE,
    waiting: bool,
    visible: bool,
    above: Above,
    // Kept alive for as long as the window exists
    _composition: (
        IDCompositionDevice,
        IDCompositionTarget,
        IDCompositionVisual,
    ),
}

unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        // Nothing here can be clicked
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(window, message, w, l),
    }
}

impl Overlay {
    pub fn new(gpu: &Gpu, area: RECT, hdr: bool) -> Result<Self> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            static REGISTER: Once = Once::new();
            REGISTER.call_once(|| {
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(answer),
                    hInstance: instance,
                    lpszClassName: CLASS,
                    ..Default::default()
                });
            });
            let window = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TRANSPARENT
                    | WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOREDIRECTIONBITMAP,
                CLASS,
                w!("ScreenLUT filter"),
                WS_POPUP,
                area.left,
                area.top,
                width,
                height,
                None,
                None,
                Some(instance),
                None,
            )?;
            Self::dress(gpu, window, width as u32, height as u32, hdr).inspect_err(|_| {
                let _ = DestroyWindow(window);
            })
        }
    }

    unsafe fn dress(gpu: &Gpu, window: HWND, width: u32, height: u32, hdr: bool) -> Result<Self> {
        SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)?;
        // Without this the filter would capture itself, so a failure here ends everything
        SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE)?;
        // Lets a developer take a picture of the filter. It then sees itself, so only for a moment.
        if cfg!(debug_assertions) && std::env::var_os("SCREENLUT_SEE_FILTER").is_some() {
            SetWindowDisplayAffinity(window, WDA_NONE)?;
        }
        let mut affinity = 0;
        GetWindowDisplayAffinity(window, &mut affinity)?;
        let seen = cfg!(debug_assertions) && affinity == WDA_NONE.0;
        if affinity != WDA_EXCLUDEFROMCAPTURE.0 && !seen {
            return Err(Error::from(E_NOTIMPL));
        }
        // Not a full-screen program: the taskbar and notifications stay as they are
        let _ = SetPropW(window, w!("NonRudeHWND"), Some(HANDLE(1 as _)));

        let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width,
            Height: height,
            Format: if hdr {
                DXGI_FORMAT_R16G16B16A16_FLOAT
            } else {
                DXGI_FORMAT_B8G8R8A8_UNORM
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
            ..Default::default()
        };
        let swap = factory.CreateSwapChainForComposition(&gpu.device, &desc, None)?;
        let newer: IDXGISwapChain2 = swap.cast()?;
        newer.SetMaximumFrameLatency(1)?;
        let ready = newer.GetFrameLatencyWaitableObject();

        let dxgi: IDXGIDevice = gpu.device.cast()?;
        let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let root = composition.CreateTargetForHwnd(window, true)?;
        let visual = composition.CreateVisual()?;
        visual.SetContent(&swap)?;
        root.SetRoot(&visual)?;
        composition.Commit()?;

        let back: ID3D11Texture2D = swap.GetBuffer(0)?;
        let mut target = None;
        gpu.device
            .CreateRenderTargetView(&back, None, Some(&mut target))?;
        Ok(Self {
            window,
            swap,
            target: made(target)?,
            ready,
            waiting: false,
            visible: false,
            above: Above::new(),
            _composition: (composition, root, visual),
        })
    }

    pub fn target(&self) -> &ID3D11RenderTargetView {
        &self.target
    }

    pub fn swap(&self) -> &IDXGISwapChain1 {
        &self.swap
    }

    /// Waits until Windows has taken the last picture. Then the newest one is captured, not an old
    /// one from before the wait, which keeps the delay short.
    pub fn wait(&mut self, most_ms: u32) {
        if self.waiting && self.visible {
            unsafe { WaitForSingleObject(self.ready, most_ms) };
        }
        self.waiting = false;
    }

    /// Hands the drawn picture to Windows and shows the window with the first one.
    pub fn present(&mut self) -> Result<()> {
        unsafe {
            self.swap.Present(1, DXGI_PRESENT(0)).ok()?;
            self.waiting = true;
            if !self.visible {
                self.visible = true;
                self.raise(SWP_SHOWWINDOW)?;
            }
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            unsafe {
                let _ = ShowWindow(self.window, SW_HIDE);
            }
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Other windows that stay on top may have come after this one.
    pub fn stay_on_top(&self) {
        if self.visible {
            let _ = self.raise(SET_WINDOW_POS_FLAGS(0));
        }
    }

    fn raise(&self, more: SET_WINDOW_POS_FLAGS) -> Result<()> {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | more;
        unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) }
    }

    /// A window that doesn't read its messages counts as frozen. New windows are told here too.
    pub fn read_messages(&mut self) {
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        if self.above.is_covered(self.window) {
            self.stay_on_top();
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = CloseHandle(self.ready);
        }
    }
}
