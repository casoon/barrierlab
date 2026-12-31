//! Perceptual RGBA8 image diffing in safe Rust.
//!
//! `pixel-diff` compares two screenshots deterministically:
//!
//! - **Pixel metric** — a YIQ colour delta with anti-aliasing detection, in the
//!   spirit of the well-known `pixelmatch` algorithm (reimplemented, not copied).
//! - **SSIM** — structural similarity over 8x8 luminance windows ([`ssim`],
//!   or [`ssim_ignoring`] with ignore regions).
//! - **Ignore masks** — known dynamic regions are excluded from the comparison.
//! - **Clusters** — changed pixels are merged into a few [`PixelRect`] regions.
//! - **Diff image** — an optional visualisation buffer.
//!
//! The core has no dependencies, performs no I/O and builds for
//! `wasm32-unknown-unknown`. The feature `png` adds `png_codec` (decode and
//! encode with a decompression-bomb limit); `serde` derives `Serialize` and
//! `Deserialize` for the data types.
//!
//! ```
//! use pixel_diff::{diff, DiffOptions, RgbaImage};
//!
//! let a = RgbaImage::new(2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255]).unwrap();
//! let mut data = a.data.clone();
//! data[4..8].copy_from_slice(&[0, 0, 0, 255]);
//! let b = RgbaImage::new(2, 1, data).unwrap();
//!
//! let r = diff(a.as_view(), b.as_view(), &DiffOptions::default()).unwrap();
//! assert_eq!(r.diff_pixels, 1);
//! ```

#![forbid(unsafe_code)]

mod cluster;
mod error;
mod image;
mod options;
mod pixelmatch;
mod ssim;

#[cfg(feature = "png")]
pub mod png_codec;

pub use error::PixelError;
pub use image::{PixelRect, RgbaImage, RgbaView};
pub use options::{DiffOptions, DiffResult};
pub use pixelmatch::diff;
pub use ssim::{ssim, ssim_ignoring};

#[cfg(all(doctest, feature = "png"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
