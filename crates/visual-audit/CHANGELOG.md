# Changelog

Alle nennenswerten Änderungen an `visual-audit` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.3.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** die öffentlichen Berichts- und DOM-Typen stammen aus `a11y-report` 0.33 und `a11y-dom` 0.33 (mit `a11y-rules` 0.33 und `pixel-diff` 0.1.2).

### Changed

- **Performance:** `compare_baseline` lässt die SSIM-Berechnung weg, wenn `min_ssim` nicht gesetzt ist; `run_in` baut den Box-Baum einmal je Lauf mit $O(1)$-Vorfahrenprüfung über DFS-Intervalle.

### Fixed

- **`visual/fixed-obscures-content`:** Der Belegpixel aus `top_nodes` muss jetzt zur fixierten Box selbst oder einem ihrer Nachfahren gehören (`is_ancestor_or_self`), nicht zu einem gemeinsamen Vorfahren wie `<body>`/`#app`.
- **Geometrie & `blank-viewport`:** Flächenberechnungen nutzen `f64` gegen Überlauf bei großen Boxen; `blank_viewport` wählt den Referenzfarbton aus dem exakten Modus, dem häufigsten Grobbin-Modus und dem gewichteten Nachbarschaftsmittel, sodass weder kleine einfarbige Elemente noch Grobbin-Grenzen einen nahezu einfarbigen Viewport verdecken.
- **`visual/text-overlap`:** Ein streamingfähiger Sweep begrenzt die Paar-Auswertung auf höchstens 1.000 überlappende Textbox-Paare (darüber `NotRun::Errored`) statt bei hunderten deckungsgleichen Boxen quadratisch Speicher zu belegen.

## [0.2.0] - 2026-12-25

### Breaking

- **Abhängigkeiten:** die öffentlichen Berichtstypen stammen aus `a11y-report` 0.32.

### Changed

- **baseline:** Aussparungen, die das ganze Bild bedecken, und eine Toleranz `NaN` sind jetzt ein `PixelError` statt `Match`. Braucht `pixel_diff::ssim_ignoring`.

### Fixed

- **baseline:** Ausgesparte Pixel gehen nicht mehr als gleiche Fenster in die SSIM ein und heben den Wert nicht mehr an.
- **layout:** `visual/container-clipped` prüft alle beschneidenden Vorfahren, nicht nur den nächsten.
- **layout:** `visual/viewport-overflow` meldet keine Nachfahren eines schon gemeldeten Vorfahren mehr und wertet Inhalt innerhalb einer `two_dimensional`-Box als `Review`.
- **model:** Die Feldbeschreibungen von `VisualBox` versprechen keine Ausnahmen mehr, die keine Regel anwendet.

## [0.1.1] - 2026-12-07

### Changed

- **i18n:** `Locale` ist jetzt der Typ aus `a11y-rules` (`pub use`), nicht mehr ein eigenes, gleichlautendes Enum; der Pfad `visual_audit::Locale` bleibt. Das Feature `de` schaltet `a11y-rules/de` mit ein. Neue Abhängigkeit auf `a11y-rules` (ohne Vorgabe-Features); `visual-wasm` wächst dadurch um unter 0,1 KiB gzip. Ohne eigenes `de` kann `Locale::De` per Feature-Vereinigung auftauchen und wird dann englisch beantwortet.

## [0.1.0] - 2026-12-03

### Added

- **anomalies:** Regeln `visual/blank-viewport` und `visual/broken-image-box` (Schwere `Low`, nur `Review`).
- **backdrop:** `sample_backdrop` und `sample_backdrop_with` tasten den Hintergrund einer Box aus einem Screenshot ab und liefern `a11y_dom::Backdrop` für die Kontrastregel in `a11y-rules`; das Crate urteilt nicht selbst über Kontrast.
- **baseline:** `compare_baseline` mit `BaselinePolicy` und `BaselineVerdict` (beide serde); `baseline_report` macht daraus den Befund `visual/regression` oder `NotRun`.
- **corpus:** eigene, reduzierte HTML-Fälle je Regel (Verstoß und sauber), gerendert zu Screenshot und Boxen, dazu die Kalibrierung an 24 echten Seiten als Daten; Belege je Regel: [visual-audit](https://casoon.github.io/barrierlab/docs/packages/visual-audit/).
- **geometry:** `css_to_device_rect` als einzige Umrechnung von CSS- in Gerätepixel, getestet mit `dpr` 1,0, 1,5 und 2,0.
- **i18n:** Feature `de` (Vorgabe) schaltet deutsche Befundtexte über `Locale`.
- **layout:** Regeln `visual/text-overlap`, `visual/viewport-overflow` (Fail bei höchstens 320 CSS-px, sonst Review), `visual/container-clipped` und `visual/fixed-obscures-content` (urteilt nur mit Paint-Reihenfolge aus `top_nodes`).
- **model:** `VisualSnapshot`, `VisualBox` mit Buildern, dazu `VisualCapture` und `RectData` (serde) für das JSON des Sammlers.
- **registry:** `METAS` deklariert alle Regelkennungen mit WCAG-Bezug vorab; ein Test verhindert undeklarierte Kennungen.
- **run:** `run` und `run_in` halten jede Regel in `rule_runs` fest; fehlender Screenshot oder fehlende Boxen ergeben `NotRun::CapabilityMissing`, nie ein stilles Bestanden.
- **xtask:** `xtask/collect.mjs` rendert eine Seite in Chromium und schreibt Screenshot und Boxen; nicht Teil des veröffentlichten Crates.
