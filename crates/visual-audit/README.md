---
title: "visual-audit"
description: "Screenshot and layout geometry audits: backdrop sampling for contrast, overlap, overflow, clipping, fixed layers, visual anomalies and a baseline diff policy."
order: 20
---

# visual-audit

Audits that need a rendered page: an RGBA screenshot plus layout boxes in CSS
pixels. Findings come in the shared `a11y-report` model, so they merge with the
output of `a11y-rules` and `web-checks`.

- **Backdrop sampling:** `sample_backdrop` reads the pixels behind a box and
  fills `a11y_dom::Backdrop` for the contrast rule in `a11y-rules`.
- **Geometry rules:** text overlap, viewport overflow (1.4.10), clipped text,
  fixed elements covering content (2.4.11/2.4.12, needs the paint-order signal
  `top_nodes`). Target size (2.5.8) is `targets/size` in `a11y-rules`.
- **Visual anomalies:** blank viewport, flat image boxes.
- **Baseline policy:** `compare_baseline` decides whether a screenshot differs
  from a stored one beyond a tolerance. No file or git logic.

Only hard, normative geometry may `Fail`; every heuristic reports `Review`. A
rule that could not run (no screenshot, no boxes) is recorded as `NotRun` in
`rule_runs`, never as a pass.

```rust
use a11y_dom::Rect;
use visual_audit::{VisualBox, VisualSnapshot, run};

let snapshot = VisualSnapshot {
    viewport: Rect { x: 0.0, y: 0.0, width: 320.0, height: 640.0 },
    device_pixel_ratio: 1.0,
    screenshot: None, // pixel rules then appear as NotRun::CapabilityMissing
    boxes: vec![VisualBox::new("banner", Rect { x: 0.0, y: 0.0, width: 480.0, height: 80.0 })],
};
let report = run(&snapshot);
assert_eq!(report.summary.fail, 1); // visual/viewport-overflow at 320 px
```

No I/O, no browser types, `#![forbid(unsafe_code)]`, builds for
`wasm32-unknown-unknown`. The feature `de` (default) adds German finding texts.
## Collecting a page (dev tool)

`xtask/collect.mjs` (Node >= 22, no dependencies, not part of the published
crate) renders a URL or file in Chromium over the DevTools protocol and writes
`<name>.<WxH>.png` and `<name>.<WxH>.boxes.json` in the format of
`VisualCapture`:

```text
CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  node xtask/collect.mjs page.html --out out --name page --viewport 320x640,1280x800 --dpr 1
```

`xtask/collect-corpus.sh` renders `tests/corpus/*.html` again. The corpus,
`tests/corpus/observations.json` and the calibration results are described in
the package page.

Details: [`docs/packages/visual-audit.md`](../../docs/packages/visual-audit.md).
