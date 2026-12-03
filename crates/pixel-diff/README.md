# pixel-diff

Perceptual RGBA8 image diffing in safe Rust: a YIQ colour comparison with
anti-aliasing detection (in the spirit of `pixelmatch`, reimplemented), SSIM over
8x8 luminance windows, ignore masks, change clusters and an optional diff image.

- **Zero dependencies** in the core, `#![forbid(unsafe_code)]`, no I/O.
- Deterministic: same input, same counts, same cluster order.
- Builds for `wasm32-unknown-unknown`.

```rust
use pixel_diff::{diff, DiffOptions, PixelRect, RgbaImage};

# let (w, h) = (4, 4);
# let a = RgbaImage::transparent(w, h).unwrap();
# let b = a.clone();
let opts = DiffOptions {
    ignore_regions: vec![PixelRect::new(0, 0, 100, 20)], // e.g. a clock
    cluster_distance: Some(8),
    compute_ssim: true,
    ..DiffOptions::default()
};
let result = diff(a.as_view(), b.as_view(), &opts)?;
println!("{} pixels, {} regions", result.diff_pixels, result.clusters.len());
# Ok::<(), pixel_diff::PixelError>(())
```

## Features

| Feature | Adds |
|---|---|
| `png` | `png_codec::{decode_png, decode_png_with_limit, encode_png}` using the `png` crate; decoding is bounded (default 64 MiB) and converts all colour types to RGBA8 |
| `serde` | `Serialize` / `Deserialize` for `PixelRect`, `DiffOptions`, `DiffResult`, `RgbaImage` |

## Notes

The pixel metric follows the algorithm described by
[pixelmatch](https://github.com/mapbox/pixelmatch) (ISC); this is an independent
implementation. License: MIT.
