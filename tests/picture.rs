//! Draws with the real shaders on the software device of Windows, so no graphics card is needed.

use screenlut::color::lut::{half, Lut3d};
use screenlut::color::tweak::Effects;
use screenlut::filter::gpu::{Gpu, DRAWN, SHOWN};
use screenlut::filter::renderer::{read_back, Renderer, Scene};
use screenlut::presets::{Library, Look, Ready};
use windows::Win32::Graphics::Dxgi::Common::*;

const W: u32 = 64;
const H: u32 = 36;

fn scene(anchor: f32) -> Scene {
    Scene {
        width: W,
        height: H,
        rotation: DXGI_MODE_ROTATION_IDENTITY,
        split: false,
        anchor,
        peak: 1000.0,
    }
}

fn plain(strength: f32) -> Ready {
    Ready {
        lut: Lut3d::identity(),
        effects: Effects::default(),
        strength,
    }
}

/// Fills a texture, draws it once and gives the result back as raw bytes.
fn draw(bytes: &[u8], format: DXGI_FORMAT, each: usize, look: &Ready, scene: &Scene) -> Vec<u8> {
    draw_in(false, bytes, format, each, look, scene)
}

fn draw_in(
    light: bool,
    bytes: &[u8],
    format: DXGI_FORMAT,
    each: usize,
    look: &Ready,
    scene: &Scene,
) -> Vec<u8> {
    let gpu = Gpu::software().expect("the software device of Windows");
    let mut renderer = Renderer::new(gpu).unwrap();
    renderer.set_look(look).unwrap();
    renderer.light = light;
    let gpu = renderer.gpu();
    let source = gpu.texture(W, H, format, SHOWN | DRAWN).unwrap();
    let target = gpu.texture(W, H, format, SHOWN | DRAWN).unwrap();
    let view = gpu.target(&target).unwrap();
    unsafe {
        let row = W * each as u32;
        gpu.context
            .UpdateSubresource(&source, 0, None, bytes.as_ptr().cast(), row, 0);
    }
    renderer.draw(&source, &view, scene, 1).unwrap();
    read_back(renderer.gpu(), &target, each).unwrap()
}

/// Many different colours, blue first as Windows keeps them.
fn colours() -> Vec<u8> {
    (0..W * H)
        .flat_map(|i| [(i * 7) as u8, (i * 13 / 3) as u8, (i * 29) as u8, 255])
        .collect()
}

fn from_half(b: &[u8]) -> f32 {
    let h = u16::from_le_bytes([b[0], b[1]]) as i32;
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (e, m) = (h >> 10 & 31, (h & 0x3FF) as f32 / 1024.0);
    if e == 0 {
        sign * m * 2f32.powi(-14)
    } else {
        sign * (1.0 + m) * 2f32.powi(e - 15)
    }
}

#[test]
fn a_neutral_filter_changes_no_pixel() {
    let input = colours();
    let out = draw(
        &input,
        DXGI_FORMAT_B8G8R8A8_UNORM,
        4,
        &plain(1.0),
        &scene(0.0),
    );
    let worst = input.iter().zip(&out).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(worst <= Some(1), "{worst:?}");
}

#[test]
fn the_shader_and_the_preview_agree() {
    let library = Library::load();
    let input = colours();
    for id in ["teal-and-amber", "black-and-white", "warm-evening"] {
        let look = Look {
            filter: id.into(),
            strength: 80,
            ..Default::default()
        };
        let mut ready = library.prepare(&look).unwrap();
        ready.effects = Effects::default();
        let out = draw(&input, DXGI_FORMAT_B8G8R8A8_UNORM, 4, &ready, &scene(0.0));
        for (a, b) in input.chunks(4).zip(out.chunks(4)) {
            let c = [a[2], a[1], a[0]].map(|v| v as f32 / 255.0);
            let t = ready.lut.resampled().sample(c);
            for i in 0..3 {
                let want = (c[i] + (t[i] - c[i]) * ready.strength) * 255.0;
                let got = b[2 - i] as f32;
                assert!((want - got).abs() <= 1.6, "{id}: {c:?} {want} {got}");
            }
        }
    }
}

#[test]
fn comparing_leaves_the_left_half_alone() {
    let input = colours();
    let mut ready = plain(1.0);
    ready.lut = Lut3d::from_fn(33, |_| [0.0; 3]);
    let scene = Scene {
        split: true,
        ..scene(0.0)
    };
    let out = draw(&input, DXGI_FORMAT_B8G8R8A8_UNORM, 4, &ready, &scene);
    let row = W as usize * 4;
    for y in 0..H as usize {
        let (a, b) = (&input[y * row..][..row], &out[y * row..][..row]);
        assert_eq!(a[..row / 2], b[..row / 2]);
        assert!(b[row / 2..].chunks(4).all(|p| p[..3] == [0, 0, 0]));
    }
}

#[test]
fn hdr_highlights_survive_a_neutral_filter() {
    // Greys from black to 1000 nits, one saturated bright red, and one colour outside of sRGB
    let nits = |i: u32| (i as f32 / (W * H - 1) as f32).powi(3) * 12.5;
    let mut want: Vec<[f32; 3]> = (0..W * H).map(|i| [nits(i); 3]).collect();
    want[10] = [8.0, 0.1, 0.1];
    want[11] = [1.2, -0.08, 0.4];
    let input: Vec<u8> = want
        .iter()
        .flat_map(|c| {
            [
                half(c[0]).to_le_bytes(),
                half(c[1]).to_le_bytes(),
                half(c[2]).to_le_bytes(),
                half(1.0).to_le_bytes(),
            ]
        })
        .flatten()
        .collect();
    let format = DXGI_FORMAT_R16G16B16A16_FLOAT;
    let out = draw(&input, format, 8, &plain(1.0), &scene(203.0));
    for (i, (w, got)) in want.iter().zip(out.chunks(8)).enumerate() {
        for k in 0..3 {
            let g = from_half(&got[k * 2..]);
            let allowed = 0.004 + w[0].abs().max(w[1]) * 0.03;
            assert!(
                (g - w[k]).abs() <= allowed,
                "pixel {i}: wanted {w:?}, got {g} in {k}"
            );
        }
    }
}

#[test]
fn hdr_and_sdr_give_the_same_look() {
    // A grey of 50% has to look the same in SDR and, at the chosen white, in HDR
    let library = Library::load();
    let ready = Ready {
        effects: Effects::default(),
        ..library.prepare(&Look::default()).unwrap()
    };
    let v = 0.5f32;
    let linear = ((v + 0.055) / 1.055).powf(2.4) * 203.0 / 80.0;
    let input: Vec<u8> = (0..W * H)
        .flat_map(|_| {
            [
                half(linear).to_le_bytes(),
                half(linear).to_le_bytes(),
                half(linear).to_le_bytes(),
                half(1.0).to_le_bytes(),
            ]
        })
        .flatten()
        .collect();
    let format = DXGI_FORMAT_R16G16B16A16_FLOAT;
    let mut full = ready;
    full.strength = 1.0;
    let out = draw(&input, format, 8, &full, &scene(203.0));
    let want = full.lut.sample([v; 3]);
    for (k, want) in want.iter().enumerate() {
        let got = (from_half(&out[k * 2..]) * 80.0 / 203.0).max(0.0);
        let got = 1.055 * got.powf(1.0 / 2.4) - 0.055;
        assert!((got - want).abs() < 0.01, "{got} {want}");
    }
}

#[test]
fn clarity_grain_and_dark_corners_stay_gentle() {
    let input = vec![128u8; (W * H * 4) as usize];
    let mut ready = plain(1.0);
    ready.effects.clarity = 1.0;
    ready.effects.vignette = 1.0;
    let out = draw(&input, DXGI_FORMAT_B8G8R8A8_UNORM, 4, &ready, &scene(0.0));
    let at = |x: u32, y: u32| out[((y * W + x) * 4) as usize];
    assert!(at(W / 2, H / 2).abs_diff(128) <= 2);
    assert!((40..110).contains(&at(0, 0)), "{}", at(0, 0));
}

#[test]
fn the_light_quality_shows_the_same_colours() {
    let library = Library::load();
    let look = Look {
        filter: "teal-and-amber".into(),
        strength: 100,
        ..Default::default()
    };
    let mut ready = library.prepare(&look).unwrap();
    // The light quality leaves these two out
    (ready.effects.clarity, ready.effects.grain) = (0.0, 0.0);
    for (look, most) in [(plain(1.0), 1), (ready, 6)] {
        let input = colours();
        let both = [false, true].map(|light| {
            draw_in(
                light,
                &input,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                4,
                &look,
                &scene(0.0),
            )
        });
        let worst = both[0].iter().zip(&both[1]).map(|(a, b)| a.abs_diff(*b));
        let worst = worst.max().unwrap();
        assert!(worst <= most + 1, "{worst}");
    }
}
