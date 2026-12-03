use pixel_diff::{PixelRect, RgbaImage, RgbaView};

use crate::EvidenceError;

/// Result of [`crop_with_padding`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CropResult {
    /// The cut-out pixels.
    pub image: RgbaImage,
    /// The region actually cut out of the source (after clamping).
    pub source_region: PixelRect,
    /// The target, clamped to the source image, relative to `image`.
    pub target_in_crop: PixelRect,
}

/// Cuts `target` plus `padding_px` of context out of `src`.
///
/// The padded region is clamped to the image; a target that reaches over the
/// right or bottom edge is clamped as well, and `target_in_crop` describes the
/// clamped target. Never panics: a zero-sized target yields
/// [`EvidenceError::EmptyRegion`], a target starting outside the image
/// [`EvidenceError::RegionOutOfBounds`], a malformed `src` [`EvidenceError::Image`].
pub fn crop_with_padding(
    src: RgbaView<'_>,
    target: PixelRect,
    padding_px: u32,
) -> Result<CropResult, EvidenceError> {
    // Re-validates buffer length and size.
    let src = RgbaView::new(src.width, src.height, src.data)?;
    if target.width == 0 || target.height == 0 {
        return Err(EvidenceError::EmptyRegion);
    }
    if target.x >= src.width || target.y >= src.height {
        return Err(EvidenceError::RegionOutOfBounds {
            region: target,
            image: (src.width, src.height),
        });
    }
    let tx1 = target.x.saturating_add(target.width).min(src.width);
    let ty1 = target.y.saturating_add(target.height).min(src.height);

    let x0 = target.x.saturating_sub(padding_px);
    let y0 = target.y.saturating_sub(padding_px);
    let x1 = tx1.saturating_add(padding_px).min(src.width);
    let y1 = ty1.saturating_add(padding_px).min(src.height);
    let (w, h) = (x1 - x0, y1 - y0);

    let mut data = Vec::with_capacity(w as usize * h as usize * 4);
    for row in y0..y1 {
        let start = (row as usize * src.width as usize + x0 as usize) * 4;
        data.extend_from_slice(&src.data[start..start + w as usize * 4]);
    }
    Ok(CropResult {
        image: RgbaImage::new(w, h, data)?,
        source_region: PixelRect::new(x0, y0, w, h),
        target_in_crop: PixelRect::new(
            target.x - x0,
            target.y - y0,
            tx1 - target.x,
            ty1 - target.y,
        ),
    })
}
