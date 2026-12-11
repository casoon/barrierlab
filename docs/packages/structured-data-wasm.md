---
title: "structured-data-wasm"
description: "The JSON-LD profiles of web-checks as WebAssembly."
order: 22
---

`web-checks::structured_data` as WebAssembly: `assess(scripts)` reads the JSON-LD blocks of a
page and returns structural issues, per-node feature assessments, vocabulary issues and duplicate
types. The package translates, it does not judge.

## Status

Crate and npm package `@casoon/structured-data-wasm`, **not yet published**. The npm package
is released like the other WASM packages (tag prefix `structured-data-wasm-npm-v` in
`release-npm.yml`); the npm Trusted Publisher must be registered before the first tag. The crate
is `publish = false`; whether it is published to crates.io as well is decided at the first release
([Releases](https://github.com/casoon/barrierlab/blob/main/docs/releasing.md)). Intended use:
validating generated JSON-LD in `@casoon/astro-structured-data` with the same rules as
astro-post-audit and auditmysite.

## Structure

```mermaid
flowchart LR
  js["string[] (ld+json texts)"] --> pb["parse_blocks"]
  pb --> an["assess_node per node and type"]
  pb --> vv["validate_vocabulary"]
  pb --> dt["duplicate_types"]
  an & vv & dt --> out["PageAssessment as JS object"]
```

## Public surface

- `assess(scripts: string[], productContext?: "merchant_product_detail" | "editorial_product" | "indeterminate"): PageAssessment`
  throws an `Error` for an unknown context.
- `rulesetVersion(): string`, `schemaOrgVersion(): string`.
- `PageAssessment`: `ruleset_version`, `schema_org_version`, `blocks[]`, `duplicate_types[]`.
  Each block has `index`, `issues` (`StructuralIssue` keys such as `invalid_json`), `json_error?` and
  `nodes[]`; each node has `index`, `id?`, `types`, `assessments` (`SchemaRuleAssessment` with
  `feature`, `requirement_status`, `missing_required`, `missing_recommended`, `manual_review`,
  `source_url`, `reviewed_at`) and `vocab_issues` (`kind` plus the type it was checked against).

The result contains data, not wording: ids, severities and texts are the host's. The TypeScript
types are hand-written and a test compares their fields with the serialisation.

## Building

`packages/structured-data-wasm/build.mjs` builds like the other WASM packages
(`[profile.wasm-release]`, the `wasm-bindgen` CLI of `Cargo.lock`, `wasm-opt -Oz` if present) and
checks the size budget (69 KiB gzip; measured 67.5 KiB with `wasm-opt`, 65.0 KiB before the forum, Q&A, course list, employer rating and review snippet profiles). `npm test` runs the
Node tests against `pkg/`.

## Dependencies

Downward: `web-checks`. Upward: nobody inside this repository.
