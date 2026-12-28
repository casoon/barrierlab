---
title: "Stand"
description: "Was im Repository liegt und wo die offenen Aufgaben stehen."
order: 5
---

**Stand: 2026-12-27**

## Was ist das

Ein **Bibliotheks-Monorepo** für Web-Audits. Die gemeinsame Berechnung der
Werkzeuge (auditmysite, astro-post-audit, liveaudit, Relief) liegt hier und
wird nach crates.io und npm veröffentlicht. Die Werkzeuge bleiben in eigenen
Repositories und binden die Pakete aus den Registries ein
([Konsumenten](consumers.md)).

## Was im Repository liegt

28 Crates unter `crates/`, dazu die npm-Pakete `packages/a11y-wasm`, `packages/html-conform-wasm`, `packages/visual-wasm`, `packages/structured-data-wasm`, `packages/page-resources-wasm` und `packages/a11y-browser` (reines TypeScript, kein Crate):

| Schicht | Pakete |
|---|---|
| L0 | `html5-parser`, `css-tokenize`, `csp-parse`, `media-query-parse`, `xpath-eval`, `relax-ng`, `schematron-engine`, `pixel-diff` |
| L1 | `a11y-dom`, `a11y-report`, `html-conform`, `stylesheet-parse`, `xml-adapters`, `visual-evidence` |
| L2 | `accname`, `style-cascade`, `a11y-rules`, `a11y-static`, `a11y-perception`, `web-checks`, `visual-audit`, `audit-score` |
| L3 | `a11y-wasm` (Crate und npm-Paket `@casoon/a11y-wasm`, gebaut über `packages/a11y-wasm/build.mjs`), `html-conform-wasm` (Crate und npm-Paket `@casoon/html-conform-wasm`, gebaut über `packages/html-conform-wasm/build.mjs`), `visual-wasm` (Crate und npm-Paket `@casoon/visual-wasm`, gebaut über `packages/visual-wasm/build.mjs`), `structured-data-wasm` (Crate und npm-Paket `@casoon/structured-data-wasm`, gebaut über `packages/structured-data-wasm/build.mjs`; noch `publish = false`), `page-resources-wasm` (Crate mit `publish = false` und npm-Paket `@casoon/page-resources-wasm`, gebaut über `packages/page-resources-wasm/build.mjs`; noch nicht veröffentlicht) |

Dazu kommt `a11y-corpus`, eine unveröffentlichte Crate (`publish = false`) ohne
Schicht: Sie bettet den gemeinsamen Konformanz-Korpus aus `corpus/` ein
(236 Fälle, 231 davon aus auditmysite) und liefert ihn typisiert an Tests.

Schichten und Regeln: [Architektur](architecture.md). Je Paket eine Seite unter
`docs/packages/`.

```
.
├── crates/          # die 28 Crates
├── corpus/          # Konformanz-Korpus (HTML + erwartete Befunde)
├── packages/        # a11y-wasm, html-conform-wasm, visual-wasm, structured-data-wasm, page-resources-wasm, a11y-browser (npm)
├── examples/a11y/   # Beispielgenerator der a11y-Crates (eigener Workspace)
├── docs/            # diese Doku
├── site/            # Projektseite (Pages)
├── xtask/           # Hilfsskripte
└── release-plz.toml # ein Tag je Paket: <paket>-vX.Y.Z
```

## Status

Der zwischenzeitliche Pflegemodus (2026-11-11 bis 2026-11-29, #256) ist beendet:
`auditmysite` (v2.3.0), `barrierlab-cli`, `liveaudit` (`@casoon/a11y-wasm`) und
`web-checks` (0.10.0) laufen auf den aktuellen Releases; `astro-post-audit` hat die
älteren Crates inzwischen ebenfalls übernommen (`casoon/astro-post-audit#120`,
geschlossen). Neue Aufgaben werden wie gewohnt über GitHub-Issues
gesteuert.

Die visuelle Audit-Suite ist auf crates.io und npm veröffentlicht:
`pixel-diff` (L0), `visual-evidence` (L1), `visual-audit` und `audit-score` (L2),
`visual-wasm` (L3). Die Regeln von `visual-audit` sind an einem eigenen Korpus
und an 24 echten Seiten kalibriert (siehe [visual-audit](packages/visual-audit.md)).
Die a11y-Crates stehen auf 0.32.1.

Die Konsolidierung von Doku, CI, Tests, Locale und `unsafe`-Verbot ist abgeschlossen
(#304–#309, #315). Offene Aufgaben stehen als GitHub-Issues im Repository; die Liste dort
ist maßgeblich, nicht diese Seite. Extern offen sind die beiden
ACT-Implementierungsanträge beim W3C
([w3c/wcag-act-rules#481](https://github.com/w3c/wcag-act-rules/issues/481),
[#482](https://github.com/w3c/wcag-act-rules/issues/482)).

## Wo die Aufgaben stehen

Ein lokales `plan/` wird nicht mehr genutzt. **GitHub-Issues sind der einzige
Tracker.** Das Konzept für das Agent-Plugin liegt im Plugin-Repository
([barrierlab-agent-plugin#1](https://github.com/casoon/barrierlab-agent-plugin/issues/1)).

## Prüfungen

Lokal: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`. Releases laufen über `release-plz` (siehe
[Releases](releasing.md)).
