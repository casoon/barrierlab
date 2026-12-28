# Changelog

Alle nennenswerten Änderungen an `page-resources-wasm` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

### Added

- **api:** `classifyUrls(urls)` ordnet Ressourcen-URLs Anbietern zu (Kennung, Name, Kategorie, Sitz, Quelle); unbekannte bleiben `null`. `isBlockingScript` und `isBlockingStylesheetMedia` sagen, ob ein Element im `<head>` den Aufbau anhält. `rulesetVersion()` nennt den Stand der Anbieterliste.
