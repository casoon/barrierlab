# Changelog

Alle nennenswerten Änderungen an `media-query-parse` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/). Die Fassung 0.1.0 steht nur in der
Git-Historie.

## [Unreleased]

## [0.4.1] - 2026-12-31

### Changed

- **Performance:** Block- und Komma-Zerlegung arbeiten ohne Token-Kopien auf `&[PositionedToken]`-Slices mit vorab verknüpften relativen Klammer-Offsets.

### Fixed

- **Parser:** Tief geschachtelte Bedingungen wie `((((…` lassen den Stapel nicht mehr überlaufen. Ab
  der 33. Ebene bleibt ein Block `<general-enclosed>`.
- **Parser:** Beidseitige Intervalle mit Bezeichner am Anfang wie `(foo < width < 400px)` werden nicht mehr still als `<general-enclosed>` akzeptiert. Leere Klammern `()` bleiben nach Media Queries Level 4 §3 ein `<general-enclosed>`.

## [0.4.0] - 2026-12-29

### Breaking

- **Fehler:** `ParseError::ExpectedColon` entfällt; der Parser hat die Variante nie erzeugt.

## [0.3.0] - 2026-12-25

### Breaking

- **Liste:** `parse_media_query_list` liefert für eine Eingabe ohne Token eine leere Liste statt
  `Err(EmptyMediaQuery)`; eine leere Liste gilt für jedes Gerät (Media Queries 4 §2.1). Wer die
  Einträge mit „irgendeiner gilt“ auswertet, muss die leere Liste als zutreffend behandeln.

### Added

- **Fehler:** `ParseError::InvalidAnyValue` für einen `<general-enclosed>`-Block, dessen Inhalt kein
  `<any-value>` ist.

### Fixed

- **Parser:** `<general-enclosed>` nimmt `<bad-string>`, `<bad-url>` und schließende Token ohne
  öffnendes (`(a ])`) nicht mehr an.

## [0.2.0] - 2026-11-06

### Added

- **Konformanz:** Die WPT-Dateien `test_media_queries.html` und `match-media-parsing.html` laufen als
  Korpus (`tests/wpt.rs`, vendort über `xtask/vendor-wpt-mediaqueries.sh`); die Liste
  bekannter Fehlschläge `tests/wpt_known_failures.txt` ist leer (casoon/barrierlab#111).

### Changed

- **Tokenizer:** Der CSS-Syntax-Level-3-Tokenizer liegt jetzt im Paket `css-tokenize` (L0).
  `media_query_parse::tokenizer` bleibt als ausgeblendeter Re-Export erhalten, damit bestehender
  Code weiter baut; neuer Code nimmt `css-tokenize` direkt.
- **Verhältnis (`<ratio>`):** `MfValue::Ratio` speichert `f64` statt `u32` (Änderung der
  öffentlichen API). `<ratio>` folgt Media Queries Level 4: Dezimalzahlen sind erlaubt
  (`1.5/1`), negative Werte und Nicht-Zahlen werden abgelehnt, ein Nenner von 0 ist
  syntaktisch gültig. Eine einzelne Zahl bleibt `MfValue::Number`.

### Fixed

- **Parser:** Ein am Eingabeende offener Block wird nach CSS Syntax 3 §5.4 implizit geschlossen;
  `(color` ist damit die gültige Abfrage `(color)` statt `UnbalancedParens`
  (casoon/barrierlab#111).
- **Changelog:** Diese Datei (casoon/barrierlab#116).
