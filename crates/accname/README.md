# accname

WAI-ARIA Accessible Name and Description Computation in Rust, generic over the
document model from [`a11y-dom`](https://crates.io/crates/a11y-dom). Part of
[barrierlab](https://github.com/casoon/barrierlab).

An implementation of [accname 1.2](https://w3c.github.io/accname/) and the naming
rules of [HTML-AAM 1.0](https://www.w3.org/TR/html-aam-1.0/) — written against
the specification, not against an existing implementation. The step numbers in
the source (2A to 2I) follow the lettering of accname 1.1; 1.2 letters three of
these steps differently: aria-label is 2C in the source and 2D in 1.2, the host
language label 2D and 2E, the embedded control 2E and 2C.

## Why this cannot be done in passing

An approximation of "subtree text plus `aria-label`" is wrong in exactly the
cases where it matters:

- `aria-labelledby` resolves chains of references and may pull in nodes that are
  otherwise hidden
- an embedded control contributes its *value* within a recursion, not its label
- for roles such as `generic` or `paragraph`, a name is simply forbidden

```rust
use a11y_dom::{elements, Arena, Document, Node};
use accname::{name, IdIndex};

let doc = Arena::builder()
    .open("form")
        .open("span").attr("id", "l").text("Vorname").close()
        .open("input").attr("id", "v").attr("aria-labelledby", "l").close()
    .close()
    .build();

let ids = IdIndex::build(doc.root());
let feld = elements(&doc).find(|n| n.local_name() == "input").unwrap();
assert_eq!(name(feld, &ids).as_deref(), Some("Vorname"));
```

Besides `name` there are `description` and `role` — the latter as role
computation per HTML-AAM, including the context-dependent cases: `header` and
`footer` are landmarks only outside sectioning elements, `section` is a `region`
only when named, and `img` with an empty `alt` is `presentation`.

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
[`examples/from_html.rs`](https://github.com/casoon/barrierlab/blob/main/crates/accname/examples/from_html.rs)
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

A host that has computed styles can call `name_rendered` and
`description_rendered` instead of `name` and `description` (or use
[`a11y-static`](https://crates.io/crates/a11y-static), which wires
`html5-parser`, `style-cascade`, `accname` and `a11y-rules` together).

### Where it was checked

`tests/wpt.rs` runs the web-platform-tests cases `accname/name/*.html`
(19 files, 489 cases): 441 pass, 48 are listed with their test names in
`tests/wpt_known_failures.txt`. That run calls `name_rendered` with a test host
that knows `display`, `visibility` and `text-transform` from the `style` attribute,
user-agent defaults, and the `::before`/`::after` rules of one file, transcribed by
hand. It therefore says nothing about `name` on raw HTML, and the corpus
does not check `description` or `role`.

## Limit without rendering

Step 2A of the specification excludes hidden nodes. Without rendering data only
`aria-hidden="true"` and the `hidden` attribute are detectable — `display: none`
and `visibility: hidden` are not. A host with `a11y_dom::Rendering` can be more
precise here; this crate deliberately stays with what can be decided without
layout.

## License

MIT.
