# Changelog

Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/).
Einträge bis 0.10.1 stehen gesammelt in der
[a11y-core-Historie](https://casoon.github.io/barrierlab/docs/packages/a11y-core-history/) — die vier Crates lagen bis dahin im
Repository `casoon/a11y-core`.

## [Unreleased]

## [0.34.0] - 2027-01-02

### Added

- **Gerenderter Text:** `name_rendered` und `description_rendered` beziehen den Text aus `::before`/`::after` samt Alternativtext (`content: … / "…"`) und `text-transform: uppercase|lowercase` ein, wenn der Host `Rendering::generated_text` und `Rendering::text_transform` liefert. Ohne diese Messungen und bei `name`/`description` ändert sich nichts. Offen bleiben CSS-Zähler, `::marker` und `capitalize` ([Grenzen](https://casoon.github.io/barrierlab/docs/packages/accname/#limits)).

## [0.33.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** baut auf `a11y-dom` 0.33.

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.33.0.

### Added

- **Beschreibung mit Stil:** `description_rendered` berechnet die zugängliche Beschreibung unter Berücksichtigung berechneter Stile (`display`, `visibility`), analog zu `name_rendered`.

### Fixed

- **Beschreibung & `aria-labelledby`:** Ein `title`, der als Beschreibung dient, fasst ASCII-Leerraum genauso flach zusammen wie beim Namen; ein mehrfacher Selbstverweis in `aria-labelledby` verdoppelt den Knoten nicht mehr.

## [0.32.2] - 2026-12-29

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.32.2; keine eigene Änderung.

## [0.32.1] - 2026-12-27

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.32.1; keine eigene Änderung.

## [0.32.0] - 2026-12-25

### Added

- **Einstieg ab HTML:** Beispiel `examples/from_html.rs` gibt Rolle, Name und Beschreibung der Bedienelemente eines Formulars aus; README und Paketseite nennen die Abhängigkeiten, die Grenzen ohne Rendering und den WPT-Stand.
- **Doku auf Englisch:** Rustdoc und Kommentare im Quelltext; die Schrittbuchstaben sind als die von accname 1.1 ausgewiesen.

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.32.0.
- **Namensverbot:** Ein Element, dessen Rolle keinen Namen erlaubt, bekommt auch über `aria-labelledby` und `title` keinen (accname 1.2, „Initialization"); `title` wird dann zur Beschreibung.

### Fixed

- **Label:** Der Inhalt von `<label>` wird rekursiv berechnet: Bildalternativen, `aria-label`, Werte eingebetteter Steuerelemente und Verstecktes zählen wie bei jedem Namen.
- **aria-labelledby:** Ein Verweis des Elements auf sich selbst geht nicht mehr verloren.
- **title und placeholder:** `title` geht bei Textfeldern vor `placeholder`, und `<textarea>` nimmt `placeholder`.
- **Leerraum:** Nur ASCII-Leerraum wird zusammengefasst; geschützte Leerzeichen bleiben im Namen.
- **Beschreibung:** `title` ist Beschreibung, wenn es nicht den Namen gestellt hat, auch bei Namen aus dem Inhalt.
- **Rolle:** `<img alt="">` mit globalem ARIA-Attribut oder Fokussierbarkeit hat die Rolle `img` statt `presentation`.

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

### Changed

- **Gleichschritt:** mit `a11y-dom` 0.31.6; keine eigene Änderung.

## [0.31.5] - 2026-12-03

### Changed

- **Gleichschritt:** mit `a11y-dom` 0.31.5; keine eigene Änderung.

## [0.31.4] - 2026-12-02

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.4; keine eigene Änderung.

## [0.31.3] - 2026-11-26

### Changed

- **Gleichschritt:** mit `a11y-report` 0.31.3; keine eigene Änderung.

## [0.31.2] - 2026-11-26

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.2; keine eigene Änderung.

## [0.31.1] - 2026-11-24

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.31.1; keine eigene Änderung.

## [0.31.0] - 2026-11-23

### Changed

- **Gleichschritt:** mit `a11y-dom` 0.31.0 (neue Pflichtfelder in `Layout` und `ColorPairs`).

### Fixed

- **Beschreibung:** `aria-label` auf dem Verweisziel und seinen Nachkommen zählt jetzt (accname 1.2, 4.2: Namensberechnung auf jedem Ziel); ein `aria-describedby` auf das Element selbst liefert dessen Inhalt statt nichts. `aria-labelledby` im Ziel wird weiterhin nicht verfolgt (2B). (#268)
- **Name:** Ein `aria-labelledby`-Ziel unter einem Vorfahren mit `display: none` gilt als versteckt und bringt seinen ganzen Teilbaum mit (2A), wie schon beim Attribut `hidden`. (#268)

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

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.30.9; keine eigene Änderung.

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

### Fixed

- **Rolle:** `role()` wendet die Konfliktauflösung für präsentationale Rollen an (WAI-ARIA 1.2, § 9.3): an fokussierbaren Elementen oder mit globalem ARIA-Attribut gilt die implizite Rolle. Vier WPT-Fälle bestehen dadurch zusätzlich.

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

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.28.3; keine eigene Änderung.

## [0.28.2] - 2026-11-07

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.28.2; keine eigene Änderung.

## [0.28.1] - 2026-11-06

### Changed

- **Gleichschritt:** mit `a11y-report` 0.28.1; keine eigene Änderung.

## [0.28.0] - 2026-11-06

### Fixed

- **Name (2A):** Nachkommen eines versteckten Knotens, der direkt per
  `aria-labelledby`/`aria-describedby` herangezogen wird, fallen nicht mehr
  weg — `<span id=l hidden><b>Nested</b></span><input aria-labelledby=l>`
  ergibt „Nested" statt keinem Namen (#100).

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

### Breaking

- **IdIndex:** Baumbereiche (#23): `IdIndex::get(from, id)` statt `get(id)`, und
  `IdIndex::labels_for(control)` statt `labels_for(id)`. Verweise lösen nur im Bereich des
  verweisenden Knotens auf: `aria-labelledby` aus dem Light DOM in eine Shadow Root ergibt
  keinen Namen mehr, ein `<label for>` über eine Bereichsgrenze beschriftet nicht. Ohne
  Shadow DOM unverändert.

## [0.22.0] - 2026-10-05

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.22.0; keine eigene Änderung.

## [0.21.0] - 2026-10-05

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.21.0; keine eigene Änderung.

## [0.20.0] - 2026-10-05

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.20.0; keine eigene Änderung.

## [0.19.1] - 2026-10-03

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.19.1; keine eigene Änderung.

## [0.19.0] - 2026-10-03

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.19.0; keine eigene Änderung.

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

### Fixed

- **name_rendered:** Ein `<label>`, das nicht dargestellt wird (`display: none` am Label oder
  einem Vorfahren), trägt nichts zum Namen bei — wie im Browser (Chrome per CDP: Name `""`).
  Per `aria-labelledby` zählt verstecktes Label weiterhin. Ohne Stil (`name`) unverändert
  (liveaudit#3).

## [0.12.2] - 2026-09-29

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.12.2; keine eigene Änderung.

## [0.12.1] - 2026-09-28

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.12.1; keine eigene Änderung.

## [0.12.0] - 2026-09-28

### Changed

- **Gleichschritt:** mit `a11y-rules` 0.12.0; keine eigene Änderung.

## [0.11.3] - 2026-09-28

### Added

- **name_rendered:** `name_rendered(doc, node, ids)` für Hosts mit `a11y_dom::Rendering`: Im
  Inhaltsdurchlauf (2F) und in `<label>`-, `<legend>`-, `<figcaption>`- und
  `<caption>`-Texten schließen Kinder mit `display: inline`/`contents` direkt an, alle
  anderen und ersetzte Elemente werden abgesetzt, `<br>` trennt immer. `display: none`
  (auch an einem Vorfahren) und `visibility: hidden`/`collapse` blenden aus (2A), außer bei
  Verweis. Ohne Stil für ein Element gilt das Verhalten von `name()`. Im Differentialkorpus
  von auditmysite (35 Seiten, mit Stilen aus CDP `DOMSnapshot`) bleibt ein echtes
  Abweichungsmuster statt sechs; „EU-Arktis", „Rechenpower", „abholen*" stimmen jetzt mit
  Chrome überein. `name()` ist unverändert.

## [0.11.2] - 2026-09-28

### Fixed

- **Name:** Rücknahme der Leerzeichen-Regel aus 0.11.1: Zwischen den Teilen eines Namens steht
  wieder immer ein Leerzeichen. Die Entscheidung nach dem Tag traf echte Seiten falsch, auf
  denen `<span>` per CSS Block-Elemente sind
  (`<a><span>Cloud & Hosting</span><span>Edge-Hosting</span></a>` ergab
  „Cloud & HostingEdge-Hosting"). Im Differentialkorpus von auditmysite (35 Seiten) standen
  5 behobenen Fällen 450 neue Abweichungen gegenüber. Ohne berechnetes `display` vom Host
  bleibt das Leerzeichen die bessere Näherung.

## [0.11.1] - 2026-09-28

### Changed

- **Build:** Edition 2024 statt 2021, Edition und MSRV werden jetzt vom Workspace geerbt.
  Rein intern; die öffentliche Fläche ist unverändert.

### Fixed

- **Name:** Inline-Elemente fügen im Namen aus dem Inhalt (Schritt 2F) und in `<label>`-,
  `<legend>`-, `<figcaption>`- und `<caption>`-Texten kein Leerzeichen mehr ein:
  `<abbr>EU</abbr>-Arktis` ergibt „EU-Arktis" statt „EU -Arktis", `Rechen<span>power</span>`
  „Rechenpower". Blockelemente, Inline-Block-Elemente (`img`, `input`, `button`, …), `br` und
  unbekannte Elemente bleiben durch ein Leerzeichen getrennt — wie in WPT
  `accname/name/comp_name_from_content.html`. Mangels berechneter Stile entscheidet das Tag.
  Gefunden im accname-Differentialkorpus von auditmysite.
- **Name:** Text innerhalb von `<legend>`, `<figcaption>`, `<caption>` und `<option>` wird an
  Blockgrenzen jetzt getrennt statt zusammengeklebt.

## [0.11.0] - 2026-09-23

### Changed

- **Texte:** Befundtexte und Regel-Hinweise auf Englisch. Entstanden im Repository
  `casoon/a11y-core` und hier nachgezogen; ab jetzt ist dieses Monorepo die
  einzige Quelle.

## [0.10.2] - 2026-09-23

### Changed

- **Repository:** Das Crate liegt jetzt im Monorepo `casoon/barrierlab`; `repository` und
  `homepage` zeigen dorthin. Keine Änderung an Code oder öffentlicher Fläche.
