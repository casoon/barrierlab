# xpath-eval

An [XPath 1.0](https://www.w3.org/TR/1999/REC-xpath-19991116/) parser and evaluator for Rust, with
an opt-in subset of [XPath 2.0](https://www.w3.org/TR/xpath20/) on request. It has no dependencies,
uses no `unsafe` (`#![forbid(unsafe_code)]`), and works on any tree that implements its `Document`
and `Node` traits. For XML text, add [`xml-adapters`](https://crates.io/crates/xml-adapters), which
provides them for `roxmltree`.

The XPath 2.0 subset covers what the EN 16931, Peppol BIS Billing 3.0, and XRechnung 3.0 rules use,
including exact 38-digit `xs:decimal` arithmetic and linear-time Pike-VM regular expressions.
Anything outside it is an error that names the missing feature. For full XPath 3.1, use
[`xee-xpath`](https://crates.io/crates/xee-xpath).

`DocumentCache` provides indexed element-name and `id()` lookup, indexed XPath 1.0 general
equality comparisons, and fused `//Name` step evaluation.

## Status

Implemented: the lexer/parser, the full location-path/predicate evaluation
core (§2), the complete XPath 1.0 Core Function Library (§4, all 27
functions, including `id()`), and a subset of XPath 2.0 (see below). See
[CONFORMANCE.md](CONFORMANCE.md) for the external XPath 1.0 corpus run.

## Example

Using [`xml-adapters`](https://crates.io/crates/xml-adapters) to parse XML text:

```rust,ignore
use xml_adapters::XmlDoc;
use xpath_eval::{Document, EvaluationContext, evaluate, parse};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let doc = XmlDoc::parse(r#"<order><item id="42"><name>Lamp</name></item></order>"#)?;
    let expr = parse("//item[@id='42']/name/text()")?;
    let result = evaluate(&expr, &EvaluationContext::new(doc.root()))?;
    assert_eq!(result.to_xpath_string(), "Lamp");
    Ok(())
}
```

Or generically over any custom `Document`/`Node` implementation:

```rust
use xpath_eval::{Document, EvaluationContext, evaluate, parse};

fn item_name<D: Document>(doc: &D) -> Result<String, Box<dyn std::error::Error>> {
    let expr = parse("//item[@id='42']/name/text()")?;
    let result = evaluate(&expr, &EvaluationContext::new(doc.root()))?;
    Ok(result.to_xpath_string())
}
```

`EvaluationContext::new` covers the common case (no variables, no namespace
context). For XPath variables (`$x`) or prefixed name tests (`p:foo`) that
need real namespace resolution, build an `EvaluationContext` directly and
supply a `variables`/`namespaces` lookup hook — see their doc comments.

## XPath 2.0 mode

XPath 1.0 is the default. A subset of XPath 2.0 (sequences, exact `xs:decimal`,
`if`/`for`/`some`/`every`, value comparisons, casts, the common string and
aggregate functions) is available through an explicit version:

```rust
use xpath_eval::{
    EvaluationContext, Node, VersionedError, XPathVersion, evaluate_boolean_versioned,
    parse_versioned,
};

fn all_non_negative<'a, N: Node<'a>>(node: N) -> Result<bool, VersionedError> {
    let expr = parse_versioned(
        "every $a in amount satisfies xs:decimal($a) ge 0",
        XPathVersion::V2,
    )?;
    evaluate_boolean_versioned(&expr, &EvaluationContext::new(node))
}
```

Anything outside the subset fails with `VersionedError::Unsupported` naming the
feature; it never evaluates to a guessed result. See
[`docs/packages/xpath-eval.md`](https://github.com/casoon/barrierlab/blob/main/docs/packages/xpath-eval.md)
for the supported constructs and the planned slices.

## Scope and known limitations

- **`id()` needs `Node::is_id_attribute()` to be overridden to do anything
  useful.** The XPath 1.0 data model derives ID-ness from a DTD or schema;
  most `Node` implementations have no such information, so the trait's
  default (`false` everywhere) means `id()` is a real function that simply
  never matches. Override `is_id_attribute()` on your `Attribute`-kind
  nodes if you know which attributes are IDs.
- **Namespace-prefix resolution requires a `namespaces` hook.** Without one
  on `EvaluationContext`, a prefixed name test (`p:foo`) never matches any
  node — it does not fall back to guessing. Supply a resolver hook for
  spec-correct prefix→URI resolution.
- **`following`/`preceding` are full document-order axes** (§2.3): each
  walk touches the potentially-large before/after portion of the whole
  tree, not just nearby nodes. Fine for typical documents; be aware of the
  cost on very large trees.
- Implementing `Node` correctly requires `document_order` to be a genuine
  total order consistent with `children()`/`attributes()`/`namespaces()` —
  see the trait's doc comments for the exact ordering rules (element before
  its namespace nodes before its attribute nodes before its children).

## Installation

```toml
[dependencies]
xpath-eval = "0.4"
```

## License

MIT — see [LICENSE](https://github.com/casoon/barrierlab/blob/main/LICENSE).
