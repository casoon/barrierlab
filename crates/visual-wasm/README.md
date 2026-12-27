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
              textColors, topNodeCounts, topNodeIdx, locale?, fontSizes?)   // Report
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
| `fontSizes` | `Float32Array`, optional | font size per box in CSS px, `0` unknown; passed after `locale` (`undefined` for the default) |
| `topNodeCounts` | `Int32Array` | per box: number of entries in `topNodeIdx`, `-1` = no hit test for this box; empty = none |
| `topNodeIdx` | `Int32Array` | the topmost nodes per box, concatenated in box order, each an index into `nodeIds` |

| Bit | Value | Meaning |
|---|---|---|
| 0 | `0x001` | text box |
| 1 | `0x002` | interactive |
| 2 | `0x004` | image |
| 3 | `0x008` | `position: fixed` or `sticky` |
| 4 | `0x010` | `overflow` hidden/clip |
| 5 | `0x020` | two-dimensional content (data table, map, ...): `viewport-overflow` gives `review` instead of `fail` |

`VisualBox` also has `in_running_text`, `inline_level`, `native_control`, `essential` and
`destination`, but no rule of `visual-audit` reads them any more (`visual/target-size-minimum` is
gone), so they have no bit and no column here; they come back together
with a rule that needs them. Likewise `textColors` is accepted but currently read by no rule.

### Paint order (`topNodeCounts`, `topNodeIdx`)

`visual/fixed-obscures-content` needs to know what is painted on top. The host computes it with a
hit test, exactly as `crates/visual-audit/xtask/collect.mjs` does: for every box that is not
fixed/sticky and is text or interactive, clip its rect to the viewport (`0, 0, innerWidth,
innerHeight`), take five points (the centre and the four corners inset by `min(2, w/4, h/4)`),
call `root.elementsFromPoint(x, y)[0]` per point (`root` = `getRootNode()` of the element, so
shadow DOM works) and map the hit to the nearest ancestor that is a box, to its index in `nodeIds`.
Duplicates removed. Elements with `pointer-events: none` never hit, so such a layer does not show
up as an obscurer.

```js
// topNodeCounts[i] = -1 for boxes without a hit test (fixed, not text/interactive, outside the
// viewport); otherwise the number of distinct hits, whose indices follow in topNodeIdx.
const counts = new Int32Array(n).fill(-1);
const idx = [];
for (const i of hitTestable) {
  const hits = new Set(points(i).map((p) => boxIndexOf(elementsFromPoint(p)[0])).filter((k) => k != null));
  counts[i] = hits.size;
  idx.push(...hits);
}
scan.runAudit(0, 0, innerWidth, innerHeight, nodeIds, parentIdx, rects, flags,
              new Int32Array(), counts, new Int32Array(idx));
```

Empty `topNodeCounts` and `topNodeIdx` (`new Int32Array()` twice) mean "no paint-order data": the
rule is `not_run: "capability_missing"`, not passed. A count of `0` is a hit test without a hit,
different from `-1`. Lengths that do not add up and indices out of range are an `Error`.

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
