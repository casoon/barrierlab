use pixel_diff::{PixelRect, RgbaView, png_codec};

use crate::{Annotation, EvidenceError, crop_with_padding, render_overlay};

/// Encodes an RGBA8 view as PNG bytes.
pub fn encode_png(view: RgbaView<'_>) -> Result<Vec<u8>, EvidenceError> {
    Ok(png_codec::encode_png(view)?)
}

/// [`crop_with_padding`] followed by PNG encoding of the crop.
pub fn crop_to_png(
    src: RgbaView<'_>,
    target: PixelRect,
    padding_px: u32,
) -> Result<Vec<u8>, EvidenceError> {
    let crop = crop_with_padding(src, target, padding_px)?;
    encode_png(crop.image.as_view())
}

/// [`render_overlay`] followed by PNG encoding.
pub fn render_overlay_png(
    src: RgbaView<'_>,
    annotations: &[Annotation],
) -> Result<Vec<u8>, EvidenceError> {
    encode_png(render_overlay(src, annotations).as_view())
}
