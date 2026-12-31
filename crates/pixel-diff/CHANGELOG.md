# Changelog

Alle nennenswerten Änderungen an `pixel-diff` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.1.2] - 2026-12-31

### Changed

- **Performance:** `ssim` und `ssim_ignoring` berechnen die 8×8-Luminanzfenster direkt aus den RGBA-Zeilen ohne zwei ganzbildgroße `Vec<f64>`-Puffer (spart bei 4K rund 132,7 MB Heap); `diff` überspringt identische Bilder und Zeilen per Byte-Vergleich, und das Clustering nutzt ein flaches Raster ohne verschachtelte Zeilen-`Vec`s.

### Fixed

- **SSIM mit `ignore_regions`:** `diff` berechnet `DiffResult::ssim` bei gesetzten `ignore_regions` über `ssim_ignoring(a, b, &opts.ignore_regions)`, sodass ausgesparte Bereiche wie Uhren oder Banner den SSIM-Wert nicht verfälschen.
- **Optionen:** `background_alpha` außerhalb von `0.0..=1.0` (negativ, `> 1.0`, `±inf`) ergibt `PixelError::InvalidBackgroundAlpha`.

## [0.1.1] - 2026-12-25

### Added

- **ssim:** `ssim_ignoring(a, b, regions)` rechnet die SSIM ohne ausgesparte Pixel und liefert `None`, wenn nichts übrig bleibt.
- **error:** `PixelError::NothingCompared` und `PixelError::InvalidBackgroundAlpha`.
- **Visuelle Regression:** Beispiel `examples/compare.rs` vergleicht zwei PNG-Dateien und endet über 0,1 % geänderter Pixel mit einem Fehlercode; README und Paketseite beschreiben den Ablauf und wie `diff` ausgesparte Bereiche behandelt.

### Fixed

- **options:** `diff` lehnt `background_alpha: NaN` ab.

## [0.1.0] - 2026-12-03

### Added

- **diff:** `diff(a, b, &DiffOptions)` vergleicht zwei RGBA8-Bilder mit YIQ-Farbabstand (Schwelle, Alpha gegen Weiß verrechnet) und Anti-Aliasing-Erkennung über die 3×3-Nachbarschaft im Stil von pixelmatch; `DiffResult` liefert Zähler, `diff_ratio`, Cluster und optional ein Diff-Bild mit konfigurierbaren Farben.
- **masks:** `DiffOptions::ignore_regions` blendet bekannte dynamische Bereiche aus; überlappende und über den Rand ragende Rechtecke werden korrekt gezählt (`ignored_pixels`).
- **cluster:** `cluster_distance` fasst geänderte Pixel iterativ über ein Zellraster und Union-Find zu `PixelRect`-Regionen mit exakten Grenzen zusammen, sortiert nach `y`, dann `x`.
- **ssim:** `ssim(a, b)` berechnet die strukturelle Ähnlichkeit über 8×8-Luminanzfenster (Schritt 4, C1 = 6,5025, C2 = 58,5225); identische Bilder ergeben genau `1.0`.
- **types:** `RgbaView`, `RgbaImage`, `PixelRect` und `PixelError` mit überlaufgeprüfter Längenvalidierung; der Kern hat keine Abhängigkeiten und baut für `wasm32-unknown-unknown`.
- **png:** Feature `png` mit `png_codec::{decode_png, decode_png_with_limit, encode_png}`; Graustufen, Gray-Alpha, RGB, Palette und 16 Bit kommen als RGBA8 an, `png::Limits` begrenzt die Dekompression.
- **serde:** Feature `serde` leitet `Serialize` und `Deserialize` für die Datentypen ab.
