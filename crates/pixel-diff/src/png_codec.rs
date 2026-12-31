//! PNG decoding and encoding (feature `png`).

use crate::{PixelError, RgbaImage, RgbaView};

/// Default decoder allocation limit: 64 MiB.
pub const DEFAULT_MAX_BYTES: usize = 64 * 1024 * 1024;

/// Decodes a PNG into RGBA8 with the default limit of [`DEFAULT_MAX_BYTES`].
///
/// # Errors
///
/// [`PixelError::PngDecode`] for malformed data or exceeded limits.
pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage, PixelError> {
    decode_png_with_limit(bytes, DEFAULT_MAX_BYTES)
}

/// Decodes a PNG into RGBA8. `max_bytes` bounds the decoder's allocations and the
/// size of the decoded RGBA buffer (protection against decompression bombs).
/// Grayscale, gray-alpha, RGB, palette and 16-bit images are all converted to RGBA8.
///
/// # Errors
///
/// [`PixelError::PngDecode`] for malformed data or exceeded limits.
pub fn decode_png_with_limit(bytes: &[u8], max_bytes: usize) -> Result<RgbaImage, PixelError> {
    let err = |e: &dyn std::fmt::Display| PixelError::PngDecode(e.to_string());
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(bytes),
        png::Limits { bytes: max_bytes },
    );
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().map_err(|e| err(&e))?;

    let (w, h) = {
        let info = reader.info();
        (info.width, info.height)
    };
    let rgba_len = crate::image::expected_len(w, h).map_err(|e| err(&e))?;
    if rgba_len > max_bytes {
        return Err(PixelError::PngDecode(format!(
            "decoded size {rgba_len} bytes exceeds limit {max_bytes}"
        )));
    }
    let buf_len = reader
        .output_buffer_size()
        .ok_or_else(|| PixelError::PngDecode("image size overflows".into()))?;
    if buf_len > max_bytes {
        return Err(PixelError::PngDecode(format!(
            "frame buffer {buf_len} bytes exceeds limit {max_bytes}"
        )));
    }
    let mut buf = vec![0_u8; buf_len];
    let info = reader.next_frame(&mut buf).map_err(|e| err(&e))?;
    let raw = &buf[..info.buffer_size()];

    let data = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Indexed => {
            return Err(PixelError::PngDecode("palette was not expanded".into()));
        }
    };
    RgbaImage::new(info.width, info.height, data).map_err(|e| err(&e))
}

/// Encodes an RGBA8 image as PNG.
///
/// # Errors
///
/// The validation errors of [`RgbaView::new`] and [`PixelError::PngEncode`].
pub fn encode_png(img: RgbaView<'_>) -> Result<Vec<u8>, PixelError> {
    img.validate()?;
    let err = |e: &dyn std::fmt::Display| PixelError::PngEncode(e.to_string());
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| err(&e))?;
        writer.write_image_data(img.data).map_err(|e| err(&e))?;
    }
    Ok(out)
}
