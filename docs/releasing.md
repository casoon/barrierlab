---
title: "Releases"
description: "Tags, release-plz, crates.io, npm und der WASM-Bauweg."
order: 4
---

## Tags

Ein Tag je Paket: `<paket>-vX.Y.Z`, zum Beispiel `accname-v0.11.0`. Es gibt
keinen gemeinsamen Repository-Tag. Konfiguriert in `release-plz.toml`.

Die vier a11y-core-Crates bleiben im Gleichschritt versioniert,
weil sie einen gemeinsamen Vertrag bilden. Alles andere versioniert eigenständig.

## crates.io

**Kein Release-PR.** Actions dürfen in diesem Repo keine Pull Requests anlegen,
und bei einem Betreuer braucht es den Umweg nicht. Der Ablauf:

1. Version im Crate-Manifest anheben und den Changelog-Eintrag schreiben —
   normaler Commit auf `main`.
2. `.github/workflows/release-plz.yml` läuft bei jedem Push auf `main` und
   veröffentlicht in Abhängigkeitsreihenfolge, was noch nicht in der Registry
   steht. Unveränderte Versionen übergeht es.
3. Tag (`<paket>-vX.Y.Z`) und GitHub-Release legt release-plz dabei selbst an.

Mit `workflow_dispatch` und `dry_run` (Standard) zeigt der Workflow nur die
Versionen im Repo, ohne etwas zu veröffentlichen.
### Trusted Publishing

Veröffentlicht wird über **crates.io Trusted Publishing** (GitHub OIDC), nicht
über ein Token. `release-plz` tauscht das OIDC-Token selbst gegen ein
kurzlebiges crates.io-Token — deshalb steht in diesem Repository **kein**
`CARGO_REGISTRY_TOKEN` und auch nicht `rust-lang/crates-io-auth-action`.

Auf der Repo-Seite ist alles eingerichtet:

| | Wert |
|---|---|
| Workflow | `.github/workflows/release-plz.yml` |
| Berechtigung | `id-token: write` |
| Umgebung | keine |

Auf crates.io trägt **jedes Crate einmalig** einen Trusted Publisher ein, unter
*Settings → Trusted Publishing → Add*:

| Feld | Wert |
|---|---|
| Repository owner | `casoon` |
| Repository name | `barrierlab` |
| Workflow filename | `release-plz.yml` |
| Environment | leer |

Eine GitHub-Umgebung wird **nicht** benutzt. Ihr Name ginge in den OIDC-Anspruch
ein und müsste auf crates.io genauso eingetragen sein; das ist eine zusätzliche
Stelle, an der beides auseinanderlaufen kann. Wer den Schutz später will, trägt
die Umgebung an beiden Stellen gleichzeitig ein — im Job **und** in jeder
Crate-Konfiguration.

**Ein neues Crate lässt sich damit nicht anlegen** — crates.io verlangt für die
erste Version eine Veröffentlichung von Hand. Erst danach greift der Weg oben.

Ein neues Crate steht deshalb bis zu seiner ersten Version mit `release = false`
in `release-plz.toml`. Nach `cargo publish -p <crate>` den Trusted Publisher
eintragen und den Eintrag entfernen. So zuletzt bei der visuellen Audit-Suite
(0.1.0 am 2026-12-03).

`xml-adapters` war so ein Fall. Es hängt von `xpath-eval` und `relax-ng` ab, als Abhängigkeiten führt (`xpath-eval` hat keine Dev-Abhängigkeit auf `xml-adapters` mehr; dessen Integrationstests liegen in `crates/xml-adapters/tests/`). Reihenfolge beim ersten Mal: `xml-adapters` von Hand, danach läuft alles über `release-plz`.
- `repository`-Metadaten zeigen nach dem Import auf dieses Repository. Der erste
  Release eines umgezogenen Crates korrigiert damit auch den Link auf crates.io.

## npm

Nur für Pakete unter `packages/`. Veröffentlicht werden `@casoon/a11y-wasm`,
`@casoon/html-conform-wasm` (Tag-Präfix `html-conform-wasm-npm-v`) und
`@casoon/visual-wasm` (Tag-Präfix `visual-wasm-npm-v`, Größenbudget 103 KiB gzip in
`packages/visual-wasm/build.mjs`) und `@casoon/structured-data-wasm` (Tag-Präfix
`structured-data-wasm-npm-v`, Größenbudget 76 KiB gzip in
`packages/structured-data-wasm/build.mjs`) und `@casoon/page-resources-wasm` (Tag-Präfix
`page-resources-wasm-npm-v`, Größenbudget 24 KiB gzip in
`packages/page-resources-wasm/build.mjs`) und `@casoon/a11y-browser` (Tag-Präfix
`a11y-browser-npm-v`; reines TypeScript ohne eigenes WASM, `build.mjs` ruft `tsc` auf, der
Workflow installiert dafür per pnpm, baut `a11y-wasm` und `visual-wasm` und lässt vorher die
Tests laufen), sonst derselbe Ablauf, über
**npm Trusted Publishing** (GitHub OIDC, Provenance, kein Token) aus
`.github/workflows/release-npm.yml`:

1. Version in `packages/a11y-wasm/package.json` auf die des Crates bringen, Commit
   auf `main`.
2. Tag `a11y-wasm-npm-vX.Y.Z` auf diesen Commit setzen und pushen. Der Tag muss
   zur Version in `package.json` passen. Ein eigenes Präfix, weil release-plz
   `a11y-wasm-vX.Y.Z` für das Crate mit dem Workflow-Token setzt und ein solcher
   Tag keinen Workflow startet.
3. Der Job `build` baut das WASM-Artefakt, lässt die Tests des Pakets laufen, packt das Tarball und prüft, dass
   LICENSE, README und `pkg/` (bei `a11y-browser`: `dist/`) darin liegen. Der Job `publish-npm` wartet auf die
   Freigabe in der GitHub-Umgebung `npm` und veröffentlicht genau dieses Tarball.

Im Workspace bindet `a11y-browser` die wasm-Pakete aus `packages/` ein
(`linkWorkspacePackages` in `pnpm-workspace.yaml`), solange deren Version in den Bereich in
`package.json` passt; sonst nimmt pnpm die Registry. Das Tarball behält die Bereiche.
Braucht `a11y-browser` eine Änderung eines wasm-Pakets, wird zuerst dieses veröffentlicht.

Auf npmjs.com trägt **jedes Paket** einmalig einen Trusted Publisher ein
(*Settings → Trusted Publisher*): Organisation `casoon`, Repository `barrierlab`,
Workflow `release-npm.yml`, Umgebung `npm`, „Allow npm publish“ angehakt. Ein
neues Paket muss dafür einmal von Hand veröffentlicht werden, weil npm den Eintrag nur für
vorhandene Pakete anbietet; npm zeigt danach eine Frist (zwei Tage), in der ein Publish aus CI den
Eintrag bestätigen muss.

## WASM

`wasm-pack` kennt kein `--profile` und baut deshalb immer mit
`[profile.release]`. Für Größenoptimierung gibt es `[profile.wasm-release]`
(`opt-level = "z"`, `panic = "abort"`) im Workspace-Manifest; gebaut wird
entsprechend über

```
cargo build --profile wasm-release --target wasm32-unknown-unknown -p a11y-wasm
wasm-bindgen --target web --out-dir packages/a11y-wasm/pkg <artefakt>
```

statt über `wasm-pack build --release`.

## Binaries: `html-conform`

Das Crate `html-conform` baut mit dem Feature `cli` ein Kommandozeilenwerkzeug. Seine
Binaries entstehen in `.github/workflows/release-html-conform-binaries.yml`: je Ziel
(Linux x86_64 und aarch64 als musl, macOS x86_64 und aarch64, Windows x86_64) ein Archiv mit
`.sha256`, dazu eine kombinierte `SHA256SUMS` und eine Build-Provenance-Attestation
(`actions/attest-build-provenance`). Alles landet am GitHub-Release des Tags
`html-conform-vX.Y.Z`; wo release-plz noch keines angelegt hat, legt der Workflow es an.

Der Tag kommt weiterhin von release-plz (unverändert). Ein mit dem Workflow-Token gesetzter Tag
startet allerdings keinen Workflow (wie bei `release-npm.yml`). Deshalb nach dem
release-plz-Lauf von Hand anstoßen:

```
gh workflow run release-html-conform-binaries.yml -f tag=html-conform-vX.Y.Z
```

Ein von Hand gepushter Tag `html-conform-v*` startet den Workflow selbst. Der Tag muss zur
Version in `crates/html-conform/Cargo.toml` passen. Im README des Crates steht, wie ein
Download zu prüfen ist (`shasum -a 256 -c`, `gh attestation verify`).

## Was hier sonst nicht veröffentlicht wird

Keine weitere Binärauslieferung. Plattform-Binaries und die npm-Pakete, die sie
nachladen, bleiben bei den Werkzeugen (astro-post-audit, auditmysite).
