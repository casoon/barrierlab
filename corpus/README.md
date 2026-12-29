# Konformitätskorpus

Eine Quelle für „was soll eine Regel auf dieser Seite melden", für alle Hosts
(`auditmysite`, `liveaudit`, `astro-post-audit`). Rust-Hosts nehmen die Crate
[`a11y-corpus`](../crates/a11y-corpus), die diese Dateien einbettet; `liveaudit`
liest das Verzeichnis aus einer festgehaltenen Revision (`LIVEAUDIT_CORPUS`
überschreibt den Ort).

## Format

Ein Fall sind zwei Dateien: `<name>.html` und `<name>.expected.json`.

```json
{
  "case": "<name>",
  "expectations": [
    { "rule_id": "contrast/text-insufficient", "selector": ".hero h1",
      "verdict": "violation", "occurrences": 1 },
    { "rule_id": "auth/paste-blocked", "verdict": "violation",
      "requires": ["probe:paste"] }
  ]
}
```

- `verdict`: `violation`, `pass`, `needs_review`, `absent`, `not_applicable`, `errored`.
- `selector` und `occurrences` sind optional.
- `requires`: was ein Host können muss, sonst überspringt er die Erwartung. `tier:semantics`, `tier:rendering`, `tier:stylesheets` (Datenschicht der Regel in `a11y-rules`; bei `structure` steht nichts) und `probe:paste`. Ein Test in `a11y-corpus` hält die `tier:`-Einträge mit dem Regelkatalog im Gleichschritt.
- Unbekannte Felder sind ein Fehler.

## Was hier nicht steht

Fälle mit Regelkennungen, die `a11y-rules` nicht kennt, und Konfigurationsfälle
(`audit_exclude_*`) bleiben beim Host. Ebenso die bekannten Abweichungen je Host:
das Korpus sagt, was gelten soll, die Baseline, was der Host noch nicht kann.

## Herkunft

Übernommen am 2026-12-02 aus `auditmysite/tests/fixtures/detection_corpus`
(231 von 236 Fällen; in 75 davon fehlen die Erwartungen mit hostspezifischen
Kennungen: `focus-visible`, `document-title`, `html-has-lang`, `video-caption`,
`media-alt`, `keyboard-trap`, `html-content-model`, `modern-attribute-misuse`,
`css-overflow-hidden`, `display/text-not-visible`, `display/text-media-visible`).
Nicht übernommen: `audit_exclude_*` und `visual_reflow_*`. Hier entstanden sind
`contrast_dimmed_*`, `motion_long_*` sowie `structure_visual_only`,
`content_table_header_cells` und `names_beside_the_label` (eigene Seiten nach
Fällen aus dem
[accessibility-tool-audit](https://github.com/alphagov/accessibility-tool-audit)
des GDS, casoon/barrierlab#408).
