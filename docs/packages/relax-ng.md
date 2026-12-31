---
title: "relax-ng"
description: "RELAX NG in pure Rust: reads compact and XML schemas, simplifies them and validates instances with Brzozowski derivatives, from a tree or from events."
order: 2
---

Reads a RELAX NG schema (compact and XML syntax), simplifies it and validates instances with
Brzozowski derivatives. Norm: the RELAX NG Specification. The core contains no XML parser;
instances come in through the `Element` trait (tree) or as events (`StreamValidator`).

## Schemas in several files

`include` and `external` (`externalRef` in the XML syntax) are read through the caller's
`SchemaResolver`. A referenced file inherits the namespace in force at the reference: the one
`inherit = prefix` names, else the `default namespace` (`ns` in the XML syntax). It applies to names
the file gives no namespace of their own, and the two files may use different syntaxes.

## Streaming validation

`StreamValidator` validates a document from events, without the caller building an `Element`
tree (barrierlab#77). The tree path (`validate`, `Schema::validate`) is built on it: it turns the
`Element` tree into the same events, so there is one implementation of the derivation steps.

```rust
let mut v = schema.stream_validator::<()>(&registry)?; // or StreamValidator::new
v.start_element(name, attributes, namespace_bindings, location)?;
v.text("…")?;           // any number of times, joined up to the next tag
v.end_element()?;
let findings = v.finish()?; // Vec<ValidationError<L>>, empty = valid
```

`findings()` gives the findings so far, for a caller that reports early or stops after enough of
them. Text is checked at the next tag, so a finding about it appears only then.

### Event model

| Event | Derivative step |
|---|---|
| `start_element(name, attributes, bindings, location)` | `startTagOpen` (every way the parent pattern allows a child of that name: its content and what may follow it), then `attDeriv` per attribute (unordered); `startTagClose` is implicit: the child content starts with the remaining pattern |
| `text(&str)` | collected in the frame of the open element |
| next `start_element` / `end_element` | the collected text is derived as **one** text node (`textDeriv`) |
| `end_element` | derive remaining text, then the nullable check (`endTag`); otherwise `MissingContent`. The parent moves on to what may follow the child |
| `finish` | checks that exactly one root element was complete |

Attributes arrive bundled with `start_element`, not as separate events: a pull parser delivers
them with the start tag anyway, and so there is no state "tag open, attributes incomplete".

### Text

- `data`, `value` and `list` need the complete text of a text node. Text is therefore buffered
  per open element and derived only at a child boundary (start or end tag). Consecutive `text`
  calls are one run; joining text across comments stays with the caller (as with
  `Content::Text`).
- Whitespace only (§6.2.7, weak match): next to other children it is not derived. "Next to other
  children" means that an earlier child existed or that a child starts right after it. This is
  the tree path's criterion `child count > 1`, only without looking ahead to the end of the
  element. An element whose only child is a whitespace run is offered that run, and also matches
  a pattern for no content.
- Whitespace is ASCII whitespace, here as in datatypes and in schemas: XML's four characters and the
  form feed, which no XML document can contain. A no-break space is text like any other.
- Text that does not match is `UnexpectedText`, except for whitespace when nothing in the pattern
  asks for text (`wants_text`), identical to the tree path.

### State

One frame per open element: remaining patterns (interned, `Id`), datatype context (namespace
bindings), location, buffered text, child counter. There is more than one remaining pattern only
where the schema allows several elements of the same name with different followers: which of them
a child is shows only in its attributes and content, so what may follow it is decided at its end
tag. Their number is bounded by the schema, not by the nesting depth. In addition the path of element names, the
list of findings and a counter for skipped subtrees. Memory grows with nesting depth, findings,
the length of the longest undivided text run and the pattern interner of the schema, not with the
size of the document. (The interner keeps the distinct patterns that occur and what
was derived from them. An attribute whose content is `text` is derived once per name; for the
others, the memo keeps at most 1,024 distinct values per pattern and attribute name. Mixes of
optional attributes, names under a wildcard and namespace declarations can still be new with every
element. So once the tables take roughly 16 MB, only the patterns the open elements need are kept;
the others are derived again if they come back.)

### Measured

`cargo run --release --example stream_vs_tree -- 1000000 [tree|stream]` validates one generated
document of 1,000,000 `<item id="…">entry …</item>` elements with unique ids against
`element list { element item { attribute id { text }, text }* }`, in a process of its own per
path, and reports the peak heap (counting allocator) and the time.

| Path | Peak heap | Time |
|---|---:|---:|
| Tree, building it included | 184.9 MiB | 0.20 s |
| Push (`StreamValidator`) | < 0.1 MiB | 0.11 s |
| `xmllint --relaxng` (`libxml2`, 35.1 MiB XML file) | 461.5 MiB RSS | 0.34 s |

The tree path (and DOM-based validators such as `libxml2`) pays for the tree in
memory; the push path holds only the open elements. (Before the attribute memo
was capped, the same run peaked at 487 MiB and 302 MiB.)

Moving the tree path onto the push core changed neither number: before and after, median of 10
runs on one machine, the tree run took 0.35 s (building the tree included) and peaked at 185 MiB,
the push run 0.25 s.

Deriving an attribute whose content is `text` once per name halved the push run: before and after,
median of 9 runs on one machine, it took 0.40 s and 0.20 s, and its peak fell below 0.1 MiB.

### Positions

The caller passes `location: Option<L>` per element; `L: Clone`. A finding carries the location
of the element it arises on (attributes, text, `MissingContent`) or of the unexpected child
(`UnexpectedElement`), as in the tree path. The paths are the same `ExpandedName` lists.

### Unexpected elements

An unexpected element yields `UnexpectedElement` and its subtree is skipped (events inside it are
counted, not checked), as in the tree path. The pattern of the parent does not advance.

### Errors in the event stream

An invalid event stream (end tag without start, second root, text outside the root other than
whitespace, `finish` before the end of the root) is a `StreamError`, never a finding and never a
silent success. After it the state is undefined; the validator is discarded. A schema with an
unsupported datatype fails in `new` with `DatatypeError`, as in the tree path.

### Limits

- A single text run is buffered whole.
- To validate another document on the same `StreamValidator` while keeping the compiled derivative
  interner warm, call `StreamValidator::reset` or `StreamValidator::finish_and_reset`. For the tree
  API, `Schema::validator(&registry)` returns a reusable `Validator` that shares its interner across
  `validate` calls. Both `Validator` and `StreamValidator` are `!Send` and `!Sync` (their internal
  derivative interner uses `Rc`), while `Schema`, `CompiledSchema`, and `DatatypeRegistry` are
  `Send + Sync` — in multi-threaded code each worker thread should create its own validator from
  the shared schema.
- No recovery after an unexpected element in the public push API:
  `ValidationOptions::recover_after_unexpected_element` (#76) is offered only through the tree
  path (`validate_with_options`). Internally the recovery lives in the shared core and is
  switched on by the tree path; `StreamValidator` always runs with it off, and without the option
  both paths report the same.
- No parser: callers pass names already expanded, without `xmlns` attributes.

### Equivalence

There is one implementation of the derivation steps, `StreamValidator` (`src/validator/stream.rs`).
The tree path (`drive` in `src/validator.rs`) walks the `Element` tree iteratively and feeds it the
events; the opt-in recovery (`ValidationOptions`) is a mode of that core, so findings, their order
and the recovery are the same by construction. Two things stay with the tree path: it does not
descend into a subtree the core skips (no `children()` call there), and it reads a finding's
`Element::Location` from the element while it is still open (the core only carries a serial
number), so `Element::Location` needs no `Clone`. Tests check that the two drivers agree:
the spec test (`tests/spectest.rs`) drives every `valid`/`invalid` instance through
both paths, with text runs split in two, and requires **the same findings in the same order**, not
only the same verdict. An ignored test in `html-conform` checks the same over the whole vnu corpus
(`cargo test --release -p html-conform --lib stream_and_tree -- --ignored`).

## How it is tested

- **The official XML test suite** (`tests/spectest.rs`): all 385 schemas and 580 documents get the verdict
  the suite gives them (100 %).
- **The official Compact Syntax test suite** (`tests/compacttest.rs`): all 87 of 87 `.rnc` cases pass (100 %).
- **Long documents** (`tests/large_documents.rs`): a manual of about 108,000 elements and 2.8 MB against
  a schema in several files, with the compact and the XML syntax mixed. It needs every construct that
  was corrected in 0.2.7 to 0.2.10. The test asks for the exact findings: none on the valid document, and
  on the one with twelve defects each finding with its kind and its element, the same from the tree and
  from events.
- **jing** (`tests/jing.rs`, not in CI because it needs Java): made-up schemas and documents, compared with
  the validator by the authors of RELAX NG.

### Compared with jing

Run of 29 December 2026 on what became relax-ng 0.2.12, with jing 20241231: 9,000 schemas with
1,085,250 documents, about half of them valid. The two agree on every document, and the twelve
defects of the long document are invalid for jing too. Two differences are left, both errors of jing:

| Cause | Cases | Specification |
|---|---:|---|
| An element name on both sides of an interleave is overlooked if one of them is `mixed` inside a choice | 1 schema | 7.4 |
| `totalDigits` counts trailing zeros, so `12.50` has four digits | left out of the run | XSD 4.3.11 |

The first run, on 27 December 2026 with relax-ng 0.2.10, found three errors of relax-ng: a missing
attribute that went unnoticed (25 documents), schemas rejected because of a definition `start` does
not reach (2,273) and schemas accepted although they repeat `data` or `value` (65). They are corrected
in 0.2.12.

The schemas are random and strange on purpose; the counts say nothing about how often a
real schema is affected. To repeat the run:

```bash
crates/relax-ng/xtask/fetch-jing.sh
for seed in 1 2 3; do
  JING_SEED=$seed JING_SCHEMAS=3000 cargo test --release -p relax-ng --test jing -- --ignored --nocapture
done
```
