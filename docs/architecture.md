---
title: "Architektur"
description: "Schichten, Abhängigkeitsgraph und die Regeln, unter denen ein Paket hier liegt."
order: 1
---

## Grundsatz

Dieses Repository enthält **Bibliotheken**, keine Werkzeuge. Jeder Host —
auditmysite, astro-post-audit, liveaudit, Relief —
lebt in seinem eigenen Repository und bindet die Pakete über crates.io bzw. npm
ein. Eine Bibliothek hier darf nie einen Host voraussetzen.

## Schichten

```mermaid
flowchart BT
  subgraph L0["L0 · Parser und Engines"]
    h5[html5-parser]
    csp[csp-parse]
    tok[css-tokenize]
    mq[media-query-parse]
    xp[xpath-eval]
    rng[relax-ng]
    sch[schematron-engine]
    pd[pixel-diff]
  end
  subgraph L1["L1 · Modell"]
    dom[a11y-dom]
    rep[a11y-report]
    hc[html-conform]
    cssp[stylesheet-parse]
    xa[xml-adapters]
    ev[visual-evidence]
  end
  subgraph L2["L2 · Berechnung"]
    acc[accname]
    cas[style-cascade]
    rules[a11y-rules]
    stat[a11y-static]
    perc[a11y-perception]
    wc[web-checks]
    va[visual-audit]
    sc[audit-score]
  end
  subgraph L3["L3 · Auslieferung"]
    wasm[a11y-wasm]
    hcwasm[html-conform-wasm]
    vwasm[visual-wasm]
    sdwasm[structured-data-wasm]
    prwasm[page-resources-wasm]
  end
  subgraph L4["L4 · Werkzeuge, eigene Repositories"]
    ams[auditmysite]
    apa[astro-post-audit]
    la[liveaudit]
    rl[Relief]
  end

  sch --> xp
  xa -.->|"Features relax-ng, xpath"| rng & xp
  hc --> h5 & csp & mq & xp & rng & sch & rep
  cssp --> tok
  mq --> tok
  dom -.->|"Feature html5-parser"| h5
  acc --> dom
  cas --> dom & cssp & mq
  rules --> dom & rep & cas & cssp
  stat --> h5 & dom & rep & rules & acc & cas & cssp
  ev --> pd
  va --> dom & rep & pd & rules
  sc --> rep
  wasm --> rules & acc & dom & rep
  hcwasm --> hc & rep
  vwasm --> va & ev & dom & rep & pd
  sdwasm --> wc
  prwasm --> wc
  ams --> rules & hc & perc & wc
  apa --> rules & hc & wc
  la --> wasm & prwasm
  rl --> perc & acc & dom & rep
```

Das Diagramm zeigt die produktiven `[dependencies]` aus `crates/*/Cargo.toml`; Dev-Abhängigkeiten
fehlen. Gestrichelt sind optionale Abhängigkeiten (Features). Ein Pfeil `a11y-rules → accname`
gibt es bewusst nicht: `accname` ist dort nur `dev-dependency`, produktiv kommt der Name über
`a11y-dom::Semantics`. `a11y-perception` und `web-checks` haben keine Pfeile nach `a11y-report`:
Sie sind **Prädikat- und Projektions-Crates**. Sie liefern Daten und Auswertungen (Schnappschuss,
Lesereihenfolge, Diff; robots, Meta, OpenGraph, JSON-LD), aus denen der Host seine Befunde bildet —
Kennungen, Schweregrade und Texte gehören ihm. Befund-Crates dagegen (`a11y-rules`, `html-conform`,
`visual-audit`, `audit-score`) bauen auf `a11y-report` auf und erzeugen oder bewerten Befunde.

| Schicht | Aufgabe | Regel |
|---|---|---|
| L0 | Syntax lesen: HTML, CSP, Media Queries, XPath, RELAX NG, Schematron; Pixelvergleich roher RGBA-Bilder (`pixel-diff`) | keine Bewertung, keine Zugänglichkeitsbegriffe |
| L1 | Datenmodell: Baum, Befund, Konformanz, Stylesheet; Adapter fremder Bäume für L0 | ein Befundmodell für alle Hosts (`a11y-report`); `xml-adapters` bindet `roxmltree` an `relax-ng`/`xpath-eval` (und damit `schematron-engine`), die Kerne bleiben formatfrei; `visual-evidence` bereitet Screenshots zu Belegen auf (Ausschnitt, Markierung, Hash), ohne zu bewerten |
| L2 | Berechnung: Name, Kaskade, Regeln, Wahrnehmung, Prüfungen | reine Funktionen über L1, browserfrei; `a11y-rules` darf auf `accname` und `style-cascade` aufbauen; `a11y-static` steht darüber und fügt Parser, Modell, Regeln und Kaskade zum Lauf über statisches HTML zusammen; `visual-audit` prüft Screenshot und Layout-Geometrie im selben Befundmodell und übernimmt von `a11y-rules` nur den Typ `Locale`, `audit-score` rechnet optional Kennzahlen über einen fertigen Bericht — `a11y-report` selbst bleibt ohne Score |
| L3 | Auslieferung in andere Laufzeiten (WASM) | reicht durch, bewertet nicht; `a11y-wasm` (Regeln), `html-conform-wasm` (Konformanz), `visual-wasm` (visuelle Audits), `structured-data-wasm` (JSON-LD-Profile aus `web-checks`) und `page-resources-wasm` (Drittanbieter und Aufhaltendes aus `web-checks`) sind getrennte Pakete, damit das Größenbudget von `a11y-wasm` unberührt bleibt |
| L4 | Erhebung, Orchestrierung, Ausgabe | außerhalb dieses Repositorys |

## Feste Regeln

1. **Abhängigkeiten nur nach unten.** Kein Paket importiert ein Paket einer
   höheren Schicht. Innerhalb einer Schicht sind Abhängigkeiten erlaubt, solange
   der Graph azyklisch ist; in L2 steht `a11y-rules` oben und hängt von
   `style-cascade` ab, `a11y-static` darüber auch von `accname`
   (`schematron-engine` → `xpath-eval` in L0 ist derselbe Fall). Kein Host im
   Repository. Eine bewusste Ausnahme vom Zuschnitt „Bibliothek, kein Werkzeug“:
   `html-conform` bringt über das Feature `cli` ein Binary `html-conform` mit; das
   Feature ist aus, fügt keine Abhängigkeit hinzu und ist kein Host im obigen Sinn.
2. **Browserfrei bis L3.** Kein `chromiumoxide`, keine CDP-Typen in einer
   öffentlichen API. Die Aufnahme im Browser bleibt Sache der Hosts; Pakete
   nehmen Daten entgegen, sie holen sie nicht. Zwei benannte Ausnahmen vom
   Zuschnitt: Die Datentypen von `a11y-perception` spiegeln den
   CDP-Zugänglichkeitsbaum 1:1 — bewusst, damit Hosts ihn ohne Umwege füllen
   können; CDP-Typen selbst stehen nicht in der API. `web-checks` ist
   SEO-Code, den zwei Hosts gemeinsam brauchen, keine Zugänglichkeit.
   Screenshots kommen als rohe RGBA8-Puffer herein; PNG kennt nur das
   optionale Feature `png` von `pixel-diff` und `visual-evidence`.
3. **Intern `path` + `version`.** Interne Abhängigkeiten stehen mit beidem in
   `workspace.dependencies`, damit dasselbe Manifest lokal baut und
   veröffentlichbar bleibt. Hosts binden ausschließlich aus der Registry ein.
4. **Adapter bewerten nicht.** Was nur übersetzt (`a11y-wasm`), trifft keine
   Entscheidung über Befunde.
5. **Ein Feld gilt erst als vorhanden, wenn ein Lauf es gefüllt gesehen hat.**
   Teuer gelernt: zwei Felder eines Snapshots waren monatelang tot, ohne dass
   Tests oder Lesen es zeigten.

## Reihenfolge des Aufbaus

| Schritt | Paket | Woher | Zustand |
|---|---|---|---|
| 1 | `a11y-report`, `a11y-dom`, `accname`, `a11y-rules` | `casoon/a11y-core` | **importiert** (0.10.1), Historie mitgekommen |
| 2 | `html-conform` + `html5-parser`, `csp-parse`, `media-query-parse`, `xpath-eval`, `relax-ng`, `schematron-engine` | eigene Repositories | **importiert**, `=`-Pins aufgelöst |
| 3 | `a11y-wasm` | `casoon/liveaudit`, `packages/core` | **importiert**, Crate + npm-Paket `@casoon/a11y-wasm` |
| 4 | `a11y-perception` | `casoon/auditmysite` | **importiert** (0.1.0), browserfrei, 27 Tests |
| 5 | `web-checks` | Doppelungen aus auditmysite und astro-post-audit | **erste Familie** (`robots`) drin; die übrigen einzeln, jede vorher geprüft |
| 6 | `pixel-diff`, `visual-evidence`, `visual-audit`, `audit-score`, `visual-wasm` | neu geschrieben | **veröffentlicht** (0.1.0 auf crates.io und npm, Regeln an 24 echten Seiten kalibriert) |

Jeder Schritt zieht die Historie des Ursprungs mit; die alten Repositories
werden danach archiviert, nicht gelöscht — veröffentlichte Pakete verweisen auf
sie.
