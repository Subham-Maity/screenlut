//! Draws one captured picture with the filter on it.

use super::gpu::{made, Gpu, DRAWN, SHOWN};
use crate::color::lut::SIZE;
use crate::presets::Ready;
use windows::core::{Interface, Result};
use windows::Win32::Graphics::Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

macro_rules! shader {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".cso"))
    };
}

/// The same layout as `Params` in `common.hlsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Params {
    turn_x: [f32; 4],
    turn_y: [f32; 4],
    size: [f32; 2],
    strength: f32,
    clarity: f32,
    vignette: f32,
    grain: f32,
    seed: f32,
    split: f32,
    anchor: f32,
    peak: f32,
    blur_step: [f32; 2],
}

/// What stays the same from picture to picture.
#[derive(Debug, Clone, Copy)]
pub struct Scene {
    pub width: u32,
    pub height: u32,
    pub rotation: DXGI_MODE_ROTATION,
    pub split: bool,
    /// Nits that count as white. 0 means an SDR picture.
    pub anchor: f32,
    pub peak: f32,
}

struct Layer {
    view: ID3D11ShaderResourceView,
    target: ID3D11RenderTargetView,
    width: u32,
    height: u32,
}

pub struct Renderer {
    gpu: Gpu,
    triangle: ID3D11VertexShader,
    sdr: ID3D11PixelShader,
    hdr: ID3D11PixelShader,
    simple: ID3D11PixelShader,
    shrink: ID3D11PixelShader,
    blur: ID3D11PixelShader,
    probe: ID3D11PixelShader,
    params: ID3D11Buffer,
    /// The two textures that pictures arrive in, so that their views are made only once
    sources: Vec<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
    table: Option<ID3D11ShaderResourceView>,
    soft: Option<[Layer; 2]>,
    look: [f32; 4],
    /// The same colours with less work: no clarity, no grain, and a simpler way to read the table
    pub light: bool,
}

impl Renderer {
    pub fn new(gpu: Gpu) -> Result<Self> {
        let pixel = |code: &[u8]| {
            let mut shader = None;
            unsafe {
                gpu.device
                    .CreatePixelShader(code, None, Some(&mut shader))?
            };
            made(shader)
        };
        let mut triangle = None;
        unsafe {
            gpu.device
                .CreateVertexShader(shader!("vs_main"), None, Some(&mut triangle))?;
        }
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<Params>() as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        let mut params = None;
        unsafe { gpu.device.CreateBuffer(&desc, None, Some(&mut params))? };
        let sampler = |filter| {
            let desc = D3D11_SAMPLER_DESC {
                Filter: filter,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            let mut sampler = None;
            unsafe { gpu.device.CreateSamplerState(&desc, Some(&mut sampler))? };
            made(sampler)
        };
        let samplers = [
            Some(sampler(D3D11_FILTER_MIN_MAG_MIP_POINT)?),
            Some(sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR)?),
        ];
        let out = Self {
            triangle: made(triangle)?,
            sdr: pixel(shader!("ps_sdr"))?,
            hdr: pixel(shader!("ps_hdr"))?,
            simple: pixel(shader!("ps_simple"))?,
            shrink: pixel(shader!("ps_shrink"))?,
            blur: pixel(shader!("ps_blur"))?,
            probe: pixel(shader!("ps_probe"))?,
            params: made(params)?,
            sources: Vec::new(),
            table: None,
            soft: None,
            look: [0.0; 4],
            light: false,
            gpu,
        };
        unsafe {
            let c = &out.gpu.context;
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&out.triangle, None);
            c.PSSetConstantBuffers(0, Some(&[Some(out.params.clone())]));
            c.PSSetSamplers(0, Some(&samplers));
        }
        Ok(out)
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn set_look(&mut self, look: &Ready) -> Result<()> {
        let table = look.lut.resampled().half_floats();
        let side = SIZE as u32;
        let desc = D3D11_TEXTURE3D_DESC {
            Width: side,
            Height: side,
            Depth: side,
            MipLevels: 1,
            Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: SHOWN,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let data = D3D11_SUBRESOURCE_DATA {
            pSysMem: table.as_ptr().cast(),
            SysMemPitch: side * 8,
            SysMemSlicePitch: side * side * 8,
        };
        let mut texture = None;
        unsafe {
            self.gpu
                .device
                .CreateTexture3D(&desc, Some(&data), Some(&mut texture))?
        };
        self.table = Some(self.gpu.view(&made(texture)?)?);
        let e = look.effects;
        self.look = [look.strength, e.clarity, e.vignette, e.grain];
        Ok(())
    }

    fn uses_clarity(&self) -> bool {
        self.look[1] != 0.0 && !self.light
    }

    /// Draws `picture` into `target`. `number` makes the grain different in every picture.
    pub fn draw(
        &mut self,
        picture: &ID3D11Texture2D,
        target: &ID3D11RenderTargetView,
        scene: &Scene,
        number: u64,
    ) -> Result<()> {
        let [strength, mut clarity, vignette, mut grain] = self.look;
        if self.light {
            (clarity, grain) = (0.0, 0.0);
        }
        let mut params = Params {
            strength,
            clarity,
            vignette,
            grain,
            seed: (number % 97) as f32 * 0.0137,
            split: if scene.split { 0.5 } else { 0.0 },
            ..params_for(scene)
        };
        let picture = self.view_of(picture)?;
        let context = self.gpu.context.clone();
        if self.uses_clarity() {
            self.make_soft(&picture, scene, params)?;
        }
        params.size = [scene.width as f32, scene.height as f32];
        self.set(&params);
        let soft = self.soft.as_ref().map(|s| s[0].view.clone());
        unsafe {
            context.PSSetShaderResources(0, Some(&[Some(picture), self.table.clone(), soft]));
        }
        let shader = if scene.anchor > 0.0 {
            &self.hdr
        } else if self.light {
            &self.simple
        } else {
            &self.sdr
        };
        self.cover(shader, target, scene.width, scene.height);
        unsafe {
            context.PSSetShaderResources(0, Some(&[None, None, None]));
            context.OMSetRenderTargets(None, None);
        }
        Ok(())
    }

    /// Draws a tiny picture that is 1 where something can be seen and 0 where it is black.
    pub fn draw_probe(
        &mut self,
        picture: &ID3D11Texture2D,
        target: &ID3D11RenderTargetView,
        scene: &Scene,
        size: (u32, u32),
    ) -> Result<()> {
        let view = self.view_of(picture)?;
        self.set(&params_for(scene));
        unsafe {
            self.gpu
                .context
                .PSSetShaderResources(0, Some(&[Some(view)]))
        };
        self.cover(&self.probe, target, size.0, size.1);
        unsafe {
            self.gpu.context.PSSetShaderResources(0, Some(&[None]));
            self.gpu.context.OMSetRenderTargets(None, None);
        }
        Ok(())
    }

    fn view_of(&mut self, picture: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
        if let Some((_, view)) = self.sources.iter().find(|(t, _)| t == picture) {
            return Ok(view.clone());
        }
        let view = self.gpu.view(picture)?;
        self.sources.truncate(1);
        self.sources.insert(0, (picture.clone(), view.clone()));
        Ok(view)
    }

    /// The brightness at a quarter of the size, blurred in both directions.
    fn make_soft(
        &mut self,
        picture: &ID3D11ShaderResourceView,
        scene: &Scene,
        base: Params,
    ) -> Result<()> {
        let (width, height) = (scene.width.div_ceil(4), scene.height.div_ceil(4));
        if self
            .soft
            .as_ref()
            .is_none_or(|s| (s[0].width, s[0].height) != (width, height))
        {
            let layer = || -> Result<Layer> {
                let texture =
                    self.gpu
                        .texture(width, height, DXGI_FORMAT_R16_FLOAT, SHOWN | DRAWN)?;
                Ok(Layer {
                    view: self.gpu.view(&texture)?,
                    target: self.gpu.target(&texture)?,
                    width,
                    height,
                })
            };
            self.soft = Some([layer()?, layer()?]);
        }
        let Some([one, two]) = &self.soft else {
            return Ok(());
        };
        let context = &self.gpu.context;
        let size = [scene.width as f32, scene.height as f32];
        let pass =
            |from: [Option<ID3D11ShaderResourceView>; 3], to: &Layer, shader, step: [f32; 2]| {
                self.set(&Params {
                    size,
                    blur_step: step,
                    ..base
                });
                unsafe {
                    // A texture can't be read and drawn at the same time
                    context.PSSetShaderResources(0, Some(&[None, None, None]));
                    context.OMSetRenderTargets(Some(&[Some(to.target.clone())]), None);
                    context.PSSetShaderResources(0, Some(&from));
                }
                self.cover(shader, &to.target, to.width, to.height);
            };
        pass(
            [Some(picture.clone()), None, None],
            one,
            &self.shrink,
            [0.0; 2],
        );
        pass(
            [None, None, Some(one.view.clone())],
            two,
            &self.blur,
            [1.0 / width as f32, 0.0],
        );
        pass(
            [None, None, Some(two.view.clone())],
            one,
            &self.blur,
            [0.0, 1.0 / height as f32],
        );
        unsafe { context.OMSetRenderTargets(None, None) };
        Ok(())
    }

    fn set(&self, params: &Params) {
        unsafe {
            self.gpu.context.UpdateSubresource(
                &self.params,
                0,
                None,
                (&raw const *params).cast(),
                0,
                0,
            );
        }
    }

    fn cover(
        &self,
        shader: &ID3D11PixelShader,
        target: &ID3D11RenderTargetView,
        width: u32,
        height: u32,
    ) {
        let area = D3D11_VIEWPORT {
            Width: width as f32,
            Height: height as f32,
            MaxDepth: 1.0,
            ..Default::default()
        };
        unsafe {
            let c = &self.gpu.context;
            c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            c.RSSetViewports(Some(&[area]));
            c.PSSetShader(shader, None);
            c.Draw(3, 0);
        }
    }
}

fn params_for(scene: &Scene) -> Params {
    // A turned display is captured unturned, so every pixel has to be looked up around the corner
    let (turn_x, turn_y) = match scene.rotation {
        DXGI_MODE_ROTATION_ROTATE90 => ([0.0, 1.0, 0.0, 0.0], [-1.0, 0.0, 1.0, 0.0]),
        DXGI_MODE_ROTATION_ROTATE180 => ([-1.0, 0.0, 1.0, 0.0], [0.0, -1.0, 1.0, 0.0]),
        DXGI_MODE_ROTATION_ROTATE270 => ([0.0, -1.0, 1.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
        _ => ([1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]),
    };
    Params {
        turn_x,
        turn_y,
        size: [scene.width as f32, scene.height as f32],
        anchor: scene.anchor,
        peak: scene.peak,
        ..Default::default()
    }
}

/// Is this a picture in linear light with values above 1, as HDR gives it?
pub fn is_hdr(picture: &ID3D11Texture2D) -> bool {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { picture.GetDesc(&mut desc) };
    desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT
}

/// Copies a texture back to the processor, row by row without gaps. Only for small or rare use.
pub fn read_back(gpu: &Gpu, texture: &ID3D11Texture2D, bytes_per_pixel: usize) -> Result<Vec<u8>> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut desc) };
    let copy = gpu.readable(desc.Width, desc.Height, desc.Format)?;
    unsafe { gpu.context.CopyResource(&copy, texture) };
    read_rows(
        gpu,
        &copy,
        desc.Width as usize * bytes_per_pixel,
        desc.Height as usize,
        0,
    )
}

/// `flags` can say not to wait. Then an error means "not ready yet".
pub fn read_rows(
    gpu: &Gpu,
    copy: &ID3D11Texture2D,
    row: usize,
    rows: usize,
    flags: u32,
) -> Result<Vec<u8>> {
    let resource: ID3D11Resource = copy.cast()?;
    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
    let mut out = Vec::with_capacity(row * rows);
    unsafe {
        gpu.context
            .Map(&resource, 0, D3D11_MAP_READ, flags, Some(&mut map))?;
        for y in 0..rows {
            let start = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
            out.extend_from_slice(std::slice::from_raw_parts(start, row));
        }
        gpu.context.Unmap(&resource, 0);
    }
    Ok(out)
}
