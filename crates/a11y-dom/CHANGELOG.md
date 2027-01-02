# Changelog

Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/).
Einträge bis 0.10.1 stehen gesammelt in der
[a11y-core-Historie](https://casoon.github.io/barrierlab/docs/packages/a11y-core-history/) — die vier Crates lagen bis dahin im
Repository `casoon/a11y-core`.

## [Unreleased]

## [0.34.0] - 2027-01-02

### Added

- **Host-Haken:** `Document::duplicate_attributes` (Standard `None`) für gemeldete doppelte HTML-Attribute und `Rendering::frame_has_focusable` (Standard `None`) zur Prüfung fokussierbarer Inhalte in eingebetteten Frames.
- **Gerenderter Text:** `Rendering::generated_text` (`GeneratedText`, `PseudoElement`) und `Rendering::text_transform` (`TextTransform`), beide mit Vorgabe `None` = nicht gemessen. „Kein Text“ (`Absent`) und „nicht ermittelbar“ (`Undetermined`) sind getrennte Werte.

## [0.33.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** Der optionale Adapter (Feature `html5-parser`) baut auf `html5-parser` 0.6.

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.33.0.

### Fixed

- **Deklaratives Shadow DOM:** `Html5Node::tree_scope` vergibt für den Inhalt von `<template shadowrootmode="open|closed">` einen eigenen `TreeScope` je Shadow Root, sodass IDs und ID-Verweise (`aria-labelledby`, `label[for]`) wie im Browser auf ihren Baumbereich begrenzt bleiben.

## [0.32.2] - 2026-12-29

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.32.2; keine eigene Änderung.

## [0.32.1] - 2026-12-27

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.32.1; keine eigene Änderung.

## [0.32.0] - 2026-12-25

### Added

- **Dokumentkennung:** `Node::document_identity` (Vorgabe `None`) unterscheidet Dokumente für Zwischenspeicher je `NodeId`; `Arena` und der `html5-parser`-Adapter geben sie an (casoon/barrierlab#375).
- **Animationsdauer:** `Rendering::finite_animation_s` nimmt die aktive Dauer der längsten endlichen, von selbst startenden Animation eines Elements auf; Vorgabe `None`, nicht gemessen (casoon/barrierlab#359).

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.32.0.
- **Parsebaum:** Der Inhalt eines `<template>` erscheint beim `html5-parser`-Adapter nicht mehr als Kind des Elements; ID-Auflösung, Selektoren und Regeln sehen das inerte Markup nicht. `<template shadowrootmode="open|closed">` bleibt sichtbar.

### Fixed

- **Arena:** `root()` auf einer leeren Arena panickt mit einer erklärenden Meldung statt mit einem Indexfehler; die Dokumentation nennt, dass nur der erste Knoten die Wurzel ist.

## [0.31.12] - 2026-12-16

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.12; keine eigene Änderung.

## [0.31.11] - 2026-12-15

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.11; keine eigene Änderung.

## [0.31.10] - 2026-12-14

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.10; keine eigene Änderung.

## [0.31.9] - 2026-12-12

### Changed

- **Gleichschritt:** Gemeinsame Patchversion der vier a11y-Crates.

## [0.31.8] - 2026-12-10

### Changed

- **Gleichschritt:** mit `a11y-dom` 0.31.8; keine eigene Änderung.

## [0.31.7] - 2026-12-10

### Changed

- **Gleichschritt:** mit `a11y-dom` 0.31.7; keine eigene Änderung.

## [0.31.6] - 2026-12-07

### Added

- **`Rendering::font_size_min_px`:** eine sichere Untergrenze der Schriftgröße, wenn `ComputedStyle::font_size_px` fehlt, etwa bei `clamp(1.55rem, 2.4vw, 2.25rem)`; Vorgabe `None`, bestehende Hosts bleiben gültig (casoon/barrierlab#302).

### Deprecated

- **`Interaction` (Tier 4):** das Trait, `Tier::Interaction`, `Caps::interaction` und `Caps::with_interaction` sind `#[deprecated]` (seit 0.31.6). Kein Host implementiert sie, keine Regel nutzt sie; neue Messungen kommen als Vorgabemethode auf `Rendering`. Entfernung im nächsten Breaking-Release der a11y-Crates (casoon/barrierlab#308).

## [0.31.5] - 2026-12-03

### Added

- **`Color`:** `relative_luminance()`, `contrast_ratio(other)` und `composite_over(back)` — die WCAG-2.x-Kontrastmathematik, bisher privat in `a11y-rules`, jetzt für alle Pakete über dem Modell gemeinsam.

## [0.31.4] - 2026-12-02

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.4; keine eigene Änderung.

## [0.31.3] - 2026-11-26

### Changed

- **Gleichschritt:** mit `a11y-report` 0.31.3; keine eigene Änderung.

## [0.31.2] - 2026-11-26

### Added

- **`in_svg`:** ob ein Knoten SVG-Inhalt ist (`<svg>` oder Nachfahre, nicht über `<foreignObject>` hinweg); bisher nur in `a11y-rules`, jetzt öffentlich, damit Hosts die Entscheidung nicht nachbauen (casoon/barrierlab#271).
- **`Rendering::generated_images`:** die Bilder, die das Stylesheet an einem Element einfügt (`GeneratedImage`, `GeneratedImageSource`); Vorgabe `None`, Hosts ohne Stylesheets bleiben wie sie sind (casoon/barrierlab#273).

## [0.31.1] - 2026-11-24

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.1; keine eigene Änderung.

## [0.31.0] - 2026-11-23

### Breaking

- **`Layout::focus_outline_removed`:** der Autor hat den Fokusrahmen entfernt, ohne Ersatz (F78); nur ein Host setzt es, der die Kaskade für den fokussierten Zustand rechnet. Wer `Layout` als Literal ohne `..Default::default()` baut, setzt es mit (casoon/barrierlab#228, A1).
- **`ColorPairs`:** neues Feld `opacity` (aufsummierte Deckkraft der Kette); wer die Struktur als Literal baut, setzt es mit (casoon/barrierlab#261).

### Added

- **`Semantics::accessible_description`:** liefert die Accessible Description (accname 1.2); Standard `None`, bestehende Hosts bleiben gültig (casoon/barrierlab#260).

## [0.30.12] - 2026-11-17

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.12; keine eigene Änderung.

## [0.30.11] - 2026-11-17

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.11; keine eigene Änderung.

## [0.30.10] - 2026-11-17

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.10; keine eigene Änderung.

## [0.30.9] - 2026-11-17

### Added

- **Darstellung:** `Rendering::media_playback` und `MediaPlayback` (spielt, stumm, Dauer, Tonspur eines `<audio>`/`<video>` nach dem Laden), Vorgabe `None`.

## [0.30.8] - 2026-11-16

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.8; keine eigene Änderung.

## [0.30.7] - 2026-11-16

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.7; keine eigene Änderung.

## [0.30.6] - 2026-11-16

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.6; keine eigene Änderung.

## [0.30.5] - 2026-11-16

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.5; keine eigene Änderung.

## [0.30.4] - 2026-11-16

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.4; keine eigene Änderung.

## [0.30.3] - 2026-11-16

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.3; keine eigene Änderung.

## [0.30.2] - 2026-11-14

### Added

- **Rendering:** `Rendering::color_pairs` (Vorgabe `None`) und `ColorPairs`: ein Host ohne Pixel kann die Farbpaare liefern, die er kennt (Verlaufsstufen, `opacity`, `text-shadow`), statt Stichproben vorzutäuschen.

## [0.30.1] - 2026-11-11

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.1; keine eigene Änderung.

## [0.30.0] - 2026-11-11

### Changed

- **Gleichschritt:** mit `a11y-report` 0.30.0; keine eigene Änderung.

## [0.29.0] - 2026-11-09

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.29.0; keine eigene Änderung.

## [0.28.3] - 2026-11-08

### Added

- **Rendering:** `Rendering::frame_reachable(node) -> Option<bool>` (Vorgabe `None`, nicht gemessen): ob das Dokument eines `<iframe>`/`<frame>` lesbar ist; casoon/barrierlab#132.
- **Rendering:** `BoxTransform` und `Rendering::box_transform(node) -> Option<BoxTransform>` (Vorgabe `None`): berechnetes `transform` und `rotate` eines Elements. Eine Methode statt zweier neuer Felder an `ComputedStyle`, weil neue Felder an diesem Struct (kein `non_exhaustive`) jeden Host brechen, der es als Struct-Literal baut; casoon/barrierlab#134.
- **Rendering:** `PasteProbe { cancelled, inserted }` und `Rendering::paste_probe(node) -> Option<PasteProbe>` (Vorgabe `None`): Rohbeobachtungen einer synthetischen Einfüge-Probe an einem Passwort- oder Codefeld; casoon/barrierlab#133.
- **Rendering:** `FocusCover { points, covered, blocker }` und `Rendering::focus_cover(node) -> Option<FocusCover>` (Vorgabe `None`): Abdeckung eines fokussierten Bedienelements durch fixierte oder klebende Elemente nach einem Fokuslauf des Hosts; casoon/barrierlab#135.
- **Rendering:** `SpacingClip { before, after }` und `Rendering::text_spacing_clip(node) -> Option<SpacingClip>` (Vorgabe `None`): Vorher/Nachher-Paar, ob ein Element seinen Text durch verstecktes Overflow abschneidet, vor und nach dem Überschreiben des Textabstands durch den Host; casoon/barrierlab#136.

## [0.28.2] - 2026-11-07

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.28.2; keine eigene Änderung.

## [0.28.1] - 2026-11-06

### Changed

- **Gleichschritt:** mit `a11y-report` 0.28.1; keine eigene Änderung.

## [0.28.0] - 2026-11-06

### Added

- **Feature `html5-parser`:** `impl Document for html5_parser::Document` mit dem Handle
  `Html5Node`, damit ein Host den Parsebaum nicht in eine `Arena` kopieren muss. Standardmäßig
  aus; ohne das Feature bleibt die Abhängigkeitsliste leer.

## [0.27.0] - 2026-11-03

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.27.0; keine eigene Änderung.

## [0.26.1] - 2026-10-27

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.26.1; keine eigene Änderung.

## [0.26.0] - 2026-10-26

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.26.0; keine eigene Änderung.

## [0.25.0] - 2026-10-25

### Changed

- **Gleichschritt:** mit `a11y-report` 0.25.0; keine eigene Änderung.

## [0.24.1] - 2026-10-24

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.24.1; keine eigene Änderung.

## [0.24.0] - 2026-10-24

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.24.0; keine eigene Änderung.

## [0.23.0] - 2026-10-23

### Added

- **Baumbereiche:** `TreeScope`, `ScopedId`, `scoped_id` und `Node::tree_scope()` (#23): IDs
  gelten je Baumbereich, dem Dokument oder einer Shadow Root. Die Methode hat eine
  Vorgabe (ein einziger Bereich), ein Host ohne Shadow DOM ändert nichts.
- **Baumbereiche:** `ArenaBuilder::shadow_root()`, `slotted()` und `end_scope()` (#23). Per
  `<slot>` eingesetzter Inhalt gehört zum äußeren Bereich, auch wenn er im flachen Baum
  unter der Shadow Root hängt.
- **ComputedStyle:** `appearance`, `border_top_style`, `border_top_width_px`,
  `border_top_color` und `own_background_color` (das eigene, nicht über die Vorfahren
  aufgelöste `background-color`) — für den Kontrast selbst gezeichneter Bedienelemente
  nach 1.4.11 (#21).

## [0.22.0] - 2026-10-05

### Added

- **Layout:** `Layout::pointer_events_none` und `Layout::animating` (eine endliche Animation
  auf dem Element oder einem Vorfahren läuft beim Messen noch) — für `targets/size`
  (casoon/auditmysite#705, #706).

## [0.21.0] - 2026-10-05

### Breaking

- **Layout:** Jedes Feld ist jetzt `Option`. `None` heißt „nicht gemessen", nicht „nein".
  Ein Host kann liefern, was er erhebt — etwa nur `obscured` —, ohne dass die Heuristiken
  auf den übrigen Feldern mit Vorgabewerten laufen (casoon/barrierlab#47). Wer
  `Layout { .. }` baut, setzt `Some(..)`.

### Added

- **Rendering:** `Backdrop` und `Rendering::sampled_backdrop`: eine Stichprobe der relativen
  Leuchtdichten hinter einem Text, für Verläufe, Bilder und Überlagerungen. Vorgabe `None`.
- **Rendering:** `Rendering::visually_hidden`: ob der Text eines Knotens optisch verborgen ist,
  obwohl `display` und `visibility` ihn darstellen (`clip`, `clip-path`, `text-indent`,
  Kasten von höchstens 1 px mit `overflow: hidden`). Vorgabe `None`.

## [0.20.0] - 2026-10-05

### Breaking

- **ComputedStyle:** Wer `ComputedStyle { .. }` von Hand baut, ergänzt die neuen Felder oder
  `..Default::default()`.

### Added

- **ComputedStyle:** `list_style_type`, `text_decoration_line`, `font_style`, `font_family`,
  `border_bottom_style` (casoon/barrierlab#21). `ComputedStyle` implementiert jetzt
  `Default`; neue Felder lassen sich so mit `..Default::default()` auslassen.
- **Rendering:** `Rendering::scroll_overflow_px`: Überhang eines Kastens mit `overflow: auto`
  oder `scroll` in CSS-Pixeln, Vorgabe `None` (nicht gemessen). Eine eigene Methode statt
  eines `Layout`-Felds: Ein Host, der nur den Überhang misst, liefert kein halbes `Layout`,
  auf dem die Heuristiken mit Vorgabewerten liefen (gefunden bei auditmysite#698).

## [0.19.1] - 2026-10-03

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.19.1; keine eigene Änderung.

## [0.19.0] - 2026-10-03

### Breaking

- **Caps:** `Caps` bekommt das Feld `stylesheets`; wer `Caps { .. }` von Hand baut, ergänzt es.

### Added

- **Caps:** `Tier::Stylesheets` und `Caps::stylesheets` / `Caps::with_stylesheets`: die
  Stylesheets der Seite als eigene Schicht, unabhängig von Semantik und Darstellung
  (casoon/barrierlab#21).

## [0.18.0] - 2026-10-03

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.18.0; keine eigene Änderung.

## [0.17.0] - 2026-10-01

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.17.0; keine eigene Änderung.

## [0.16.0] - 2026-10-01

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.16.0; keine eigene Änderung.

## [0.15.0] - 2026-10-01

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.15.0; keine eigene Änderung.

## [0.14.2] - 2026-10-01

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.14.2; keine eigene Änderung.

## [0.14.1] - 2026-10-01

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.14.1; keine eigene Änderung.

## [0.14.0] - 2026-10-01

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.14.0; keine eigene Änderung.

## [0.13.5] - 2026-09-30

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.13.5; keine eigene Änderung.

## [0.13.4] - 2026-09-30

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.13.4; keine eigene Änderung.

## [0.13.3] - 2026-09-30

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.13.3; keine eigene Änderung.

## [0.13.2] - 2026-09-30

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.13.2; keine eigene Änderung.

## [0.13.1] - 2026-09-30

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.13.1; keine eigene Änderung.

## [0.13.0] - 2026-09-30

### Added

- **Layout:** `Layout` und `Rendering::layout()` (Vorgabe `None`): Layout-Angaben für
  heuristische Regeln — umgekehrte Flex-Richtung, `order`, `min-width`, `cursor: pointer`,
  Endlos-Animation, Verdeckung durch fixierte Elemente, Leisten tiefer als
  `scroll-padding-top`, gemessene Fokus-Sichtbarkeit. Nicht brechend: Ein Host ohne diese
  Daten bekommt die Heuristiken nicht (liveaudit#6).

## [0.12.2] - 2026-09-29

### Changed

- **Doku:** Vertrag für Shadow DOM festgehalten: Der Host liefert den flachen Baum —
  Shadow-Root-Kinder unter dem Host, zugewiesene Knoten unter ihrem `<slot>`, nicht
  zugewiesene Light-DOM-Kinder gar nicht.

## [0.12.1] - 2026-09-28

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.12.1; keine eigene Änderung.

## [0.12.0] - 2026-09-28

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.12.0; keine eigene Änderung.

## [0.11.3] - 2026-09-28

### Changed

- **Gleichschritt:** mit `accname` 0.11.3; keine eigene Änderung.

## [0.11.2] - 2026-09-28

### Changed

- **Gleichschritt:** mit `accname` 0.11.2; keine eigene Änderung.

## [0.11.1] - 2026-09-28

### Changed

- **Build:** Edition 2024 statt 2021, Edition und MSRV werden jetzt vom Workspace geerbt.
  Rein intern; die öffentliche Fläche ist unverändert.

## [0.11.0] - 2026-09-23

### Changed

- **Texte:** Befundtexte und Regel-Hinweise auf Englisch. Entstanden im Repository
  `casoon/a11y-core` und hier nachgezogen; ab jetzt ist dieses Monorepo die
  einzige Quelle.

## [0.10.2] - 2026-09-23

### Changed

- **Repository:** Das Crate liegt jetzt im Monorepo `casoon/barrierlab`; `repository` und
  `homepage` zeigen dorthin. Keine Änderung an Code oder öffentlicher Fläche.
