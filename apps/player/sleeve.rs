//! Procedural print. The current cover and (during a transition) its predecessor
//! are the only full-size images. The queue uses small vector motifs.
use super::*;
pub const PALETTES: [[u32; 5]; 4] = [
    [0xd64831, 0xffaa59, 0xffedba, 0x873d40, 0x262033],
    [0x3c4074, 0xc1a0d3, 0xffddd0, 0x53528d, 0x191d40],
    [0x216872, 0x81d5bf, 0xffefd0, 0x237072, 0x102b3a],
    [0xa13756, 0xf09285, 0xffebc8, 0x7d354e, 0x251d3e],
];
pub fn render(id: usize) -> Image {
    const N: usize = 248;
    let mut pixels = vec![0; N * N * 4];
    let [sky, haze, sun, mid, near] = PALETTES[id % 4];
    let mut seed = id as u32 + 77;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as f32 / 65536. - 0.5
    };
    let phase = (id % 29) as f32 * 2.35;
    let shades: [u32; 5] = std::array::from_fn(|i| motion::color(mid, near, i as f32 / 4.));
    let ridges: [[f32; 5]; N] = std::array::from_fn(|x| {
        let u = x as f32 / N as f32;
        let ridge = |k: f32| {
            0.46 + 0.042 * k
                + 0.095 * (u * 5.4 + k * 2.9 + phase).cos()
                + 0.019 * (u * 17. + k * 1.5).sin()
                + 0.006 * (u * 68. + k).sin()
                + 0.003 * (u * 127. + phase).sin()
        };
        std::array::from_fn(|i| ridge(i as f32))
    });
    for y in 0..N {
        let v = y as f32 / N as f32;
        let streak = noise() * 0.03;
        for (x, peaks) in ridges.iter().enumerate() {
            let u = x as f32 / N as f32;
            let dx = u - 0.61 - 0.12 * phase.sin();
            let mut c = motion::color(sky, haze, (v * 1.65).min(1.));
            if dx * dx + (v - 0.39).powi(2) < 0.194_f32.powi(2) {
                c = sun
            }
            for (i, height) in peaks.iter().enumerate() {
                if v > *height {
                    c = shades[i]
                }
            }
            if v > 0.68 {
                let z = (v - 0.68) / 0.32;
                c = motion::color(haze, mid, (z + noise() * 0.08).clamp(0., 1.));
                if dx.abs() < 0.05 + z * 0.11 + streak * 5. && noise() > -0.34 {
                    c = sun
                }
                if u < 0.37 - z * 0.44 + streak || (1. - u) < 0.12 + z * 0.12 - streak {
                    c = near
                }
                if v > 0.94 - 0.045 * (u * 7.).sin() - 0.04 * u {
                    c = near
                }
            }
            let grain = (noise() * 23.) as i32;
            let i = (y * N + x) * 4;
            for j in 0..3 {
                pixels[i + j] = (((c >> (8 * j)) & 255) as i32 + grain).clamp(0, 255) as u8
            }
            pixels[i + 3] = 255
        }
    }
    Image::bgra(N as u32, N as u32, (N * 4) as u32, pixels.into()).unwrap()
}

/// Keep the visible composite if another track is selected mid-transition.
pub fn snapshot(old: &Image, current: &Image, t: f32) -> Image {
    let w = current.width();
    let stride = current.stride() as usize;
    let split = (t * w as f32).round() as usize * 4;
    let mut pixels = Vec::with_capacity(current.byte_len());
    for (a, b) in old
        .pixels()
        .chunks_exact(stride)
        .zip(current.pixels().chunks_exact(stride))
    {
        pixels.extend_from_slice(&a[split..]);
        pixels.extend_from_slice(&b[..split]);
    }
    Image::bgra(w, current.height(), current.stride(), pixels.into()).unwrap()
}
