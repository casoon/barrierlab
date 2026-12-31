---
title: "pixel-diff"
description: "Perceptual RGBA image diffing: YIQ pixelmatch, anti-aliasing, SSIM, ignore masks and change clusters."
order: 17
---

A standalone, dependency-free engine for deterministic comparison of two RGBA8
screenshots. It sits in layer L0: no `a11y-*` dependency, no browser, no file
system.

## Status

On [crates.io](https://crates.io/crates/pixel-diff). Consumers are the visual-evidence and visual-audit
packages and the auditors built on them.

## What the package does

- **Pixel metric:** YIQ colour delta against `35215 * threshold^2`, alpha blended
  against white, so fully transparent pixels with different RGB do not differ.
  Anti-aliased edge pixels (3x3 neighbourhood, `has_many_siblings`) are counted
  separately in `aa_pixels` unless `include_aa` is set. Independent
  implementation of the pixelmatch algorithm.
- **SSIM:** mean over 8x8 luminance windows at stride 4, constants
  `C1 = 6.5025`, `C2 = 58.5225`, computed directly on 8x8 RGBA tiles without
  full-image luminance buffers; identical images give `1.0` via a byte-equality
  fast path (~0.17 ms at 1080p). `ssim_ignoring` (also used by `diff` when
  `compute_ssim` is set) leaves ignored pixels out: a window made only of them
  does not count, a partly covered one counts with its remaining pixels, and
  `None` means every pixel was ignored. Call `ssim(a, b)` directly when you want
  an unmasked whole-image score.
- **Ignore masks:** `ignore_regions` are excluded and reported as
  `ignored_pixels`; `diff_ratio` relates to the remaining pixels.
- **Clusters:** `cluster_distance` merges changed pixels via a grid (cell size
  `max(d, 1)`, touching cells merge) and union-find, iterative and sorted by
  `y`, then `x`. Bounds are exact pixel bounds.
- **Diff image:** optional, with configurable colours for differences,
  anti-aliasing and masked pixels over a dimmed original.

## Visual regression test

```toml
[dev-dependencies]
pixel-diff = { version = "0.1", features = ["png"] }
```

Keep a baseline screenshot next to the test and compare each new one with it.
Taking the screenshot is up to your browser or renderer; this crate reads pixels.

```rust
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
`crates/pixel-diff/examples/compare.rs`:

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
`diff_ratio`, `DiffResult::ssim` (via `ssim_ignoring`) and the clusters, and
are painted in `mask_color` in the diff image. Anti-aliasing detection still
looks at the 3x3 neighbourhood, so ignored content can decide how a changed
pixel right next to a region is classified (`include_aa: true` turns the
detection off). For a whole-image SSIM that includes masked regions, call
`ssim(a, b)` directly.

If the regions cover the whole image, `diff_ratio` is `0.0` and the check above
passes; compare `ignored_pixels` with `total_pixels` to catch that.

## Features

- `png`: `png_codec` with `decode_png`, `decode_png_with_limit` (default 64 MiB)
  and `encode_png`; all colour types are converted to RGBA8.
- `serde`: derives for `PixelRect`, `DiffOptions`, `DiffResult`, `RgbaImage`.

## What the package does not do

No file or network I/O, no CLI, no accessibility vocabulary, no `a11y-report`
findings, no own PNG/DEFLATE implementation. Images of different size are an
error, not resized.
