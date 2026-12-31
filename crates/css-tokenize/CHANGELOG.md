# Changelog

Alle nennenswerten Änderungen an `css-tokenize` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.1.2] - 2026-12-31

### Changed

- **Performance:** Der Tokenizer arbeitet direkt auf einem geborgten UTF-8-Byte-/Zeichen-Cursor ohne vorherige `Vec<char>`-Kopie der gesamten Eingabe, parst Zahlen ohne Zwischen-`String` und akkumuliert Hex-Escapes in `u32`. Die anfängliche Vorab-Allokation in `tokenize` ist auf 65.536 Token begrenzt, damit sehr große Kommentare oder Strings nicht Dutzende Megabyte vorab reservieren.

## [0.1.1] - 2026-12-25

### Added

- **Byte-Bereiche:** `tokenize_with_spans` liefert jedes Token mit seinem Bereich in der Eingabe, wie sie hereinkam, also vor der Vorverarbeitung von CRLF, CR, Form Feed und NUL.

## [0.1.0] - 2026-11-06

### Added

- **Tokenizer:** Erste Fassung (casoon/barrierlab#116): der CSS-Syntax-Level-3-Tokenizer aus
  `media-query-parse`, unverändert herausgelöst und ohne Abhängigkeiten.
