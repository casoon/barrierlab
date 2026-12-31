# Changelog

Alle nennenswerten Änderungen an `structured-data-wasm` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.3.1] - 2026-12-31

### Added

- **api:** `PageAssessment` meldet über `reference_budget_exhausted`, ob das seitenweite Kopierbudget für `@id`-Verweise ausgeschöpft wurde.

## [0.3.0] - 2026-12-29

### Breaking

- **types:** `SchemaFeatureAvailability` kennt `"limited"` nicht mehr; `assess` hat den Wert seit 0.2.0 nicht mehr geliefert (`web-checks` 0.15.0).

## [0.2.1] - 2026-12-25

### Fixed

- **Prüfung:** Stand von `web-checks` 0.14.0: `publishingPrinciples` auf `Person` ist keine falsche Eigenschaft mehr, und `WebDesignCompany`, kein schema.org-Typ, hat kein Feldinventar mehr.

### Security

- **Abhängigkeiten:** gebaut mit `serde_json` 1.0.157 (RUSTSEC-2026-0650: Stapelüberlauf beim Parsen präparierter JSON-Werte).

## [0.2.0] - 2026-12-11

### Changed

- **api:** `assess` löst `@id`-Verweise auf Knoten derselben Seite vor der Bewertung auf (kein Fehlalarm mehr bei `mainEntity: { "@id": … }` auf eine Person im `@graph`); die Vokabularprüfung liest weiter die Knoten, wie sie im Block stehen.

- **types:** `SchemaFeatureAvailability` kennt `"retired"` (FAQ), `SchemaFeature` kennt `"image_metadata"`, `"paywalled_content"`, `"discussion_forum"`, `"qa_page"`, `"course_list"`, `"employer_aggregate_rating"` und `"review_snippet"`, `ManualReview` kennt `"review_not_self_serving"` (aus `web-checks`).

### Added

- **api:** `assessSiteProfile(profile, foundTypes, ignore?)` meldet, welche üblichen Typen eines Seitenprofils im ganzen Build fehlen (wirft bei einem unbekannten Profil), `siteProfiles()` listet alle Profile mit ihren Erwartungen, `collectTypes(scripts)` die Typen einer Seite; dazu die Typen `SiteProfile`, `Expectation`, `MissingExpectation`, `SiteProfileInfo`. Das Größenbudget steigt von 69 auf 76 KiB gzip (gemessen 73,5 KiB, vorher 67,5 KiB).
- **api:** `assess(scripts, productContext?)` liest die JSON-LD-Blöcke einer Seite und liefert je Block Strukturprobleme und je Knoten die Bewertungen der Merkmalsprofile (fehlende Pflicht- und Empfehlungspfade, Quelle, Stand), Vokabularprobleme und die Typen, die in mehreren Blöcken stehen; dazu `rulesetVersion()` und `schemaOrgVersion()`.
- **types:** `structured_data.d.ts` beschreibt die Ergebnisobjekte; ein Test vergleicht die Felder mit der Serialisierung.
