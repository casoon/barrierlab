# Changelog

Alle nennenswerten Änderungen an `structured-data-wasm` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

### Changed

- **types:** `SchemaFeatureAvailability` kennt `"retired"` (FAQ), `SchemaFeature` kennt `"image_metadata"`, `"paywalled_content"`, `"discussion_forum"`, `"qa_page"`, `"course_list"`, `"employer_aggregate_rating"` und `"review_snippet"`, `ManualReview` kennt `"review_not_self_serving"` (aus `web-checks`).

### Added

- **api:** `assess(scripts, productContext?)` liest die JSON-LD-Blöcke einer Seite und liefert je Block Strukturprobleme und je Knoten die Bewertungen der Merkmalsprofile (fehlende Pflicht- und Empfehlungspfade, Quelle, Stand), Vokabularprobleme und die Typen, die in mehreren Blöcken stehen; dazu `rulesetVersion()` und `schemaOrgVersion()`.
- **types:** `structured_data.d.ts` beschreibt die Ergebnisobjekte; ein Test vergleicht die Felder mit der Serialisierung.
