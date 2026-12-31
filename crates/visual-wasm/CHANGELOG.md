# Changelog

Alle nennenswerten Änderungen an `visual-wasm` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.3.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** baut auf `a11y-report` 0.33, `a11y-dom` 0.33, `visual-audit` 0.3.0, `visual-evidence` 0.1.2 und `pixel-diff` 0.1.2.

## [0.2.0] - 2026-12-25

### Breaking

- **Rust:** `run_audit_geometry_js` und `VisualScan::run_audit` haben einen Parameter mehr (`font_sizes`); in JavaScript ist er optional.

### Added

- **api:** `runAudit` und `runAuditGeometry` nehmen nach `locale` optional `fontSizes` (Schriftgröße je Box, `0` unbekannt); ohne sie konnte `visual/text-overlap` 4 px hohe Textreste nicht aussortieren. In Rust: `run_audit_geometry_with_font_sizes` und `Capture::run_audit_with_font_sizes`.

### Changed

- **types:** `report.d.ts` nennt `Finding.basis` sowie `Location.position` und `end`.

## [0.1.0] - 2026-12-03

### Added

- **api:** `VisualScan` nimmt den Screenshot als RGBA8 (`ImageData.data`) und bietet `sampleBackdrops`, `runAudit` (Boxen als flache Spalten), `diffAgainst`, `renderOverlay` und `renderOverlayLayer`; Spalten und Flag-Bits beschreibt die [Paketseite](https://casoon.github.io/barrierlab/docs/packages/visual-wasm/).
- **api:** `runAuditGeometry` läuft ohne Screenshot; die Pixelregeln stehen dann mit `not_run: "capability_missing"` im Bericht.
- **api:** `topNodeCounts` und `topNodeIdx` tragen die Paint-Reihenfolge aus `elementsFromPoint` für `visual/fixed-obscures-content`; ohne sie läuft die Regel nicht.
- **errors:** widersprüchliche Spalten, unbekannte Flag-Bits und nicht endliche Zahlen ergeben einen `Error` in JavaScript statt eines Panics.
- **size:** Das Bundle kommt ohne PNG-Codec und SHA-256 aus; Feature `de` (Standard) bringt die deutschen Befundtexte.
- **types:** `report.d.ts` spiegelt `a11y-report` und ergänzt `BaselineResult`, `BaselineVerdict` und `OverlayAnnotation`.
