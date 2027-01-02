---
title: "Host-Verträge: Reflow und Interaktion"
description: "Entscheidungsvorlage: was die Hosts bei Reflow und bei Aktionen mit Beobachtung heute messen, was davon geteilt gehört und wann neu zu entscheiden ist."
order: 7
---

Entscheidungsvorlage zu [#436](https://github.com/casoon/barrierlab/issues/436) und
[#437](https://github.com/casoon/barrierlab/issues/437). Reine Analyse, kein Code, keine neue API.

Stand: barrierlab `61d6b54`, auditmysite 2.5.2 und liveaudit im jeweiligen lokalen Checkout,
gelesen am 2027-01-02. Alles hier ist aus dem Quelltext gelesen, nichts davon wurde ausgeführt.
„Nicht gefunden" bezieht sich bei den Hosts auf die genannten Dateien, nicht auf eine
Volltextsuche. Was als **Vorschlag** bezeichnet ist, gibt es noch nicht.

## Ergebnis

| Thema | Zwei Hosts? | Empfehlung |
|---|---|---|
| Kontrollierte Messung bei 320 CSS-px | Nein, nur auditmysite | Keine neue Regel. Der geteilte Ausgangspunkt `visual/viewport-overflow` existiert; zuerst füttert ihn auditmysite bei 320 px |
| Aktionen mit Ereignisbeobachtung | Nein, nur auditmysite | Host-spezifisch lassen. Geteilt bleiben `AXSnapshot`, `AXTreeDiff` und `FocusSnapshot` |

Maßstab ist die Regel aus [Konsumenten](consumers.md): geteilt wird, was zwei Hosts nachweislich
gleich brauchen.

## Reflow (1.4.10)

### Was heute gemessen wird

| Wo | Was | Grenze |
|---|---|---|
| auditmysite `src/wcag/rules/reflow.rs`, `src/wcag/rules/js/find_overflow.js` | Setzt 320 × 256, wartet 350 ms, vergleicht `scrollWidth` mit `innerWidth` (5 px Toleranz) und sucht das am weitesten hinausragende Element. Meldet auch Text, den eine nicht scrollbare Seite abschneidet | Ein Befund je Seite; nur der rechte Rand; 256 px Höhe gesetzt, aber nicht ausgewertet |
| auditmysite `src/visual/mod.rs` | Ruft `visual-audit` im Desktop-Pass (1280 px) und im Mobil-Pass (390 px) auf | Nie bei 320 px, `visual/viewport-overflow` ergibt dort also höchstens Review |
| auditmysite `src/mobile/js/mobile_friendliness.js` | `scrollWidth` gegen `innerWidth` im Mobil-Pass | Eigene Mobil-Wertung, kein Nachweis für 1.4.10 |
| liveaudit `packages/liveaudit/src/index.ts` über `packages/a11y-browser/src/visual.ts` | Mit der Option `visual`: Boxen und `innerWidth`/`innerHeight` des offenen Fensters | Setzt keinen Viewport. `packages/ui/src/testmode.ts` schließt das Nachahmen der Breite ausdrücklich aus |
| barrierlab `crates/a11y-rules/src/heuristics.rs` | `reflow/min-width`: `min-width` über 320 px, Review | Statischer Stellvertreter, misst keinen Überlauf |
| barrierlab `crates/visual-audit/src/layout.rs` | `visual/viewport-overflow`: Boxen, die rechts über den Viewport ragen | Siehe Lücken unten |

Die [Bestandsaufnahme](page-dependent-rules-inventory.md) (Zeile 1) nennt
`visual/viewport-overflow` nicht. Die Regel ist aber veröffentlicht, trägt 1.4.10 und
wird von beiden Hosts gefüllt: bis 320 px Breite meldet sie `Fail`, bei möglichem
zweidimensionalem Inhalt und bei breiterem Viewport `Review`. Ein zweites `reflow/overflow-x`
in `a11y-rules` würde denselben Sachverhalt doppelt melden.

Bringt jemand das Fenster selbst auf 320 px, kann auch liveaudit diesen `Fail` liefern. Das ist
eine Gelegenheitsmessung, kein zweiter Host: liveaudit kann den Zustand weder herstellen noch
zusichern.

### Lücken von `visual/viewport-overflow`

1. **Breite nicht ablesbar.** Ein Lauf ohne Befund bei 1280 px steht als gelaufen im Bericht.
   Die gemessene Breite steht nur in der Evidenz eines Befunds. Wer daraus „1.4.10 geprüft"
   liest, liest zu viel.
2. **Unter 320 px zu streng.** Die Bedingung ist „höchstens 320", die Norm verlangt aber nur 320.
   Ein Überlauf bei 250 px ergibt heute `Fail`.
3. **Kein Scrollmaß des Dokuments.** Der Befundtext sagt, die Seite scrolle waagerecht; die Regel
   schließt das aus den Boxen.
4. **Abgeschnittener Text** einer nicht scrollbaren Seite ist ein eigener Fall. auditmysite meldet
   ihn, `visual/container-clipped` erfasst Verwandtes, aber nur als Review.
5. **Nur der rechte Rand.** Rechts-nach-links-Seiten laufen links über. Für senkrechte
   Schrift gilt die Höhe von 256 px. Beides prüft auch auditmysite nicht.

### Vorschlag: Daten am Snapshot

| Feld | Zweck | Heute |
|---|---|---|
| Layout-Viewport, Breite und Höhe in CSS-px | Entscheidet, ob überhaupt eine Aussage zu 1.4.10 möglich ist | `VisualSnapshot::viewport`, je nach Host aber auch die ganze Seite |
| Herkunft des Viewports: vom Host gesetzt oder vorgefunden | Trennt Messung und Gelegenheit | fehlt |
| `scrollWidth`/`scrollHeight`, `clientWidth`/`clientHeight` der Wurzel | Belegt das Scrollen; `innerWidth` schließt die Bildlaufleiste ein | fehlt |
| `overflow` des Viewports je Achse (von `html` oder `body`) | Trennt „scrollt" von „schneidet ab" | fehlt |
| Bounds der Elemente, auch außerhalb des Fensters | Nennt die Ursache | `VisualSnapshot::boxes` |
| Überlauf-Kontext: beschneidet oder scrollt | Verschachteltes Scrollen | nur `overflow_clips` (`hidden`/`clip`) |
| Merkmal „zweidimensional" | Ausnahme der Norm | `two_dimensional`, `is_image` |
| Schreibrichtung und `direction` der Wurzel | Welcher Rand, welche Achse | fehlt |
| Zoom | Browser-Zoom verkleinert den Layout-Viewport und steckt damit in der Breite. Pinch-Zoom ist kein Reflow und gehört getrennt ausgewiesen | fehlt |

### Wann nichts behauptet wird

| Lage | Ergebnis | Heute |
|---|---|---|
| Keine Boxen | `CapabilityMissing` | vorhanden |
| Viewport ohne verwertbare Größe | `Errored` | vorhanden |
| Viewport ließ sich nicht setzen, Auswertung schlug fehl | `Errored` mit Grund | in auditmysite vorhanden (`viewport_override_failed`, `page_evaluation_failed`, `missing_evaluation_value`) |
| Breite ist nicht 320 px | Für 1.4.10 `CapabilityMissing` mit gemessener Breite | **Vorschlag** |
| Schreibrichtung wird nicht unterstützt | `CapabilityMissing` mit Grund | **Vorschlag** |
| Scrollmaße fehlen | `Review` statt `Fail` | **Vorschlag** |

Der Review-Hinweis bei breiterem Viewport ist für sich nützlich. Ob er unter derselben Kennung
neben einem `NotRun` bestehen kann, ist bei der Umsetzung zu entscheiden; eine Regel kann nicht
zugleich gelaufen und nicht gelaufen sein.

### Ausnahmen

Ausgenommen ist Inhalt, der für Nutzung oder Bedeutung ein zweidimensionales Layout braucht.
Am Tag allein ist das nicht zu entscheiden: eine Layouttabelle ist keine Datentabelle, und eine
Karte rechtfertigt nicht den Überlauf der Seite um sie herum. Deshalb:

- Datentabellen, Karten, Diagramme, Videos, Spiele und Werkzeugleisten, die beim Arbeiten am
  Inhalt sichtbar bleiben müssen, ergeben höchstens `Review`, nie pauschal `Fail`.
- Die Ausnahme gilt dem Element und seinem Inhalt, nicht der Seite. Text daneben muss umbrechen.
- Ein Container, der in den Viewport passt und innen scrollt, verbreitert die Seite nicht.
  Ob Fließtext darin waagerecht gescrollt werden muss, bleibt eine eigene Frage.

### Testfälle

| Fall | Erwartung bei 320 px | Korpus von `visual-audit` |
|---|---|---|
| Altes Layout mit fester Breite | `Fail` | `reflow_fixed_width` |
| Dieselbe Seite fluide repariert | kein Befund | `reflow_ok` zeigt eine fluide Seite; als Paar prüfen |
| Datentabelle | `Review` | `reflow_table` |
| Layouttabelle (`role="presentation"`) | `Fail` | fehlt |
| Karte neben überlaufendem Text | `Review` für die Karte, `Fail` für den Text | fehlt |
| Moderne Komponenten: Karussell, Off-Canvas-Menü, klebende Kopfzeile | kein Befund | fehlt als Reflow-Fall |
| Scrollender Container, der in den Viewport passt | kein Befund an der Seite | fehlt |
| `overflow-x: hidden` an der Wurzel, Text abgeschnitten | Befund „abgeschnitten", nicht „scrollt" | fehlt |
| Rechts-nach-links-Seite, Überlauf links | `Fail` oder `NotRun`, nie ohne Befund gelaufen | fehlt |
| Senkrechte Schrift | Prüfung gegen 256 px Höhe oder `NotRun` | fehlt |
| Fehlerhafte Seite bei 1280 px gemessen | keine Aussage zu 1.4.10 | `reflow_fixed_width` liegt auch in 1280 px vor |

Die in #436 genannten Benchmark-Paare wurden in `docs/`, `crates/` und `packages/` nicht
gefunden; ihr Ort ist vor der Umsetzung zu klären.

### Reihenfolge

1. **auditmysite, ohne neue API:** im bestehenden 320-px-Schritt zusätzlich Boxen erheben und
   `visual_audit::run` aufrufen. Die eigene Regel bleibt maßgeblich, die Abweichungen werden
   gesammelt. Das kostet eine weitere Erhebung je Seite; wie viel, ist nicht gemessen.
2. **barrierlab:** die belegten Abweichungen beheben. Lücke 2 lässt sich unabhängig davon
   korrigieren. Neue Felder erst, wenn auditmysite sie füllt.
3. **Zweiter Host:** das geplante Agent-Plugin, sobald es Viewports setzt, oder ein Testlauf, der
   vor liveaudit selbst auf 320 px stellt und das mitteilt.
4. **Danach** ersetzt die geteilte Regel `css-overflow-hidden` in auditmysite, sofern der
   Vergleich das trägt.

**Neu entscheiden,** wenn ein zweiter Host den Viewport in einem echten Lauf auf 320 px setzt
oder Schritt 1 Abweichungen zeigt, die neue Felder verlangen.

**Host-Sache bleiben** das Setzen und Wiederherstellen des Viewports, Warten und Nachladen,
Zeitbudgets, die Wahl der Seiten und die Wertung. In auditmysite führt ein Fehler beim
Wiederherstellen heute nur zu einer Warnung im Protokoll (`src/audit/pipeline/mod.rs`).

**Aussagegrenze:** Ein Snapshot bei 320 px belegt einen Zustand einer Seite. Er zeigt nicht, ob
Inhalt oder Funktion bei dieser Breite verschwunden ist, und nicht, was nach dem Öffnen eines
Menüs geschieht. „Kein Befund" heißt nicht „1.4.10 erfüllt".

## Aktionen und Beobachtungen

### Was heute vorhanden ist

| | auditmysite | liveaudit und `a11y-browser` |
|---|---|---|
| Tastatur | Echte Tastenereignisse über CDP (`src/interaction/keyboard.rs`) | Keine. `packages/ui/src/testmode.ts` setzt den Fokus schrittweise per `focus()` |
| Zeiger | Echte Maus; `element.click()` in den gelesenen Journeys für Dialog, Menü und Warenkorb (`src/interaction/pointer.rs`) | Keiner |
| Weitere Eingriffe | Fokus, Scrollen | Fokus-, Einfüge- und Textabstandssonde (`probes.ts`), `reportValidity()` im Formulartest |
| Ruhe nach der Aktion | `StabilityProvenance` mit Status, Wartezeit und Grund (`stability.rs`) | Formulartest wartet fest 150 ms; `live.ts` entprellt Neuscans |
| Zustandsvergleich | `AXSnapshot` vorher und nachher, `AXTreeDiff` | Formulartest vergleicht den Text hinter `aria-describedby`; kein Zugriff auf den nativen AX-Baum |
| Live-Regionen | `LiveEvent` mit Zeit, Höflichkeit, Rolle, Text (`live_regions.rs`) | Nicht gefunden. Der `MutationObserver` in `live.ts` löst nur Neuscans aus |
| Spur | `JourneyTrace` mit Schritten als Freitext (`src/a11y_journey/finding.rs`) | Keine |
| Abbruch | Statusgründe wie `budget_exhausted`, `journey_timeout`, `state_change_not_allowed` | `ProbeSkip` mit `cap`, `override-failed`, `unmeasured` |
| Urteil | Automatischer Befund | Im Testmodus urteilt die Person |

Am nächsten kommen sich die Hosts bei der Tab-Reihenfolge und beim Formularfehler. Auch dort
unterscheiden sich Auslöser (Tastendruck gegen `focus()`, Klick auf Absenden gegen `reportValidity()`),
Beobachtung und Urteil. Ein gemeinsamer Vertrag hätte heute nur einen Erzeuger.

### Empfehlung: host-spezifisch lassen

- **Ein Erzeuger.** Nur auditmysite verbindet Aktionen mit beobachteten Ereignissen.
- **Auch dort noch kein fester Vertrag.** Die Schritte in `JourneyTrace` sind Zeichenketten ohne
  Zeit. `AXSnapshot::timestamp_ms` ist als Zeit seit Navigationsbeginn beschrieben; die
  Menü-Journey übergibt 0, die Disclosure-Journey die Zeit seit einem eigenen Startpunkt. Eine
  Ordnung über Aktionen, Aufnahmen und Live-Ereignisse hinweg lässt sich daraus nicht ableiten.
- **Das Geteilte ist schon geteilt.** `a11y-perception` nimmt Aufnahmen entgegen und
  vergleicht sie, ohne zu wissen, wer gehandelt hat.
- **`Interaction` (Tier 4) bleibt abgekündigt.** Ein Trait ohne zweiten Host wiederholt diesen
  Fall.

Lücken in auditmysite, die dort ohne gemeinsamen Vertrag zu schließen wären:

- Der Beobachter sieht `childList` und `characterData`, keine Attribute. Eine Region, die nur
  durch `hidden` oder eine Klasse sichtbar wird, erzeugt kein Ereignis. Native implizite
  Rollen wie die von `<output>` werden nicht erkannt.
- Der Puffer fasst 200 Einträge, ältere entfallen ohne Hinweis. Die Spur kann dann nicht sagen,
  dass sie unvollständig ist.
- `LiveEvent` nennt weder Ziel noch Dokument.
- Der synthetische Klick belegt nicht, dass eine echte Maus dasselbe bewirkt.

### Was ein Ereignis belegt

| Stufe | Quelle | Belegt | Belegt nicht |
|---|---|---|---|
| 1. DOM-Änderung | `MutationObserver` | Text oder Knoten haben sich geändert | Dass der Browser sie an die Accessibility-Schnittstelle gab |
| 2. AX-Zustand | `AXTreeDiff` | Zwei Aufnahmen unterscheiden sich | Was dazwischen kurz da war; dass ein Ereignis ausgelöst wurde |
| 3. AX-Ereignis | Ereignisse der Plattformschnittstelle | Der Browser hat gemeldet | Dass ein Screenreader es vorlas |
| 4. Ansage | Ausgabe eines Screenreaders | Dieses Produkt sagte dies in dieser Konfiguration | Dass andere es ebenso tun |

Die gelesenen Teile von auditmysite erreichen Stufe 1 und 2, liveaudit höchstens Stufe 1. Die Stufen
3 und 4 erhebt dort niemand. Ein Befund nennt die Stufe, auf der er steht. Aus Stufe 1 oder 2 wird nie
„wurde angesagt", und „nichts beobachtet" ist nur bei vollständiger Beobachtung eine Aussage
über die Seite.

### Wann neu zu entscheiden ist

Alle drei Bedingungen müssen gelten:

1. Ein zweiter Host führt geordnete Aktionen aus **und** zeichnet Ereignisse auf, in einem Lauf
   nachgewiesen.
2. Beide brauchen dieselbe Auswertung, nicht nur ähnliche Daten.
3. Mindestens eine Journey liegt aus beiden Hosts als Aufzeichnung vor.

Dann ist der Gegenstand ein Datenformat mit reiner Auswertung, kein Trait, der handelt. Es
braucht mindestens (**Vorschlag**):

- fortlaufende Nummer und monotone Zeit, gemeinsam für Aktionen, Aufnahmen und Ereignisse,
- Identität von Dokument, Frame und Ziel, auch nach einer Navigation,
- Art der Eingabe (Taste, Maus, programmatisch) und ob sie vertrauenswürdig war,
- Stufe der Beobachtung nach der Tabelle oben,
- Abdeckung: was beobachtet wurde, ab wann, bis wann, was verloren ging,
- Grund des Endes: Ruhe, Budget, Navigation, Fehler.

### Kontrollen

Sie gelten für einen gemeinsamen Vertrag und taugen schon heute als Testfälle im Host.

| Kontrolle | Erwartung |
|---|---|
| Aktion wirkt mit Maus und Taste gleich | kein Befund |
| Aktion wirkt nur mit der Maus | Befund zur Tastatur |
| Aktion wirkt mit keiner von beiden | Kein Tastaturbefund; der Auslöser ist ungeeignet |
| Meldung erscheint verspätet, innerhalb des Budgets | erfasst |
| Meldung erscheint nach dem Budget | „nicht beobachtet" mit Wartezeit, kein sicherer Befund |
| Meldung verschwindet vor der zweiten Aufnahme | in der Ereignisspur, nicht im Diff |
| Region wird nur per Attribut sichtbar | erfasst oder als nicht abgedeckt ausgewiesen |
| Beobachter fehlt, Puffer läuft über, Frame nicht erreichbar | `NotRun` oder unvollständig, nie ohne Befund gelaufen |
| Sichtbare Änderung ohne Live-Region | Befund auf Stufe 1, ohne Aussage über eine Ansage |

### Wer was verantwortet

- **barrierlab** wertet übergebene Daten aus: Aufnahmen, Vergleiche, Regeln, `NotRun` mit Grund.
  Es handelt nicht und wartet nicht.
- **Automationshosts** wählen Ziele, führen Aktionen aus, beobachten, halten Budgets ein,
  sichern Zustandsänderungen ab und stellen den Ausgang wieder her.
- **Ein unabhängiger Benchmark** hält die erwarteten Ergebnisse. Er leitet sie nicht aus
  barrierlab oder einem Host ab und misst Screenreader-Ausgaben, falls überhaupt, selbst.

## Nicht ermittelt

- Ob `visual/viewport-overflow` und die Regel von auditmysite auf denselben Seiten gleich urteilen.
- Ob weitere Konsumenten wie Relief oder das Agent-Plugin inzwischen Viewports setzen oder
  Ereignisse aufzeichnen; ihr Quelltext wurde nicht gelesen.
- Welche Fassung von `@casoon/a11y-browser` in liveaudit installiert ist. Beschrieben ist der
  Quelltext in diesem Repository.
