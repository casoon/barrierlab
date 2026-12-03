# visual-wasm

The WASM boundary of the visual audit suite. It contains **no checks of its own**: it translates
flat columns and raw RGBA bytes from the browser into the types of
[`visual-audit`](https://crates.io/crates/visual-audit),
[`pixel-diff`](https://crates.io/crates/pixel-diff) and
[`visual-evidence`](https://crates.io/crates/visual-evidence) and hands their result back, as
`a11y-report` reports and plain objects. A missing check belongs in `visual-audit`.

```
npm i @casoon/visual-wasm   # the prebuilt WASM package
```

## No PNG, no SHA-256

The browser delivers the screenshot as RGBA8 (`CanvasRenderingContext2D.getImageData(..).data`,
or `ImageData` from an `OffscreenCanvas`). The bundle therefore depends on `visual-evidence`
without `hash` and `png`, and on `pixel-diff` without `png`: no PNG codec, no `sha2`. About
100 KiB gzip.

## API

```ts
const scan = new VisualScan(width, height, dpr, rgba);   // throws on a wrong buffer length

scan.sampleBackdrops(rectsXywh, canvas?)   // (number[] | null)[]   luminance per rect
scan.runAudit(vx, vy, vw, vh, nodeIds, parentIdx, rectsXywh, flags,
              textColors, destinations, locale?)        // Report
scan.diffAgainst(baselineRgba, bw, bh, threshold, ignoreRectsXywh, locale?)
                                                        // { outcome, report }
scan.renderOverlay(annotationsJson)        // Uint8Array, screenshot + marks (RGBA)
scan.renderOverlayLayer(annotationsJson)   // Uint8Array, marks on a transparent layer

runAuditGeometry(vx, vy, vw, vh, nodeIds, ...)   // Report, no screenshot
```

Method names are camelCase, as in `@casoon/a11y-wasm`. Columns are flat typed arrays; a column
whose length contradicts the others, an unknown flag bit, a parent index out of range or a
non-finite number is an `Error` in JavaScript, never a trap.

### Coordinates

`sampleBackdrops`, `diffAgainst` ignore rects and the overlay annotations are CSS pixels in the
coordinate system of the screenshot (origin top-left). `runAudit` takes boxes in the page
coordinate system and the visible area `(vx, vy, vw, vh)` in it; pixel `(0, 0)` of the screenshot
lies at `(vx, vy)`. Use `0, 0` when boxes are already viewport-relative.

### `sampleBackdrops`

Returns one entry per rect: the relative luminances (WCAG) of the sampled backdrop pixels, or
`null` if nothing can be sampled (empty, outside the image, not finite). `null` means "not
determinable", not "passes". `canvas` is the colour (`0xRRGGBB`, default white) that translucent
pixels are composited over. The arrays have the shape of `a11y_dom::Backdrop`, so they can be fed
to the `Rendering` backdrop of `@casoon/a11y-wasm` as soon as that takes them.

### `runAudit` columns

| Column | Type | Meaning |
|---|---|---|
| `nodeIds` | `string[]` | one id per box; sets the length |
| `parentIdx` | `Int32Array` | index of the parent in `nodeIds`, `-1` for none |
| `rectsXywh` | `Float32Array` | 4 values per box: x, y, width, height (CSS px) |
| `flags` | `Uint16Array` | bit mask, below |
| `textColors` | `Int32Array` | `0xRRGGBB` per box, `-1` unknown; empty = all unknown |
| `destinations` | `string[]` | link target per box, `""` for none; empty = none |

| Bit | Value | Meaning |
|---|---|---|
| 0 | `0x001` | text box |
| 1 | `0x002` | interactive |
| 2 | `0x004` | image |
| 3 | `0x008` | `position: fixed` or `sticky` |
| 4 | `0x010` | `overflow` hidden/clip |
| 5 | `0x020` | in running text (2.5.8 exception "inline") |
| 6 | `0x040` | inline-level, running text undecided (too small becomes `review`) |
| 7 | `0x080` | native browser control (2.5.8 "user agent control") |
| 8 | `0x100` | essential (2.5.8 "essential") |

### Without a screenshot

If the canvas is tainted or the capture failed, call `runAuditGeometry` (same columns, no
`VisualScan`). The geometry rules run; the pixel rules appear in `rule_runs` with
`not_run: "capability_missing"` and a reason, never as passed.

### `diffAgainst`

Returns `{ outcome, report }`. `outcome.verdict` is `match`, `regressed` (with `diff_ratio`,
`ssim`, `clusters`), `dimension_changed` or `missing_baseline`; the report carries the rule
`visual/regression`. An empty baseline (`new Uint8Array()`, size 0 x 0) is "no baseline" and gives
`missing_baseline` with `not_run: "capability_missing"`. Only the colour threshold is a
parameter; the other tolerances are the defaults of `visual_audit::BaselinePolicy`.

### Overlays

`annotationsJson` is a JSON array of `{ x, y, width, height, stroke?, stroke_width?, fill?,
badge? }` (rect in CSS px; colours `[r, g, b, a]`; `stroke_width` in device pixels, default 2).
The result is raw RGBA of the screenshot size for `putImageData`. An annotation entirely outside
the image is skipped.

### Locale

`locale` is `"en"` (default) or `"de"`. German texts come with the default feature `de`
(+1.8 KiB gzip); built with `--no-default-features`, `"de"` is an `Error`.

## License

MIT
