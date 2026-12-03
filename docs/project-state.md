---
title: "Stand"
description: "Was im Repository liegt und wo die offenen Aufgaben stehen."
order: 5
---

**Stand: 2026-12-03**

## Was ist das

Ein **Bibliotheks-Monorepo** für Web-Audits. Die gemeinsame Berechnung der
Werkzeuge (auditmysite, astro-post-audit, liveaudit, Relief) liegt hier und
wird nach crates.io und npm veröffentlicht. Die Werkzeuge bleiben in eigenen
Repositories und binden die Pakete aus den Registries ein
([Konsumenten](consumers.md)).

## Was im Repository liegt

25 Crates unter `crates/`, dazu die npm-Pakete `packages/a11y-wasm`, `packages/html-conform-wasm` und `packages/visual-wasm`:

| Schicht | Pakete |
|---|---|
| L0 | `html5-parser`, `css-tokenize`, `csp-parse`, `media-query-parse`, `xpath-eval`, `relax-ng`, `schematron-engine`, `pixel-diff` |
| L1 | `a11y-dom`, `a11y-report`, `html-conform`, `stylesheet-parse`, `xml-adapters`, `visual-evidence` |
| L2 | `accname`, `style-cascade`, `a11y-rules`, `a11y-static`, `a11y-perception`, `web-checks`, `visual-audit`, `audit-score` |
| L3 | `a11y-wasm` (Crate und npm-Paket `@casoon/a11y-wasm`, gebaut über `packages/a11y-wasm/build.mjs`), `html-conform-wasm` (Crate und npm-Paket `@casoon/html-conform-wasm`, gebaut über `packages/html-conform-wasm/build.mjs`), `visual-wasm` (Crate und npm-Paket `@casoon/visual-wasm`, gebaut über `packages/visual-wasm/build.mjs`) |

Schichten und Regeln: [Architektur](architecture.md). Je Paket eine Seite unter
`docs/packages/`.

```
.
├── crates/          # die 25 Crates
├── packages/        # a11y-wasm, html-conform-wasm, visual-wasm (npm)
├── examples/a11y/   # Beispielgenerator der a11y-Crates (eigener Workspace)
├── docs/            # diese Doku
├── site/            # Projektseite (Pages)
├── xtask/           # Hilfsskripte
└── release-plz.toml # ein Tag je Paket: <paket>-vX.Y.Z
```

## Status

Der zwischenzeitliche Pflegemodus (2026-11-11 bis 2026-11-29, #256) ist beendet:
`auditmysite` (v2.3.0), `barrierlab-cli`, `liveaudit` (`@casoon/a11y-wasm`) und
`web-checks` (0.10.0) laufen auf den aktuellen Releases; die noch ausstehende
Übernahme der älteren Crates in `astro-post-audit` wird dort separat verfolgt
(`casoon/astro-post-audit#120`). Neue Aufgaben werden wie gewohnt über GitHub-Issues
gesteuert.

Neu angelegt und noch nicht veröffentlicht ist die visuelle Audit-Suite:
`pixel-diff` (L0), `visual-evidence` (L1), `visual-audit` und `audit-score` (L2),
`visual-wasm` (L3). Für die Regeln von `visual-audit` fehlen noch Belege aus einem
echten Korpus (siehe [visual-audit](packages/visual-audit.md)).

## Wo die Aufgaben stehen

Ein lokales `plan/` wird nicht mehr genutzt. **GitHub-Issues sind der einzige
Tracker.** Das Konzept für das Agent-Plugin liegt im Plugin-Repository
([barrierlab-agent-plugin#1](https://github.com/casoon/barrierlab-agent-plugin/issues/1)).

## Prüfungen

Lokal: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`. Releases laufen über `release-plz` (siehe
[Releases](releasing.md)).
