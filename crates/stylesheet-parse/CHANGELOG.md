# Changelog

Alle nennenswerten Änderungen an `stylesheet-parse` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.3.0] - 2026-12-31

### Breaking

- **CSS Nesting (`Stylesheet::style_rules`):** Deklarationen, die nach einer verschachtelten Regel stehen, werden in `Stylesheet::style_rules` nun als eigene `Scoped`-Einträge in Quellreihenfolge hinter der verschachtelten Regel geliefert (`CSSNestedDeclarations`, CSS Nesting §4.2), statt vor sie gezogen zu werden; Zahl und Reihenfolge der zurückgegebenen Regeln ändern sich entsprechend. Direkte Deklarationen in verschachtelten `@media`-/Gruppenregeln behalten die Selektorliste der Elternregel statt `:is(…)`.
- **Gleichheit (`StyleRule`):** `PartialEq` berücksichtigt nun auch die Verschränkung zwischen Deklarationen und verschachtelten Regeln sowie implizite Elternregeln, sodass zwei `StyleRule`-Werte nur dann als gleich gelten, wenn sie auch dasselbe `style_rules()`-Ergebnis liefern.

### Changed

- **Performance:** Zeilen- und Spaltenpositionen (`advance`) werden in `parse_stylesheet` nur an echten Regel- und Deklarationsanfängen fortgeschrieben; die Serialisierung vermeidet Zwischen-`String`s.

### Fixed

- **Deklarationen:** Werte von Nicht-Custom-Properties, die nur aus einem `{}`-Block auf oberster Ebene bestehen (z. B. `color: {}`), werden verworfen (CSS Syntax §5.5.6 lässt den Block syntaktisch als ganzen Wert zu, keine Standard-Eigenschaftsgrammatik akzeptiert ihn).
- **Robustheit:** Nachträgliches Ändern der öffentlichen Felder `StyleRule::declarations` oder `StyleRule::nested` (z. B. `declarations.clear()`) führt in `Stylesheet::style_rules` nicht mehr zu einem Index-Panic.

## [0.2.1] - 2026-12-29

### Fixed

- **Byte Order Mark:** Ein U+FEFF am Anfang des Stylesheets wird überlesen. Bisher wurde es Teil des ersten Selektors, und ein `@media` an erster Stelle verlor seine Bedingung. Zeile und Spalte beginnen dahinter, der Byte-Versatz zählt es mit.

## [0.2.0] - 2026-12-25

### Breaking

- **Strukturen:** `Stylesheet`, `StyleRule`, `Declaration` und `Scoped` haben neue Felder und sind `#[non_exhaustive]`; wer sie als Literal baut, nimmt die Konstruktoren.

### Added

- **Quellpositionen:** Stilregeln und Deklarationen tragen `position` (Zeile, Spalte, Byte-Versatz), `Scoped` reicht die der Regel durch; `Stylesheet::source` und `StyleRule::source` benennen die Quelle. `parse_stylesheet` braucht dafür etwa 15 % länger.
- **Konstruktoren:** `Stylesheet::new`, `StyleRule::new` und `Declaration::new`.

### Changed

- **Gleichheit:** `==` vergleicht den Inhalt; `position` und `source` zählen nicht.

### Fixed

- **Verschachtelung:** Ein Typselektor hinter `&` wird nicht mehr an den Elternselektor angehängt
  (`.foo { &div {} }` ergab `.foodiv`), sondern ergibt `div:is(.foo)`; Zahlen oder Funktionen
  direkt hinter `&` (`&-1`) verwerfen den Selektor.
- **Deklarationen:** Ein Wert mit einer schließenden Klammer ohne passende öffnende wird auch
  innerhalb von Klammern verworfen (`rgb(1 ] 2)`).

## [0.1.1] - 2026-11-06

### Changed

- **Abhängigkeiten:** Tokenisiert wird mit `css-tokenize` statt über `media-query-parse`; die
  Abhängigkeit von `media-query-parse` entfällt (casoon/barrierlab#116).

## [0.1.0] - 2026-10-03

### Added

- **Parser:** Erste Fassung (casoon/barrierlab#21): `parse_stylesheet` nach CSS Syntax Level 3 §5
  (Editor's Draft, mit Verschachtelung), tokenisiert mit `media-query-parse`.
  Details: [stylesheet-parse](https://casoon.github.io/barrierlab/docs/packages/stylesheet-parse/).
- **Parser:** Fehlerbehandlung wie spezifiziert; zusätzlich fallen Deklarationen und Selektorlisten
  weg, auf die keine Grammatik passen kann (fehlerhafte Token, leere Listeneinträge).
- **Parser:** Grenzen gegen bösartige Eingaben: Blocktiefe 128, aufgelöster Selektor 64 KiB.
- **Parser:** Geprüft an 337 Stylesheets von 48 Seiten sowie Bootstrap 5.3.3 und Tailwind 2.2.19:
  kein Panic, rund 0,1 s je MB im Release-Build.
- **Regeln:** `Style`, `Media`, `Keyframes` (auch mit Herstellerpräfix), `Group` (`@supports`,
  `@layer {}`, `@container`, `@scope`, `@document`, `@-moz-document`, `@starting-style`), `Other`
  für alle übrigen At-Regeln.
- **Serialisierung:** Präludien, Selektoren und Werte serialisiert nach CSS Syntax §9 und
  CSSOM §2.1; `!important` als eigenes Feld.
- **Stylesheet:** `Stylesheet::style_rules` und `Stylesheet::keyframes` ebnen durch `@media`,
  Gruppenregeln und CSS Nesting ein und liefern den Kontext von außen nach innen. `&` am
  Selektoranfang wird durch den Elternselektor ersetzt, sonst durch `:is(…)`.
