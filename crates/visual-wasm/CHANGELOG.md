# Changelog

Alle nennenswerten Änderungen an `visual-wasm` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

### Added

- **api:** `VisualScan` nimmt den Screenshot als RGBA8 (`ImageData.data`) entgegen und bietet `sampleBackdrops` (Leuchtdichten je CSS-Rechteck oder `null`), `runAudit` (Boxen als flache Spalten, Bitmaske `flags` für Text, interaktiv, Bild, fixiert, Beschneidung, Fließtext, inline, nativ und wesentlich, optional Textfarben und Linkziele, Sprache `en`/`de`), `diffAgainst` (Baseline-Vergleich mit Ausnahmebereichen, leere Baseline ist `missing_baseline`) sowie `renderOverlay` und `renderOverlayLayer` (rohes RGBA).
- **api:** `runAuditGeometry` läuft ohne Screenshot; die Pixelregeln stehen dann mit `not_run: "capability_missing"` im Bericht, nie als bestanden.
- **errors:** Spalten, die einander widersprechen, unbekannte Flag-Bits, Elternindizes außerhalb des Bereichs und nicht endliche Zahlen ergeben einen `Error` in JavaScript statt eines Panics.
- **size:** Das Bundle kommt ohne PNG-Codec und SHA-256 aus (`visual-evidence` ohne `hash`/`png`, `pixel-diff` ohne `png`); Feature `de` (Standard) bringt die deutschen Befundtexte.
- **types:** `report.d.ts` spiegelt `a11y-report` und ergänzt `BaselineResult`, `BaselineVerdict` und `OverlayAnnotation`; ein Test vergleicht die Felder mit der Serialisierung.
