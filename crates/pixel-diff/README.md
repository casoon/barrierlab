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

## Visual regression test

```toml
[dev-dependencies]
pixel-diff = { version = "0.1", features = ["png"] }
```

Keep a baseline screenshot next to the test and compare each new one with it.
Taking the screenshot is up to your browser or renderer; this crate reads pixels.

```rust,no_run
use pixel_diff::png_codec::{decode_png, encode_png};
use pixel_diff::{DiffOptions, diff};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let baseline = decode_png(&std::fs::read("baseline.png")?)?;
    let current = decode_png(&std::fs::read("current.png")?)?;

    let options = DiffOptions {
        emit_diff_image: true,
        ..DiffOptions::default()
    };
    let result = diff(baseline.as_view(), current.as_view(), &options)?;

    if let Some(image) = &result.diff_image {
        std::fs::write("diff.png", encode_png(image.as_view())?)?;
    }
    assert!(result.diff_ratio <= 0.001, "{} pixels differ", result.diff_pixels);
    Ok(())
}
```

Both images must have the same size; a different size is an error, not a
difference.

The repository has a command line version,
[`examples/compare.rs`](https://github.com/casoon/barrierlab/blob/main/crates/pixel-diff/examples/compare.rs):

```sh
cargo run -p pixel-diff --features png --example compare -- baseline.png current.png diff.png
```

It exits with 0 if at most 0.1 % of the pixels differ, with 1 if more do and
with 2 if the comparison could not run. For a white 200x100 baseline and a
current image with a black 20x10 block at (40, 20) it prints:

```text
changed pixels: 200 of 20000
anti-aliased pixels: 0
ratio: 0.010000
SSIM: 0.979657
cluster: x=40 y=20 20x10
```

### Ignoring regions

Put clocks, ads and other changing areas into `ignore_regions`:

```rust
use pixel_diff::{DiffOptions, PixelRect};

let options = DiffOptions {
    ignore_regions: vec![PixelRect::new(0, 0, 200, 24)],
    ..DiffOptions::default()
};
```

`diff` does not compare the pixels in these regions: they count in
`ignored_pixels`, not in `diff_pixels` or `aa_pixels`, are left out of
`diff_ratio` and the clusters, and are painted in `mask_color` in the diff
image. Two things still read them:

- Anti-aliasing detection looks at the 3x3 neighbourhood, so ignored content can
  decide how a changed pixel right next to a region is classified.
  `include_aa: true` turns the detection off.
- `DiffResult::ssim` (with `compute_ssim`) covers the whole image. For an SSIM
  without the regions call `ssim_ignoring(a, b, &options.ignore_regions)`.

If the regions cover the whole image, `diff_ratio` is `0.0` and the check above
passes; compare `ignored_pixels` with `total_pixels` to catch that.

## Features

| Feature | Adds |
|---|---|
| `png` | `png_codec::{decode_png, decode_png_with_limit, encode_png}` using the `png` crate; decoding is bounded (default 64 MiB) and converts all colour types to RGBA8 |
| `serde` | `Serialize` / `Deserialize` for `PixelRect`, `DiffOptions`, `DiffResult`, `RgbaImage` |

## Notes

The pixel metric follows the algorithm described by
[pixelmatch](https://github.com/mapbox/pixelmatch) (ISC); this is an independent
implementation. License: MIT.
