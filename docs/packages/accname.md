---
title: "accname"
description: "Accessible name computation per WAI-ARIA, checked differentially against Chrome."
order: 9
---

Accessible Name and Description Computation per WAI-ARIA (accname 1.2) and
HTML-AAM, generic over `a11y-dom`. The entry point for everything that needs a
name.

## Status

On [crates.io](https://crates.io/crates/accname), versioned in lockstep with the other three
a11y crates. Checked differentially against Chrome: auditmysite has
`accname-diff` for this; on the first corpus 381 of 395 names matched, and
the deviations all came from `contents` — the dominant cause was CSS
`text-transform`, which Chrome applies to the name. `name_rendered` applies it since #435
if the host measures it; that comparison has not been repeated.

## Structure

```mermaid
flowchart LR
  doc["Document\n(a11y-dom)"] --> idx[IdIndex]
  idx --> nm["name()"]
  doc --> nm
  nm --> steps["Step sequence per accname 1.2:\naria-labelledby → aria-label →\nHTML label → contents → title"]
  doc --> rl["role(), implicit()"]
  rl --> nm
  nm --> out["Name as String"]
  doc --> ds["description()"]
```

## From an HTML string

[`a11y-dom`](https://crates.io/crates/a11y-dom) implements its document trait for
the parse tree of [`html5-parser`](https://crates.io/crates/html5-parser), so
static HTML needs no browser and no copy of the tree:

```toml
[dependencies]
a11y-dom = { version = "0.33", features = ["html5-parser"] }
accname = "0.33"
html5-parser = "0.6"
```

```rust
use a11y_dom::{Node, elements};
use accname::{IdIndex, description, name, role};

fn main() {
    let doc = html5_parser::parse(
        r#"<span id="s">Street</span>
           <input aria-labelledby="s" aria-describedby="h">
           <p id="h">Including the house number</p>
           <button></button>"#,
    )
    .document;
    // Not `doc.root()`: that is the parser's document node.
    let ids = IdIndex::build(a11y_dom::Document::root(&doc));

    for element in elements(&doc).filter(|e| matches!(e.local_name(), "input" | "button")) {
        println!(
            "<{}> role={} name={:?} description={:?}",
            element.local_name(),
            role(element).unwrap_or("-"),
            name(element, &ids),
            description(element, &ids),
        );
    }
}
```

```text
<input> role=textbox name=Some("Street") description=Some("Including the house number")
<button> role=button name=None description=None
```

A longer form, with an image inside a label and an icon button, is in
`crates/accname/examples/from_html.rs`
(`cargo run -p accname --example from_html`).

### What the result can and cannot say

The result is what the markup alone yields. Nothing is laid out, styled or
scripted:

- `display: none` and `visibility: hidden` are not seen, so text hidden that way
  still counts. Only `hidden` and `aria-hidden="true"` exclude content.
- Every child is set apart by a space, inline elements included.
- `::before`/`::after`, CSS counters, `text-transform`, values set by script and
  shadow DOM built by script are missing.
- `None` means that no name follows from the markup, not that a browser exposes
  none. A name is what a screen reader is given, not what it says.

A host that has computed styles can call `name_rendered` instead of `name`.

### Where it was checked

`tests/wpt.rs` runs the web-platform-tests cases `accname/name/*.html`
(19 files, 489 cases): 441 pass, 48 are listed with their test names in
`tests/wpt_known_failures.txt`. That run calls `name_rendered` with a test host
that knows `display`, `visibility` and `text-transform` from the `style` attribute,
user-agent defaults, and the `::before`/`::after` rules of one file, transcribed by
hand. It therefore says nothing about `name` on raw HTML, and the corpus
does not check `description` or `role`.

## Public surface

| Entry | Purpose |
|---|---|
| `name`, `description` | the two computations |
| `role`, `implicit`, `allows_name_from_content`, `name_is_prohibited` | role knowledge the step sequence needs |
| `IdIndex` | resolution of `aria-labelledby`/`aria-describedby` without repeated tree searches |

## Conformance corpus

The web-platform-tests cases `accname/name/*.html` are vendored under
`crates/accname/tests/corpus/wpt` (`xtask/vendor-wpt-accname.sh`, BSD-3-Clause,
origin in `UPSTREAM.md`) and run by `tests/wpt.rs`: every element with
`data-expectedlabel` is one case. Failures from documented gaps
(CSS counters, `::marker`, `text-transform: capitalize`, `<style>` blocks, values set by script, shadow DOM built by script) are listed in
`tests/wpt_known_failures.txt`; the test fails both for an unlisted failure and
for a listed case that now passes (`WPT_BLESS=1` regenerates the list).

## Mutations

`tests/mutations/steps.toml` lists targeted mutations of the name computation (hidden
nodes and the `aria-labelledby` exception, cycle guard, `aria-label`, native labels,
embedded control values, content walk and separators, description, role lists and
presentational-role conflict). Each entry names its killer in `killed_by`: the unit
tests (`lib:`), `test:wpt`, `test:rendered` or `test:steps` (the step-by-step cases in
`tests/steps.rs`); entries that change nothing observable are `equivalent` with a reason.
`xtask/mutate.py crates/accname` runs them. Not part of CI; run it before changing the
step sequence.

## Dependencies

Downward: `a11y-dom`. Upward: `a11y-static`, `a11y-wasm`, hosts with document-based
collection; `a11y-rules` uses it in its tests.

## Limits

`name()` sees no CSS: `text-transform`, `::before`/`::after` and the
browser's visibility rules are not modeled. A space therefore always separates the parts
of a name, even for inline elements:
`<abbr>EU</abbr>-Arktis` yields "EU -Arktis", Chrome "EU-Arktis". Only
what carries `hidden` or `aria-hidden="true"` counts as hidden. A decision based on the
tag was tried in 0.11.1 and reverted in 0.11.2 — on real pages
`<span>` is often a block element via CSS (auditmysite corpus: 450 new
deviations against 5 fixed).

Hosts with computed styles ([`Rendering`](a11y-dom.md), tier 3) call
`name_rendered(doc, node, ids)`. There, children with `display: inline`
or `contents` attach directly, all others and replaced elements (`img`, `svg`, …)
are set apart, `<br>` always separates; `display: none` (also on an
ancestor) and `visibility: hidden` hide content — a `<label>` hidden this way
also no longer names its field — except for an explicit
reference via `aria-labelledby`. The host must supply the whitespace text nodes
— CDP `DOM.getDocument` omits them, `DOMSnapshot` does not. In the
auditmysite corpus (35 pages) this leaves one real deviation pattern instead of
six.

Two more host measurements are optional; without them names stay as described above:

- **Generated text** (`Rendering::generated_text`): the text of `::before` and `::after`
  joins the content of its element, without an added space unless the pseudo-element is
  not inline. The alternative text of `content: … / "…"` replaces the visible text; images
  without one contribute nothing. What the host reports as undetermined is left out, not
  guessed.
- **`text-transform`** (`Rendering::text_transform`): `uppercase` and `lowercase` change
  the text as browsers do; alternative text is not transformed. The text stays as in the
  source where the result is not certain: other values such as `capitalize`, languages
  with casing rules of their own (`az`, `ba`, `crh`, `el`, `ga`, `hy`, `lt`, `tr`, `tt`),
  and a `Σ` in lower case. Without `lang` the Unicode default mapping applies.

Below `display: none` there is neither, so a hidden `aria-labelledby` target gives its
source text. Still open: CSS counters and quotes in `content`, and `::marker`.
Whether meaningful text belongs in `content` at all is a different question, which
`css/generated-content` in `a11y-rules` raises.

The content of a `<label>` is computed like any name from content, so image
alternatives, `aria-label` and embedded control values count and hidden content
does not. An element whose role prohibits naming gets no name at all, not even
from `aria-labelledby` or `title`; its `title` is then the description. Only
ASCII white space is collapsed, so a no-break space stays in the name.

`<dt>` (role `term`) gets no name from content: `term` is listed neither in
ARIA 1.2 nor in the ARIA 1.3 draft under "name from content", and in the draft
explicitly under "name prohibited". Chrome nevertheless names `<dt>` from its
content — an expected deviation. Where a host has native values (Chrome via CDP),
these are to be marked separately — not silently swapped for this package's own
computation.
