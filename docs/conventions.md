---
title: "Konventionen"
description: "Befundmodell, Aussagegrenzen und API-Stil — was für jedes Paket gilt."
order: 2
---

Was für jedes Paket in diesem Repository gilt.

## Befunde

- Ein Befundmodell für alle: `a11y-report` (`Outcome`, `Evidence`, `NotRun`,
  `RuleRun`, `Severity`). Neue Pakete definieren kein eigenes. `html-conform`
  liefert noch seinen `CheckReport`, den `to_report()` überführt;
  `web-checks` und `a11y-perception` liefern Daten, keine Befunde.
- **„Lief nicht" ist nicht „bestanden".** Fehlt eine Voraussetzung — kein
  AX-Baum, kein Fokus, abgebrochene Aufnahme, uneindeutige Knotenidentität —,
  dann `NotRun` mit Grund. Niemals still ein Erfolg.
- Jede Regel nennt ihre Quelle: nativ vom Browser gemeldet oder hier berechnet.
  Beides im Bericht unterscheidbar.
- Jede Regel zeigt auf einen Fall aus einem echten Korpus, sonst kommt sie nicht
  hinein. Das hält Sonderfallsammlungen klein.

## Aussagegrenzen

- Browserdaten belegen den **Anlass** zu einer Ansage, nicht die Ansage selbst.
  Kein Paket behauptet, was ein Screenreader gesagt hat.
- Näherungen werden als solche gekennzeichnet (Lesereihenfolge, Linearisierung),
  nicht als virtueller Puffer ausgegeben.
- Fähigkeits-Tiers aus `a11y-dom` gelten unverändert: ohne die nötigen Daten
  keine validierte Aussage.

## API-Stil

- Keine Browser- oder CDP-Typen in öffentlichen Signaturen.
- Fehlende Werte explizit (`Option`), nicht durch Standardwerte ersetzt.
- Serialisierung über `serde`, Feature-gesteuert, wo sie nicht der Kern ist.
- Öffentliche Fläche klein halten: erst veröffentlichen, wenn ein zweiter
  Konsument sie tatsächlich braucht.

## Eingaben von außen

Parser bekommen fremdes HTML, CSS, XML und Header. Keine Eingabe darf einen Panic,
einen Stapelüberlauf oder eine Endlosschleife auslösen.

- `unsafe` ist verboten (`[workspace.lints]` in der `Cargo.toml`, dazu
  `#![forbid(unsafe_code)]` je Bibliothek). Ein neues Crate erbt die Lints mit
  `[lints] workspace = true`.
- **Fuzzing:** `fuzz/` hat je Parser ein Ziel für
  [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), `crates/html-conform/fuzz` eines
  für die ganze Prüfung. Vor einer größeren Änderung an einem Parser laufen lassen:
  `cargo +nightly fuzz run css -- -max_total_time=120 -timeout=10`.
- **Beweise:** Module `proofs` hinter `cfg(kani)` beweisen kleine Rechenfunktionen mit
  [Kani](https://model-checking.github.io/kani/) für alle Eingaben im genannten Bereich:
  `cargo kani -p relax-ng`, ebenso `pixel-diff` und `web-checks`, für `html-conform` mit
  `--features cli`. Zusammen dauert das einige Minuten.

Beides läuft von Hand, nicht in der CI.

## Sprache

- Code, Bezeichner, Commit-Titel und veröffentlichte READMEs: Englisch.
- Doku in `docs/` und Planung: Deutsch.
