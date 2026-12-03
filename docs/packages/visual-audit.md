---
title: "visual-audit"
description: "Screenshot and layout geometry audits: backdrop sampling, overlap, overflow, target size, visual anomalies and a baseline diff policy in the shared finding model."
order: 20
---

Layer L2. Audits that need a rendered page: an RGBA screenshot (`pixel-diff`'s
`RgbaView`) plus layout boxes in CSS pixels. Findings use `a11y-report`
(`Finding`, `RuleRun`, `NotRun`), so a host merges them with `a11y-rules` and
`web-checks`. The package takes data, it does not fetch it: no file system, no
clock, no browser types, `#![forbid(unsafe_code)]`, builds for
`wasm32-unknown-unknown`.

## Status

New, not yet released. Hosts (`auditmysite`, `liveaudit`) call
`sample_backdrop`, `run` and `compare_baseline`; see the host contract in the
plan. A WASM boundary (`visual-wasm`) is not part of this package.

## Input model

`VisualSnapshot { viewport, device_pixel_ratio, screenshot, boxes }`.

- All `Rect` values are CSS pixels in one coordinate system. `viewport` is the
  visible area in it; the screenshot shows exactly that area, so image pixel
  `(0, 0)` lies at `viewport.x / viewport.y` (for a full-page screenshot the
  viewport is the whole page).
- `boxes` holds only boxes that are rendered and visible. The rules do not
  re-check `inert`, `display: none`, `pointer-events: none` or off-screen
  targets; a host that filters them gets no false neighbours.
- `VisualBox` carries the flags from the plan (`is_text`, `is_interactive`,
  `is_image`, `is_fixed_or_sticky`, `overflow_clips`, `text_color`, ...) plus
  the target-size exception inputs `in_running_text`, `inline_level`,
  `native_control`, `essential` and `destination`. All default to `false` /
  `None` through `VisualBox::new`. For a box that clips its content, `rect` is
  the clip edge (padding box).

## Coordinates and pixels

`css_to_device_rect` is the single CSS-to-device conversion. The start is
floored, the end is ceiled, so the result encloses the CSS area; then it is
clamped to the image. A tolerance of 1e-4 device pixels absorbs float noise.
Tested at dpr 1.0, 1.5 and 2.0. Invalid dpr, empty or non-finite rects and
rects entirely outside the image give `None`.

## Backdrop sampling

`sample_backdrop(view, css_rect, dpr, canvas)` returns `a11y_dom::Backdrop`:
one WCAG relative luminance per sample, alpha composited over `canvas`,
row-major. A 1 device pixel inset skips border lines (not applied when
nothing would remain); large boxes are strided to at most 4096 samples
(`SampleOptions`). The package does not judge contrast itself: `a11y-rules`
judges median and 40th percentile of the ratios, and a second implementation
here would drift. Luminance, ratio and compositing come from
`a11y_dom::Color`.

## Rules

| Rule | WCAG | Outcomes | Needs | `NotRun` when |
|---|---|---|---|---|
| `visual/text-overlap` | 1.4.4, 1.4.12 | Review | boxes | no boxes: `CapabilityMissing`; fewer than two text boxes: `NotApplicable` |
| `visual/viewport-overflow` | 1.4.10 | Fail at viewport <= 320 px; Review for images and wider viewports | boxes | no boxes: `CapabilityMissing`; unusable viewport: `Errored` |
| `visual/container-clipped` | 1.4.4, 1.4.12 | Review | boxes | no boxes: `CapabilityMissing`; no text in a clipping container: `NotApplicable` |
| `visual/target-size-minimum` | 2.5.8 | Fail; Review where an exception stays open | boxes | no boxes: `CapabilityMissing`; no interactive box: `NotApplicable` |
| `visual/fixed-obscures-content` | 2.4.11, 2.4.12 | Review | boxes | no boxes: `CapabilityMissing`; no fixed/sticky box: `NotApplicable` |
| `visual/blank-viewport` | none (best practice) | Review | screenshot | no screenshot: `CapabilityMissing`; unusable screenshot or dpr: `Errored` |
| `visual/broken-image-box` | none (best practice) | Review | boxes, screenshot | missing input: `CapabilityMissing`; no image box: `NotApplicable` |
| `visual/text-edge-clip` | 1.4.4, 1.4.12 | Review | boxes, screenshot | missing input: `CapabilityMissing`; no clipping text box: `NotApplicable` |
| `visual/regression` | none (best practice) | Review | two screenshots | no baseline: `CapabilityMissing` (via `baseline_report`, not `run`) |

Every rule always appears in `rule_runs`. Only `visual/viewport-overflow` and
`visual/target-size-minimum` can `Fail`; `Meta::may_fail` declares it and a
test enforces it.

### Details worth knowing

- **Overlap:** sweep-line over x with an active list, y checked only for the
  active set; ancestor/descendant pairs (via `parent_id`) and fixed boxes are
  skipped. An overlap over 15% of the smaller box is reported; 50% or more gets
  severity High. Always Review: a box is a rectangle, the text in it is not.
- **Viewport overflow:** 1.4.10 forbids horizontal scrolling at 320 CSS px, and
  allows it for two-dimensional content. Hence Fail only at <= 320 px and not
  for images. Boxes inside a clipping container that ends inside the viewport,
  fixed boxes and children of an already reported box are not reported.
  1 px tolerance.
- **Target size (2.5.8):** an undersized target (< 24 px in either dimension)
  passes when a 24 px circle around its centre touches no other target and no
  circle of another undersized target. Touching without crossing counts as
  not crossing (as in `a11y-rules`). Exceptions from the Understanding text:
  *inline* (`in_running_text`), *user agent control* (`native_control`),
  *essential* (`essential`) are set by the host; *equivalent* is computed:
  another target with the same destination document (fragment stripped,
  fragment-only links excluded) has the full size. When a target is
  inline-level (`inline_level`) and the host did not confirm "in a sentence",
  the inline exception stays open and the finding is Review. The spacing and
  size checks are exact geometry; the exceptions can only be as good as the
  flags the host sets, in particular `destination` for links.
- **Blank viewport:** more than 98% of sampled pixels within 3 per channel of
  the most common colour, and no text or image box shows anything else.
  The second condition spares a plain page with one small heading.
- **Broken image:** image boxes of at least 32 x 32 CSS px, at least half
  inside the image, whose pixels spread at most 2 per channel. A genuinely flat
  placeholder triggers it too, hence Review.
- **Text edge clip:** only the right and bottom clip edges (text starts at the
  left/top edge by design). A strip of `round(dpr)` device pixels with ink on
  3% to under 90% of its pixels; a solid line is a border, not a cut glyph.
  Ink means "farther from the background than half the text colour's
  distance". Not judged without `text_color` or when the box is not fully in
  the image.

## Baseline policy

`compare_baseline(Option<RgbaView>, RgbaView, &BaselinePolicy)` returns
`BaselineVerdict::{Match, Regressed { diff_ratio, ssim, clusters },
DimensionChanged { baseline, current }, MissingBaseline}`; both types are
serde-capable. The verdict regresses when `diff_ratio > max_diff_ratio` or
`ssim < min_ssim`. Named `IgnoreRegion`s apply to both measures (for the
SSIM they are painted black in copies of both images). Defaults (0.1% pixels,
SSIM 0.99, colour threshold 0.1, cluster distance 8) are a starting point.
`baseline_report` turns a verdict into a `Report`: Review finding for
`Regressed` and `DimensionChanged`, `NotRun::CapabilityMissing` for a missing
baseline (nothing was compared, so it is not a match). Loading and storing
baselines stays with the host.

## Texts and determinism

English by default; `Locale::De` with feature `de` (default). Identifiers,
outcomes and WCAG references do not depend on the locale. Output order is
fixed (rule order, then box order); no hash-map iteration reaches the report.

## Evidence: rule, fixture, real corpus

The repository has no screenshot or box-geometry corpus. Each fixture in
`tests/rules.rs` models one concrete situation. The last column states what
exists in the repository; "related" means a DOM-level case in `corpus/` for
the same situation that `a11y-rules` checks without pixels or boxes. No
geometry capture of these pages has been made.

| Rule | Fixture (`tests/rules.rs`) | Real-corpus evidence |
|---|---|---|
| `visual/text-overlap` | `text_overlap_flags_title_running_into_price`: product card title and price at 200% text size | pending |
| `visual/viewport-overflow` | `viewport_overflow_fails_at_320`: fixed 480 px promo banner at 320 px | pending |
| `visual/container-clipped` | `container_clipped_flags_text_taller_than_its_badge`: 20 px badge with `overflow: hidden` | related: `corpus/visual_text_spacing_clipped.html` (`text-spacing/clipped`); geometry capture pending |
| `visual/target-size-minimum` | `target_size_fails_for_adjacent_16px_buttons`, `..._equivalent_exception_uses_the_destination`, `..._circle_touching_a_large_target_fails` | related: `corpus/target_size_equivalent.html`, `corpus/target_size_hidden_neighbours.html` (`targets/size`); geometry capture pending |
| `visual/fixed-obscures-content` | `fixed_header_covering_links_is_review`: fixed header over links | related: `corpus/interaction_focus_obscured.html` (`focus/obscured`); geometry capture pending |
| `visual/blank-viewport` | `blank_viewport_flags_an_all_white_screenshot`: white screen after a script error | pending |
| `visual/broken-image-box` | `broken_image_box_flags_a_flat_image_and_spares_a_real_one` | pending |
| `visual/text-edge-clip` | `text_edge_clip_flags_glyph_pixels_at_the_clip_edge`: clipped one-line tile title | pending |
| `visual/regression` | `tests/baseline.rs` | pending |

Until a rule has a captured case (screenshot plus boxes from a real page), its
thresholds are reasoned from the cited norms, not calibrated.

## What the package does not do

- No contrast verdict from pixels; only the samples for `a11y-rules`.
- No scrolling, focusing or other page interaction; `fixed-obscures-content`
  sees one scroll position and cannot say what a real Tab press would scroll
  into view.
- No file, git or network logic, no PNG handling (use `pixel-diff`'s `png`
  feature in the host), no score (`audit-score`).
