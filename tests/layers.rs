#![cfg(feature = "studio")]
use std::sync::{Arc, mpsc};
use std::time::Duration;
use witchui::{
    assets::*,
    effects::*,
    graphics::{Color, Image},
};

fn pix(color: [u8; 4]) -> Image {
    Image::bgra(1, 1, 4, color.to_vec().into()).unwrap()
}
fn layer(x: &Image) -> Layer<'_> {
    Layer::new(x)
}
fn rgba_png() -> Vec<u8> {
    use image::ImageEncoder;
    let mut result = Vec::new();
    image::codecs::png::PngEncoder::new(&mut result)
        .write_image(
            &[240, 40, 10, 128, 42, 120, 210, 0],
            2,
            1,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    result
}
#[test]
fn png_premultiplied_and_bounded() {
    let b = Budget::default();
    let data = rgba_png();
    let img = decode(&data, 8, b).unwrap();
    assert_eq!(img.pixels(), &[5, 20, 120, 128, 0, 0, 0, 0]);
    assert_eq!(img.byte_len(), 8);
    assert_eq!(decode(&data, 1, b).unwrap().width(), 1);
    assert!(matches!(
        decode(&data, 2, Budget { pixels: 1, ..b }),
        Err(Error::Limit)
    ));
    assert!(matches!(
        decode(&data, 2, Budget { encoded: 2, ..b }),
        Err(Error::Limit)
    ));
    assert!(decode(&data[..12], 400, b).is_err());
    assert!(decode(b"not a supported picture", 20, b).is_err());
}
#[test]
fn jpeg_downsample() {
    let mut data = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut data)
        .encode(&[238; 24 * 12 * 3], 24, 12, image::ExtendedColorType::Rgb8)
        .unwrap();
    let img = decode(&data, 10, Budget::default()).unwrap();
    assert_eq!((img.width(), img.height()), (10, 5));
    assert!(img.pixels().iter().skip(3).step_by(4).all(|v| *v == 255));
}
#[test]
fn svg_centered_and_no_external_files() {
    let ok=br#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16"><path d="M0 0H32V16H0Z" fill="red"/></svg>"#;
    let v = svg(ok, 8, 8, Budget::default()).unwrap();
    assert_eq!(v.pixels()[3], 0);
    assert_eq!(&v.pixels()[128..132], &[0, 0, 255, 255]);
    for invalid in [
        r#"<svg><image href="file:///sample.png"/></svg>"#,
        r#"<svg><script/></svg>"#,
        r#"<svg><filter/></svg>"#,
        r#"<!DOCTYPE svg><svg/>"#,
    ] {
        assert!(svg(invalid.as_bytes(), 20, 20, Budget::default()).is_err())
    }
    assert!(svg(ok, u32::MAX, 5000, Budget::default()).is_err());
}
#[test]
fn alpha_masks_and_group_isolation() {
    let back = pix([0, 0, 255, 255]);
    let front = pix([255, 0, 0, 255]);
    let mask = pix([128; 4]);
    let b = Budget::default();
    let merged = compose(1, 1, &[layer(&back), layer(&front)], b).unwrap();
    let group = compose_masked(1, 1, &[layer(&back), layer(&front)], Some(&mask), b).unwrap();
    assert_eq!(group.pixels(), &[128, 0, 0, 128]);
    let flat = compose(1, 1, &[layer(&merged).opacity(128)], b).unwrap();
    assert_eq!(group.pixels(), flat.pixels());
    let separate = compose(
        1,
        1,
        &[layer(&back).opacity(128), layer(&front).opacity(128)],
        b,
    )
    .unwrap();
    assert_ne!(separate.pixels(), group.pixels());
    assert_eq!(
        compose(1, 1, &[layer(&front).mask(&mask)], b)
            .unwrap()
            .pixels(),
        group.pixels()
    );
}
#[test]
fn blends_and_negative_coordinates() {
    let gray = pix([128, 128, 128, 255]);
    let b = Budget::default();
    for (mode, value) in [
        (Blend::Normal, 128),
        (Blend::Multiply, 64),
        (Blend::Screen, 192),
    ] {
        let result = compose(1, 1, &[layer(&gray), layer(&gray).blend(mode)], b).unwrap();
        assert_eq!(result.pixels(), &[value, value, value, 255]);
    }
    let stride = Image::bgra(
        2,
        1,
        12,
        vec![0, 0, 0, 255, 4, 5, 6, 255, 0, 0, 0, 0].into(),
    )
    .unwrap();
    assert_eq!(
        compose(1, 1, &[layer(&stride).at(-1, 0)], b)
            .unwrap()
            .pixels(),
        &[4, 5, 6, 255]
    );
    assert!(compose(1, 1, &[layer(&stride).mask(&gray)], b).is_err());
    assert_eq!(
        compose(1, 1, &[layer(&gray).at(i32::MIN, i32::MAX)], b)
            .unwrap()
            .pixels(),
        &[0; 4]
    );
}
#[test]
fn blur_does_not_leave_tile_seams() {
    let v: Vec<u8> = (0..239 * 135)
        .flat_map(|x| [0, (x % 127) as u8, (x % 251) as u8, 255])
        .collect();
    let img = Image::bgra(239, 135, 239 * 4, v.into()).unwrap();
    let b = Budget::default();
    assert_eq!(blur(&img, 0, b).unwrap().id(), img.id());
    for radius in [1, 5, 9] {
        let a = blur(&img, radius, b).unwrap();
        let tight = blur(
            &img,
            radius,
            Budget {
                scratch: 8 * 72 * 72,
                ..b
            },
        )
        .unwrap();
        assert_eq!(tight.pixels(), a.pixels());
        assert_ne!(tight.pixels(), img.pixels());
    }
    assert!(blur(&img, 3, Budget { scratch: 64, ..b }).is_err());
    assert!(blur(&img, 65, b).is_err());
}
#[test]
fn soft_shadow_has_falloff_and_padding() {
    let im = Image::bgra(7, 7, 28, vec![255; 7 * 7 * 4].into()).unwrap();
    let s = shadow(&im, 2, Color::rgba(0xff0000, 160), Budget::default()).unwrap();
    assert_eq!((s.width(), s.height()), (19, 19));
    assert!(s.pixels()[(9 * 19 + 9) * 4 + 3] > s.pixels()[3]);
    for px in s.pixels().as_chunks::<4>().0 {
        assert_eq!(px[2], px[3]);
        assert!(px[3] <= 160);
    }
}
#[test]
fn byte_budget_evicts_lru_and_releases_storage() {
    let mut c = ImageCache::new(2, 8);
    let data: Arc<[u8]> = vec![255; 4].into();
    for _ in 0..100 {
        let img = Image::bgra(1, 1, 4, data.clone()).unwrap();
        c.insert(1, img);
        c.insert(2, pix([1; 4]));
        c.get(&1);
        c.insert(3, pix([2; 4]));
        assert!(c.get(&2).is_none());
        assert_eq!(c.bytes(), 8);
        assert!(!c.insert(4, Image::bgra(3, 1, 12, vec![0; 12].into()).unwrap()));
        c.clear();
        assert_eq!(Arc::strong_count(&data), 1);
    }
}
#[test]
fn latest_load_wins_and_cancellation_is_quiet() {
    let (started, got) = mpsc::channel();
    let (proceed, waiting) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    let old = tx.clone();
    let mut loader = Loader::default();
    loader
        .submit(
            move || {
                started.send(()).unwrap();
                waiting.recv().unwrap();
                Ok(pix([1; 4]))
            },
            move || old.send(1).unwrap(),
        )
        .unwrap();
    got.recv_timeout(Duration::from_secs(5)).unwrap();
    loader.cancel();
    loader
        .submit(|| Ok(pix([2; 4])), move || tx.send(2).unwrap())
        .unwrap();
    proceed.send(()).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), 2);
    assert_eq!(loader.take().unwrap().unwrap().pixels(), &[2; 4]);
    assert!(loader.take().is_none());
}
