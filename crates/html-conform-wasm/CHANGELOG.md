# Changelog

All notable changes to this crate are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.6.0] - 2026-12-31

### Breaking

- **Dependencies:** `report()` returns `a11y-report` 0.33; built on `html-conform` 0.11.0.

## [0.5.2] - 2026-12-29

### Changed

- **Speed:** built on `relax-ng` 0.2.11, which validates HTML pages about 10% faster and no longer
  lets memory grow with the document (casoon/barrierlab#398, casoon/barrierlab#400).

### Fixed

- **Byte order mark:** built on `html-conform` 0.10.2. A leading U+FEFF in the input is skipped
  instead of causing parse errors.

## [0.5.1] - 2026-12-27

### Changed

- **Speed:** built on `relax-ng` 0.2.10, which checks attributes with free text, such as ids and URLs,
  once per name (casoon/barrierlab#395).

### Fixed

- **Checks:** built on `html-conform` 0.10.1. Content MathML such as `<plus/>` or `<list>` is no longer
  reported, and a no-break space directly inside `<ul>`, `<dl>` or `<select>` is reported as
  unexpected text (casoon/barrierlab#382, casoon/barrierlab#387, casoon/barrierlab#388).

## [0.5.0] - 2026-12-25

### Changed

- **Checks:** built on `html-conform` 0.10.0.

### Fixed

- **Types:** `report.d.ts` lists `Finding.basis` and `Location.end`.

### Security

- **Dependencies:** built with `serde_json` 1.0.157 (RUSTSEC-2026-0650: stack overflow when parsing crafted JSON values) and `url` 2.5.9.

## [0.4.1] - 2026-12-09

### Fixed

- **Checks:** built on `html-conform` 0.9.2, so `input[list]` with a matching `datalist` and
  `headers` that name an existing `th` are no longer reported (casoon/barrierlab#324).

## [0.4.0] - 2026-11-11

### Changed

- **Dependencies:** requires `html-conform` 0.8.0, so findings follow that release: `text.normalization` warns about text not in NFC, and findings at an element carry a structural `location.selector`. Details: [html-conform changelog](https://github.com/casoon/barrierlab/blob/main/crates/html-conform/CHANGELOG.md).

## [0.3.0] - 2026-11-11

### Changed

- **Dependencies:** requires `html-conform` 0.7.0, so findings follow that release: `help_url` on every finding, `xmlns:*` on SVG and MathML elements and a nested SVG `a` are reported. Details: [html-conform changelog](https://github.com/casoon/barrierlab/blob/main/crates/html-conform/CHANGELOG.md).

## [0.2.0] - 2026-11-10

### Changed

- **Dependencies:** requires `html-conform` 0.6.0, so findings follow that release: RDFa 1.1 and the ITS 2.0 attributes are accepted, `xmlns:prefix` on an HTML element is reported. Details: [html-conform changelog](https://github.com/casoon/barrierlab/blob/main/crates/html-conform/CHANGELOG.md).

## [0.1.1] - 2026-11-10

### Changed

- **npm:** `@casoon/html-conform-wasm` is published from CI with npm provenance; 0.1.0 was a one-time manual publish that created the package. No code change.

## [0.1.0] - 2026-11-10

### Added

- **WASM:** `check(html)` returns the `html-conform` result as an `a11y-report` `Report`. A document that is too deeply nested is reported as `rule_runs` entry `html-conform` with `not_run: "errored"` and a reason, never as an empty pass (barrierlab#73).
