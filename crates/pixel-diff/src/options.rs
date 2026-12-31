use crate::{PixelError, PixelRect, RgbaImage};

/// Options for [`diff`](crate::diff).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct DiffOptions {
    /// Colour threshold `0.0..=1.0` (default `0.1`, as in pixelmatch). Smaller is stricter.
    pub threshold: f64,
    /// `true`: anti-aliased pixels count as differences. `false` (default): pixels
    /// detected as anti-aliasing are counted in `aa_pixels` instead of `diff_pixels`.
    pub include_aa: bool,
    /// Regions excluded from the comparison (clamped to the image).
    pub ignore_regions: Vec<PixelRect>,
    /// Produce [`DiffResult::diff_image`] (default `false`).
    pub emit_diff_image: bool,
    /// Merge changed pixels into regions. `Some(d)` uses a grid with cell size
    /// `max(d, 1)`; pixels in the same or in touching cells end up in one cluster.
    pub cluster_distance: Option<u32>,
    /// Also compute SSIM (default `false`).
    pub compute_ssim: bool,
    /// Diff-image colour of changed pixels (RGBA).
    pub diff_color: [u8; 4],
    /// Diff-image colour of anti-aliased pixels (RGBA).
    pub aa_color: [u8; 4],
    /// Diff-image colour of ignored pixels (RGBA).
    pub mask_color: [u8; 4],
    /// Opacity `0.0..=1.0` of the dimmed original behind the diff (default `0.1`).
    pub background_alpha: f64,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            threshold: 0.1,
            include_aa: false,
            ignore_regions: Vec::new(),
            emit_diff_image: false,
            cluster_distance: None,
            compute_ssim: false,
            diff_color: [255, 0, 0, 255],
            aa_color: [255, 255, 0, 255],
            mask_color: [128, 128, 128, 255],
            background_alpha: 0.1,
        }
    }
}

impl DiffOptions {
    pub(crate) fn validate(&self) -> Result<(), PixelError> {
        if !(0.0..=1.0).contains(&self.threshold) {
            return Err(PixelError::InvalidThreshold(self.threshold));
        }
        if !(0.0..=1.0).contains(&self.background_alpha) {
            return Err(PixelError::InvalidBackgroundAlpha);
        }
        Ok(())
    }
}

/// Result of [`diff`](crate::diff).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DiffResult {
    pub width: u32,
    pub height: u32,
    pub total_pixels: u64,
    /// Pixels inside the ignore regions.
    pub ignored_pixels: u64,
    pub diff_pixels: u64,
    /// Pixels classified as anti-aliasing (only with `include_aa == false`).
    pub aa_pixels: u64,
    /// `diff_pixels / (total_pixels - ignored_pixels)`, `0.0` if everything is ignored.
    pub diff_ratio: f64,
    /// SSIM `0.0..=1.0` if requested (excluding `ignore_regions`; `None` if every pixel is ignored).
    pub ssim: Option<f64>,
    /// Merged change regions, sorted by `y`, then `x`. Empty without clustering.
    pub clusters: Vec<PixelRect>,
    /// Visualisation, if requested.
    pub diff_image: Option<RgbaImage>,
}
