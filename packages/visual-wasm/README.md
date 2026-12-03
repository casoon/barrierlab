# @casoon/visual-wasm

The visual audit of [barrierlab](https://github.com/casoon/barrierlab) as WebAssembly, for the
browser, extensions and Workers: backdrop sampling for contrast, layout and pixel audits, baseline
diffs and overlays on the raw RGBA of a canvas. The package translates, it does not judge: the
checks live in the Rust crates `visual-audit`, `pixel-diff` and `visual-evidence`. Reports come in
the shared `a11y-report` model, the same as `@casoon/a11y-wasm`.

```sh
npm i @casoon/visual-wasm
```

No PNG codec and no SHA-256 in the bundle (about 100 KiB gzip): the browser hands over RGBA8
directly. Load the module only when the user asks for the visual check; it does not touch the
start-up of `@casoon/a11y-wasm`.

```js
import init, { VisualScan, runAuditGeometry } from "@casoon/visual-wasm";
await init(); // in Node: initSync({ module: readFileSync(...) })

const image = ctx.getImageData(0, 0, canvas.width, canvas.height);
const scan = new VisualScan(image.width, image.height, devicePixelRatio, new Uint8Array(image.data.buffer));

// Backdrop luminances per CSS rect: number[] or null (not determinable)
const backdrops = scan.sampleBackdrops(new Float32Array([x, y, w, h, /* ... */]));

// Visual audit from flat columns; flags is a bit mask (see the crate README)
const report = scan.runAudit(
  0, 0, innerWidth, innerHeight,
  nodeIds, parentIdx, rectsXywh, flags,
  new Int32Array(),                       // text colours, optional
  topNodeCounts, topNodeIdx,              // paint order from elementsFromPoint; empty = fixed-obscures not run
);

// Without a screenshot (tainted canvas): the pixel rules are `not_run: "capability_missing"`
const geometryOnly = runAuditGeometry(0, 0, innerWidth, innerHeight, nodeIds, parentIdx, rectsXywh, flags, new Int32Array(), new Int32Array(), new Int32Array());

// Baseline and overlay
const { outcome, report: regression } = scan.diffAgainst(baselineRgba, bw, bh, 0.1, new Float32Array());
const marks = scan.renderOverlayLayer(JSON.stringify([{ x, y, width, height, badge: 1 }]));
overlayCtx.putImageData(new ImageData(new Uint8ClampedArray(marks), image.width, image.height), 0, 0);
```

Columns whose lengths contradict each other, unknown flag bits and non-finite numbers throw an
`Error`. A report entry with `not_run` is not a pass.

- [API, flag bits and coordinates](https://github.com/casoon/barrierlab/blob/main/crates/visual-wasm/README.md)
- [Documentation](https://casoon.github.io/barrierlab/docs/packages/visual-wasm/)
- [Source](https://github.com/casoon/barrierlab/tree/main/packages/visual-wasm)

## Verify

Releases are built in GitHub Actions and published with npm provenance:

```sh
npm audit signatures
```

## License

MIT
