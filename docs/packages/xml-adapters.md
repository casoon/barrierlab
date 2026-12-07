---
title: "xml-adapters"
description: "roxmltree adapters for relax-ng, xpath-eval and schematron-engine: validate an XML file in a few lines."
order: 8
---

`relax-ng`, `xpath-eval` and `schematron-engine` take documents through traits and parse none
themselves. This crate implements those traits for `roxmltree`, so a host that has XML text
validates it against a RELAX NG and a Schematron schema without writing the glue first. It sits
in L1 because it knows the L0 traits; the L0 crates do not know it (rule "no host format in the
core"). The `xpath-eval` integration tests (Jaxen, XPath 1.0/2.0 regression, EN 16931) run here,
so that `xpath-eval` has no dev-dependency on this crate.

## Status

On [crates.io](https://crates.io/crates/xml-adapters). Only `roxmltree`; adapters for other
trees (`xmltree`, `quick-xml` DOMs) have no user yet and get an issue once one needs them
(see casoon/barrierlab#75).

## Structure

```mermaid
flowchart LR
  xml["XML text"] --> rox["roxmltree::Document"]
  rox --> rng["RngElement\nrelax_ng::Element"]
  rox --> arena["XmlDoc / XmlNode\nxpath_eval::Document"]
  rng --> rv["relax_ng::validate"]
  arena --> sv["schematron_engine::evaluate"]
```

## Public surface

- `RngElement` (feature `relax-ng`): `relax_ng::Element` over a `roxmltree` element. Text is
  merged across comments and processing instructions, `xmlns` declarations are not attributes,
  bindings in scope (inherited too) serve `QName` values.
- `XmlDoc`, `XmlNode` (feature `xpath`): an arena copy of the tree in document order implementing
  `xpath_eval::Document` and `Node`. Namespace axis with the implicit `xml` node, attribute nodes,
  comments, processing instructions, empty namespace URI as "none", `xml:id` as ID attribute.
  `XmlDoc::parse(&str)` or `XmlDoc::from_roxmltree(&Document)` for other parser options.
- `Position`: line and column from 1, byte offset from 0. It is the `Location` of `RngElement`
  (so a `relax_ng::ValidationError` carries it) and `XmlNode::position()` (so a Schematron
  `Report::node` has it).

## Limits

- `roxmltree` exposes no DTD attribute types, so `id()` finds `xml:id` only.
- Positions are those of the start tag's `<`; text, attribute and comment nodes have none.
- The `xpath-eval` integration tests in `tests/` (`jaxen`, `en16931`, `xpath10_regression`,
  `xpath20`, `xpath20_regex`) need the `xpath` feature; the two corpus runners read the
  corpora fetched into `crates/xpath-eval/tests/corpus/`.

## Verification

`crates/xml-adapters/tests/validate.rs`: one document against an RNG and a Schematron schema
(valid, invalid, positions), the namespace axis, comments, processing instructions, `xml:id` and
document order, plus the README example as a doctest. The Jaxen, regression and EN 16931 suites of
`xpath-eval` live in `tests/` here and run over this adapter.
