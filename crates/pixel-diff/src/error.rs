use std::fmt;

/// Errors of this crate.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PixelError {
    /// The buffer length is not `width * height * 4`.
    BufferLengthMismatch { expected: usize, actual: usize },
    /// `width * height * 4` does not fit into `usize`.
    DimensionOverflow { width: u32, height: u32 },
    /// The two images differ in size.
    DimensionMismatch { a: (u32, u32), b: (u32, u32) },
    /// `width == 0` or `height == 0`.
    EmptyImage,
    /// The threshold is `NaN` or outside `0.0..=1.0`.
    InvalidThreshold(f64),
    /// The ignore regions cover the whole image, so nothing was compared.
    NothingCompared,
    /// `background_alpha` is `NaN` or outside `0.0..=1.0`.
    InvalidBackgroundAlpha,
    /// PNG decoding failed (feature `png`).
    #[cfg(feature = "png")]
    PngDecode(String),
    /// PNG encoding failed (feature `png`).
    #[cfg(feature = "png")]
    PngEncode(String),
}

impl fmt::Display for PixelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "buffer length {actual} does not match expected {expected}"
                )
            }
            Self::DimensionOverflow { width, height } => {
                write!(f, "image size {width}x{height} overflows the address space")
            }
            Self::DimensionMismatch { a, b } => {
                write!(f, "image sizes differ: {}x{} vs {}x{}", a.0, a.1, b.0, b.1)
            }
            Self::EmptyImage => f.write_str("image has zero width or height"),
            Self::InvalidThreshold(t) => write!(f, "invalid threshold {t} (expected 0.0..=1.0)"),
            Self::NothingCompared => f.write_str("the ignore regions cover the whole image"),
            Self::InvalidBackgroundAlpha => {
                f.write_str("invalid background_alpha (expected 0.0..=1.0)")
            }
            #[cfg(feature = "png")]
            Self::PngDecode(m) => write!(f, "PNG decode error: {m}"),
            #[cfg(feature = "png")]
            Self::PngEncode(m) => write!(f, "PNG encode error: {m}"),
        }
    }
}

impl std::error::Error for PixelError {}
