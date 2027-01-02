//! Keeps a copy of the last picture, and finds out whether a new one is really new. Windows reports
//! our own overlay as a change too. Without this the filter would draw a still screen again and
//! again, as fast as the monitor can go.

use crate::filter::gpu::{made, Gpu, SHOWN};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Graphics::Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;

/// Longer than this isn't worth waiting for. Then the picture simply counts as new.
const MOST: Duration = Duration::from_millis(4);

struct Copy {
    texture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    width: u32,
    height: u32,
}

pub struct Keeper {
    gpu: Gpu,
    triangle: ID3D11VertexShader,
    differs: ID3D11PixelShader,
    any: ID3D11Predicate,
    copies: Option<[Copy; 2]>,
    /// Which copy holds the last picture
    last: Option<usize>,
    patience: Duration,
}

impl Keeper {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let (mut triangle, mut differs, mut any) = (None, None, None);
        let desc = D3D11_QUERY_DESC {
            Query: D3D11_QUERY_OCCLUSION_PREDICATE,
            MiscFlags: 0,
        };
        unsafe {
            let code = include_bytes!(concat!(env!("OUT_DIR"), "/vs_main.cso"));
            gpu.device
                .CreateVertexShader(code, None, Some(&mut triangle))?;
            let code = include_bytes!(concat!(env!("OUT_DIR"), "/ps_differs.cso"));
            gpu.device
                .CreatePixelShader(code, None, Some(&mut differs))?;
            gpu.device.CreatePredicate(&desc, Some(&mut any))?;
        }
        Ok(Self {
            gpu: gpu.clone(),
            triangle: made(triangle)?,
            differs: made(differs)?,
            any: made(any)?,
            copies: None,
            last: None,
            patience: MOST,
        })
    }

    pub fn texture(&self) -> Option<&ID3D11Texture2D> {
        Some(&self.copies.as_ref()?[self.last?].texture)
    }

    /// Copies the picture. With `compare`, false means that it is the same as the last one.
    pub fn keep(&mut self, picture: &ID3D11Texture2D, compare: bool) -> Result<bool> {
        if self.copies.is_none() {
            self.copies = Some([self.copy_for(picture)?, self.copy_for(picture)?]);
        }
        let Some(copies) = &self.copies else {
            return Ok(true);
        };
        let spare = self.last.map_or(0, |last| 1 - last);
        unsafe {
            self.gpu
                .context
                .CopyResource(&copies[spare].texture, picture)
        };
        if compare && self.last.is_some() && !self.differ(copies) {
            return Ok(false);
        }
        self.last = Some(spare);
        Ok(true)
    }

    fn copy_for(&self, picture: &ID3D11Texture2D) -> Result<Copy> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { picture.GetDesc(&mut desc) };
        let texture = self
            .gpu
            .texture(desc.Width, desc.Height, desc.Format, SHOWN)?;
        Ok(Copy {
            view: self.gpu.view(&texture)?,
            texture,
            width: desc.Width,
            height: desc.Height,
        })
    }

    fn differ(&self, [one, two]: &[Copy; 2]) -> bool {
        let area = D3D11_VIEWPORT {
            Width: one.width as f32,
            Height: one.height as f32,
            MaxDepth: 1.0,
            ..Default::default()
        };
        // "Not ready yet" is also a success, so the value itself has to tell
        const UNKNOWN: i32 = -1;
        let mut answer = UNKNOWN;
        unsafe {
            let c = &self.gpu.context;
            c.OMSetRenderTargets(None, None);
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.triangle, None);
            c.PSSetShader(&self.differs, None);
            c.RSSetViewports(Some(&[area]));
            c.PSSetShaderResources(0, Some(&[Some(one.view.clone())]));
            c.PSSetShaderResources(3, Some(&[Some(two.view.clone())]));
            c.Begin(&self.any);
            c.Draw(3, 0);
            c.End(&self.any);
            c.PSSetShaderResources(0, Some(&[None, None, None, None]));
            let start = Instant::now();
            while answer == UNKNOWN && start.elapsed() < self.patience {
                let to = (&raw mut answer).cast();
                if c.GetData(&self.any, Some(to), 4, 0).is_err() {
                    break;
                }
                // Asking without a pause would keep a whole core of the processor busy
                std::thread::sleep(Duration::from_micros(300));
            }
        }
        answer != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

    #[test]
    fn one_changed_pixel_is_enough() {
        let gpu = Gpu::software().unwrap();
        let mut keeper = Keeper::new(&gpu).unwrap();
        // This is about the answer. A busy PC without a graphics card needs longer for it.
        keeper.patience = Duration::from_secs(5);
        let (width, height) = (64u32, 36u32);
        let mut pixels = vec![90u8; (width * height * 4) as usize];
        let picture = gpu
            .texture(width, height, DXGI_FORMAT_B8G8R8A8_UNORM, SHOWN)
            .unwrap();
        let show = |keeper: &mut Keeper, pixels: &[u8], compare| {
            unsafe {
                let data = pixels.as_ptr().cast();
                gpu.context
                    .UpdateSubresource(&picture, 0, None, data, width * 4, 0);
            }
            keeper.keep(&picture, compare).unwrap()
        };
        assert!(show(&mut keeper, &pixels, true));
        assert!(show(&mut keeper, &pixels, false));
        assert!(!show(&mut keeper, &pixels, true));
        pixels[1001] = 91;
        assert!(show(&mut keeper, &pixels, true));
        assert!(!show(&mut keeper, &pixels, true));
    }
}
