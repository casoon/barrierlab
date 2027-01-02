# Changelog

Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.21.0] - 2027-01-02

### Added

- **`withGeneratedText`:** nimmt den Text aus `::before`/`::after` entgegen; er geht in Namen und Beschreibungen ein. Ohne den Aufruf ändert sich nichts.
- **`withRendering`:** Bits 6 und 7 der `flags` tragen `text-transform`; `uppercase` und `lowercase` wirken auf Namen und Beschreibungen.

## [0.20.0] - 2026-12-31

### Breaking

- **`Scan::with_rendering` (`withRendering`):** gibt in Rust `Result<(), JsValue>` statt `()` zurück und wirft in JavaScript einen `Error`, wenn die Spaltenlängen nicht zur Arena passen.
- **Abhängigkeiten:** baut auf `a11y-dom`, `a11y-report`, `a11y-rules` und `accname` 0.33.

### Fixed

- **Spaltenprüfung:** `Arena::from_columns` weist ungültige UTF-8-Schnitte im Blob ab, `Scan::with_layout` prüft die Spaltenlängen gegen die Knotenzahl, `RenderArena` sichert Spaltenzugriffe bei abweichenden Längen ab und verlangt endliche, nichtnegative Werte für `bounds`, `font_size_px` und `min_width_px`.

## [0.19.2] - 2026-12-29

### Changed

- **Regeln:** Stand von `a11y-rules` 0.32.2: `tables/header-without-data` meldet bei überstehendem `rowspan` nicht mehr falsch; `color/link-indistinct` prüft auch Links unter Klassen wie `logout-link` oder `DialogOverlay`, `motion/reduced-motion-ignored` auch Seiten mit einer Abschaltung wie `.footer *`.
- **Regeln:** Fünf neue Regeln aus `a11y-rules`: `headings/visual-only` (nur mit `withRendering`), `lists/visual-only`, `tables/header-empty`, `forms/label-multiple` und `images/alt-empty-with-title`; `label-in-name/mismatch` vergleicht an Wortgrenzen (casoon/barrierlab#408).
- **Größe:** Jede Regel steht nur noch einmal im Artefakt statt je einmal für Läufe mit und ohne `withRendering`, und die Routinen für Kommazahlen und Kleinschreibung sind kleiner. Berichte ändern sich dadurch nicht.

## [0.19.1] - 2026-12-27

### Changed

- **Regeln:** Stand von `a11y-rules` 0.32.1. Ein ruhendes Diagramm mit `data-viz` allein löst `display/toggle-missing` und `display/init-missing` nicht mehr aus (casoon/auditmysite#1412).

## [0.19.0] - 2026-12-25

### Added

- **`withRendering`:** Bit 4 (`display: inline`) und Bit 5 (`contents`) der `flags`; ohne sie galt jedes Element als `block`, und ein Name wie aus `<span>Bar</span>riere` bekam ein Leerzeichen. Ohne die Bits ändert sich nichts.

### Changed

- **Regeln:** Stand von `a11y-rules` 0.32.0.
- **Typen:** `report.d.ts` nennt `Finding.basis` sowie `Location.position` und `end`.

### Fixed

- **`inert`:** Regeln über Rolle und Name melden nicht mehr in inerten Teilbäumen; ein offener `<dialog>` ohne eigenes `inert` wird weiter geprüft.

## [0.18.0] - 2026-12-07

### Changed

- **BREAKING, `withLayout`:** die Layout-Spalten tragen eine Formatversion: `withLayout(version, flags: Uint16Array, order, min_width_px, bounds)`, Version `1` = bisheriges Bitmuster. Falsche Version oder reserviertes Bit wirft einen `Error`, die Layout-Regeln laufen dann nicht. Migration: `Uint16Array` statt `Uint8Array`, `1` als erstes Argument; Format und Bits in [docs/packages/a11y-wasm.md](../../docs/packages/a11y-wasm.md#layout-format-version) (casoon/barrierlab#308).

## [0.17.5] - 2026-12-02

### Added

- **`withRendering`:** Bit 3 der `flags` markiert einen Knoten als optisch verborgen (`.sr-only`-Muster); `contrast/*` überspringt ihn, ohne dass der Host Farben fälschen muss (casoon/barrierlab#292). Ohne das Bit ändert sich nichts.

### Changed

- **Regeln:** `color/link-indistinct` und `contrast/control-*` stehen ohne Messung als `not_run: capability_missing` im Bericht, auch auf Seiten ohne passenden Link oder Bedienelement, statt als gelaufen mit null Befunden (casoon/barrierlab#291).

## [0.17.4] - 2026-11-26

### Changed

- **Regeln:** baut gegen `a11y-rules` 0.31.2: neue Kennung `images/css-image-text-alternative` (1.1.1, F3, `REVIEW`); sie läuft hier nicht, weil die Seite die Bilder aus CSS nicht meldet, und steht als nicht gelaufen im Bericht.

## [0.17.3] - 2026-11-24

### Changed

- **Regeln:** baut gegen `a11y-rules` 0.31.1: `role="img"` ohne Namen meldet `images/role-img-name-missing`, `meter`/`progressbar` ohne Namen `names/indicator-name-missing` (beide 1.1.1), und `media/video-captions-missing` zählt ein `<track>` ohne `kind` als Untertitelspur.

## [0.17.2] - 2026-11-23

### Added

- **Beschreibung:** `Semantics::accessible_description` über `accname::description`; damit läuft `names/description-duplicates-name` (casoon/barrierlab#260).
- **Regeln:** mit `a11y-rules` 0.31.0: `focus/indicator-missing` (F78), `tables/header-missing` (F91), `media/video-captions-missing`, Kontrast unter `opacity` und Text in `aria-hidden`-`<svg>` als `REVIEW`.

### Changed

- **Abhängigkeiten:** baut auf `a11y-dom`, `a11y-report`, `a11y-rules` und `accname` 0.31.0 statt 0.30.12; die JS-Schnittstelle bleibt unverändert.
- **Layout:** `Layout::focus_outline_removed` bleibt `None`; der Browser bewegt den Fokus, die Kaskade für den fokussierten Zustand rechnet dieses Paket nicht (casoon/barrierlab#228).
- **Größe:** Größenbudget auf 205 KB gzip angehoben; gemessen 200,8 KB mit den neuen Regeln.

## [0.17.1] - 2026-11-17

### Changed

- **Regeln:** baut gegen `a11y-rules` 0.30.12: `keyboard/hidden-focusable` zählt ein Modal ohne Box (0×0, etwa OneTrusts geschlossenes Einstellungsfenster) nicht mehr als offen.

## [0.17.0] - 2026-11-17

### Added

- **Messspalten:** `Scan.withMedia(nodes, paused, muted, duration, has_audio)` liefert die Wiedergabe selbststartender `<audio>`- und `<video>`-Elemente; damit läuft `media/audio-autoplay-measured` statt als `not_run` zu erscheinen. `paused`, `muted` und `has_audio` sind `1`, `0` oder `-1` (nicht bestimmt), `duration` in Sekunden (`Infinity` für einen Datenstrom, `NaN` nicht bestimmt).

### Changed

- **Größe:** Größenbudget auf 200 KB gzip angehoben (Entscheidung vom 17.11.2026); das Modul lag mit den Regeln aus `a11y-rules` 0.30.x bei 195,0 KB.

## [0.16.1] - 2026-11-17

### Changed

- **Regeln:** baut gegen `a11y-rules` 0.30.11 statt 0.29.0: die Korrekturen aus dem Abgleich mit den W3C-ACT-Testfällen (0.30.x), dazu die Regeln `orientation/locked`, `timing/meta-refresh-enhanced` und `media/audio-autoplay-measured`. Die Messspalte für selbststartende Medien liefert `a11y-wasm` noch nicht; `media/audio-autoplay-measured` steht ohne sie als `not_run` in `rule_runs`.

## [0.16.0] - 2026-11-09

### Added

- **Shadow DOM:** `Scan.withScopes(scopes)` setzt den Baumbereich je Knoten (`0` Dokument, sonst Shadow Root); ID-Verweise treffen nur Ziele im eigenen Bereich, dieselbe ID in zwei Bereichen ist kein Duplikat. `Arena::set_scopes` prüft Länge, Wurzel und Wertebereich (casoon/liveaudit#10).
- **Messspalten:** `Scan.withFrames`, `withTransforms`, `withPasteProbes`, `withFocusCover` und `withTextSpacing` (dünn besetzt, je Spalte optional; eine fehlende Spalte bleibt „nicht gemessen" und die Regel `NotRun`). Das Cargo-Feature `probes` ist Standard und lässt sich mit `--no-default-features` abschalten (casoon/liveaudit#16).
- **Größe:** Größenbudget auf 180 KB gzip angehoben (Entscheidung vom 09.11.2026), weil die Messspalten rund 9 KB brauchen (gemessen 178,8 KiB gzip).
- **Build:** `packages/a11y-wasm/build.mjs` liest `A11Y_WASM_FEATURES` für zusätzliche Cargo-Features.

### Changed

- **Breaking, nicht gemessen:** Ohne Layout-Spalten stehen die Heuristiken mit `NotRun::CapabilityMissing` in `rule_runs` statt mit `untested`-Befund am Wurzelknoten; Folge aus `a11y-rules`; casoon/barrierlab#145.

## [0.15.2] - 2026-11-08

### Changed

- **Regeln:** baut gegen `a11y-rules` 0.28.3 mit fünf neuen Regeln (`frames/cross-origin`, `orientation/root-rotated`, `auth/paste-blocked`, `focus/obscured-enhanced`, `text-spacing/clipped`). Ein Host ohne die zugehörigen Messungen bekommt bis zu fünf `not_run`-Einträge mehr je Lauf; die Spalten für diese Messungen liefert `a11y-wasm` noch nicht.

## [0.15.1] - 2026-11-07

### Changed

- **Regeln:** baut gegen `a11y-rules` 0.28.2; `keyboard/hidden-focusable` meldet hinter einem offenen Modal Review statt Fail (casoon/barrierlab#90).

## [0.15.0] - 2026-11-06

### Added

- **TypeScript:** `Report.schema: number` in der `.d.ts` (Version des JSON-Vertrags, derzeit 1).
- **TypeScript:** `Report.inputs?: InputNote[]` und `InputKind` in der `.d.ts`.
- **TypeScript:** `Scan.run()` ist als `Report` typisiert (`Report`, `Finding`, `RuleRun`, `Summary`, `Outcome`, `Severity` und weitere in der `.d.ts`); ein Test hält die Felder gegen die Serialisierung von `a11y-report`.

### Changed

- **Schnittstelle:** `new Scan(...)` prüft die Spalten des Collectors und wirft einen `Error` mit Angabe der Spalte, statt das Modul bei ungleichen Längen oder Indizes außerhalb des Bereichs abzubrechen.
- **npm:** `@casoon/a11y-wasm` wird aus einem GitHub-Actions-Workflow mit Trusted Publishing und Provenance veröffentlicht; das Paket enthält jetzt LICENSE und README.

## [0.14.0] - 2026-10-24

### Changed

- **Größe:** 154,4 KB gzip.
- **Regeln:** Gebaut auf `a11y-rules` 0.24.0: `links/generic-name` mit der Liste aus
  auditmysite (15 Sprachen) und Kontextauswertung, neu `links/url-name`,
  `links/single-character-name`, `links/new-window-unannounced` und
  `links/purpose-link-only`. Keine Änderung an der Schnittstelle.

## [0.13.0] - 2026-10-23

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.23.0: sieben neue `manual/*`-Punkte und
  `contrast/control-*` (1.4.11). Keine Änderung an der Schnittstelle.
- **Rendering:** Baumbereiche (Shadow DOM) liefert dieses Paket noch nicht; alle Knoten liegen
  im Dokumentbereich, die ID-Auflösung bleibt damit wie bisher. Die neuen Stilfelder für
  1.4.11 sind `None`.

## [0.12.0] - 2026-10-05

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.22.0: `targets/size-enhanced` (2.5.5) und die
  überarbeiteten Heuristiken. Keine Änderung an der Schnittstelle.
- **Rendering:** `pointer_events_none` und `animating` liefert dieses Paket noch nicht (`None`).

## [0.11.0] - 2026-10-05

### Changed

- **Größe:** Größenbudget auf 170 KB gzip angehoben (gemessen 150,0 KB).
- **Regeln:** Gebaut auf `a11y-rules` 0.21.0: `contrast/text-enhanced` (1.4.6), Kontrast ohne
  optisch verborgenen und mit überdecktem Text, Messwerte als Evidence.
- **Rendering:** `Layout` ist feldweise optional; dieses Paket füllt jedes Feld. Abtastung und
  `visually_hidden` liefert es noch nicht.

## [0.10.0] - 2026-10-05

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.20.0: die Regeln `lists/role-redundant`,
  `color/link-indistinct` und `keyboard/scrollable-region-not-focusable`. Keine Änderung an der Schnittstelle.
- **Rendering:** Die Stilfelder und den Scroll-Überhang, die diese Regeln brauchen, liefert
  dieses Paket noch nicht; sie stehen als `UNTESTED` im Bericht, sobald es etwas zu prüfen
  gäbe.

## [0.9.1] - 2026-10-03

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.19.1. Keine Änderung an der Schnittstelle.

## [0.9.0] - 2026-10-03

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.19.0. Keine Änderung an der Schnittstelle.
- **Rendering:** Die neuen Regeln über Stylesheets laufen hier noch nicht — das Paket gibt
  keine Stylesheets weiter; sie stehen als nicht gelaufen im Bericht.

## [0.8.0] - 2026-10-03

### Changed

- **Größe:** Das Größenbudget liegt seitdem bei 150 KB gzip (gemessen 142,8 KB).
- **Regeln:** Gebaut auf `a11y-rules` 0.18.0: die Regeln aus B5–B7 (barrierlab#18–#20) —
  Links und Zeiger, Bilder und Medien, Tabellen, Dokument, Sprache und Rollen — und die
  statischen `viz/*`- und `display/*`-Regeln der Darstellungskonvention (barrierlab#22).
  Keine Änderung an der Schnittstelle.

## [0.7.0] - 2026-10-01

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.17.0: die Landmark- und Strukturregeln aus B4
  (barrierlab#17) — eindeutige, oberste und doppelte Landmarks, Inhalt außerhalb von
  Landmarks, Seite ohne Überschriften, Tastaturerreichbarkeit, Dialog ohne Fokusziel,
  Akkordeon. Keine Änderung an der Schnittstelle.

## [0.6.0] - 2026-10-01

### Changed

- **Größe:** Das Größenbudget liegt seitdem bei 130 KB gzip.
- **Regeln:** Gebaut auf `a11y-rules` 0.16.0: die Formularregeln aus B3 (barrierlab#16) —
  autocomplete, Zweck, Fehlerkennzeichnung, Gruppen, Pflichtfelder, Anweisungen, Absenden,
  wiederholte Eingabe, Kontextwechsel, CAPTCHA. Keine Änderung an der Schnittstelle.

## [0.5.0] - 2026-10-01

### Changed

- **Größe:** 111,6 KB gzip bei 110 KB Budget (112.640 Byte).
- **Regeln:** Gebaut auf `a11y-rules` 0.15.0: die Namensregeln aus B2 (barrierlab#15) —
  Pflichtnamen, Dialoge, `<summary>`, Live-Regionen, Label in Name. Keine Änderung an der Schnittstelle.

## [0.4.0] - 2026-10-01

### Changed

- **Größe:** Das Größenbudget liegt seitdem bei 110 KB gzip.
- **Regeln:** Gebaut auf `a11y-rules` 0.14.0: die ARIA-Attributregeln aus B1 (barrierlab#14)
  laufen jetzt auch in der Seite — erlaubte/verbotene Attribute, Werte, Pflicht-Eltern und
  -Kinder, Tabs, Combobox, popover/inert. Keine Änderung an der Schnittstelle.

## [0.3.1] - 2026-09-30

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.13.5. Keine Änderung an der Schnittstelle; übernimmt
  die Fehlalarm-Korrekturen aus 0.13.1–0.13.5 (Viewport-Trenner, Pflichtattribute nach
  ARIA 1.2, `aria-activedescendant`, Landmark-Grenze über Rollen, Sprunglink am Ziel und zum
  Hauptinhalt, `img` mit `aria-label`/`title`, SVG im benannten Link, geschlossenes
  `<details>`, eingeklapptes `aria-controls`, main-missing hinter offenem Dialog).

## [0.3.0] - 2026-09-30

### Added

- **Scan:** `Scan.withLayout(flags, order, minWidthPx, bounds)`: Layout und Geometrie für die
  heuristischen Regeln; `RenderArena` bedient damit `bounds` und `layout`. `withRendering`
  bleibt unverändert. Größe 168,5 → 197,6 KB roh, 80,9 → 92,4 KB gzip.

### Changed

- **Regeln:** Gebaut auf `a11y-rules` 0.13.0. Übernimmt den Geltungsbereich je Regel: Befunde an
  versteckten Elementen entfallen (liveaudit#1, #3, #4), dazu Checkliste und Heuristiken
  (liveaudit#6, #7).
- **RenderArena:** `RenderArena` berechnet den Namen mit `accname::name_rendered`: Per
  `display: none` versteckte Labels und Teilbäume tragen nichts bei.

## [0.2.1] - 2026-09-28

### Changed

- **Größe:** Baut `a11y-rules` ohne das Feature `de`: Das Modul trägt keine deutschen Texte
  mehr, die es in der laufenden Seite nie ausgibt. 173,6 → 168,4 KB roh, 83,3 → 80,9 KB gzip.
  Befunde und Texte unverändert.

## [0.2.0] - 2026-09-28

### Changed

- **Regeln:** Gegen `a11y-*` 0.12.0 gebaut: `ids/duplicate` meldet nur noch doppelte IDs, auf
  die ein IDREF zeigt (WCAG 2.2, Kriterium 4.1.2). Befundtexte bleiben englisch — die
  Sprache wählt der Host, und die laufende Seite spricht Englisch.

## [0.1.1] - 2026-09-23

### Changed

- **Regeln:** Gegen `a11y-*` 0.11.0 gebaut (englische Befundtexte).
- **Contributors:** `bool::then` mit Closure durch `then_some` ersetzt — clippy-Befund, der in
  liveaudit nie auffiel, weil dort nur der Pages-Workflow lief.

## [0.1.0] - 2026-09-23

### Added

- **Paket:** Erster Release. Herausgezogen aus `casoon/liveaudit` (`packages/core`, dort
  `liveaudit-core` mit `publish = false`): Arena-Adapter auf `a11y-dom` und die
  `wasm-bindgen`-Grenze über `a11y-rules`. Keine eigenen Regeln.
