# Changelog

Alle nennenswerten Änderungen an `a11y-static` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.9.0] - 2027-01-02

### Added

- **Auswertung je Ziel:** `Page::evaluate` liefert auf Wunsch `a11y_report::Evaluations` mit Quelltextstellen. Fehlt ein Stylesheet, gilt keine Regel über dargestellten Inhalt als bestanden oder nicht anwendbar. `Page::audit` bleibt unverändert (casoon/barrierlab#434). Details: [a11y-static](https://casoon.github.io/barrierlab/docs/packages/a11y-static/#evaluations-per-target).
- **Host-Daten:** `Page` behält `ParseErrorKind::DuplicateAttribute`-Positionen aus `html5-parser` für `Document::duplicate_attributes`, und `Host::frame_has_focusable` prüft fokussierbare Elemente in `iframe[srcdoc]`.

## [0.8.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** baut auf den a11y-Crates 0.33, `style-cascade` 0.6, `stylesheet-parse` 0.3 und `html5-parser` 0.6; die öffentlichen Berichtstypen stammen aus `a11y-report` 0.33.

### Changed

- **Performance:** `Host::is_rendered` prüft nur noch `display` und `visibility` mit geerbtem Ketten-Cache statt für jeden Knoten und Vorfahren den gesamten `ComputedStyle` zu berechnen; `computed_style` und `accessible_name` werden je Knoten zwischengespeichert.

### Fixed

- **Laufzeit:** Tief geschachtelte Seiten werden in Millisekunden statt Minuten geprüft: 200 verschachtelte `div` brauchten über eine halbe Minute.
- **Eingaben:** `<math><mtext>x</p>` hält die Prüfung nicht mehr endlos fest (`html5-parser`). `@import "grün.css"` führt nicht mehr zu einem Panic, tief geschachtelte Selektoren und Medienbedingungen nicht mehr zum Stapelüberlauf (`style-cascade`, `media-query-parse`).
- **Beschreibung & Animationen:** `accessible_description` nutzt `accname::description_rendered`, und `finite_animation_s` weist nicht-endliche oder negative Werte für Dauer und Wiederholungen ab.
- **Eingaben:** Nach einem Attribut wie `href="?x=1&t"` wird der Rest der Seite wieder geprüft. Bisher gingen das Element und alles danach verloren (`html5-parser`).

## [0.7.1] - 2026-12-29

### Added

- **Regeln:** Fünf neue Regeln aus `a11y-rules` 0.32.2: `headings/visual-only`, `lists/visual-only`, `tables/header-empty`, `forms/label-multiple` und `images/alt-empty-with-title` (casoon/barrierlab#408).

### Changed

- **Fokus:** Ob die Tabtaste ein Element erreicht, entscheidet `per_tab_reachable` aus `a11y-rules` 0.32.2 statt einer eigenen Kopie.

### Fixed

- **Regeln:** Stand von `a11y-rules` 0.32.2, mit weniger Fehlalarmen bei `tables/header-without-data` und bisher übersehenen Befunden bei `motion/reduced-motion-ignored`, `color/link-indistinct` und `label-in-name/mismatch`.
- **Byte Order Mark:** Ein U+FEFF am Anfang von HTML oder Stylesheet zählt nicht mehr zum Inhalt (`html5-parser` 0.5.3, `stylesheet-parse` 0.2.1).

## [0.7.0] - 2026-12-25

### Breaking

- **Abhängigkeiten:** baut auf den a11y-Crates 0.32, `style-cascade` 0.5 und `stylesheet-parse` 0.2; die öffentlichen Berichtstypen stammen aus `a11y-report` 0.32.

### Added

- **Animationsdauer:** `finite_animation_s` aus der Kaskade (Dauer mal Wiederholungen); `motion/long-animation` läuft damit auch hier (casoon/barrierlab#359).
- **Stelle im Stylesheet:** Verlinkte Blätter heißen nach ihrem `href`, so nennen die Belege `declared_at` Datei, Zeile und Spalte.

### Fixed

- **Fehlende Stylesheets:** Von `appearance` wird nur noch `none` aus den bekannten Blättern behauptet; ohne ein solches sind die `contrast/control-*`-Regeln nicht gelaufen statt ohne Befund.
- **Fokus:** Welche Elemente die Tabtaste erreicht, folgt `a11y-rules`: keine inaktiven Formularfelder (auch unter `fieldset disabled`), dafür `contenteditable` und `audio`/`video` mit `controls`.

## [0.6.2] - 2026-12-07

### Fixed

- **Kontrast bei `clamp()`-Schriftgrößen:** `Rendering::font_size_min_px` aus der Kaskade; Text, dessen `clamp()`-Untergrenze schon groß ist, misst gegen 3:1 statt 4,5:1 (casoon/barrierlab#302).
- **Kontrast über einer positionierten Hinterlegung:** Text über einem `absolute inset-0`-Geschwister mit eigenem Hintergrund oder Verlauf ist `contrast/text-undetermined` statt eines Fehlschlags gegen den Hintergrund des Vorfahren (casoon/barrierlab#303).

## [0.6.1] - 2026-11-26

### Added

- **Bilder aus CSS:** `generated_images` aus der Kaskade; die neue Regel `images/css-image-text-alternative` läuft damit auch hier (casoon/barrierlab#273).

## [0.6.0] - 2026-11-23

### Breaking

- **Abhängigkeiten:** baut auf `a11y-dom`, `a11y-report`, `a11y-rules` und `accname` 0.31.0 und `style-cascade` 0.4.0; die öffentlichen Berichtstypen stammen aus `a11y-report` 0.31.

### Added

- **Fokus:** `Rendering::layout` füllt `focus_visible` und `focus_outline_removed` für per Tab erreichbare Elemente aus der Kaskade im fokussierten Zustand. Damit meldet `focus/indicator-missing` einen entfernten Rahmen als Verstoß, auch wenn die Seite irgendwo ein `:focus-visible` setzt (casoon/barrierlab#228, A1).
- **Beschreibung:** `Semantics::accessible_description` über `accname::description`; damit läuft `names/description-duplicates-name` (casoon/barrierlab#260).

## [0.5.2] - 2026-11-17

### Added

- **Layout aus der Kaskade:** `Rendering::layout` liefert `order`, umgekehrte Flex-Richtung, `cursor: pointer` und endlose Animationen. Damit laufen `order/visual-mismatch`, `keyboard/pointer-only` und `motion/infinite-animation` auch ohne Browser und melden Prüfhinweise statt „nicht gemessen" (casoon/barrierlab#228).

## [0.5.1] - 2026-11-14

### Fixed

- **Kontrast:** liefert Farbpaare (`Rendering::color_pairs`) statt Verlaufsstufen als Pixelstichproben; dadurch keine falschen `FAIL` mehr bei Verläufen. Mit den Regelkorrekturen aus `a11y-rules` 0.30.2.

## [0.5.0] - 2026-11-11

### Added

- **`help_url`:** `Page::audit` und `audit` setzen `Finding::help_url` auf die Zeile der Regel in der Regelreferenz. Neu: `rule_anchor` und `rule_help_url` (casoon/barrierlab#194).

## [0.4.0] - 2026-11-11

### Added

- **Quellposition:** `Page::audit` setzt zusätzlich `Location::end`: das Ende des Start-Tags (exklusiv), nicht des ganzen Elements. Bei Textknoten bleibt es leer (casoon/barrierlab#194).

## [0.3.0] - 2026-11-09

### Changed

- **Breaking, Abhängigkeiten:** baut auf `a11y-dom`, `a11y-report`, `a11y-rules` und `accname` 0.29.0 auf; die öffentlichen Berichtstypen stammen aus `a11y-report` 0.29, und Regeln ohne Voraussetzung stehen als `NotRun` in `rule_runs` statt als `UNTESTED`-Befund (Folge aus `a11y-rules`; casoon/barrierlab#145).

## [0.2.1] - 2026-11-08

### Added

- **Webfont-`@import`:** `Sheet::inert(source)` erklärt ein Blatt als ohne Wirkung auf Stile (nur `@font-face`); der `@import`, den es beantwortet, entfällt, statt jede Farbe unbestimmt zu machen. Der Host entscheidet, das Crate rät nicht aus der URL (casoon/barrierlab#145).
- **Import-Auflösung:** Die Expansion steckt jetzt in `style_cascade::expand_imports` und ist dort öffentlich; `a11y-static` benutzt sie selbst (casoon/barrierlab#145).
- **Quellposition:** `Page::audit` setzt `Location::position` (Zeile und Spalte ab 1, Byte-Versatz ab 0, der `<` des Start-Tags) an jedem Befund mit Knoten. Für vom Parser ergänzte Elemente gilt die Stelle des nächsten Vorfahren aus dem Quelltext, sonst bleibt das Feld leer. Welche Befunde keine Position bekommen, steht in der Doku.

## [0.2.0] - 2026-11-07

### Added

- **Ausfallgrund:** `Sheet::failed(source, reason)`; der Grund steht im `detail` des `StylesheetUnavailable`-Vermerks, die Kontrastregeln bleiben `untested`.
- **`@import`:** Ein Host, der importierte Blätter lädt, übergibt sie in `Sheet::imports`; `StylesheetUnresolved` entfällt dann. `layer`, `layer(x)`, `supports()` und Medienliste am `@import` gelten für das übergebene Blatt (Cascade 5 §6.4.1). Ohne Treffer, mit Fehlschlag und bei Zyklen bleibt der Import unaufgelöst.
- **Leeres `href`:** Ein `<link rel=stylesheet>` ohne brauchbares `href` ergibt einen `StylesheetUnavailable`-Vermerk statt still zu fehlen.
- **Doku:** URL-Auflösung und Abruf liegen beim Host.

### Changed

- **`Sheet` (inkompatibel zu 0.1.0):** `#[non_exhaustive]` mit den neuen Feldern `failure` und `imports`; Aufbau über `Sheet::new`, `Sheet::failed`, `with_media`, `with_imports`. `media` am `Sheet` ist jetzt das `media` des `<link>`, das es beantwortet, kein Überschreiben mehr; ohne `media` passt es auf jeden Link mit dem `href`.
- **Zuordnung:** Ein `<link>` wird über `href` plus `media` zugeordnet; zwei Links mit gleichem `href` und verschiedenem `media` bekommen je ihr Blatt.

## [0.1.0] - 2026-11-06

### Added

- **Fassade:** `audit(html, sheets, env)` und `Page::audit` prüfen statisches HTML mit allen Regel-Tiers (Struktur, Semantik, Darstellung, Stylesheets) in der richtigen Reihenfolge; der Host holt nur noch die Stylesheets.
- **Seite:** `Page::parse` und `Page::stylesheet_refs` finden `<link rel=stylesheet>` (ohne `alternate`, ohne `disabled`, mit `href`) und `<style>` in Dokumentreihenfolge samt `media`; die Kaskade wertet `media` gegen die `Environment` aus.
- **Eingaben:** Ein `<link>` ohne mitgeliefertes `Sheet` ergibt einen `InputNote` `StylesheetUnavailable`, ein nicht aufgelöstes `@import` einen `StylesheetUnresolved`; solange ein solcher Vermerk vorliegt, meldet der Host keine Farben, die Kontrastregeln ergeben `untested` statt bestanden oder verfehlt.
- **Host:** Der `html5-parser`-Baum wird ohne Kopie gelesen; `aria-hidden`, `inert`, das `hidden`-Attribut und `display: none` aus der Kaskade zählen als nicht dargestellt.
- **Feature `de`:** deutsche Befundtexte, durchgereicht an `a11y-rules`.
