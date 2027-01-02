---
title: "a11y-dom"
description: "The document abstraction with capability tiers that all rules run over."
order: 4
---

The abstraction over the document: a DOM-shaped tree as a trait, plus
capability tiers. This lets the same rule run over a parsed HTML tree,
over a browser AX tree and over the live page.

## Status

On [crates.io](https://crates.io/crates/a11y-dom), versioned in lockstep with `a11y-report`,
`accname` and `a11y-rules`. Used by `accname`, `style-cascade`, `a11y-rules`, `a11y-static`,
`a11y-wasm` and the hosts auditmysite, astro-post-audit and Relief; auditmysite builds a tree
from CDP data out of it in `dom_document.rs`.

## Structure

```mermaid
flowchart TB
  subgraph tiers["Capability tiers"]
    d["Document\n(structure: elements, attributes, children)"]
    s["Semantics\n(computed role, name, state)"]
    r["Rendering\n(layout, visibility, colors)"]
  end
  d --> s --> r
  arena["Arena / ArenaBuilder\n(own tree storage for tests and parsers)"] -.implements.-> d
  host["Host adapter\n(CDP, scraper, live page)"] -.implements.-> d
```

## Public surface

| Type | Purpose |
|---|---|
| `Document` | the minimum: tree, elements, attributes |
| `Node::document_identity` | a process-wide unique number of the node's document, never reused, so that caches per `NodeId` can tell documents apart (`style-cascade`). Default `None`; `Arena` and the parse tree adapter state one. A host with its own tree takes numbers from `1 << 63` upwards from its own counter |
| `Semantics`, `Rendering` | tiers a host offers only if it really has the data |
| `Rendering` host measurements | default methods, `None` = not measured: `layout`, `finite_animation_s` (#359: active duration of the longest finite animation that starts by itself), `scroll_overflow_px`, `visually_hidden`, `generated_images` (#273), `sampled_backdrop`, `frame_reachable` (#132), `box_transform` (#134), `paste_probe` (#133), `focus_cover` (#135), `text_spacing_clip` (#136), `media_playback`, `generated_text` and `text_transform` (#435) |
| `GeneratedText`, `PseudoElement` | the text `content` inserts at `::before` or `::after`, via `Rendering::generated_text()` (default `None` = not measured): `Absent` (measured, no text), `Undetermined` (there is a pseudo-element, its text cannot be read, e.g. `counter()`) or `Text` with the alternative text or else the visible text, its `text-transform` and whether it is set apart. Only for pseudo-elements the browser renders. `::marker` is not covered yet |
| `TextTransform` | computed `text-transform` of an element, for its own text nodes, via `Rendering::text_transform()` (default `None`): `None`, `Uppercase`, `Lowercase`, `Other` |
| `BoxTransform` | computed `transform` and `rotate` of an element as strings, via `Rendering::box_transform()` (default `None`); a method instead of two `ComputedStyle` fields because new fields on that non-`non_exhaustive` struct break hosts that build it as a literal |
| `MediaPlayback` | an `<audio>`/`<video>` after load: `paused`, `muted`, `duration_s` (infinite for a stream) and `has_audio`, each optional; via `Rendering::media_playback()` (default `None`). The host allows autoplay with sound, or every medium would stand still |
| `PasteProbe` | raw observations of a synthetic paste event at a password or code field (`cancelled`, `inserted`), via `Rendering::paste_probe()` (default `None`); the host runs it as an opt-in pass because it executes page handlers and writes `value` |
| `FocusCover` | after the host focused and scrolled a control: sample `points`, how many are `covered` by a fixed or sticky foreign element painted above it, and the `blocker`; via `Rendering::focus_cover()` (default `None`); the host records how it scrolled |
| `SpacingClip` | the model for text spacing: one fact per element, taken twice (`before`, `after` the host applied the 1.4.12 override): whether it clips its own text through hidden overflow; via `Rendering::text_spacing_clip()` (default `None`). The host injects the override, measures, removes it, and reports whether injection worked (`None` otherwise) |
| `Layout` | layout information for heuristic rules, via `Rendering::layout()` (default `None`) |
| `Arena`, `ArenaBuilder`, `ArenaNode` | ready-made implementation for tests and parser-based hosts |

## Parse tree adapter

With the optional feature `html5-parser`, `html5_parser::Document` itself
implements `Document` (handle type `Html5Node`), so a host can run rules
over the parse tree without copying it into an `Arena`. Comments and
doctype are skipped. The content of a `<template>` is inert and not part of the
tree; with `shadowrootmode="open"` or `"closed"` (declarative shadow root) it
appears as children of the `<template>` element. `document_order` walks the
tree because the parser's node ids follow allocation order. The feature is off
by default.

## Arena

The first node pushed into an `ArenaBuilder` is the root. Further top-level
nodes are counted but not reachable from it, and `root()` panics on an empty
arena.

## Dependencies

Downward: nothing except `html5-parser` (optional, feature `html5-parser`). Upward: `accname`,
`a11y-rules`, host adapters.

## Limits

A tier is a promise about **availability**, not about quality. A host that
offers `Rendering` promises layout data — not that it is correct. If a tier
is missing, the rules built on it return `NotRun`, not "passed".
