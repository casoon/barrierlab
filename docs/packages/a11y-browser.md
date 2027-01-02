---
title: "a11y-browser"
description: "The DOM collector for a11y-wasm: reads a live page and hands it to the rules."
order: 27
---

`@casoon/a11y-browser` is the browser side of [`a11y-wasm`](a11y-wasm.md): it reads a live DOM
into the arena the rule engine expects, runs the rules and returns the report. It is a pure
TypeScript package with no Rust crate and no WASM of its own. The page is read, not changed: the
inspected subtree is not mutated, and a rule that did not run is reported as not run, never as
passed.

## Status

npm package `@casoon/a11y-browser`, published since 0.1.0. Released like the other npm packages
(tag prefix `a11y-browser-npm-v` in `release-npm.yml`, npm Trusted Publishing,
[Releases](https://github.com/casoon/barrierlab/blob/main/docs/releasing.md)); 0.1.0 was published by hand and carries no provenance. The code was moved
here from the LiveAudit repository so that LiveAudit, astro-webvitals and other tools share one
collector; comments in the sources still refer to LiveAudit decisions.

## Structure

```mermaid
flowchart LR
  dom["live DOM"] --> col["collect: arena + shadow roots"]
  dom --> probes["probes, rendering, media"]
  col --> scan["scan"]
  probes --> scan
  scan --> wasm["@casoon/a11y-wasm: rules"]
  wasm --> rep["Report per document"]
  scan -. "same-origin iframe" .-> scan
  live["live: debounced subtree re-scan"] --> scan
  vis["visual-entry (optional)"] --> vw["@casoon/visual-wasm"]
```

## Public surface

One entry per module (`@casoon/a11y-browser/<entry>`), ESM with `.d.ts`:

- `scan`: `scan(root?, options?)` returns a `ScanResult` with one `DocumentScan` per document
  (`report`, `idToElement`, `elementToId`, `untested`); `elementOf` maps a finding back to its element.
- `collect`: the collector alone. `live`: `watch(start, root, onUpdate, options?)` re-scans only the
  changed subtree. `media`: measurement of autoplaying media. `taborder`: the effective tab order.
  `weight`: page weight, timings and layout shift. `report`: the report types.
- `visual`, `visual-entry`: visual checks on top of `@casoon/visual-wasm`.

`@casoon/a11y-wasm` is a dependency and must be initialised by the host before `scan`.
`@casoon/visual-wasm` is an optional peer dependency: only `visual-entry` imports it at runtime.

## Building

`packages/a11y-browser/build.mjs` runs `tsc` (ESM `.js` and `.d.ts` into `dist/`;
`rewriteRelativeImportExtensions` turns the `.ts` imports of the sources into `.js`), so consumers
need no TypeScript stripping. `npm test` runs the jsdom tests against the sources
(`node --test --experimental-strip-types`); `npm run typecheck` checks the types.

## Dependencies

Runtime: `@casoon/a11y-wasm`. Optional: `@casoon/visual-wasm`. Upward: LiveAudit, astro-webvitals.

## Limits

- A scan sees the page at one moment, at one window size. Cross-origin iframes are listed as
  `untested`.
- Geometry is measured only where a rule reads it: tab stops, pointer targets, open modals and
  images inside targets. All boxes are document coordinates; scroll containers inside the page are
  not unrolled.
- `::before` and `::after` are read only with `rendering: true` and only where their text can enter
  a name or description: in links, buttons, headings, labels, legends, captions, `<th>`, elements
  with a role named from content, and targets of `aria-labelledby`/`aria-describedby`. Each such
  element costs two more `getComputedStyle` calls. Data cells and rows are not measured, nor are
  form fields and replaced elements. `counter()`, quotes and unknown `content` values are passed on
  as "cannot be determined"; `::marker` is not read.
- The focus measurement (`focus: true`) and the focus probe move the focus and run the page's
  `focus` and `blur` handlers; they are off by default.
- The visual check compares what a screenshot of the window shows. Pixel rules say nothing about
  content outside it.
