use std::fmt;

use pixel_diff::PixelError;

/// Errors of this crate.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum EvidenceError {
    /// The target rectangle has zero width or height.
    EmptyRegion,
    /// The target rectangle lies completely outside the image.
    RegionOutOfBounds {
        region: pixel_diff::PixelRect,
        image: (u32, u32),
    },
    /// The image buffer is invalid (length, zero size, overflow) or a PNG
    /// codec step failed.
    Image(PixelError),
    /// Manifest JSON could not be produced or parsed.
    Json(String),
}

impl fmt::Display for EvidenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRegion => f.write_str("region has zero width or height"),
            Self::RegionOutOfBounds { region, image } => write!(
                f,
                "region {}x{} at ({}, {}) lies outside the {}x{} image",
                region.width, region.height, region.x, region.y, image.0, image.1
            ),
            Self::Image(e) => write!(f, "image error: {e}"),
            Self::Json(m) => write!(f, "manifest JSON error: {m}"),
        }
    }
}

impl std::error::Error for EvidenceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Image(e) => Some(e),
            _ => None,
        }
    }
}

impl From<PixelError> for EvidenceError {
    fn from(e: PixelError) -> Self {
        Self::Image(e)
    }
}
