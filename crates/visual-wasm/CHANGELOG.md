# Changelog

Alle nennenswerten Änderungen an `visual-wasm` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.1.0] - 2026-12-03

### Added

- **api:** `VisualScan` nimmt den Screenshot als RGBA8 (`ImageData.data`) und bietet `sampleBackdrops`, `runAudit` (Boxen als flache Spalten), `diffAgainst`, `renderOverlay` und `renderOverlayLayer`; Spalten und Flag-Bits beschreibt die [Paketseite](https://casoon.github.io/barrierlab/docs/packages/visual-wasm/).
- **api:** `runAuditGeometry` läuft ohne Screenshot; die Pixelregeln stehen dann mit `not_run: "capability_missing"` im Bericht.
- **api:** `topNodeCounts` und `topNodeIdx` tragen die Paint-Reihenfolge aus `elementsFromPoint` für `visual/fixed-obscures-content`; ohne sie läuft die Regel nicht.
- **errors:** widersprüchliche Spalten, unbekannte Flag-Bits und nicht endliche Zahlen ergeben einen `Error` in JavaScript statt eines Panics.
- **size:** Das Bundle kommt ohne PNG-Codec und SHA-256 aus; Feature `de` (Standard) bringt die deutschen Befundtexte.
- **types:** `report.d.ts` spiegelt `a11y-report` und ergänzt `BaselineResult`, `BaselineVerdict` und `OverlayAnnotation`.
