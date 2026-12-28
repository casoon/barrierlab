---
title: "stylesheet-parse"
description: "Reading stylesheets per CSS Syntax Level 3 and CSS Nesting: rules, at-rules, declarations, flattened with their @media context."
order: 6
---

Reads raw CSS text into rules, at-rules and declarations and flattens them —
through `@media`, group rules and nesting — into style rules with
resolved selectors and their context. It evaluates nothing: no
cascade, no selector matching, no evaluation of media queries.

## Status

On [crates.io](https://crates.io/crates/stylesheet-parse). Used by `a11y-rules`,
`style-cascade`, `a11y-static`, auditmysite and astro-post-audit; `a11y-rules`
checks stylesheet rules (`outline: none` on `:focus`,
`prefers-reduced-motion`, media queries on orientation,
`text-align`/`line-height`). The hosts pass the text in: auditmysite
from the browser's stylesheets, astro-post-audit from `dist/*.css` and
`<style>`.

Tested on 337 real stylesheets from 48 pages (24 MB) as well as on Bootstrap
5.3.3 and Tailwind 2.2.19 (3.6 MB): no panic, about 0.1 s per MB in the
release build.

## Structure

```mermaid
flowchart LR
  css["CSS text"] --> tok["Tokenizer\n(css-tokenize)"]
  tok --> parse["Parse algorithms\nCSS Syntax §5"]
  parse --> raw["raw tree\n(token ranges)"]
  raw --> conv["Classification\nStyle · Media · Keyframes · Group · Other"]
  conv --> sheet["Stylesheet"]
  sheet --> flat["style_rules() / keyframes()\nnesting resolved, context outside → inside"]
```

## Public surface

| Entry | Purpose |
|---|---|
| `parse_stylesheet` | text → `Stylesheet`; never fails |
| `Stylesheet`, `Rule` and the rule types | the tree as it stands in the source |
| `Declaration` | name (lowercase), value (serialized, without `!important`), `important`, `position` |
| `Position` | line and column (from 1, column in Unicode scalar values) and byte offset in the source as given |
| `Stylesheet::style_rules` | every style rule flattened, as `Scoped` with `Context` |
| `Stylesheet::keyframes` | every `@keyframes` rule with `Context` |

Nesting: `&` at the start of a selector is replaced by the parent selector
(by `:is(a, b)` if there are several), elsewhere by `:is(parent)`, and a
selector without `&` is treated as `& selector`. A type selector after `&` moves
to the front (`&div` → `div:is(parent)`). Declarations directly in a
nested `@media` apply to the parent selector.

## Source positions

`StyleRule::position` is the start of the selector list, `Declaration::position` the start of the
property name; `Scoped` carries the rule's. The units are those of
`a11y_report::SourcePosition`; LF, CRLF, CR and form feed end a line. Rules and declarations built
by hand (`StyleRule::new`, `Declaration::new`) have `None`. The `&` rule made of declarations in a
nested at-rule sits at its first declaration. A leading U+FEFF is skipped as a byte order mark:
lines and columns start behind it, byte offsets count it.

`Stylesheet::source` is the name a host gives the sheet; `parse_stylesheet` leaves it empty.
`StyleRule::source` overrides it for a rule from another file —
`style_cascade::expand_imports` sets it to the URL of the `@import`.

`==` compares content only: `position` and `source` are ignored.

```rust
let mut sheet = stylesheet_parse::parse_stylesheet("p {\n  color: red\n}");
sheet.source = Some("main.css".into());
let at = sheet.style_rules()[0].declarations[0].position.unwrap();
assert_eq!((at.line, at.column, at.byte_offset), (2, 3, 6));
```

## Dependencies

Downward: `css-tokenize`. Upward: `a11y-rules`, `style-cascade`,
`a11y-static`.

## Limits

- **Serialized, not original.** Values and selectors are rebuilt from the
  tokens: whitespace collapsed, comments gone, numbers compact (`.5` → `0.5`,
  `1.0` → `1`), strings always with `"`. Re-tokenized they yield
  the same tokens; the details are in the package's README.
- **No selector validation.** Only what no grammar can match is discarded:
  erroneous tokens, empty entries in a selector list. Whether a
  selector is otherwise valid is not decided by the package.
- **Unknown at-rules** end up as `Other`; rules inside their block are missing —
  a browser does not apply them either.
- **Limits against malicious input:** blocks deeper than 128 levels are
  dropped, as are resolved selectors over 64 KiB.
