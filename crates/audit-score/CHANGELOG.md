# Changelog

Alle nennenswerten Änderungen an `audit-score` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.3.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** nimmt Berichte aus `a11y-report` 0.33 entgegen.

## [0.2.0] - 2026-12-25

### Breaking

- **Abhängigkeiten:** nimmt Berichte aus `a11y-report` 0.32 entgegen.

### Fixed

- **gate:** Eine Schwelle, die sich nicht vergleichen lässt (`NaN`), besteht nicht mehr, sondern löst `Fail` bzw. `Warn` ihrer Prüfung aus.

## [0.1.0] - 2026-12-03

### Added

- **evaluate:** `evaluate(&Report, &ScoringProfile)` liefert `ScoreResult` mit `score` (`0.0..=100.0`, eine Nachkommastelle) und `coverage` (`0.0..=1.0`, ohne Regelvermerke `0.0` statt `NaN`) als getrennte Kennzahlen, dazu Zähler für offene Reviews, Empfehlungen, `Untested`-Befunde und Fails je Schweregrad. `a11y-report` bleibt score-frei.
- **evaluate:** `breakdown` nennt je Regel `raw_deduction` und `capped_deduction`, sortiert nach gedecktem Abzug absteigend, dann `rule_id` aufsteigend; Deckel `max_penalty_per_rule` und Präfix-Gewichte (längster Präfix gewinnt).
- **profile:** `ScoringProfile::wcag_strict()`, `balanced()` und `visual_focus()` sowie eigene, serde-fähige Profile; `SeverityWeights` entspricht den vier Stufen von `a11y_report::Severity`.
- **gate:** `GatePolicy::decide` entscheidet `Pass`, `Warn` oder `Fail` aus Mindest-Score, Mindest-Abdeckung und Anzahl blockierender Fails, mit Gründen je Prüfung; Grenzwerte sind strikt (`<`, `>`) und getestet.
