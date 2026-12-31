//! In-memory visual evidence for web audits.
//!
//! Turns a screenshot plus finding coordinates into reproducible evidence:
//!
//! - [`crop_with_padding`] cuts a finding out of a screenshot with context.
//! - [`render_overlay`] / [`draw_annotations`] draw frames, translucent fills
//!   and numbered badges (built-in 5x7 digits, no font stack);
//!   [`dim_outside`] darkens everything but the findings.
//! - [`EvidenceManifest`] records which screenshot (SHA-256) belongs to which
//!   finding, as byte-stable JSON.
//!
//! No file system, no clock, no `unsafe`; builds for `wasm32-unknown-unknown`.
//! Out-of-range rectangles never panic: they are clamped or rejected with
//! [`EvidenceError`].
//!
//! Features: `hash` (default) adds SHA-256 helpers and manifest builders;
//! `png` adds PNG encoding helpers via `pixel_diff::png_codec`.
//!
//! # Alpha compositing
//!
//! Colours are non-premultiplied RGBA8. Drawing uses Porter-Duff source-over in
//! integer arithmetic: with `s = src alpha`, `d = dst alpha` and
//! `o = 255*s + d*(255-s)` the result alpha is `round(o / 255)` and each
//! channel is `round((sc*s*255 + dc*d*(255-s)) / o)`, rounding half up. Over an
//! opaque destination this is exactly `round((sc*s + dc*(255-s)) / 255)`. An
//! alpha of 255 overwrites, an alpha of 0 leaves the pixel untouched.
//!
//! ```
//! use visual_evidence::{crop_with_padding, PixelRect, RgbaImage};
//!
//! let img = RgbaImage::transparent(100, 80).unwrap();
//! let crop = crop_with_padding(img.as_view(), PixelRect::new(10, 10, 20, 10), 5).unwrap();
//! assert_eq!(crop.target_in_crop, PixelRect::new(5, 5, 20, 10));
//! ```

#![forbid(unsafe_code)]

mod crop;
mod error;
mod manifest;
mod overlay;

#[cfg(feature = "hash")]
mod hash;
#[cfg(feature = "png")]
mod png;

pub use crop::{CropResult, crop_with_padding};
pub use error::EvidenceError;
pub use manifest::{EvidenceItem, EvidenceManifest, SCHEMA_VERSION};
pub use overlay::{Annotation, RgbaColor, dim_outside, draw_annotations, render_overlay};
pub use pixel_diff::{PixelRect, RgbaImage, RgbaView};

#[cfg(feature = "hash")]
pub use hash::{sha256_hex, sha256_rgba_hex};
#[cfg(feature = "png")]
pub use png::{crop_to_png, encode_png, render_overlay_png};

#[cfg(all(doctest, feature = "hash"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
