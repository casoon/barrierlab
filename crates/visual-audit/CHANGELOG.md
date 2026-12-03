# Changelog

Alle nennenswerten Änderungen an `visual-audit` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

### Added

- **backdrop:** `sample_backdrop` und `sample_backdrop_with` tasten den Hintergrund einer Box aus einem Screenshot ab (Alpha gegen die Canvas-Farbe, Rand-Inset in Gerätepixeln, Gitterabstand für große Boxen) und liefern `a11y_dom::Backdrop` für die Kontrastregel in `a11y-rules`; das Crate urteilt nicht selbst über Kontrast.
- **geometry:** `css_to_device_rect` ist die einzige Umrechnung von CSS- in Gerätepixel (Anfang abgerundet, Ende aufgerundet, auf das Bild begrenzt), getestet mit `dpr` 1,0, 1,5 und 2,0.
- **layout:** Regeln `visual/text-overlap`, `visual/viewport-overflow` (Fail bei höchstens 320 CSS-px, sonst Review), `visual/container-clipped`, `visual/target-size-minimum` (2.5.8 mit exakter 24-px-Kreis-Ausnahme sowie Ausnahmen Inline, User agent control, Essential und Equivalent) und `visual/fixed-obscures-content`; Überlappungen über Sweep-Line auf der x-Achse, Eltern-Kind-Paare ausgenommen.
- **anomalies:** Regeln `visual/blank-viewport`, `visual/broken-image-box` und `visual/text-edge-clip` melden ausschließlich `Review`.
- **baseline:** `compare_baseline` mit `BaselinePolicy` (Pixelanteil, SSIM, Farbschwelle, benannte Ignore-Regionen) und `BaselineVerdict` (`Match`, `Regressed`, `DimensionChanged`, `MissingBaseline`), beide mit serde; `baseline_report` macht daraus Befund (`visual/regression`) oder `NotRun`.
- **run:** `run` und `run_in` führen alle Regeln und halten jede in `rule_runs` fest; fehlender Screenshot oder fehlende Boxen ergeben `NotRun::CapabilityMissing`, unbrauchbare Eingaben `NotRun::Errored`, nichts Anwendbares `NotRun::NotApplicable`.
- **registry:** `METAS` deklariert alle Regelkennungen mit WCAG-Bezug vorab; ein Test stellt sicher, dass keine undeklarierte Kennung ausgegeben wird.
- **i18n:** Feature `de` (Vorgabe) schaltet deutsche Befundtexte über `Locale`; ohne das Feature gelangen sie nicht in den Binärcode.
