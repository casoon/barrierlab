# relax-ng

A [RELAX NG](https://relaxng.org/) (ISO/IEC 19757-2) schema compiler and
validator in safe Rust (`#![forbid(unsafe_code)]`). Compiles schemas in both
compact (`.rnc`) and XML (`.rng`) syntax and validates documents either over an
in-memory tree (`Element` trait) or from a push event stream (`StreamValidator`)
with bounded memory.

Typical use cases: validating XML streams (`quick-xml`), `roxmltree` documents
(via [`xml-adapters`](../xml-adapters)), publishing schemas (TEI, DocBook, JATS,
EPUB), custom configuration formats, or large modular grammars such as HTML5 +
SVG + MathML without a JVM or `libxml2` C dependency.

- **Official test suites:** passes **385 / 385** schemas and **580 / 580**
  instances of the OASIS RELAX NG XML test suite, **87 / 87** cases of the
  official RELAX NG Compact Syntax test suite, and matches `jing` 20241231's
  verdict across **1,085,250** generated documents (`relax-ng` 0.2.12,
  29 December 2026; `totalDigits` excluded from the run, plus
  [two documented cases](https://casoon.github.io/barrierlab/docs/packages/relax-ng/#compared-with-jing)
  where `jing` departs from the specification).
- **Bounded-memory streaming & reusable validators:** while streaming, memory
  depends on nesting depth, the longest undivided text run, findings, and a
  bounded derivative cache (`< 0.1 MiB` peak heap on 1,000,000 generated
  `<item>` events in ~89–114 ms), not on document length.
  `StreamValidator::reset` and `Schema::validator` reuse interned derivatives
  across document batches.
- **Prebuilt binary schemas (`serialize` feature):** compile multi-file schemas
  at build time into `.rngc` artefacts and load the simplified grammar directly
  at startup (in a few milliseconds for large grammars such as HTML5).
- **Parser- and I/O-independent:** contains no XML parser and performs no file
  or network I/O; `include` and `externalRef` go through a caller-supplied
  `SchemaResolver`.

## Usage

```rust,no_run
use relax_ng::{
    Content, DatatypeRegistry, Element, ExpandedName, ResolveError, Schema, SchemaResolver,
    SchemaSource, SchemaSyntax,
};

// This crate never reads files or the network itself — it always asks a
// caller-supplied resolver for any `include`/`externalRef`. A schema with
// none of those never actually calls it.
struct NoResolver;
impl SchemaResolver for NoResolver {
    fn resolve(&self, href: &str, _base_uri: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new(format!("no such resource: {href}")))
    }
}

let source = SchemaSource::new(
    "element greeting { attribute lang { text }, text }",
    "memory:/greeting.rnc",
    SchemaSyntax::Compact,
);
let schema = Schema::compile(&source, &NoResolver).expect("schema compiles");

// Implement `Element` over your own document tree — an XML DOM, an HTML
// parser's tree, whatever you already have. This crate parses none of it.
struct Doc { /* ... */ }
impl Element for Doc {
    type Location = ();
    fn name(&self) -> ExpandedName { /* ... */ unimplemented!() }
    fn attributes(&self) -> impl Iterator<Item = (ExpandedName, String)> { /* ... */ std::iter::empty() }
    fn children(&self) -> impl Iterator<Item = Content<Self>> { /* ... */ std::iter::empty() }
}

let errors = schema.validate(&DatatypeRegistry::new(), &Doc { /* ... */ })
    .expect("only built-in/XSD datatypes are used");
assert!(errors.is_empty(), "document is valid");
```

See [`examples/validate.rs`](examples/validate.rs) for a complete,
runnable version (`cargo run --example validate`), and the `Schema`/
`Element` rustdoc for the full contract.

### Streaming & multi-document reuse

For large XML streams or high-throughput services, use `StreamValidator` (zero
DOM allocation; memory depends on nesting depth, the longest undivided text
run, findings, and a bounded derivative cache rather than document length) or
`Schema::validator` (reuses the derivative memo table across documents). Note
that `Validator` and `StreamValidator` are `!Send` / `!Sync`; `Schema`,
`CompiledSchema`, and `DatatypeRegistry` are `Send + Sync`, so each worker
thread should create its own validator borrowing the shared schema:

```rust
use relax_ng::{
    DatatypeRegistry, ExpandedName, ResolveError, Schema, SchemaResolver, SchemaSource,
    SchemaSyntax,
};

fn name(local: &str) -> ExpandedName {
    ExpandedName::new(None::<String>, local)
}

struct NoResolver;
impl SchemaResolver for NoResolver {
    fn resolve(&self, h: &str, _: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new(h))
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let src = SchemaSource::new(
        "element list { element item { attribute id { text }, text }* }",
        "memory:/list.rnc",
        SchemaSyntax::Compact,
    );
    let schema = Schema::compile(&src, &NoResolver)?;
    let registry = DatatypeRegistry::new();

    let mut stream = schema.stream_validator::<()>(&registry)?;
    for doc_no in 0..3 {
        stream.start_element(name("list"), [], [], None)?;
        stream.start_element(
            name("item"),
            [(name("id"), doc_no.to_string())],
            [],
            None,
        )?;
        stream.text("entry")?;
        stream.end_element()?;
        stream.end_element()?;
        let errors = stream.finish_and_reset()?; // keeps warm derivative interner
        assert!(errors.is_empty());
    }
    Ok(())
}
```

## Error recovery (opt-in)

By default an element the pattern does not allow is reported once and its subtree is skipped,
so nothing inside it is checked. `validate_with_options` with
`ValidationOptions::default().recover_after_unexpected_element(true)` also checks the skipped
subtree against the union of every `element` definition of that name anywhere in the schema
(a child is accepted if any definition accepts it). Names the schema does not define stay
skipped. Errors found this way report `ValidationError::is_recovered()`.

This is a reporting choice, not part of RELAX NG, which defines validity only. The verdict
never changes: without the recovered errors the list equals the plain run's, and it is empty
in exactly the same cases. The definition found is a guess at what the author meant, so
context-dependent restrictions are unknown inside the subtree. The skipped element never
advances its parent's pattern, so siblings are matched as if it were absent. Details in the
`ValidationOptions` rustdoc.

## Datatype libraries

- The RELAX NG built-in library (empty `datatypeLibrary`, `string`/
  `token`) and XSD (`http://www.w3.org/2001/XMLSchema-datatypes` — all 19
  primitive types, the built-in derived types, and all facets) are
  implemented and registered by default via `DatatypeRegistry::new()`.
  `decimal`/date-time ordering and `duration` comparison have documented,
  deliberate precision limits.
- Any other `datatypeLibrary` (e.g. vnu's own
  `http://whattf.org/datatype-draft`) is **not** implemented by this
  crate — register your own [`DatatypeLibrary`] implementation on the
  registry instead; an unregistered library fails schema compilation
  fast, with a clear error, rather than silently mismatching.

## Resource loading

This crate never opens a file or makes a network request on its own.
`SchemaSource` carries schema text plus a base URI; a caller-supplied
`SchemaResolver` resolves any `include`/`externalRef` an `href` — reading
from disk, an in-memory map, HTTP, or anything else, with whatever
security boundary (allowed schemes, path restrictions) fits the caller.

## Performance

Validation time per page for the HTML schema that
`html-conform` validates against, measured on real pages:
the schema stage of `html_conform::check` (release build, warm, median of
7 runs), Apple M4 Pro, 48 GB, macOS 27.2, rustc 1.99.1. Both columns are
this crate, on the same machine with the same harness; nothing else is
compared.

| Page | Tags | 0.2.2 | 0.2.3 |
|---|---:|---:|---:|
| example.com | 10 | 3.3 ms | 2.2 ms |
| www.w3.org | 369 | 99 ms | 4.9 ms |
| www.gnu.org | 399 | 108 ms | 6.7 ms |
| www.usa.gov | 476 | 127 ms | 6.5 ms |
| insights.casoon.de | 492 | 291 ms | 7.0 ms |
| news.ycombinator.com | 814 | 4.0 ms | 2.3 ms |
| www.python.org | 840 | 248 ms | 7.5 ms |
| developer.mozilla.org | 851 | 285 ms | 7.5 ms |
| Insights article (Claude Code) | 854 | 406 ms | 7.8 ms |
| Insights article (Caching) | 1,390 | 734 ms | 10.4 ms |
| Insights article (Typst) | 1,659 | 897 ms | 8.6 ms |
| en.wikipedia.org/wiki/HTML | 8,069 | 2,658 ms | 74 ms |
| Insights category page | 10,281 | 8,136 ms | 32 ms |

Compiling the schema is a one-time cost per process and not included.
The pages come from `crates/html-conform/xtask/real-world-sites.txt`
(fetched with `fetch-real-world.sh`); `cargo bench -p html-conform --bench
check -- real_world` measures the whole check over the same set.

### Streaming & multi-document measurements (1M elements & 108k-element manual)

Measured on Apple M4 Pro (release build). Note the architectural difference:
`StreamValidator` validates RELAX NG events without building a DOM (and requires
the caller to supply parsed events), whereas `xmllint --relaxng` (`libxml2`)
parses the XML file into a full `xmlDoc` DOM tree in memory and also supports
DTDs, XInclude and W3C XML Schema (`.xsd`).

| Workload | `relax-ng` (`StreamValidator`) | `relax-ng` (Tree `Validator`) | `xmllint --relaxng` (`libxml2` DOM) |
|---|---:|---:|---:|
| **1,000,000 `<item>` elements** (35.1 MiB XML) | 89–114 ms · < 0.1 MiB heap | 116 ms (198 ms incl. tree, 184.9 MiB) | 338 ms · 461.5 MiB RSS |
| **108,000-element multi-file manual** (2.71 MiB) | 28.9 ms (warm reusable) | 31.4 ms (cold) / 28.9 ms (warm) | — |

Run `cargo bench -p relax-ng` and `cargo run --release -p relax-ng --example stream_vs_tree -- 1000000 stream` to reproduce locally.

## Status

Parsing (both `.rnc` and `.rng`), composition/simplification, the
Brzozowski-derivative validation engine (streaming and tree), optional `.rngc`
binary serialization (`feature = "serialize"`), and the built-in+XSD datatype
libraries are complete:

- **Official RELAX NG XML test suite (`spectest.xml`):** **100 %** — 385 of 385
  schemas and 580 of 580 instances, including multi-file `include`/`externalRef` cases.
- **Official RELAX NG Compact Syntax test suite (`compacttest.xml`):** **100 %**
  — all 87 of 87 cases pass (`tests/compacttest_known_failures.txt` is empty).

On random schemas and documents it gives the same verdict as jing, the validator by the authors of
RELAX NG, apart from two points where jing departs from the specification. Details:
[Compared with jing](https://casoon.github.io/barrierlab/docs/packages/relax-ng/#compared-with-jing).

## Why this exists

Built for [`html-conform`](https://github.com/casoon/barrierlab/tree/main/crates/html-conform)'s
RELAX NG validation layer (schema.rs), after evaluating two existing
options and rejecting both:

- `xmloxide`'s RelaxNG engine has several confirmed bugs (upstream issues
  [#52](https://github.com/jonwiggins/xmloxide/issues/52)–[#56](https://github.com/jonwiggins/xmloxide/issues/56)),
  the worst of which rejects almost any attribute in a realistically
  modular schema.
- [`dholroyd/relaxng-rust`](https://github.com/dholroyd/relaxng-rust) is
  technically strong (passes the official 384-test RELAX NG test suite,
  reads `.rnc` natively, handles multi-file composition) but carried
  **no license at all** when this crate was started — unusable as a
  dependency without the author's explicit permission. It has been
  licensed MIT OR Apache-2.0 since October 2026.

This crate is architecturally *informed by* `relaxng-rust`'s public
design (the syntax → model → validator split, targeting the official
RELAX NG test suite) but is an independent, clean-room implementation —
no code taken from it — published under MIT from the start.

## Package name and versioning

Published on crates.io as [`relax-ng`](https://crates.io/crates/relax-ng). Before
`1.0`, breaking changes to the public API are still to be expected; after that,
the crate follows normal semver.

## License

MIT — see [LICENSE](LICENSE).
