---
title: "a11y-static"
description: "Browser-free audit of static HTML: HTML text plus fetched stylesheet texts in, one Report out."
order: 12
---

Turns "HTML text and the stylesheet texts the host fetched" into an `a11y-report` `Report`,
so a host only fetches and prints. It replaces the glue that tools otherwise write by hand:
parse tree to `Semantics` via `accname`, `Rendering` over `style-cascade`, stylesheet
discovery, and the right order of `run_full` and `run_stylesheets`.

## Status

On [crates.io](https://crates.io/crates/a11y-static). Used by barrierlab-cli (not yet
published), which leaves the whole chain to it. auditmysite and astro-post-audit still wire
`accname` and `style-cascade` themselves.

## Structure

```mermaid
flowchart LR
  html["HTML text"] --> page["Page\nhtml5-parser tree"]
  page --> refs["stylesheet_refs\nlink · style"]
  refs -. "host fetches" .-> sheets["Sheet texts"]
  page --> host["internal host\naccname · style-cascade"]
  sheets --> host
  host --> rules["a11y-rules\nrun_full + run_stylesheets"]
  rules --> report["Report + input notes"]
```

## Public surface

| Item | Purpose |
|---|---|
| `audit(html, sheets, env)` | one call: parse and audit, English texts |
| `Page::parse(html)` | the parsed document |
| `Page::stylesheet_refs()` | `StylesheetRef::Link { href, media }` and `Inline { css, media }`, in document order |
| `Page::audit(sheets, env, locale)` | runs all rule tiers and the stylesheet rules, adds input notes |
| `Page::evaluate(sheets, env, locale)` | opt-in: outcomes per target, see [Evaluations per target](#evaluations-per-target) |
| `Sheet::new(source, css)` | a fetched sheet; `source` is the `href` of the link, verbatim |
| `Sheet::failed(source, reason)` | a sheet the host could not fetch; `reason` becomes the note detail |
| `Sheet::inert(source)` | a sheet the host declares as without effect on styles (a web-font stylesheet); an `@import` it answers is dropped, nothing stays undetermined |
| `Sheet::with_media(m)`, `Sheet::with_imports(v)` | the `media` of the link it answers; the sheets it `@import`s |
| `Sheet { source, css, media, failure, imports, inert }` | the fields behind these; `#[non_exhaustive]`, build through the constructors |
| `Environment`, `Locale` | re-exported from `style-cascade` and `a11y-rules` |
| feature `de` | German finding texts |

## Behaviour

- **Discovery.** `<link>` counts with the `rel` token `stylesheet`, without `alternate`, without
  `disabled`, with a non-empty `href`. Every `<style>` counts. Elements inside `<template>` do not.
- **Media.** A `media` attribute wraps the sheet's rules in `@media`; the cascade decides against
  the `Environment`.
- **Matching.** A `<link>` is answered by the `Sheet` with the same `href` and `media` (media
  compared trimmed, ASCII case-insensitive). A `Sheet` without `media` answers any link with that
  `href`; an exact match wins over it. Two links with the same `href` and different `media` each
  need their own `Sheet`.
- **URLs.** `source` is the URL as written; resolving it against the page URL, fetching, and policy
  (size, scheme, redirects) are the host's job. The crate does no I/O and no URL resolution.
- **Imports.** The crate does not follow `@import`. A host that loads imported sheets puts them in
  `Sheet::imports` (matched by `source` equal to the URL in the `@import`, nested to any depth,
  cycles stop at 16 levels or on repetition); the import is then replaced by the imported rules, in
  place, wrapped as the import says: `layer` / `layer(x)` puts the rules in that cascade layer
  (Cascade 5 §6.4.1), `supports()` and a media list become `@supports` and `@media` (see
  `style_cascade::Import`). For an `@import` in an inline `<style>` the top-level `sheets` are
  searched.
- **Web-font imports.** `@import url(https://fonts.googleapis.com/…)` of a sheet that only holds
  `@font-face` would leave every colour undetermined. The host, which knows (or decides), answers it
  with `Sheet::inert(url)` in `Sheet::imports` (or the top-level `sheets` for an inline `<style>`):
  the import is dropped, no `StylesheetUnresolved` note, the contrast rules decide. The crate never
  infers this from a URL. `style_cascade::imports_in(css)` lists the imports of a text, if the host
  needs to see them first. The expansion itself is `style_cascade::expand_imports`, public for hosts
  with their own adapter.
- **Missing input.** A `<link>` without a usable `Sheet` gives `InputKind::StylesheetUnavailable`,
  with `Sheet::failure` as detail if the host gave a reason; so does a qualifying `<link>` with
  empty or missing `href` (no subject; it is not in `stylesheet_refs`, there is nothing to fetch).
  An `@import` that stays unresolved gives `InputKind::StylesheetUnresolved` (detail: the import's
  failure reason, if any). While either note is present, the internal host
  claims no colour or background (`display` and `visibility` stay), and no `appearance` other than
  `none`. The contrast rules report `untested` or are recorded as not run, never pass or fail on
  an unstyled page.
- **Not rendered.** `aria-hidden="true"` and `inert` (node or ancestor) make a node ignored;
  `display: none` (including the `hidden` attribute through the UA rules), `visibility: hidden`
  and `collapse` make it not rendered.

## Evaluations per target

`Page::evaluate` takes the same inputs as `Page::audit` and returns `a11y_report::Evaluations`
from `a11y_rules::evaluate_full`: passed, failed, inapplicable, can't tell or untested per target.
Which rules report outcomes so far is listed under
[a11y-rules](a11y-rules.md#evaluations-per-target); all others are `untested`. It is a separate
run, so a host that wants both pays for both; `audit` is unchanged.

```rust
use a11y_static::{Environment, Locale, Page};

let page = Page::parse("<html lang=en><button>Save</button></html>");
let result = page.evaluate(&[], Environment::default(), Locale::default());
for rule in result.summaries() {
    println!("{}: {}", rule.rule_id, rule.outcome.as_str());
}
```

- A missing stylesheet or unresolved `@import` leaves open what is rendered. Rules whose scope is
  not the whole markup then neither pass nor are inapplicable; they become `untested` with the
  note as reason. Failures stay. The document language is not affected.
- Frames are inspected through `srcdoc` only; an `<iframe src>` that the rule targets is `untested`.
- A host that knows its HTML is cut off adds that itself:
  `result.note_input(InputNote::new(InputKind::DocumentIncomplete), |_| true)`.
- Element targets get source positions like findings.

## Source positions

`Page::audit` fills `Location::position` (`SourcePosition`: line and column from 1, byte offset
from 0) on every finding whose `Location::node` names a node, after the rules ran; no rule is
involved. The values come from `html5-parser`: the offset is a byte offset into the text handed to
`parse`, and for an element it is the `<` of its start tag. The column counts characters (not
bytes) since the last line break; CRLF and lone CR count as one line break, and the offset still
refers to the original text. Tests over a document with multi-byte text and with CRLF check that
the offset points at the offending tag for `images/alt-missing`, `links/name-missing` and
`buttons/name-missing`.

`Location::end` is filled from the same source: for an element it is the position just past the
closing `>` of its **start tag** (exclusive), so `position..end` spans the start tag. It is **not**
the end of the whole element: the content and the end tag are not covered. It stays empty for a
finding on a text node. A node the parser synthesized takes the `end` of the same ancestor it takes
its position from. An `end` is only set together with the position this pass writes.

Findings that get **no** position:

- Findings on a node the parser synthesized (implied `<html>`, `<head>`, `<body>`, `<tbody>`) take
  the position of the nearest ancestor that exists in the source (an implied `<tbody>` points at
  its `<table>`); with no such ancestor (an implied `<html>`) they stay empty.
- Findings without a node (none seen from the current rules; the stylesheet and page rules name
  the root element).

Page-level findings (document language, title, stylesheet rules) name the root element, so
their position is that of an explicit `<html>` tag and empty when the source has none. A finding
on a text node points at the start of the text, not at a tag. A position already present is not
overwritten.

## Stylesheet places

Findings of the stylesheet rules that come from a declaration carry it as evidence
`declared_at` (see [a11y-rules](a11y-rules.md#stylesheets)). The source name is the `href` of a
linked sheet or the URL of an `@import`, both as written in the document or the importing sheet.
A `<style>` block has no name: it is `stylesheet n`, counted from 1 over the stylesheets that
could be read, in document order, and its lines count from the start of the block's content.

## Dependencies

Downward: `html5-parser`, `a11y-dom` (feature `html5-parser`), `a11y-report`, `a11y-rules`,
`accname`, `style-cascade`, `stylesheet-parse`. Upward: hosts.

## Limits

- No layout: no box geometry, so rules that need it do not decide (`targets/size` is recorded as
  not run). `Rendering::layout` carries
  only what the cascade knows — `order`, a reversed flex direction, `cursor: pointer`, endless
  animations and, through `Rendering::finite_animation_s`, the length of finite ones, and, for elements the Tab key reaches, whether focus shows an indicator — on
  rendered elements, and nothing when a sheet is missing. The focus answer comes from running
  the cascade a second time with `:focus` for that element (`Cascade::focus_indicator`); an
  author who removes the outline without a replacement gets a failure (F78), anything the
  cascade cannot settle stays unmeasured.
- A sheet supplied for no `<link>` (and no import) is ignored; the host fetches what
  `stylesheet_refs` names.
- Imports are not followed, only the ones the host hands over are applied (`Sheet::imports`, `Sheet::inert`).
- An unresolved `@import` in a sheet that has a `media` condition is treated as unconditional.
