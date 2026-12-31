# html-conform

**Website and documentation:** [casoon.github.io/barrierlab](https://casoon.github.io/barrierlab/docs/html-conform/)

A Rust library for HTML5 specification conformance checking — validated against the [Nu Html Checker (vnu)](https://validator.github.io/validator/)'s differential test corpus (0 false positives, 99.98 % pass/fail agreement across 4,977 vendored fixtures), without a JVM, subprocesses, or HTTP network requests. Embeddable directly into any Rust application, CLI, or web service.

---

## Conformance Profile & Metrics

`html-conform` is validated continuously against the official W3C/vnu differential test suite (**4,977 test fixtures** vendored from [`validator/validator@388cb36`](https://github.com/validator/validator/commit/388cb36); from `tests/html-svg`, only the 6 vnu-authored fixtures out of 522 are vendored because the remaining 516 are W3C-copyrighted).

- **Precision Floor:** **0 False Positives** — zero false alarms across all 4,977 vendored test cases.
- **Agreement:** **99.98 % overall pass/fail agreement** across the vendored corpus (**3,794 True Positives**, **1,182 True Negatives**). This counts whether a fixture produces any finding; on 103 of the 3,794 true positives, `html-conform` reports a finding of a different class than vnu (see [Comparison with vnu](https://casoon.github.io/barrierlab/docs/html-conform/guides/vnu-comparison/)).
- **Residual False Negatives:** **1 / 4,977**, deliberate rather than unimplemented: flagging a mistyped property name inside `<style>` needs a real CSS parser plus the full CSS property registry (vnu delegates this to a vendored W3C CSS Validator; a single corpus fixture is too little evidence for that surface area). It is a documented, deliberate limitation, not a silent gap. (The 2D table cell grid, formerly the largest remaining gap, landed as `src/table_integrity.rs`; tree-construction errors come from [`html5-parser`](https://crates.io/crates/html5-parser), which does not report every one the specification names, see [What's not covered](#-whats-not-covered).)
- **One measured deviation from the corpus, by design:** the missing-`lang` warning. vnu's own test runner sets `nu.validator.checker.ignoreMissingLang=true` globally and flips it to `false` only for the single fixture whose filename contains `missing-lang`, so 752 expected-clean fixtures have no `lang` attribute merely because the check was switched off when their expectations were recorded. Real, production vnu warns on all of them, and so does `html-conform` — the differential test corrects for the harness artifact in its comparison (`tests/differential.rs`'s `has_findings_for_comparison`) instead of the checker shipping less than vnu.

---

## Validation Layers

`html-conform` combines **seven independent finding sources** into a single, unified `CheckReport`:

1. **HTML5 Tree Construction (`parser.html5`)** — Spec-compliant, error-tolerant tree parsing via [`html5-parser`](https://crates.io/crates/html5-parser). Emits tokenizer, DOCTYPE, and tree-construction parse findings with line, column, and byte offset locations. Tokenizer errors are complete; tree-construction errors are a subset (see [What's not covered](#-whats-not-covered)).
2. **Grammar & Content Model (`schema.html5`)** — Validation against the full vendored W3C RELAX NG schema ([`relax-ng`](https://crates.io/crates/relax-ng)), including SVG 1.1 and MathML 3 subtrees.
3. **Custom Datatype Micro-Syntaxes (`w:*`)** — Full spec-compliant datatype validation for 50 custom W3C attribute microsyntaxes (`w:image-candidate-strings` for `srcset`, `w:content-security-policy`, `w:media-query`, `w:datetime`, `w:iri-ref`, BCP 47 language tags, etc.).
4. **Schematron Co-Constraints (`rules/*.sch`)** — Declarative assertion rules via [`schematron-engine`](https://crates.io/crates/schematron-engine) and [`xpath-eval`](https://crates.io/crates/xpath-eval) (ARIA 1.2 constraints, structural HTML restrictions, heading hierarchy, link/script attribute combinations).
5. **Script & CSP Validation (`scripts.import-map`, `scripts.speculation-rules`, `csp.meta-enforcement`)** — Dedicated JSON validation for `<script type="importmap">` / `<script type="speculationrules">` contents, and Content Security Policy (`<meta http-equiv="Content-Security-Policy">`) enforcement against inline scripts/styles via [`csp-parse`](https://crates.io/crates/csp-parse).
6. **Table Cell Grid (`tables.integrity`)** — Lays every table out over its `colspan`/`rowspan` values to detect overlapping cells, cells spanning past the end of their row group, and columns that no cell ever begins in — a stateful 2D grid walk that the declarative XPath 1.0 rule layer cannot express.
7. **Text Normalization (`text.normalization`)** — Warns about a text run that is not in Unicode Normalization Form C.

---

## What's not covered

The corpus numbers above only measure what the vendored fixtures exercise. Known gaps that real documents hit:

- **A few tree-construction parse errors.** `html5-parser` agrees with the html5lib-tests expectations on whether a case has a parse error in 1,591 of 1,602 cases; the exceptions are listed in [`html5lib_errors_known_failures.txt`](https://github.com/casoon/barrierlab/blob/main/crates/html5-parser/tests/html5lib_errors_known_failures.txt).
- **CSS inside `<style>`** — see the one residual false negative above.

The [comparison with vnu](https://casoon.github.io/barrierlab/docs/html-conform/guides/vnu-comparison/) lists the full set of differences.

---

## Usage

Add `html-conform` to your `Cargo.toml`:

```toml
[dependencies]
html-conform = "0.11"
```

### Basic Check

```rust
use html_conform::check;

fn main() {
    let html = r#"<!DOCTYPE html>
<html lang="en">
<head><title>Test Document</title></head>
<body><p>Hello world</p></body>
</html>"#;

    let checked = check(html).expect("checker execution succeeded");
    // The shared finding model of `a11y-report`.
    let report = checked.to_report();

    for finding in &report.findings {
        println!(
            "[{:?}] {} at {:?}: {}",
            finding.outcome, finding.rule_id, finding.location.position, finding.message
        );
    }

    if checked.has_errors() {
        eprintln!("Document has conformance errors!");
    }
}
```

Add `a11y-report` to use its types by name. The crate's own `Finding` and `Severity` types are
deprecated.

### RDFa Lite preset

The `rdfa-lite` feature (off by default) adds `SchemaPreset` and `check_with_preset`, vnu's
`html5-rdfalite` preset: only the RDFa Lite 1.1 attributes are allowed. It embeds a second compiled
schema of about 246 KB, so it is a feature. The command-line tool does not offer it.

### Command line

The `cli` feature (off by default, no extra dependency) builds an `html-conform` binary:

```sh
cargo install html-conform --features cli
html-conform dist/ --format sarif > html-conform.sarif
```

It checks files, directories (`*.html`, `*.htm`, recursively) and stdin (`-`); `--format
text|json|sarif|junit`, `--fail-on fail|review`, `--color auto|always|never`, `-q`,
`--disable <rule>` / `--only <rule>` and an `html-conform.toml`. Files are decoded by BOM, then
`<meta charset>`, then UTF-8. Exit code 0
is clean, 1 findings at the `--fail-on` level, 2 usage/I/O error or a document that could not
be checked. Content the checker does not validate is reported in every format, never as a
pass. Details: [docs/html-conform/guides/cli.md](../../docs/html-conform/guides/cli.md).

#### Prebuilt binaries

Official binaries (Linux x86_64 and aarch64 as musl, macOS x86_64 and aarch64, Windows x86_64)
come only from the [GitHub releases](https://github.com/casoon/barrierlab/releases) tagged
`html-conform-vX.Y.Z` of `casoon/barrierlab`, built there by the release workflow, never on a
developer machine. To verify a download by hand, check the hash and the signed build
provenance:

```bash
shasum -a 256 -c html-conform-vX.Y.Z-<target>.tar.gz.sha256
gh attestation verify html-conform-vX.Y.Z-<target>.tar.gz --repo casoon/barrierlab
```

`SHA256SUMS` in the same release lists all archives (`.zip` on Windows).

### Fine-Grained Options

```rust
use html_conform::{CheckOptions, check_with_options};

let html = "<!DOCTYPE html><html lang=en><title>t</title><p>Hello</p></html>";
let options = CheckOptions {
    include_parse_errors: false, // exclude tokenizer/parser diagnostics
};

let report = check_with_options(html, options).unwrap();
println!("{}", report.has_errors());
```

---

## Architecture

```text
                 HTML Source String / Document
                               │
                               ▼
                    ┌─────────────────────┐
                    │  1. html5-parser    │  WHATWG Tree Construction
                    └─────────────────────┘
                               │
            ┌──────────────────┼──────────────────┐
            ▼                  ▼                  ▼
  ┌──────────────────┐ ┌───────────────┐ ┌──────────────────┐
  │ 2. relax-ng      │ │ 3. Schematron │ │ 4. JSON / CSP    │
  │    (Schema &     │ │    (Co-Con-   │ │    (Import-Maps, │
  │    Datatypes)    │ │    straints)  │ │    Speculation,  │
  └──────────────────┘ └───────────────┘ │    CSP)          │
            │                  │         └──────────────────┘
            └──────────────────┼──────────────────┘
                               │
                               ▼
                   ┌───────────────────────┐
                   │ CheckReport           │
                   │  -> to_report()       │
                   └───────────────────────┘
```

---

## 🔄 Maintenance & Refinement Loops

`html-conform` enforces quality through structured maintenance loops:

- **Loop A (Schema Sync):** Mechanical updates when W3C RELAX NG schemas or vnu upstream specifications update (`xtask/vendor-corpus.sh`).
- **Loop B (Assertion Refinement Loop):** Iterative refinement of Schematron rules and datatype checkers against the 4,977-fixture differential test suite, strictly maintaining the **0 False Positive floor**.
- **Loop C (Real-World Sanity Check):** Supplementary, manual/non-CI signal that fetches real websites and diffs `html-conform`'s findings against a locally-run Nu Html Checker (vnu) jar (`xtask/fetch-real-world.sh` + `xtask/compare-real-world.sh`, see [`xtask/README.md`](xtask/README.md)). Not part of the pinned 4,977-fixture corpus baseline, and not expected to hit 0 false positives — real pages carry their own unrelated markup errors.

---

## 🧪 Fuzzing & Benchmarks

- **Fuzzing:** `fuzz/` is a standalone [`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) crate (requires a nightly toolchain) that feeds arbitrary bytes through the whole `check()` pipeline. Local dev tool only — not run in CI:
  ```sh
  cargo +nightly fuzz run check fuzz/corpus/check tests/corpus/html
  ```
  (the `tests/corpus/html` argument seeds the fuzzer from the existing corpus without copying it; crashes land in `fuzz/artifacts/check/`).
- **Start-up:** `cargo run --release --example first_check` times the first `check()` of a fresh process, which loads the prebuilt schema (`prebuilt/html5.rngc`). Run it from a shell loop, or under `/usr/bin/time -l` for instructions retired, to compare before and after a change.
- **Benchmarks:** `benches/check.rs` (`criterion`) times `check()` against a small typical page and a large, table-heavy real-world page from `tests/corpus/`. CI only compiles the benchmarks (`cargo bench --no-run`) to catch bit-rot; run them locally for actual numbers:
  ```sh
  cargo bench
  ```

---

## 📜 License & Attributions

- **Code:** MIT License — see [`LICENSE`](LICENSE). This is a [REUSE](https://reuse.software/)-compliant project.
- **Third-Party & Vendored Assets:** the RELAX NG schema and test corpus (`schema/`, `tests/corpus/`) are vendored from [`validator/validator`](https://github.com/validator/validator) under the MIT License, not authored by this project — see [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).
