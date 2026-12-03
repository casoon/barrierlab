#![cfg(feature = "png")]

use pixel_diff::png_codec::{decode_png, decode_png_with_limit, encode_png};
use pixel_diff::{PixelError, RgbaImage};

fn encode_raw(w: u32, h: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(color);
    enc.set_depth(depth);
    enc.write_header().unwrap().write_image_data(data).unwrap();
    out
}

#[test]
fn rgba_roundtrip() {
    let data: Vec<u8> = (0..4 * 3 * 2).map(|i| (i * 11) as u8).collect();
    let img = RgbaImage::new(3, 2, data).unwrap();
    let bytes = encode_png(img.as_view()).unwrap();
    assert_eq!(decode_png(&bytes).unwrap(), img);
}

#[test]
fn rgb_becomes_opaque_rgba() {
    let bytes = encode_raw(
        2,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[1, 2, 3, 4, 5, 6],
    );
    let img = decode_png(&bytes).unwrap();
    assert_eq!(img.data, vec![1, 2, 3, 255, 4, 5, 6, 255]);
}

#[test]
fn grayscale_becomes_rgba() {
    let bytes = encode_raw(
        2,
        1,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[7, 200],
    );
    let img = decode_png(&bytes).unwrap();
    assert_eq!(img.data, vec![7, 7, 7, 255, 200, 200, 200, 255]);
}

#[test]
fn gray_alpha_becomes_rgba() {
    let bytes = encode_raw(
        1,
        1,
        png::ColorType::GrayscaleAlpha,
        png::BitDepth::Eight,
        &[9, 128],
    );
    assert_eq!(decode_png(&bytes).unwrap().data, vec![9, 9, 9, 128]);
}

#[test]
fn sixteen_bit_is_stripped() {
    let bytes = encode_raw(
        1,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Sixteen,
        &[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc],
    );
    assert_eq!(
        decode_png(&bytes).unwrap().data,
        vec![0x12, 0x56, 0x9a, 255]
    );
}

#[test]
fn palette_is_expanded() {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 2, 1);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(vec![10, 20, 30, 40, 50, 60]);
    enc.write_header()
        .unwrap()
        .write_image_data(&[1, 0])
        .unwrap();
    assert_eq!(
        decode_png(&out).unwrap().data,
        vec![40, 50, 60, 255, 10, 20, 30, 255]
    );
}

#[test]
fn limit_rejects_large_image() {
    let img = RgbaImage::transparent(64, 64).unwrap(); // 16 KiB decoded
    let bytes = encode_png(img.as_view()).unwrap();
    assert!(matches!(
        decode_png_with_limit(&bytes, 1024),
        Err(PixelError::PngDecode(_))
    ));
    assert!(decode_png_with_limit(&bytes, 1 << 20).is_ok());
}

#[test]
fn garbage_is_an_error() {
    assert!(matches!(
        decode_png(b"not a png"),
        Err(PixelError::PngDecode(_))
    ));
}
