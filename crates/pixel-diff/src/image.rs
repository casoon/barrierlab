use crate::PixelError;

/// An axis-aligned pixel rectangle. `x`/`y` is the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PixelRect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether the pixel `(x, y)` lies inside the rectangle.
    pub fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x
            && y >= self.y
            && u64::from(x) < u64::from(self.x) + u64::from(self.width)
            && u64::from(y) < u64::from(self.y) + u64::from(self.height)
    }
}

/// Validates the dimensions and returns the expected byte length.
pub(crate) fn expected_len(width: u32, height: u32) -> Result<usize, PixelError> {
    if width == 0 || height == 0 {
        return Err(PixelError::EmptyImage);
    }
    (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or(PixelError::DimensionOverflow { width, height })
}

fn check(width: u32, height: u32, actual: usize) -> Result<(), PixelError> {
    let expected = expected_len(width, height)?;
    if expected != actual {
        return Err(PixelError::BufferLengthMismatch { expected, actual });
    }
    Ok(())
}

/// Borrowed view on RGBA8 pixels (row-major, 4 bytes per pixel).
///
/// The fields are public for convenience; [`diff`](crate::diff) and
/// [`ssim`](crate::ssim) re-validate them, so a hand-built view cannot cause a
/// panic, only an error.
#[derive(Debug, Clone, Copy)]
pub struct RgbaView<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [u8],
}

impl<'a> RgbaView<'a> {
    /// Creates a view; checks size (overflow-safe), non-emptiness and length.
    pub fn new(width: u32, height: u32, data: &'a [u8]) -> Result<Self, PixelError> {
        check(width, height, data.len())?;
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub(crate) fn validate(&self) -> Result<(), PixelError> {
        check(self.width, self.height, self.data.len())
    }
}

/// Owned RGBA8 buffer (row-major, 4 bytes per pixel).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbaImage {
    /// Creates an image from an existing buffer; same checks as [`RgbaView::new`].
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Self, PixelError> {
        check(width, height, data.len())?;
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Alias of [`RgbaImage::new`].
    pub fn from_raw(width: u32, height: u32, data: Vec<u8>) -> Result<Self, PixelError> {
        Self::new(width, height, data)
    }

    /// A fully transparent black image.
    pub fn transparent(width: u32, height: u32) -> Result<Self, PixelError> {
        let len = expected_len(width, height)?;
        Ok(Self {
            width,
            height,
            data: vec![0; len],
        })
    }

    /// Borrowed view on this image.
    pub fn as_view(&self) -> RgbaView<'_> {
        RgbaView {
            width: self.width,
            height: self.height,
            data: &self.data,
        }
    }
}
