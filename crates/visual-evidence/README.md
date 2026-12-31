# visual-evidence

In-memory visual evidence for web audits: crop a finding out of a screenshot,
draw highlight overlays, and record which screenshot belongs to which finding in
a byte-stable manifest with SHA-256 hashes.

- No file system, no clock, `#![forbid(unsafe_code)]`; builds for
  `wasm32-unknown-unknown`.
- Out-of-range rectangles are clamped or rejected with `EvidenceError`, never a panic.
- Overlays need no font stack: frames, translucent fills, spotlight dimming and
  numbered badges (built-in 5x7 digits). Compositing is Porter-Duff source-over
  in integer arithmetic, rounding half up.

```rust
use visual_evidence::*;

fn main() -> Result<(), EvidenceError> {
    let shot = RgbaImage::transparent(200, 100)?;
    let finding = PixelRect::new(40, 30, 60, 20);

    let crop = crop_with_padding(shot.as_view(), finding, 8)?;
    let overlay = render_overlay(shot.as_view(), &[Annotation {
        rect: finding,
        stroke: RgbaColor::rgb(220, 38, 38),
        stroke_width: 2,
        fill: Some(RgbaColor::new(220, 38, 38, 48)),
        badge_index: Some(1),
    }]);

    let mut manifest = EvidenceManifest::from_screenshot(shot.as_view());
    manifest.items.push(EvidenceItem::from_crop("contrast:1", finding, &crop));
    let json = manifest.to_json()?;
    assert_eq!(overlay.width, shot.width);
    assert!(!json.is_empty());
    Ok(())
}
```

## Features

| Feature | Adds |
|---|---|
| `hash` (default) | `sha256_hex`, `sha256_rgba_hex`, `EvidenceManifest::from_screenshot`, `EvidenceItem::from_crop` (via `sha2`, no default features) |
| `png` | `encode_png`, `crop_to_png`, `render_overlay_png` via `pixel_diff::png_codec` |

Without `hash` the manifest type and its JSON are unchanged; the hash strings
are then supplied by the host.

## What exactly is hashed

`sha256_rgba_hex` hashes `width` (u32 LE), `height` (u32 LE), then the raw RGBA8
bytes. The hash depends on pixels only, not on PNG encoding. Hashing PNG bytes
is possible with `sha256_hex`; pick one convention per manifest.

License: MIT.
