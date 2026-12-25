---
title: "structured-data-wasm"
description: "The JSON-LD profiles of web-checks as WebAssembly."
order: 26
---

`web-checks::structured_data` as WebAssembly: `assess(scripts)` reads the JSON-LD blocks of a
page and returns structural issues, per-node feature assessments, vocabulary issues and duplicate
types; `assessSiteProfile` reports which types a kind of website commonly has that occur nowhere in
the whole build. The package translates, it does not judge.

## Status

npm package `@casoon/structured-data-wasm`, published since 0.1.0. It is released like the other
WASM packages (tag prefix `structured-data-wasm-npm-v` in `release-npm.yml`, npm Trusted
Publishing, [Releases](https://github.com/casoon/barrierlab/blob/main/docs/releasing.md)); 0.1.0
was published by hand and carries no provenance. The crate is not on crates.io
(`publish = false`); consumers use the npm package. Used by `@casoon/astro-structured-data` (build and Dev
Toolbar) and the `@casoon/astro-webvitals` debug overlay, with the same rules as astro-post-audit
and auditmysite.

## Structure

```mermaid
flowchart LR
  js["string[] (ld+json texts)"] --> pb["parse_blocks"]
  pb --> rr["resolve_references"]
  rr --> an["assess_node per node and type"]
  pb --> vv["validate_vocabulary"]
  pb --> dt["duplicate_types"]
  an & vv & dt --> out["PageAssessment as JS object"]
```

## Public surface

- `assess(scripts: string[], productContext?: "merchant_product_detail" | "editorial_product" | "indeterminate"): PageAssessment`
  throws an `Error` for an unknown context.
- `collectTypes(scripts: string[]): string[]`: the types occurring on one page, sorted and unique
  (nodes, `@graph`, and objects nested in them). The host unions the lists of all pages.
- `assessSiteProfile(profile: SiteProfile, foundTypes: string[], ignore?: string[]): MissingExpectation[]`:
  the expectations of the profile that no found type satisfies, in list order; throws an `Error` for
  an unknown profile. `SiteProfile` is `company`, `local_business`, `blog`, `shop`, `software`,
  `agency`, `docs`, `event`, `association`, `person` or `none`. A `MissingExpectation` is
  `{ alternatives: string[], reason: string }`; a subtype satisfies it. Hints only, never a failure.
- `siteProfiles(): SiteProfileInfo[]`: every profile with its expectations (for documentation or a
  toolbar), `none` last with an empty list.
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
checks the size budget (76 KiB gzip; measured 75.4 KiB with `wasm-opt`, 67.5 KiB before the site profiles and 65.0 KiB before the forum, Q&A, course list, employer rating and review snippet profiles). `npm test` runs the
Node tests against `pkg/`.

## Dependencies

Downward: `web-checks`. Upward: nobody inside this repository.

## Limits

The package reads only the script texts it is given: it does not fetch pages, does not read
microdata or RDFa and does not see JSON-LD that a script adds later. The feature assessments
follow the documented requirements at their `reviewed_at` date; they do not prove that a search
engine shows a rich result.
