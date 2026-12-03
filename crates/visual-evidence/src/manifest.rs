use pixel_diff::PixelRect;
use serde::{Deserialize, Serialize};

use crate::EvidenceError;

/// Current `EvidenceManifest::schema_version`.
pub const SCHEMA_VERSION: u16 = 1;

/// Which screenshot belongs to which finding. Deterministic: no clock inside
/// (`captured_at` comes from the host), only `Vec`s, fixed field order, so
/// [`EvidenceManifest::to_json`] is byte-stable.
///
/// The hash fields are plain strings. With feature `hash` the builders
/// [`EvidenceManifest::from_screenshot`] and [`EvidenceItem::from_crop`] fill
/// them; without it the host supplies them (or uses `crop_sha256: None`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceManifest {
    pub schema_version: u16,
    /// Capture time as supplied by the host (e.g. RFC 3339).
    pub captured_at: Option<String>,
    pub source_url: Option<String>,
    /// Viewport `(width, height)` in pixels.
    pub viewport: (u32, u32),
    /// Hex SHA-256 of the screenshot (see `sha256_rgba_hex` or of the PNG bytes
    /// — the host chooses, but must be consistent).
    pub screenshot_sha256: String,
    pub items: Vec<EvidenceItem>,
}

/// Evidence for a single finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceItem {
    /// Stable reference to the finding (identity or rule id).
    pub finding_id: String,
    pub region: PixelRect,
    pub crop_sha256: Option<String>,
    pub note: Option<String>,
}

impl EvidenceManifest {
    /// A manifest without items; `screenshot_sha256` is supplied by the caller.
    pub fn new(viewport: (u32, u32), screenshot_sha256: impl Into<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            captured_at: None,
            source_url: None,
            viewport,
            screenshot_sha256: screenshot_sha256.into(),
            items: Vec::new(),
        }
    }

    /// Manifest for `screenshot`: viewport is the image size, the hash is
    /// [`sha256_rgba_hex`](crate::sha256_rgba_hex).
    #[cfg(feature = "hash")]
    pub fn from_screenshot(screenshot: pixel_diff::RgbaView<'_>) -> Self {
        Self::new(
            (screenshot.width, screenshot.height),
            crate::sha256_rgba_hex(screenshot),
        )
    }

    /// Compact JSON with fixed field order; identical input gives identical bytes.
    pub fn to_json(&self) -> Result<String, EvidenceError> {
        serde_json::to_string(self).map_err(|e| EvidenceError::Json(e.to_string()))
    }

    /// Parses JSON produced by [`to_json`](Self::to_json).
    pub fn from_json(json: &str) -> Result<Self, EvidenceError> {
        serde_json::from_str(json).map_err(|e| EvidenceError::Json(e.to_string()))
    }
}

impl EvidenceItem {
    /// An item without crop hash and note.
    pub fn new(finding_id: impl Into<String>, region: PixelRect) -> Self {
        Self {
            finding_id: finding_id.into(),
            region,
            crop_sha256: None,
            note: None,
        }
    }

    /// An item whose `crop_sha256` is the [`sha256_rgba_hex`](crate::sha256_rgba_hex)
    /// of the crop image.
    #[cfg(feature = "hash")]
    pub fn from_crop(
        finding_id: impl Into<String>,
        region: PixelRect,
        crop: &crate::CropResult,
    ) -> Self {
        Self {
            crop_sha256: Some(crate::sha256_rgba_hex(crop.image.as_view())),
            ..Self::new(finding_id, region)
        }
    }
}
