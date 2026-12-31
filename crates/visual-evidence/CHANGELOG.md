# Changelog

Alle nennenswerten Änderungen an `visual-evidence` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.1.2] - 2026-12-31

### Changed

- **Performance:** `dim_outside` nutzt eine zeilenweise Scanline-Maske in $O(W \times H + H \times R + \sum \text{Rechteckflächen})$ statt je Pixel über alle $R$ Zielrechtecke zu iterieren.

## [0.1.1] - 2026-12-25

### Fixed

- **overlay:** Ein leeres Rechteck (Breite oder Höhe 0) bekommt auch kein Badge.

## [0.1.0] - 2026-12-03

### Added

- **crop:** `crop_with_padding` schneidet eine Fundstelle mit Kontext-Rand aus einem Screenshot; Rand und Ziel werden überlaufsicher an die Bildgrenzen geklemmt, `CropResult` liefert `source_region` und `target_in_crop`; leere oder komplett außerhalb liegende Ziele ergeben `EvidenceError` statt Panic.
- **overlay:** `render_overlay`, `draw_annotations` und `dim_outside` zeichnen Rahmen, halbtransparente Flächen, Abdunkeln der Umgebung und Index-Badges mit eingebauten 5×7-Ziffern; Alpha-Compositing ist Porter-Duff source-over in Ganzzahlarithmetik, kaufmännisch gerundet.
- **manifest:** `EvidenceManifest` und `EvidenceItem` mit `to_json`/`from_json`; die JSON-Ausgabe ist byte-stabil (feste Feldreihenfolge, nur `Vec`, keine Systemzeit).
- **hash:** Feature `hash` (Standard) mit `sha256_hex` und `sha256_rgba_hex` (Breite, Höhe, Rohpixel) sowie `EvidenceManifest::from_screenshot` und `EvidenceItem::from_crop`.
- **png:** Feature `png` mit `encode_png`, `crop_to_png` und `render_overlay_png` über `pixel_diff::png_codec`.
- **error:** `EvidenceError` (`#[non_exhaustive]`, `Display`, `std::error::Error`).
