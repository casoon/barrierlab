# Changelog

Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/).
Einträge bis 0.10.1 stehen gesammelt in
[a11y-core bis 0.11.0](https://casoon.github.io/barrierlab/docs/packages/a11y-core-history/) —
die vier Crates lagen bis dahin im Repository `casoon/a11y-core`. Was die aus
auditmysite übernommenen Regeln ersetzen, worauf sie sich stützen und wo sie
abweichen, steht je Schritt in
[Übernahme aus auditmysite](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/).

## [Unreleased]

## [0.34.0] - 2027-01-02

### Fixed

- Rekursive DOM-Traversierungen in `presentation::block_texts`, `structure::headings::content_names` und `structure::lists::list_children` auf iterative Stacks umgestellt; `stylesheet_rules::short_name` prüft `n.is_finite() && n >= 0.0` (casoon/barrierlab#440).

### Added

- **Auswertung je Ziel:** `evaluate`, `evaluate_with_semantics` und `evaluate_full` liefern auf Wunsch `a11y_report::Evaluations` zu jeder Kennung. Umgestellt sind Seitensprache, Button-Namen, ARIA-Werte und `frames/negative-tabindex-interactive`; alle übrigen Regeln stehen als `untested` mit Grund darin. Die `run_*`-Läufe bleiben unverändert (casoon/barrierlab#434). Details: [a11y-rules](https://casoon.github.io/barrierlab/docs/packages/a11y-rules/#evaluations-per-target).
- **Bilder:** `images/presentation-with-alt` (Verstoß für `<img>` mit `role="presentation|none"` und nicht-leerem `alt`, WCAG 1.1.1 / ARIA in HTML) und `images/alt-title-mismatch` (Prüfhinweis für voneinander abweichende `alt`- und `title`-Attribute, WCAG 1.1.1).
- **Bewegung & Medien:** `motion/blink-element` (Verstoß für `<blink>`, WCAG 2.2.2, F47) und `media/audio-transcript-missing` (Prüfhinweis für `<audio>` ohne `<track>`-Textalternative, WCAG 1.2.1; ACT `2eb176` und `e7aa44`).
- **Sprache & Richtung:** `language/direction-mismatch` (Verstoß für RTL-Sprachtags ohne wirksames `dir="rtl"` bzw. mit ausdrücklichem `dir="ltr"`, WCAG 1.3.2, H56) und `document/lang-content-mismatch` (Prüfhinweis bei erkennbarer Abweichung zwischen `html[lang]` und der Dokumentsprache, WCAG 3.1.1).
- **Links:** `links/image-alt-duplicates-text` (Verstoß bei `<img>`-`alt`, das den sichtbaren Linktext wiederholt, WCAG 1.1.1 / 2.4.4, H2), `links/adjacent-same-href` (Prüfhinweis für direkt benachbarte Links zum selben Ziel, WCAG 2.4.4, H2), `links/invalid-href` (Verstoß für `javascript:`-Ziele, WCAG 2.1.1 / 4.1.2, F42; Prüfhinweis für `<a href="#">`), `links/role-button` (Prüfhinweis für `<a role="button">`, WCAG 2.1.1 / 4.1.2) und `links/file-format-unannounced` (Prüfhinweis für Links auf PDF-/Medien-/Bilddateien ohne Formatangabe im Linknamen, WCAG 2.4.4).
- **Schaltflächen & Formulare:** `buttons/generic-name` (Prüfhinweis für nichtssagende Namen wie „click“ oder „image“ an Bild-Buttons, WCAG 2.4.6 / 1.1.1) und `forms/duplicate-label` (Prüfhinweis für doppelte sichtbare Feldlabels im selben Formular- und Fieldset-Kontext, WCAG 2.4.6 / 3.3.2).
- **Tastatur & Frames:** `keyboard/accesskey-used` (Prüfhinweis für das `accesskey`-Attribut, WCAG 2.1.4), `keyboard/blur-trap` (Verstoß/Prüfhinweis für Fokusfallen über Inline-Handler wie `onfocus="this.blur()"` oder blockierte Tab-Tasten, WCAG 2.1.2; ACT `a1b64e` und `80af7b`) und `frames/negative-tabindex-interactive` (Verstoß für `<iframe>` mit negativem `tabindex` und fokussierbarem Inhalt, WCAG 2.1.1; ACT `akn7bn`).
- **Tabellen:** `tables/nested` (Verstoß für verschachtelte Datentabellen und Tabellen in `<th>`, WCAG 1.3.1; Prüfhinweis bei kopfloser Außentabelle) und `tables/complex-headers-unassociated` (Prüfhinweis für komplexe Datentabellen mit mehrstufigen Köpfen ohne `headers`-Zuordnung, WCAG 1.3.1, H43).
- **Markup:** `markup/duplicate-attribute` (Verstoß für doppelte Attribute am selben Start-Tag, wenn der Host Parse-Positionen liefert; ACT `e6952f`).
- **Stylesheets & Typografie:** `text/all-caps` (Prüfhinweis für `text-transform: uppercase`, WCAG 1.4.8), `text/italic-long` (Prüfhinweis für `font-style: italic` auf Fließtext-Selektoren, WCAG 1.4.8), `text/small-font` (Prüfhinweis für sehr kleine feste Schriftgrößen, WCAG 1.4.4), `css/generated-content` (Prüfhinweis für nicht-dekorativen Text über CSS-`content` in `::before`/`::after`, WCAG 1.3.1, F87) und `text/overflow-clipped` (Verstoß/Prüfhinweis für abgeschnittenen Text bei fester Größe mit `overflow: hidden|clip`, WCAG 1.4.4; ACT `59br37`).

### Changed

- **Urteilsschärfe (`Review` → `Fail` für deterministische WCAG-2.2-Verstöße):**
  - `motion/infinite-animation`: `<marquee>` meldet `Fail` (WCAG 2.2.2, F16); endlose CSS-Animationen bleiben `Review`.
  - `forms/placeholder-as-label`: reine Platzhalter ohne `<label>`, `aria-label`, `aria-labelledby` oder `title` melden `Fail` (WCAG 3.3.2); Platzhalter neben `aria-label`/`title` bleiben `Review`.
  - `forms/group-name-missing`: `<fieldset>` ohne benanntes `<legend>`/`aria-label`/`aria-labelledby` meldet `Fail` (WCAG 1.3.1 / 3.3.2, H71); allgemeine `role="group"` bleiben `Review`.
  - `forms/label-multiple`: mehrere nicht-leere `<label>` für dasselbe Feld melden `Fail` (WCAG 3.3.2).
  - `images/alt-empty-with-title`: `<img alt="" title="…">` meldet `Fail` (WCAG 1.1.1, H67).
  - `images/alt-suspicious`: reine Bilddateinamen als `alt` (z. B. `photo.png`) melden `Fail` (WCAG 1.1.1, F30); Füllwörter bleiben `Review`.
  - `keyboard/pointer-only`: Inline-`onclick` ohne Tastatur-Handler, `tabindex` oder interaktive Rolle meldet `Fail` (WCAG 2.1.1, F54); reines `cursor: pointer` bleibt `Review`.
  - `tables/header-empty`: leere `<th>`-Kopfzellen melden `Fail` (WCAG 1.3.1, entfernt aus `BEST_PRACTICE_RULES`).
  - `tables/header-missing`: Tabellen mit `<thead>` aus `<td>`-Zellen und ohne `<th>` melden `Fail` (WCAG 1.3.1, F91); einfache kopflose Tabellen bleiben `Review`.
  - `links/single-character-name`: reine Satzzeichen als Linktext (z. B. `.`) melden `Fail` (WCAG 2.4.4); einzelne Buchstaben bleiben `Review`.

### Fixed

- **WCAG-Zuordnung nach ACT:** `images/input-alt-missing` nennt neben 1.1.1 auch 4.1.2 (ein Grafik-Button ohne Namen ist ein Bedienelement ohne Namen; ACT `59796f` führt beide Kriterien als Anforderung), `keyboard/scrollable-region-not-focusable` neben 2.1.1 auch 2.1.3 (was 2.1.1 verletzt, verletzt auch das strengere 2.1.3; ACT `0ssw9k` führt beide). Das Hauptkriterium (`primary_wcag`) und damit die Stufe bleiben unverändert.
- **Listen:** `lists/item-outside-list` prüft neben `<li>` auch verwaiste `<dt>`- und `<dd>`-Elemente außerhalb eines `<dl>`.
- **Links:** `links/ambiguous-name` erfasst auch Elemente mit `role="link"` und SVG-`<a>` (ACT `b20e66`).
- **Überschriften & Umgehen von Blöcken:** `headings/none` erkennt wiederholte Seitenbereiche in `<aside>`/`complementary` vor dem eigentlichen Seiteninhalt, wenn weder Überschrift noch `<main>` noch Sprunglink vorhanden ist (ACT `cf77f2`).
- **Sichtbarkeit:** `<track>`-Elemente gelten in `Scope::Rendered` nicht mehr als ausgeblendet, sodass Kind-`<track>`-Elemente von `<audio>` und `<video>` im gerenderten Zustand gefunden werden.

## [0.33.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** baut auf `style-cascade` 0.6 und `stylesheet-parse` 0.3, deren Typen in der öffentlichen API stehen.

### Changed

- **Performance:** `aria-owns`- und `popovertarget`-Auflösung über einen $O(1)$-ID-Index statt linearer DOM-Suchen, gemeinsamer `x`-sortierter Zielgrößen-Durchlauf für `targets/size` und `targets/size-enhanced` mit $O(1)$-Gegenstück-Index sowie eine Obergrenze von 100.000 Rasterzellen in `tables::unassigned` gegen Speicherexplosion bei extremen `colspan`/`rowspan`-Kombinationen.

### Fixed

- **Medienfragmente:** `media/audio-autoplay` weist nicht-endliche, negative oder umgekehrte Zeitangaben in `#t=…`-Fragmenten (`inf`, `nan`, negativ, `end < start`) ab, statt sie fälschlich als ≤ 3 s durchgehen zu lassen.
- **Tabellen, Viewport & Inline-Stile:** `tables/headers-attr-invalid` weist `headers`-Attribute an verwaisten Zellen außerhalb einer `<table>` ab, `tables/presentational-with-headers` berücksichtigt Konfliktauflösung präsentationaler Rollen, `<meta name="viewport">` wird unabhängig von Groß-/Kleinschreibung und Außenleerraum erkannt (mit endlichen Skalierungswerten), und Inline-`style`-Prüfungen erkennen `! important` mit Leerraum.

## [0.32.2] - 2026-12-29

### Added

- **Bilder:** `images/alt-empty-with-title` meldet als Prüfhinweis ein Bild mit leerem `alt` und einem `title`: Assistenztechnik übergeht es, mit der Maus erscheint der Text (WCAG 1.1.1, H67; casoon/barrierlab#408).
- **Formulare:** `forms/label-multiple` meldet als Prüfhinweis ein Feld, das mehrere Labels benennen (WCAG 3.3.2; casoon/barrierlab#408).
- **Listen:** `lists/visual-only` meldet als Prüfhinweis mindestens drei Zeilen in Folge, die mit demselben Aufzählungszeichen beginnen und mit `<br>` getrennt sind (WCAG 1.3.1, F2; casoon/barrierlab#408).
- **Tabellen:** `tables/header-empty` nennt leere `<th>` als Best Practice ohne Erfolgskriterium (casoon/barrierlab#408).
- **Überschriften:** `headings/visual-only` meldet als Prüfhinweis einen kurzen Absatz, der nur durch Größe und Gewicht wie eine Überschrift über dem nächsten Absatz steht (WCAG 1.3.1, F2); ohne gemessene Schriftgröße ist die Regel nicht gelaufen (casoon/barrierlab#408).
- **Fokus:** `per_tab_reachable` ist öffentlich: ob die Tabtaste ein Element erreicht, entscheidet ein Host damit so wie die Regeln.

### Fixed

- **Namen:** `label-in-name/mismatch` vergleicht an Wortgrenzen. Steht die sichtbare Beschriftung nur als Teil eines längeren Wortes im Namen („Français“ in „Lien vers version française“), gibt es jetzt einen Prüfhinweis; bisher galt sie als enthalten (casoon/barrierlab#408).
- **Tabellen:** Ein `rowspan`, das über seine Zeilengruppe hinausragt (`<th scope="col" rowspan="2">` in einem einzeiligen `<thead>`), verschiebt die Zellen der nächsten Gruppe nicht mehr; `tables/header-without-data` meldete dort eine Spaltenüberschrift mit Daten als Verstoß.
- **Tabellen:** Sehr große Werte für `rowspan` belegen keinen Speicher mehr für Zeilen, die es nicht gibt; eine einzige Zelle konnte rund 1 GB kosten.
- **Bewegung:** Eine Abschaltung unter `prefers-reduced-motion: reduce` mit `*` im Selektor gilt nur noch für das, was sie trifft. `.footer *` oder `[class*="foot"]` unterdrückten `motion/reduced-motion-ignored` für die ganze Seite.
- **Links:** `color/link-indistinct` überspringt Links als Logo nur noch, wenn in `class` oder `id` das Wort „logo“ steht. Bisher genügte die Buchstabenfolge, sodass Links unter `logout-link`, `DialogOverlay` oder `blogOverview` ungeprüft blieben.

## [0.32.1] - 2026-12-27

### Fixed

- **Darstellungskonvention:** `display/toggle-missing` meldet nur bei bewegten oder bedienbaren Visualisierungen oder gesetztem `html[data-display]`, `display/init-missing` nur mit einem Umschalter; ein ruhendes Diagramm mit `data-viz` allein gilt nicht mehr als Nutzung der Konvention (casoon/auditmysite#1412).
- **Fokus:** `focus/outline-removed` erkennt einen Fokusrahmen an, den ein Container unter `:focus-within` zeichnet (casoon/auditmysite#1404).

## [0.32.0] - 2026-12-25

### Breaking

- **Abhängigkeiten:** baut auf `style-cascade` 0.5 und `stylesheet-parse` 0.2, deren Typen in der öffentlichen API stehen.

### Added

- **Bewegung:** `motion/long-animation` meldet als Prüfhinweis eine endliche Animation von mehr als fünf Sekunden ohne Bedienelement zum Anhalten (WCAG 2.2.2); ohne gemessene Dauer (`Rendering::finite_animation_s`) ist die Regel nicht gelaufen (casoon/barrierlab#359).
- **Stelle im Stylesheet:** Befunde der Stylesheet-Regeln nennen die auslösende Deklaration als Beleg `declared_at` (`Quelle:Zeile:Spalte`); Meldung und `Finding::id` bleiben gleich.

### Changed

- **Kontrast abgedunkelter Folien:** Text unter `aria-hidden="true"`, der bei Deckkraft unter 1 die Schwelle verfehlt, ist `contrast/text-undetermined` statt `contrast/text-insufficient`, und `contrast/text-enhanced` ist dort ungeprüft statt verfehlt (casoon/barrierlab#363).

### Fixed

- **Zielgrößen:** `targets/size` und `targets/size-enhanced` stehen als `not_run: capability_missing` im Bericht, wenn es Zeigerziele gibt, der Host aber an keinem Element `bounds` misst; vorher galten sie dort als gelaufen ohne Befund.
- **Textkontrast:** Gibt es Text und lässt sich für keinen ein Farbpaar bestimmen, sind `contrast/text-insufficient` und `contrast/text-enhanced` nicht gelaufen (`capability_missing`); die Befunde `contrast/text-undetermined` bleiben.
- **Bedienelementkontrast:** Ist die Farbe der Grenze eines selbst gezeichneten Bedienelements unbekannt, meldet `contrast/control-undetermined` das, statt das Element zu übergehen.
- **Kontrast:** `label for` und `aria-labelledby` eines inaktiven Bedienelements gelten nur im eigenen Baumbereich; eine gleiche ID in einer Shadow Root nimmt keine Beschriftung mehr aus.
- **Vermerke:** Eine Regel, der eine Messung fehlt und die trotzdem Befunde hat (`<marquee>`, `onclick`), steht als gelaufen mit ihrer Zahl und dem Vermerk als Begründung im Bericht, nicht als nicht gelaufen mit null Befunden.
- **Tastatur:** Ein inaktives Formularfeld ist auch mit `tabindex` nicht per Tab erreichbar, ebenso unter `fieldset disabled` außerhalb der ersten `legend`; Elemente mit `contenteditable` und `audio`/`video` mit `controls` sind es.
- **Links:** `links/ambiguous-name` meldet in Dokumentreihenfolge.
- **Tabellen:** Kopfzellen und Zeilen verschachtelter Tabellen zählen nicht zur äußeren.

## [0.31.12] - 2026-12-16

### Fixed

- **Names:** a name made only of icon-font glyphs falls back to a non-empty `title` attribute (accname 1.2 step 2I, axe `link-name`) instead of leaving the link unnamed; `<a title="Follow us on LinkedIn"><i class="wxp-icon--linkedin"></i></a>` (basf.com) is named again. A glyph-only link without `title`, or with a `title` of only whitespace or glyphs, stays unnamed.

## [0.31.11] - 2026-12-15

### Fixed

- **Namen:** `links/name-missing`, `buttons/name-missing` und die übrigen Namensregeln zählen einen Namen aus nur Leerraum und Private-Use-Zeichen nicht als Namen. Chromium rechnet den `::before`-Glyph eines Icon-Fonts ein (`<a href="#"><i class="fa fa-search"></i></a>` heißt U+F002); lesbar ist das nicht (ostseecamp-ferienpark.de).
- **`label-in-name/mismatch`:** Text, den der Host als optisch verborgen meldet (`Rendering::visually_hidden`, `.visually-hidden`/`.sr-only`), ist keine sichtbare Beschriftung. gov.uk: `<button aria-label="Show search menu"><span class="govuk-visually-hidden">Search GOV.UK</span><svg/></button>` zeigt nur ein Symbol. Ohne diese Messung zählt der Text weiter.

## [0.31.10] - 2026-12-14

### Fixed

- **Kontrast:** Ein Text, an dem oder an dessen Vorfahren beim Messen noch eine endliche Animation läuft (`Layout::animating`), wird nicht mehr nach einem beliebigen Bild der Animation beurteilt: `contrast/text-undetermined` meldet ihn als nicht beurteilt, `contrast/text-insufficient` und `contrast/text-enhanced` melden nichts. Ein Hinweis mit `opacity`-Puls fiel in auditmysite je nach Zeitpunkt der Messung durch oder bestand (auditmysite#706).

## [0.31.9] - 2026-12-12

### Fixed

- **Navigation:** Deutsch, französisch und spanisch beschriftete Brotkrumen-Navigationen werden auch ohne Liste erkannt (casoon/astro-post-audit#180).
- **Kontrast:** `contrast/control-insufficient` überspringt Bedienelemente mit `opacity: 0` am Element oder einem Vorfahren. Sie malen nichts; sichtbar ist ihr Stellvertreter, etwa das Label bei Segment-Schaltern aus Radiobuttons (casoon/barrierlab#343).

## [0.31.8] - 2026-12-10

### Fixed

- **`inert/dialog-inert`:** meldet nur noch ein offenes `<dialog open>`, das `inert` ist. Ein `role="dialog"` oder ein `<dialog>` ohne `open` mit `inert` ist der Ruhezustand eines Overlays, das ein Skript öffnet; die Kombination konnte vorher nie bestehen. Der Befund ist immer `FAIL`, das `REVIEW` für `role="dialog"` entfällt (casoon/astro-post-audit#149).
- **`landmarks/content-outside`:** Inhalt in einem `inert`-Teilbaum zählt nicht, auch wenn der Host ihn nicht als ausgelassen meldet; er steht nicht im Accessibility-Tree (casoon/astro-post-audit#149).
- **`keyboard/hidden-focusable`:** unverändert (`inert`-Teilbäume werden übersprungen); neuer Test für `aria-hidden`, `inert` und `role="dialog"` zusammen.

## [0.31.7] - 2026-12-10

### Fixed

- **`aria/required-children-missing`:** Das Untermenü (`role="menu"`/`menubar`) neben dem Menüpunkt zählt für `menubar` und `menu` nicht als fremde Rolle (APG-Menubar-Muster), und loser Text neben einem erforderlichen Bestandteil macht den Behälter nicht mehr leer. Eine fremde Rolle neben dem Bestandteil bleibt ein Befund (ACT bc4a75; casoon/astro-post-audit#150).
- **`links/generic-name`, `links/purpose-link-only`:** „Start" ist kein nichtssagender Linkname mehr. Auf deutschen Seiten ist es die übliche Beschriftung des Startseiten-Links; die Liste ist nicht nach Dokumentsprache getrennt, der Eintrag fällt deshalb ganz weg (casoon/astro-post-audit#156).
- **`motion/reduced-motion-ignored`:** Ein `prefers-reduced-motion: reduce`-Wächter, der das bewegte Element über eine andere seiner Klassen trifft (`.wave-1` bewegt, `.wave` schaltet ab), gilt als Wächter; entschieden wird je Element, nicht nach Selektortext (casoon/astro-post-audit#151).
- **Pseudo-Elemente:** Mit `style-cascade` 0.4.4 trifft ein Selektor auf ein Pseudo-Element das Ursprungselement nicht mehr; eine Regel auf `::-webkit-calendar-picker-indicator { line-height: 1 }` macht Absätze nicht mehr zu `text/line-height-tight` (casoon/astro-post-audit#164).

## [0.31.6] - 2026-12-07

### Fixed

- **Kontrast:** Fehlt die genaue Schriftgröße, entscheidet die Untergrenze aus `Rendering::font_size_min_px` über großen Text, nur in die sichere Richtung: Erreicht schon sie 24 px (18,66 px fett), gilt 3:1 statt 4,5:1. Fluide Größen wie `clamp(1.55rem, 2.4vw, 2.25rem)` verfehlten sonst 4,5:1 als normaler Text (casoon/barrierlab#302).

## [0.31.5] - 2026-12-03

### Changed

- **Kontrast:** rechnet mit `a11y_dom::Color::relative_luminance`, `contrast_ratio` und `composite_over` statt eigener Kopien; Ergebnisse unverändert.
- **Regelkatalog (`primary_wcag_of`, `wcag_level_of`):** Die acht Kennungen `landmarks/not-top-level`, `landmarks/banner-duplicate`, `landmarks/contentinfo-duplicate`, `landmarks/content-outside`, `aria/role-redundant`, `lists/role-redundant`, `patterns/tooltip-unreferenced` und `frames/cross-origin` sind bewusst Best Practice bzw. Abdeckungshinweis ohne Erfolgskriterium und liefern `None`; Hosts führen sie ohne Kriterium. Nur Dokumentation und Test, kein Verhalten geändert (casoon/barrierlab#294).

## [0.31.4] - 2026-12-02

### Fixed

- **Regeln `color/link-indistinct`, `contrast/control-*`:** Ohne die nötige Messung des Hosts (Textauszeichnung, Schnitt, Schrift, Unterkante bzw. `appearance`) stehen sie jetzt immer als `not_run: capability_missing` im Bericht, auch auf Seiten ohne Link im Fließtext oder ohne selbst gezeichnetes Bedienelement; vorher erschienen sie dort als gelaufen mit null Befunden (casoon/barrierlab#291).

### Added

- **Regelkatalog (`Meta`):** `Meta::primary_wcag: Option<&'static str>`, `Meta::level() -> Option<WcagLevel>` sowie `primary_wcag_of(id)` und `wcag_level_of(id)` für die kennungsgenaue Zuordnung des primären WCAG-2.2-Erfolgskriteriums und der Konformitätsstufe (`None` für Best-Practice- und Abdeckungs-Kennungen ohne Erfolgskriterium; casoon/barrierlab#278).

## [0.31.3] - 2026-11-26

### Changed

- **Gleichschritt:** mit `a11y-report` 0.31.3; keine eigene Änderung.

## [0.31.2] - 2026-11-26

### Added

- **Bilder:** `images/css-image-text-alternative` (1.1.1, F3, niedrig, `REVIEW`) meldet ein Bild, das das Stylesheet einfügt (`content: url(…)`, `background-image: url(…)`), an einem Element ohne Namen und ohne Inhalt. Braucht `Rendering::generated_images`; ohne läuft sie nicht (casoon/barrierlab#273).

## [0.31.1] - 2026-11-24

### Changed

- **Bilder:** Ein Element mit `role="img"` (`<div>`, `<span>`, `<canvas>`, …) ohne zugänglichen Namen meldet die neue Kennung `images/role-img-name-missing` (1.1.1, hoch, `FAIL`; ACT 23a2a8) statt `names/required-missing`; kein Element meldet beide. Auch die Chrome-Rolle `image` zählt.
- **Namen:** `meter` und `progressbar` (nativ und per ARIA) ohne zugänglichen Namen melden die neue Kennung `names/indicator-name-missing` (1.1.1, hoch, `FAIL`) statt `names/required-missing`: Anzeigen sind Nicht-Text-Inhalt, keine Bedienelemente (axe `aria-meter-name`, `aria-progressbar-name`; keine ACT-Regel). `names/required-missing` trägt nur noch 4.1.2.

### Fixed

- **Medien:** `media/video-captions-missing` zählt ein `<track>` ohne `kind` als Untertitelspur: Nach HTML ist der fehlende Wert der Zustand `subtitles`. Ein ungültiger Wert (auch leer oder mit Leerraum) ist `metadata` und zählt weiterhin nicht, ebenso `descriptions` und `chapters`.

## [0.31.0] - 2026-11-23

### Breaking

- **Gleichschritt:** baut auf `a11y-dom` 0.31.0 (neue Pflichtfelder `Layout::focus_outline_removed` und `ColorPairs::opacity`) und `style-cascade` 0.4.0.

### Added

- **Fokus:** `focus/indicator-missing` ist ein Verstoß (2.4.7, F78) statt `REVIEW`, wenn der Host `Layout::focus_outline_removed` meldet: der Autor hat den Rahmen entfernt, und beim Fokussieren ändert sich sonst nichts. Ein `onfocus`-Handler auf der Seite lässt es `REVIEW` bleiben, ein Host ohne das Feld (Browser-Messung) ebenfalls. Der seitenweite `focus/outline-removed` bleibt unverändert (casoon/barrierlab#228, A1).
- **Tabellen:** `tables/header-missing` ist ein Verstoß (1.3.1, F91) statt `REVIEW`, wenn die erste Zeile nur aus `<td>` mit ganz fettem Text (`<b>`, `<strong>`) besteht, weitere Zeilen folgen und nirgends ein `<th>` steht. Fett per Stylesheet erkennt die Regel nicht (casoon/barrierlab#228, C).
- **Namen:** `names/description-duplicates-name` meldet ein interaktives Element, dessen Accessible Description den Namen nur wiederholt, als `REVIEW` (4.1.2, niedrig); kein Verstoß, da 4.1.2 verschiedene Texte nicht verlangt (casoon/barrierlab#260, Entscheidung zu casoon/auditmysite#919). Hosts ohne `accessible_description` melden nichts.
- **Medien:** `media/video-captions-missing` meldet ein `<video>` ohne `<track kind="captions">` oder `subtitles` als `REVIEW` (1.2.2); stumm ohne `controls` und versteckt bleibt ohne Befund (#228).
- **Kontrast:** `contrast/text-insufficient` und der `REVIEW` mit gemischten Farbpaaren nennen bei `opacity` unter 1 die Ursache: Evidenz `opacity`, `effective_foreground`, `state_dependent` und ein Satz im Text, dass mit dieser Deckkraft gemessen wurde (#261). Dafür trägt `ColorPairs` (`a11y-dom`) das neue Feld `opacity`; `style-cascade` füllt es.

### Changed

- **Kontrast:** Text, dessen nächster `aria-hidden="true"`-Vorfahr ein `<svg>` ist (oder der in einem solchen `<svg>` liegt), unter der Schwelle ist `REVIEW` (`contrast/text-undetermined`) statt Verstoß: reine Dekoration wäre ausgenommen, Information nicht (#262). Text in anderen `aria-hidden`-Elementen bleibt ein Verstoß.

## [0.30.12] - 2026-11-17

### Fixed

- **Tastatur:** `keyboard/hidden-focusable` zählt ein Modal ohne Box (0×0, etwa OneTrusts geschlossenes Einstellungsfenster) nicht mehr als offen; der versteckte Hintergrund bleibt dann ein Verstoß statt `REVIEW` (#252).

## [0.30.11] - 2026-11-17

### Fixed

- **Medien:** Der `REVIEW` von `media/audio-autoplay-measured` behauptet nicht mehr „mit Ton“, wenn sich Tonspur oder Dauer nicht messen ließen; er sagt, was offen blieb.

## [0.30.10] - 2026-11-17

### Fixed

- **Medien:** `media/audio-autoplay-measured` meldet `REVIEW` statt Verstoß, wenn die Seite eigene Knöpfe zum Anhalten oder Stummschalten anbietet (ACT 80f0bf, Passed Example 3); ob sie wirken, zeigt die Messung nicht.

## [0.30.9] - 2026-11-17

### Added

- **Zeit:** `timing/meta-refresh-enhanced` meldet jede verzögerte Refresh-Anweisung als AAA-Verstoß (2.2.4, 3.2.5), auch über 20 Stunden, wo `timing/meta-refresh` die Ausnahme von 2.2.1 gelten lässt (ACT bisz58).
- **Medien:** `media/audio-autoplay-measured` entscheidet selbststartenden Ton aus der Messung des Hosts (`Rendering::media_playback`): Spielt ein Medium nach dem Laden länger als drei Sekunden mit Ton und ohne eigene Bedienelemente, ist das ein Verstoß gegen 1.4.2. Für gemessene Medien entfällt der `REVIEW` von `media/audio-autoplay` (ACT 80f0bf).

## [0.30.8] - 2026-11-16

### Fixed

- **Namen:** `label-in-name/mismatch` zählt Text in einer Ligatur-Symbolschrift (Material Icons, Material Symbols) nicht als sichtbare Beschriftung, wenn der Host berechnete Stile liefert: `<button aria-label="Find">search</button>` zeigt eine Lupe, kein Wort (ACT 2ee8b8).

## [0.30.7] - 2026-11-16

### Added

- **Ausrichtung:** `orientation/locked` vergleicht die Drehung eines Elements unter `@media (orientation: …)` in beiden Ausrichtungen und meldet eine Vierteldrehung Unterschied als Verstoß (1.3.4, ACT b33eff).

### Changed

- **Ausrichtung:** `orientation/root-rotated` meldet eine gedrehte Wurzel zur Prüfung statt als Verstoß: Ein Schnappschuss sieht nur eine Ausrichtung, und eine Drehung in beiden sperrt keine.
- **Ausrichtung:** `orientation/content-hidden` meldet nur noch ausgeblendeten Inhalt; Drehen prüft `orientation/locked`.

## [0.30.6] - 2026-11-16

### Fixed

- **ARIA:** Ein `role="listitem"` außerhalb einer Liste meldet `aria/required-parent-missing` mit Schwere mittel wie ein `<li>` außerhalb einer Liste (`lists/item-outside-list`); seit 0.30.2 war er kritisch.

## [0.30.5] - 2026-11-16

### Fixed

- **Text:** `text/line-height-tight` und `text/justified` zählen nur gezeichnete Absätze; einer unter `display: none` (am Absatz oder einem Vorfahren) wurde mitgezählt.

## [0.30.4] - 2026-11-16

### Fixed

- **Tastatur:** `keyboard/scrollable-region-not-focusable` zählt Bilder mit Alternativtext als Inhalt; ein scrollender Streifen aus Logos ohne Text wurde übersehen (ACT 0ssw9k).

## [0.30.3] - 2026-11-16

### Added

- **ARIA:** `aria/presentation-conflict` meldet ein als schmückend ausgezeichnetes Element (`role="none"`/`"presentation"`, `<img alt="">`), das ein globales ARIA-Attribut oder seine Fokussierbarkeit doch im Accessibility-Tree hält.
- **ARIA:** `aria/presentational-children-focusable` meldet Fokussierbares in einem Element mit präsentationalen Kindern (Button, Checkbox, Tab, Menüpunkt …).
- **Sprache:** `language/part-invalid` meldet ein `lang` unterhalb von `<html>`, das kein gültiges BCP-47-Kürzel ist und die Sprache von Text bestimmt.
- **Textabstände:** `text-spacing/letter-important`, `text-spacing/word-important` und `text-spacing/line-height-important` melden Abstände, die mit `!important` im `style`-Attribut unter den Werten aus 1.4.12 festgesetzt sind.

Alle Regeln gehen auf Testfälle der W3C-ACT-Regeln zurück: [Ergebnis je Regel](https://casoon.github.io/barrierlab/docs/testing/act/).

## [0.30.2] - 2026-11-14

### Fixed

- **ARIA:** `role="none"`/`"presentation"` greift nicht an fokussierbaren Elementen oder solchen mit globalem ARIA-Attribut (WAI-ARIA 1.2, § 9.3); ein deaktiviertes Bedienelement ist nicht fokussierbar. Davon hängen Bild-, Überschriften-, Button-, Formular-, Objekt-, Frame- und Tabellenregeln ab.
- **ARIA:** `aria/required-children-missing` prüft, dass ein Container nur erlaubte Rollen besitzt; `aria/required-parent-missing` prüft `role="listitem"` außerhalb von `<li>`; `aria/attribute-not-allowed` zählt leere Werte bei der Rollenunterstützung mit; `aria/attribute-value-invalid` verlangt in `aria-errormessage`/`aria-activedescendant` genau eine ID und bei Pflicht-`aria-controls` ein vorhandenes Ziel.
- **Namen:** `alt` nur aus Leerraum, `role="img"` ohne Namen und leere Überschriften (auch über `aria-labelledby` auf leere Ziele) werden gemeldet; `input type="image"` nimmt `title` als Namen; ein Verweis auf ein Ziel außerhalb der Sicht ergibt `REVIEW` statt eines Urteils; `svg/name-missing` prüft auch Grafikrollen innerhalb eines `svg`; `label-in-name/mismatch` behandelt ein einzelnes sichtbares Zeichen als Symbol.
- **Dokument:** `document/lang-invalid` erkennt unbekannte Sprachkürzel (`em`) und dreibuchstabige Kürzel für Sprachen mit zweibuchstabigem (`eng`); `zoom/viewport-locked` liest `maximum-scale` nach CSS Device Adaptation; `timing/meta-refresh` wertet nur das erste gültige `meta refresh` nach HTML aus.
- **Medien:** `media/audio-autoplay` prüft auch `<video>` und meldet nichts bei nutzbaren `controls`.
- **Tabellen:** `tables/header-without-data` entscheidet je Kopfzelle nach dem HTML-Tabellenmodell (auch `headers`, `grid`/`columnheader`); `tables/headers-attr-invalid` übergeht Tabellen mit `role="presentation"`.
- **Kontrast:** Verläufe, `opacity` und `text-shadow` werden aus Farbpaaren entschieden statt aus Stichproben; Text in Hintergrundfarbe, Beschriftungen deaktivierter Bedienelemente und reine Symbolzeichen ergeben keinen `FAIL` mehr (Symbolzeichen: `REVIEW`).
- **Fokus:** `focus/outline-removed` ergibt `REVIEW` statt `FAIL`, wenn ein Element einen `onfocus`-Handler hat.
- **Überschriften:** `headings/none` ergibt `REVIEW`, wenn ein Skript den Block umgehbar machen könnte.

Alle Änderungen gehen auf Testfälle der W3C-ACT-Regeln zurück: [Ergebnis je Regel](https://casoon.github.io/barrierlab/docs/testing/act/); casoon/barrierlab#225.

## [0.30.1] - 2026-11-11

### Fixed

- **Kontrast:** `contrast/text-insufficient` (und die AAA-Prüfung) melden reine Dekoration nicht mehr: Text unter `aria-hidden="true"`, der nur aus Satzzeichen und Symbolen besteht (`·`, `|`, `→`), ist nach WCAG 1.4.3 und 1.4.6 ausgenommen. Buchstaben und Ziffern unter `aria-hidden` und Zeichen ohne `aria-hidden` bleiben gemessen; casoon/barrierlab#221.

## [0.30.0] - 2026-11-11

### Changed

- **Gleichschritt:** mit `a11y-report` 0.30.0; keine eigene Änderung.

## [0.29.0] - 2026-11-09

### Changed

- **Breaking, nicht gemessen:** Neun bestehende Regeln melden eine fehlende Messung des Hosts als `NotRun::CapabilityMissing` mit Grund in `rule_runs` statt als `UNTESTED`-Befund am Wurzelknoten. Hosts lesen `rule_runs` und müssen nicht mehr nach Ausgang und Wurzelknoten filtern. Welche Regeln, und was als Befund bleibt, steht in `docs/packages/a11y-rules.md`; casoon/barrierlab#145.

### Removed

- **Breaking, Fokus:** Die Kennung `focus/indicator-unmeasured` entfällt; ein Host ohne Fokus-Messung erhält `focus/indicator-missing` mit `NotRun::CapabilityMissing`. Der Regelkatalog zählt eine Kennung weniger; casoon/barrierlab#145.

## [0.28.3] - 2026-11-08

### Added

- **Rahmen:** `frames/cross-origin` (kein Erfolgskriterium, Abdeckungsnotiz): `UNTESTED` je dargestellten Rahmen, dessen Dokument `Rendering::frame_reachable` als nicht lesbar meldet, mit `src` im Text. Liefert der Host für keinen Rahmen eine Messung, steht die Kennung als `NotRun::CapabilityMissing` mit Grund im Bericht; casoon/barrierlab#132.
- **Textabstand:** `text-spacing/clipped` (1.4.12, `REVIEW`): ein Element schneidet seinen Text mit überschriebenem Textabstand neu ab (`after && !before` aus `Rendering::text_spacing_clip`). Überlappung und anderweitig verschwindender Inhalt bleiben unsichtbar, deshalb nie `FAIL`. Ohne Paar (etwa blockiertes Einspritzen) `NotRun::CapabilityMissing`; casoon/barrierlab#136.
- **Fokus:** `focus/obscured-enhanced` (2.4.12, AAA, `REVIEW`): nach einem Fokuslauf deckt ein fixiertes oder klebendes Element mindestens einen Abtastpunkt (`Rendering::focus_cover`); ohne Messung `NotRun::CapabilityMissing`. `focus/obscured` (2.4.11) meldet mit der Messung, wenn alle Punkte überdeckt sind, und lässt dann das statische Bit `obscured` für das Element außen vor; casoon/barrierlab#135.
- **Authentifizierung:** `auth/paste-blocked` (3.3.8, `FAIL`): ein Handler bricht das Einfügen in ein Passwort- oder Codefeld ab und fügt den Text nicht selbst ein (`Rendering::paste_probe`). Das Ereignis ist synthetisch, Grenzen in `docs/packages/a11y-rules.md`. Ohne Probe an einem Kandidatenfeld steht die Kennung als `NotRun::CapabilityMissing` im Bericht; casoon/barrierlab#133.
- **Ausrichtung:** `orientation/root-rotated` (1.3.4, `FAIL`): `html` oder `body` ist um eine Vierteldrehung gedreht (berechnete `transform`-Matrix oder `rotate`-Winkel, Einzelheiten und Grenzen in `docs/packages/a11y-rules.md`). Ohne Messung an `html` und `body` steht die Kennung als `NotRun::CapabilityMissing` im Bericht; casoon/barrierlab#134.
- **Nicht gemessen:** Eine Regel kann eine fehlende Messung des Hosts als Ausführungsvermerk melden (`NotRun::CapabilityMissing` mit Grund in `rule_runs`) statt als `UNTESTED`-Befund am Wurzelknoten; der Host muss nicht nach Wurzelbefunden filtern. Zunächst nur von den neuen Kennungen benutzt, die bestehenden Regeln melden unverändert; casoon/barrierlab#145.

- **Regelkatalog:** `catalogue()` liefert alle Regeldeklarationen in fester Reihenfolge (Tier 1, 2, 3, Stylesheets), `meta_for(id)` die Deklaration zu einer Befund-Kennung. Mit dem neuen Feature `serde` sind `Meta` und `Scope` serialisierbar (`tier` als Name, z. B. `structure`); ein Test prüft, dass jede Kennung genau einmal vorkommt und die Regelreferenz dieselbe Menge listet; casoon/barrierlab#129.
- **Checkliste:** zwei weitere `manual/*`-Punkte: `text-spacing` (1.4.12, erscheint bei Text auf der Seite) und `content-on-hover-focus` (1.4.13, erscheint bei `role="tooltip"`, `popover`, `aria-haspopup` oder `onmouseover`). Beide `UNTESTED`: ob bei geändertem Textabstand Text verloren geht oder Hover-Inhalt sich schließen und überfahren lässt, entscheidet kein Markup und keine Kaskade; casoon/barrierlab#114.

## [0.28.2] - 2026-11-07

### Changed

- **Tastatur:** `keyboard/hidden-focusable` meldet Fokussierbares unter `aria-hidden` *außerhalb* eines offenen Modals (`<dialog open>` oder `aria-modal="true"`) als Review statt Fail, weil die Fokusführung im Dialog nur eine laufende Seite entscheiden kann; der Befund verweist auf das Modal (Evidenz `open_modal`). Fokussierbares `aria-hidden` innerhalb des Modals und ohne offenes Modal bleibt Fail; casoon/barrierlab#90, auditmysite#920.

## [0.28.1] - 2026-11-06

### Changed

- **Gleichschritt:** mit `a11y-report` 0.28.1; keine eigene Änderung.

## [0.28.0] - 2026-11-06

### Added

- **Checkliste:** zehn weitere `manual/*`-Punkte für WCAG-2.2-Kriterien, die bisher nirgends deklariert waren: `dragging-movements` (2.5.7), `consistent-help` (3.2.6), `keyboard-trap` (2.1.2), `character-shortcuts` (2.1.4), `error-prevention` (3.3.4), `pointer-cancellation` (2.5.2), `consistent-navigation` (3.2.3), `consistent-identification` (3.2.4), `sensory-characteristics` (1.3.3), `multiple-ways` (2.4.5); casoon/barrierlab#114.

### Changed

- **Breaking, Semver:** `Meta` ist `#[non_exhaustive]`: ein Struct-Literal außerhalb des Crates kompiliert nicht mehr, neue Felder sind künftig keine Breaking Changes. Hosts lesen `Meta` nur (über die Regel-Registries); im Workspace baut sie außerhalb von `a11y-rules` niemand; casoon/barrierlab#110.
- **Interne Bezeichner:** Module, Typen, Funktionen, Variablen und Testnamen sind ins Englische übersetzt (Konvention aus `docs/conventions.md`); keine Änderung der öffentlichen API, der Regel-Kennungen und der Texte; casoon/barrierlab#109.
- **Breaking, Feature `de`:** `Meta::help_de` gibt es unabhängig vom Feature; ohne `de` ist es
  leer. Die Gestalt von `Meta` hängt damit nicht mehr von Features ab.
- **Selektoren:** Der Selektor-Abgleich der Stylesheet-Regeln kommt aus `style-cascade` und liest jetzt CSS-Escapes im Bezeichner (`.sm\:hidden`); Selektoren damit sind nicht mehr „unbekannt".

### Fixed

- **Kontrast:** Die deutschen Meldungen der Kontrastregeln schreiben Verhältnisse mit Dezimalkomma (`1,25:1`, gefordert `4,5:1`) statt mit Punkt. Die Belege (`contrast_ratio`, `required_ratio`) bleiben unverändert mit Punkt (casoon/barrierlab#96).
- **Ausführungsvermerke:** `RuleRun::wcag` ist jetzt gefüllt, für gelaufene wie für nicht gelaufene Regeln; casoon/barrierlab#101.
- **Deklarationen:** Die Zuordnung von `METAS` und Regelfunktionen in `structure`, `semantics` und `rendering` prüft die Länge zur Übersetzungszeit; casoon/barrierlab#102.

## [0.27.0] - 2026-11-03

### Added

- **Empfehlungen:** `BEST_PRACTICE_RULES`, `BestPracticeRule` und `best_practice_rule(id)` führen die Kennungen, die Empfehlungen sind, mit normativer Begründung (`reason`, `reason_in(locale)`) (casoon/barrierlab#81).

### Changed

- **Empfehlungen:** Die Befunde `headings/h1-missing`, `headings/skip-level`, `landmarks/*` (`main-missing`, `main-duplicate`, `not-top-level`, `banner-duplicate`, `contentinfo-duplicate`, `content-outside`), `lists/empty`, `lists/role-redundant`, `aria/role-redundant`, `patterns/tooltip-unreferenced` und `zoom/viewport-*` sind `REVIEW` mit `Basis::BestPractice` statt `FAIL` mit Schlagwort; Hosts müssen sie nicht mehr herabstufen. Die Darstellungskonvention (`viz/*`, `display/*`) bleibt unverändert.

## [0.26.1] - 2026-10-27

### Added

- **Regelkorpus:** `tests/korpus.rs` prüft jede Kennung aus `Meta::ids` direkt mit Treffer, ähnlichem konformem Gegenbeispiel und nicht anwendbarem Dokument, dazu Grenzwerte und Varianten; ein Gate scheitert, sobald einer Kennung eine der drei Fallarten fehlt (casoon/auditmysite#783).
- **Mutationskatalog:** `tests/mutations/*.toml` nennt je Kennung gezielte Mutationen, die ein Korpusfall töten muss; `xtask/mutate.py` führt sie nacheinander aus, ein Gate prüft Abdeckung und Eindeutigkeit.

### Changed

- **Geltungsbereich:** `media/audio-autoplay` sieht das ganze Markup (versteckter Ton spielt trotzdem), `tables/headers-attr-invalid` nur noch den Accessibility-Tree (ACT a25f45), die Checkliste `manual/*` das Dargestellte auch unter `aria-hidden`.
- **Landmarks:** Eine Seite ohne jeden Inhalt meldet keine `landmarks/*-missing` mehr; `landmarks/content-outside` übergeht, was der Baum auslässt (inert hinter einem modalen Dialog).
- **Sprunglink:** `keyboard/skip-link-missing` meldet nur, wenn es etwas zu überspringen gibt (ein Link, Navigation oder Kopfbereich).
- **Links:** `color/link-indistinct` ist `REVIEW` statt `FAIL`, wenn die Linkfarbe 3:1 zum Text erreicht (G183); die Linkregeln (`links/*-name`, `purpose-link-only`, `color/link-indistinct`) prüfen auch Elemente mit der Rolle `link`.
- **Kontextwechsel:** `context/on-input` ist `REVIEW` statt `FAIL`, wenn das Feld eine Beschreibung hat (G13), und prüft auch Kontrollkästchen (F37).

### Fixed

- **Kontrast:** Ohne Toleranz gegen die Schwelle (4,499:1 erreicht 4,5:1 nicht, Understanding 1.4.3); inaktive Bedienelemente sind ausgenommen.
- **Dokument:** Ein leeres `lang` ist `document/lang-missing`, nicht `lang-invalid`; Untertags über 8 Zeichen sind ungültig; nur der HTML-`<title>` zählt, nicht der eines SVG.
- **Überschriften:** `role="heading"` mit `aria-level` zählt für `headings/h1-missing`, `empty` und `skip-level`; ein `hN` mit fremder Rolle nicht; ein leeres `aria-label` benennt keine Überschrift.
- **Rollen:** `aria/role-invalid` meldet nicht, wenn ein späteres Token eine gültige Rolle ist (ACT 674b10).
- **Namen:** `names/required-missing` umfasst `tree`, `grid` und `treegrid`; `label-in-name/mismatch` meldet auch einen Namen, der nur ein Teil des sichtbaren Textes ist.
- **Formulare:** `forms/placeholder-as-label` gilt auch neben einem `aria-label`; `forms/autocomplete-invalid` nicht an Schaltflächen und deaktivierten Feldern; ein `<button>` mit ungültigem `type` ist ein Absende-Button.
- **Listen:** `lists/empty` nicht zusätzlich zu `lists/invalid-structure`; ein `<dt>` ohne folgendes `<dd>` ist `lists/term-without-definition`; `<menu>` ist eine Liste.
- **Tabellen:** `title` benennt eine Tabelle (`tables/name-missing`).
- **Sprache:** Zitate sind für `language/part-unmarked` nicht mehr ausgenommen.
- **Stylesheets:** `text/justified` und `text/line-height-tight` lesen das `style`-Attribut; `focus/outline-removed` zählt ein `:focus-visible`, das den Rahmen entfernt, als Entfernen und `:focus:not(:focus-visible)` nicht.
- **Zeit:** `timing/meta-refresh` meldet auch genau 20 Stunden (ausgenommen ist erst „länger als 20 Stunden").
- **Bilder:** `images/server-side-map` nur an einem `img[ismap]` in einem Link.
- **Darstellungskonvention:** `viz/*` übergeht Figuren unter `hidden`.
- **Zielgröße:** `targets/size` und `targets/size-enhanced` messen einen Inline-Link samt der ersetzten Elemente darin (Bild im Link) und behandeln `iframe`, `object` und `embed` nicht als Ziel.
- **Scrollbereiche:** `keyboard/scrollable-region-not-focusable` meldet auf einer leeren Seite kein „ungemessen" mehr, wenn der Host `html` oder `body` misst.
- **Landmarks:** `landmarks/content-outside` übergeht einen ausgelassenen Knoten nur, wenn unter ihm nichts Erreichbares liegt oder er eine Landmark ist; Inhalt in einem generischen `div`, das Chrome auslässt, bleibt gemeldet.
- **Links:** `color/link-indistinct` meldet einen Link ohne berechneten Stil nicht mehr als ungemessen, wenn der Host Stile liefert (am `<body>`), und übergeht einen Link mit `display: none`: Er wird nicht dargestellt, etwa als Ersatzinhalt eines geladenen `<object>`.
- **Objekte:** Der Ersatzinhalt eines `<object>` zählt als Textalternative, auch wenn der Browser ihn nach dem Laden nicht darstellt (H53).
- **Listen:** `lists/item-outside-list` steht jetzt in `Meta::ids` der Listenregel. Bisher fehlte für die Kennung der `RuleRun`, und sie fehlte in der [Regelreferenz](https://casoon.github.io/barrierlab/docs/a11y/reference/regeln/).

## [0.26.0] - 2026-10-26

### Changed

- **Bedingt:** `keyboard/click-handler-not-focusable` ist `REVIEW`, wenn ein per Tab erreichbares Element darin steckt; `svg/name-missing` ist `FAIL` nur mit Rolle `img` oder `graphics-*`, sonst `REVIEW`.
- **Formulare:** Ein Feld, das nur einen Platzhalter hat, meldet nicht mehr `forms/label-missing`, sondern `forms/placeholder-as-label` (`REVIEW`): Der Platzhalter stiftet den Namen.
- **Landmarks:** `landmarks/main-missing`, `main-duplicate`, `not-top-level`, `banner-duplicate`, `contentinfo-duplicate` und `content-outside` sind Best Practice ohne 1.3.1 bzw. 2.4.1.
- **Normative Zuordnung:** Alle Regeln geprüft (auditmysite#779): Ein `FAIL`
  mit WCAG-Kriterium steht nur noch dort, wo das Markup den Verstoß belegt.
  Entscheidung und Begründung je Regel:
  [Normative Zuordnung](https://casoon.github.io/barrierlab/docs/packages/a11y-rules/#normative-zuordnung).
- **Rahmen:** `frames/name-missing` trägt nur noch 4.1.2, nicht mehr 2.4.1.
- **Rollen und Listen:** `aria/role-redundant`, `lists/role-redundant`, `patterns/tooltip-unreferenced` und `lists/empty` sind Best Practice ohne Kriterium.
- **Überschriften:** `headings/h1-missing` und `headings/skip-level` tragen das Schlagwort `best-practice` statt 1.3.1. Eine korrekt ausgezeichnete h2 ohne h1 ist kein Verstoß.
- **Überschriften:** `headings/none` (2.4.1) meldet nur noch, wenn neben Überschriften auch main-Landmark und Sprunglink fehlen — `FAIL`, wenn Navigation oder Kopfbereich als Landmark ausgezeichnet sind, sonst `REVIEW`. Eine einfache Seite mit `<main>` erzeugt keinen Befund mehr.
- **Vermutungen:** `REVIEW` statt `FAIL` für `tables/header-missing`, `keyboard/positive-tabindex`, `ids/duplicate`, `links/used-as-button`, `images/server-side-map` (jetzt 2.1.1 statt 1.1.1), `dialog/focusable-missing` und `forms/error-unidentified`, `group-missing`, `group-name-missing`, `no-submit`, `placeholder-as-label`.
- **Viewport:** `zoom/viewport-missing` ist Best Practice ohne 1.4.4 und 1.4.10.

## [0.25.0] - 2026-10-25

### Changed

- **Gleichschritt:** mit `a11y-report` 0.25.0; keine eigene Änderung.

## [0.24.1] - 2026-10-24

### Fixed

- **Viewport:** `zoom/viewport-scale-limited` (Begrenzung zwischen 200 % und
  500 %) trägt nicht mehr 1.4.4, sondern das Schlagwort `best-practice`: 1.4.4
  verlangt 200 % und ist in diesem Fall erfüllt. Hosts zählten den Befund
  bisher als WCAG-Verstoß (auditmysite, inros-lackner.de mit
  `maximum-scale=2`). Der Verstoß unter 200 % (`zoom/viewport-locked`) trägt
  1.4.4 weiter.

## [0.24.0] - 2026-10-24

### Added

- **Links:** Linkzweck aus auditmysite (`link_purpose`, `link_purpose_link_only`;
  casoon/barrierlab#13, #18), alle Befunde Tier 2 und `REVIEW`:
  `links/url-name` (2.4.4, niedrig, nur ohne Kontext),
  `links/single-character-name` (2.4.4, mittel, Ziffern ausgenommen),
  `links/new-window-unannounced` (3.2.5 AAA, niedrig) und
  `links/purpose-link-only` (2.4.9 AAA, niedrig). Details:
  [Linkzweck](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0240-linkzweck).
- **Links:** `links/new-window-unannounced` prüft `target="_blank"`; die
  Hinweisliste kennt auch deutsche Ankündigungen („öffnet in neuem Fenster").

### Changed

- **Links:** `links/generic-name` nutzt auditmysites Liste: rund 150 Phrasen
  in 15 Sprachen. Bewusste Kehrtwende (Entscheidung des Nutzers vom
  23.10.2026): Navigationsbeschriftungen wie „Start", „Weiter", „Download"
  oder „Info", bisher bewusst ausgenommen, zählen jetzt. Erwartbar mehr
  Hinweise in Navigationen; die Testvorlage meldet jetzt „Start".
- **Links:** `links/generic-name` wertet den Zusammenhang aus: Mit
  `aria-describedby`, Text daneben, Text im selben `p`/`li`/`td`/`th`/`dd` oder
  einer Überschrift davor im selben Baustein (bis vier Ebenen hoch) ist der
  Befund Low statt Medium. Nachgestellte Pfeile und Satzzeichen („Mehr ›")
  werden vor dem Vergleich entfernt.
- **WASM:** 154,4 KB gzip (Budget 170 KB).

## [0.23.0] - 2026-10-23

### Added

- **Checkliste:** sieben neue `manual/*`-Punkte für die Prüfhinweise, die
  auditmysite bisher selbst erzeugte (#39, casoon/auditmysite#722), wie die
  übrigen `UNTESTED` einmal je Seite und nur mit Anlass:
  `manual/pointer-gestures` (2.5.1), `manual/motion-actuation` (2.5.4, eigene
  Regel mit `Scope::Markup`), `manual/no-timing` (2.2.3),
  `manual/interruptions` (2.2.4), `manual/re-authenticating` (2.2.5),
  `manual/unusual-words` (3.1.3), `manual/help` (3.3.5). Anlässe:
  [Prüfhinweise](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#checkliste).
- **Kontrast:** `contrast/control-insufficient` (`FAIL`, mittel) und
  `contrast/control-undetermined` (`UNTESTED`), WCAG 1.4.11: Die Grenze eines
  selbst gezeichneten Kontrollkästchens, Optionsfelds, Schalters oder
  Schiebereglers (`appearance: none`) braucht 3:1 gegenüber dem Hintergrund
  des Elternelements. Grenze ist der obere Rahmen, sonst die eigene Fläche;
  native Elemente werden nicht gemessen. Fehlt der Hintergrund: `UNTESTED`.
  [Herkunft](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#kontrast-von-bedienelementen).

### Changed

- **Baumbereiche:** Alle ID-Verweise lösen je Baumbereich auf (#23):
  `ids/duplicate`, `aria/reference-missing`, `aria/owns-conflict`,
  `popover/target-missing`, `label[for]`, `headers`, `form`,
  `aria-describedby` in den Formularregeln, Tooltips, Visualisierungen.
  Befunde ändern sich für Dokumente mit Shadow DOM, wenn der Host die Bereiche
  liefert: gleiche IDs in getrennten Roots sind kein Duplikat mehr; ein Verweis
  aus dem Light DOM in eine Shadow Root ist `aria/reference-missing`; ein
  `<label for>` über die Grenze lässt `forms/label-missing` stehen. Ohne
  Shadow DOM unverändert.

## [0.22.0] - 2026-10-05

### Added

- **Zielgrößen:** `targets/size-enhanced` (`REVIEW`, niedrig; WCAG 2.5.5 AAA):
  44 × 44 CSS-px, Ausnahmen „inline" und „Equivalent", keine
  Abstandsausnahme. Gemeldet wird nur, was `targets/size` nicht schon meldet.
  Belege der Heuristik-Änderungen dieser Version (auditmysite#698):
  [Zielgrößen und Heuristiken](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0220-zielgrößen-und-heuristiken-698).

### Changed

- **Bewegung:** `motion/infinite-animation` meldet `<marquee>` — ohne eigene
  Pause, auch ohne gemessenes Layout (Korpus `no_focus_targets`). Lade-Kreisel
  mit kurzem Durchlauf bleiben gemeldet: 2.2.2 gilt für Bewegung, die
  insgesamt länger als fünf Sekunden läuft (bewusste Abweichung von
  auditmysite).
- **Fokus:** `focus/obscured` übergeht optisch verborgene Elemente (spiegel.de:
  1 × 1 px großer Sprunglink).
- **Reihenfolge:** `order/visual-mismatch` zählt auch umgeordneten Text ohne
  Bedienelemente — 1.3.2 betrifft die Lesereihenfolge (Korpus
  `text_and_layout`). Nicht mehr gemeldet: Behälter, deren Bedienelemente alle
  zum selben Ziel führen (spiegel.de: 20 Teaserkarten mit Bild- und
  Titellink, `flex-row-reverse`).
- **Tastatur:** `keyboard/pointer-only` übergeht das Kartenmuster:
  `cursor: pointer` auf einem Kasten mit Link oder Knopf darin
  (bundesregierung.de: 27 Teaserkarten).
- **Zielgrößen:** `targets/size` (2.5.8), Ausnahme „Equivalent": Ein sichtbarer
  Link zum selben Dokument von mindestens 24 px genügt; Verweise innerhalb der
  Seite (`#setup`, `#`) haben kein Gegenstück, ein Gegenstück unter
  `aria-hidden`, `inert`, optisch verborgen oder außerhalb des Bilds zählt
  nicht (Korpus `target_size_equivalent`).
- **Zielgrößen:** `targets/size`: Nachbarn unter `inert` oder mit
  `pointer-events: none` engen nicht ein (`target_size_hidden_neighbours`,
  #705); solche Ziele, optisch verborgene und aus dem Bild geschobene
  (Sprunglinks bei −99999 px, bundesregierung.de) werden auch selbst nicht
  gemessen.
- **Zielgrößen:** `targets/size`: Ein Ziel, das beim Messen noch wächst
  (`Layout::animating`), bleibt `UNTESTED` statt zu klein
  (`target_size_animation`, #706).
- **Zielgrößen:** `targets/size`: Zeigerziele sind alle Bedienelemente, nicht
  nur die per Tab erreichbaren. Bei „roving tabindex" haben die übrigen
  Elemente einer Gruppe `tabindex="-1"` und werden trotzdem angeklickt
  (bundesregierung.de, Karussellpunkte 10 × 10 px, `#slick-slide-control00`).

## [0.21.0] - 2026-10-05

### Added

- **Kontrast:** `contrast/text-enhanced` (`FAIL`, mittel; WCAG 1.4.6 AAA):
  7:1, bei großem Text 4,5:1. Gemeldet wird nur, was 1.4.3 besteht; was schon
  dort verfehlt, steht nicht doppelt. Belege (casoon/barrierlab#47):
  [Kontrast](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0210-kontrast-47).
- **Kontrast:** Über Bildern und Verläufen: Fehlt die Hintergrundfarbe,
  liefert der Host aber eine Abtastung (`Rendering::sampled_backdrop`),
  urteilt die Regel wie auditmysite vor der Umstellung — Median verfehlt:
  `FAIL`; Median und 40. Perzentil bestehen: bestanden; dazwischen `REVIEW`
  unter `contrast/text-undetermined` (bzw. `contrast/text-enhanced` für AAA).
- **Kontrast:** Befunde tragen das gemessene und das geforderte Verhältnis als
  `Evidence::computed` (`contrast_ratio`, `required_ratio`, bei Abtastung
  zusätzlich `contrast_ratio_p40`) — für Berichte, die die Zahlen zeigen.

### Changed

- **Heuristiken:** Ist das `Layout`-Feld, das eine Heuristik braucht, an keinem
  Element gemessen, meldet sie einmal `UNTESTED` für die Seite. Vorher lief
  sie still ohne Befund und zählte als gelaufen. Betrifft
  `order/visual-mismatch`, `motion/infinite-animation`, `reflow/min-width`,
  `focus/obscured` und den `cursor`-Teil von `keyboard/pointer-only`.
- **Kontrast:** Optisch verborgener Text (`Rendering::visually_hidden`) wird
  nicht gemessen — er hat keinen sichtbaren Kontrast.
- **Kontrast:** Text, dessen Mitte ein fixiertes oder klebendes Element
  überdeckt (`Layout::obscured`, etwa ein Cookie-Banner), ist
  `contrast/text-undetermined` statt eines Urteils über Farben, die man so
  nicht sieht (auditmysite #716).
- **Kontrast:** Text unter `aria-hidden` wird weiter gemessen; WCAG 1.4.3 gilt
  für sichtbaren Text, unabhängig vom Accessibility-Tree (bewusste Abweichung
  von auditmysite, #395).

## [0.20.0] - 2026-10-05

### Added

- **Darstellung:** Der zweite Teil von casoon/barrierlab#21: drei Regeln aus
  auditmysite, die gemessene Darstellungswerte brauchen. Alle drei sind
  Tier 3 und urteilen mit `FAIL`; liefert der Host ein Feld nicht, steht je
  Regel und Seite ein `UNTESTED` im Bericht, kein stiller Nicht-Befund.
  Belege und Abweichungen:
  [Darstellungswerte](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0200-darstellungswerte-21-zweiter-teil).
- **Farbe:** `color/link-indistinct` (`FAIL`, mittel; 1.4.1): ein Link im
  Fließtext, der sich nur über die Farbe abhebt; braucht
  `text_decoration_line`, `font_style`, `font_family`, `border_bottom_style`.
- **Listen:** `lists/role-redundant` (`FAIL`, niedrig; 4.1.2): `role="list"`
  an `<ul>`/`<ol>`, das sie nicht braucht; braucht
  `ComputedStyle::list_style_type`.
- **Tastatur:** `keyboard/scrollable-region-not-focusable` (`FAIL`, hoch;
  2.1.1): ein scrollbarer Bereich ohne Tastaturzugang; braucht
  `Rendering::scroll_overflow_px`, Puffer 13 px wie axe.

## [0.19.1] - 2026-10-03

### Fixed

- **Bewegung:** `motion/reduced-motion-ignored` fand keine Animation, die der
  Browser geliefert hat: Chrome schreibt die Kurzschreibweise in `cssText` voll
  aus (`2s linear 0s infinite normal none running spin`), und das `none` des
  Füllmodus galt als Name. Jetzt nach CSS Animations: Ein Schlüsselwort geht
  zuerst an die Eigenschaft, die es noch nicht hat, erst der Rest ist der Name.
  Gefunden bei der Umstellung von auditmysite (casoon/auditmysite#743, Korpus
  `media_and_motion`).
- **Formulare:** Quiz radio buttons and checkboxes no longer trigger format-instruction hints (casoon/astro-post-audit#75).
- **Formulare:** Search inputs, search regions and comboboxes no longer request personal autocomplete tokens (casoon/astro-post-audit#76).
- **Sprache:** Language detection excludes descendants with their own non-empty `lang` (casoon/astro-post-audit#77).

## [0.19.0] - 2026-10-03

### Added

- **API:** `run_stylesheets` / `run_stylesheets_in` ergänzen einen Bericht um
  diese Regeln. Jedes `run_*` vermerkt sie vorher als
  `NotRun::CapabilityMissing` („Host liefert keine Stylesheets").
- **API:** `stylesheet_metas`, `stylesheet_rules`, `StylesheetRule`; neue
  Schicht `Tier::Stylesheets` in `a11y-dom`.
- **Stylesheets:** Die Regeln über Stylesheets aus auditmysite
  (casoon/barrierlab#21, erster Teil). Dort las JavaScript
  `document.styleSheets`; hier kommen die Sheets als Text herein, geparst vom
  neuen Paket `stylesheet-parse`: `focus/outline-removed` (`FAIL`, hoch;
  2.4.7), `motion/reduced-motion-ignored` (`REVIEW`, mittel; 2.3.3 AAA),
  `orientation/content-hidden` (`REVIEW`, mittel, hoch für
  `html`/`body`/`main`; 1.3.4), `text/justified` und `text/line-height-tight`
  (`REVIEW`, niedrig; 1.4.8 AAA). Belege und Abweichungen:
  [Stylesheets](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0190-stylesheets-21-erster-teil).
- **Stylesheets:** Ein Selektor-Abgleich gegen das Dokument (Teilmenge von
  Selectors Level 4, dreiwertig: Treffer, kein Treffer, unbekannt), damit nur
  zählt, was auf der Seite vorkommt — wie `querySelectorAll` in auditmysite
  (#712).

### Fixed

- **Bilder und Medien:** `images/area-alt-missing` und `media/audio-autoplay`
  (0.18.0) meldeten mit berechneten Stilen nichts: Das UA-Stylesheet gibt
  `<area>` und `<audio>` ohne `controls` `display: none`, die Sicht ließ sie
  deshalb weg. Für diese beiden zählt jetzt nur das `hidden`-Attribut. Gefunden
  bei der Umstellung von auditmysite (casoon/auditmysite#743, Korpus
  `misc_content_checks`, `media_and_visual`).

## [0.18.0] - 2026-10-03

### Added

- **Bilder und Medien:** B6 (casoon/barrierlab#19), Tier 1:
  `images/area-alt-missing`, `images/input-alt-missing`, `objects/alt-missing`
  (je `FAIL`, hoch; 1.1.1), `images/server-side-map` (`FAIL`, mittel; 1.1.1),
  `media/audio-autoplay` (`REVIEW`, mittel; 1.4.2). Tier 2, weil es die
  Namensberechnung braucht: `frames/name-missing` (`FAIL`, hoch; 2.4.1,
  4.1.2).
  [B6](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0180-bilder-und-medien-b6).
- **Darstellungskonvention:** Die statischen Regeln der
  [Darstellungsmodi](https://casoon.github.io/barrierlab/docs/a11y/concepts/darstellungsmodi/)
  (#22, Entwurf v0; `figure[data-viz]`, `html[data-display]`), Tier 1, Modul
  `viz`, nur auf Seiten mit der Konvention und mit dem Schlagwort
  `best-practice`: `viz/text-missing` (`FAIL`, hoch; 1.1.1),
  `display/text-hidden` (`FAIL`, hoch; `REVIEW`, niedrig bei Verweis per
  `aria-describedby`/`aria-details`; 1.1.1), `viz/caption-missing` (`FAIL`,
  niedrig; 1.1.1), `viz/static-missing` (`FAIL`, mittel; 2.2.2),
  `viz/table-missing` (`REVIEW`, niedrig; 1.3.1), `display/toggle-missing`
  (`FAIL`, mittel; 2.2.2), `display/init-missing` (`REVIEW`, niedrig; 2.2.2).
  [#22](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0180-darstellungskonvention-22).
- **Links und Zeiger:** B5 (casoon/barrierlab#18), Tier 1:
  `keyboard/click-handler-not-focusable` (`FAIL`, hoch; 2.1.1),
  `links/used-as-button` (`FAIL`, niedrig; 4.1.2),
  `navigation/location-missing` (`REVIEW`, niedrig; 2.4.8 AAA).
- **Regelmigration:** Die letzten drei Pakete der Regelmigration aus
  auditmysite (B5–B7, casoon/barrierlab#18–#20) und die statischen Regeln der
  Darstellungskonvention (casoon/barrierlab#22): 28 neue Kennungen. Belege,
  nicht übernommene Prüfungen und Abweichungen stehen je Paket in
  [Übernahme aus auditmysite](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0180-links-und-zeiger-b5).
- **Tabellen, Dokument, Sprache, Rollen:** B7 (casoon/barrierlab#20), Tier 1:
  `tables/header-without-data` (`FAIL`, hoch), `tables/data-undetermined`
  (`UNTESTED`, hoch), `tables/headers-attr-invalid` (`FAIL`, hoch; alle 1.3.1),
  `document/lang-mismatch` (`FAIL`, mittel; 3.1.1), `language/part-unmarked`
  (`REVIEW`, mittel) und `language/part-undetermined` (`UNTESTED`, mittel; beide
  3.1.2), `language/abbreviation-unexpanded` (`REVIEW`, niedrig; 3.1.4 AAA),
  `timing/meta-refresh` (`FAIL`, hoch; 2.2.1),
  `headings/section-without-heading` (`REVIEW`, niedrig; 2.4.10 AAA),
  `aria/role-redundant` (`FAIL`, niedrig; 4.1.2), `names/title-only`
  (`REVIEW`, mittel; 4.1.2), `patterns/tooltip-unreferenced` (`FAIL`, niedrig;
  1.4.13).
  [B7](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0180-tabellen-dokument-sprache-rollen-b7).

### Changed

- **Checkliste:** `manual/media-alternatives` erscheint auch, wenn die Seite
  ein Video von YouTube, Vimeo, Dailymotion oder Wistia per `<iframe>`
  einbettet.
- **Tastatur:** `keyboard/pointer-only` (Tier 3) meldet ein Inline-`onclick`
  nicht mehr, das `keyboard/click-handler-not-focusable` schon meldet. Auf
  einem Host mit Darstellung entstand sonst für dasselbe Element ein zweiter
  Befund.

## [0.17.0] - 2026-10-01

### Added

- **Dialoge:** `dialog/focusable-missing` (`FAIL`, mittel; 2.4.3).
- **Landmarks:** Die Landmark-, Tastatur- und Strukturregeln aus auditmysite
  (casoon/barrierlab#17, B4), Tier 2 außer `headings/none`. Die Landmark-Rolle
  bestimmt die Regel selbst aus dem Markup, nicht aus der Rolle des Hosts.
  Neu: `landmarks/not-unique` (`REVIEW`, mittel), `landmarks/not-top-level`,
  `landmarks/banner-duplicate`, `landmarks/contentinfo-duplicate`,
  `landmarks/content-outside` (je `FAIL`, mittel). Belege und Abweichungen:
  [B4](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0170-landmarks-tastatur-struktur-b4).
- **Muster:** `patterns/accordion-controls-missing` (`REVIEW`, niedrig).
- **Tastatur:** `keyboard/focusable-no-role` (`REVIEW`, niedrig) und
  `keyboard/interactive-not-focusable` (`REVIEW`, hoch).
- **Überschriften:** `headings/none` (Tier 1; `FAIL`, mittel; `REVIEW`,
  niedrig hinter offenem Dialog).

## [0.16.0] - 2026-10-01

### Added

- **Anmeldung:** `auth/captcha` (`REVIEW`, mittel).
- **Formulare:** Die Formularregeln aus auditmysite (casoon/barrierlab#16,
  B3): `forms/autocomplete-invalid` (`FAIL`, niedrig),
  `forms/purpose-missing` (`REVIEW`, mittel), `forms/error-unidentified`,
  `forms/group-missing`, `forms/group-name-missing` (je `FAIL`, mittel),
  `forms/required-unmarked` (`REVIEW`, mittel), `forms/instructions-missing`
  (`REVIEW`, niedrig), `forms/title-only-label` (`REVIEW`, mittel),
  `forms/no-submit` (`FAIL`, mittel; `REVIEW`, niedrig ohne `action` und
  Textfeld), `forms/redundant-entry` (`REVIEW`, mittel). Tier, Belege und
  Abweichungen:
  [B3](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0160-formulare-b3).
- **Kontext:** Kontextwechsel bei Fokus und Eingabe: `context/on-input`
  (`FAIL`, mittel; `REVIEW`, niedrig), `context/on-focus` (`REVIEW`, hoch),
  `context/autofocus` (`REVIEW`, mittel).

### Changed

- **Namen:** `names/required-missing` meldet Formularfeld-Rollen (`textbox`,
  `searchbox`, `combobox`, `listbox`, `spinbutton`, `slider`, `checkbox`,
  `radio`, `radiogroup`, `switch`) ohne Namen als Critical — dieselbe Schwere
  wie das native Feld ohne Label (`forms/label-missing`). Bisher High; die
  übrigen Rollen bleiben High. Beleg: auditmysite-Kalibrierung
  `combobox_missing_expanded`, `widget_patterns` (dort meldete die abgelöste
  Regel `label` Critical).

## [0.15.0] - 2026-10-01

### Added

- **Dialoge:** `dialog/name-missing` (hoch), `dialog/modal-unmarked` (mittel).
- **Namen:** Die Namensregeln aus auditmysite (casoon/barrierlab#15, B2), alle
  Tier 2: `names/required-missing` (hoch), `names/symbol-only` (mittel),
  `label-in-name/mismatch` (mittel). Unbenannte Buttons, Links und SVGs melden
  weiter ihre eigenen Regeln, nicht noch einmal `names/required-missing`.
  Abweichungen:
  [B2](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0150-namen-b2).
- **Status:** `status/live-overridden` (hoch für `alert`, mittel für `status`,
  `log`).
- **Summary:** `summary/name-missing` (hoch).

### Changed

- **Namen:** Ein leerer `role="tab"` braucht einen Namen (WCAG 4.1.2, auch ohne
  „Name Required" in ARIA 1.2) — nachgezogen nach dem Vergleichslauf mit
  auditmysite.
- **Namen:** `label-in-name/mismatch` nimmt Symbol-Labels aus (`¹⁾`,
  Understanding 2.5.3) und meldet gleiche Wörter in anderer Reihenfolge als
  `REVIEW` (dm.de).
- **Namen:** `buttons/name-missing` meldet keine `<summary>` mehr. `accname`
  gibt ihr die Rolle `button`, Chrome `DisclosureTriangle`;
  `summary/name-missing` meldet sie jetzt auf jedem Host genau einmal.

## [0.14.2] - 2026-10-01

### Fixed

- **Listen:** Ein verwaistes `listitem` meldet nur noch
  `lists/item-outside-list`, nicht zusätzlich `aria/required-parent-missing`
  (auditmysite-Kalibrierung `invalid_aria.html`). Dafür erkennt
  `lists/item-outside-list` auch ein `<li>` unter einer Liste, die per `role`
  etwas anderes geworden ist (`ul[role=tablist] > li`, auditmysite#715); ein
  `<li>` mit eigener Rolle (`none` im Menü-Muster, `tab`) gilt dort nicht als
  Listeneintrag.

## [0.14.1] - 2026-10-01

### Fixed

- **Listen:** `lists/invalid-structure`: Ein `<li>` mit einer anderen
  expliziten Rolle als `listitem` (etwa `role="group"` bei Slidern) zählt nicht
  als Listeneintrag. Bis 0.14.0 fing auditmysites eigene `aria-roles`-Regel
  diesen Fall ab; mit B1 ist sie entfallen. Beleg: berlin.de,
  `ul.swiper-wrapper > li[role=group]` (wie axe `list`).

## [0.14.0] - 2026-10-01

### Added

- **ARIA:** Die ARIA-Regeln aus auditmysite (casoon/barrierlab#14, B1); die
  Rollen- und Attributtabellen sind aus WAI-ARIA 1.2 erzeugt, als Bitmasken je
  Rolle. Tier 1: `aria/attribute-unknown`, `aria/attribute-value-invalid`,
  `aria/owns-conflict`, `aria/tab-selected-missing`, `aria/tabpanel-missing`,
  `aria/combobox-popup-missing`. Tier 2: `aria/attribute-not-allowed`,
  `aria/attribute-prohibited`, `aria/required-parent-missing`,
  `aria/required-children-missing`. Abweichungen:
  [B1](https://casoon.github.io/barrierlab/docs/packages/a11y-rules-auditmysite/#0140-aria-b1).
- **Inert:** `inert/dialog-inert` (Tier 1).
- **Popover:** `popover/target-missing`, `popover/target-invalid` (Tier 1).

### Changed

- **ARIA:** Rollen aus WAI-ARIA Graphics (`graphics-document`, `-object`,
  `-symbol`) und DPUB-ARIA 1.1 (`doc-*`) gelten für `aria/role-invalid` als
  gültig; die Attributregeln urteilen über sie nicht (auditmysite-Korpus
  `svg_graphics_role_no_name`).
- **ARIA:** `aria/reference-missing` prüft auch `aria-details`, `aria-flowto`
  und `aria-errormessage` — Letzteres nur, solange `aria-invalid` gesetzt und
  nicht `false` ist (ARIA 1.2: die Fehlermeldung ist erst dann maßgeblich).

## [0.13.5] - 2026-09-30

### Fixed

- **Landmarks:** `landmarks/main-missing` hinter einem offenen Dialog: Auch ein
  `role="dialog"`/`"alertdialog"` ohne `aria-modal` zählt — der
  Consent-Dialog von administracion.gob.es blendet `<main>` ohne es aus
  (auditmysite#709).

## [0.13.4] - 2026-09-30

### Fixed

- **Landmarks:** `landmarks/main-missing`: Ist ein modaler Dialog offen
  (`role="dialog"`/`"alertdialog"` mit `aria-modal="true"`, oder
  `<dialog open>`) und keine main-Landmark erreichbar, ist das `REVIEW` (Low)
  statt `FAIL` — die Seite blendet ihren Inhalt korrekt aus, solange der Dialog
  offen ist. Beleg: fünf von 21 EU-Portalen mit offenem Consent-Dialog
  (auditmysite#709).

## [0.13.3] - 2026-09-30

### Fixed

- **Tastatur:** `keyboard/skip-link-missing`: Ein Fragmentlink auf den Anfang
  des Hauptinhalts (die main-Landmark oder ein Element an ihrem Anfang) ist ein
  Sprunglink, wo immer er steht — auch hinter den Links eines Cookie-Banners
  (bund.de, #26). `href=""` beendet die Folge der Fragmentlinks nicht mehr. Ein
  Anker mitten im Inhalt zählt weiter nicht.

## [0.13.2] - 2026-09-30

### Fixed

- **ARIA:** `aria/reference-missing`: Ein `aria-controls` an einem Element mit
  `aria-expanded="false"` darf auf ein Ziel zeigen, das erst beim Öffnen
  entsteht (wie axe-core). Beleg: die Menüs der Web-Komponenten auf bund.de und
  sachsen-anhalt.de (Vergleichslauf auditmysite#690).
- **Sichtbarkeit:** Der Inhalt eines geschlossenen `<details>` — alles außer
  der ersten `<summary>` — gilt als nicht dargestellt (HTML, „The details
  element"). Chrome blendet ihn über `content-visibility` aus, berechnetes
  `display` und `visibility` halten ihn für sichtbar. Beleg: geographia.eu, 22
  Karten-Links in `details.more` als `links/name-missing` gemeldet
  (Vergleichslauf auditmysite#690).

## [0.13.1] - 2026-09-30

### Fixed

- **ARIA:** `aria/required-attribute-missing` folgt ARIA 1.2: `slider` braucht
  nur noch `aria-valuenow` (min/max haben Vorgaben), `option` kein
  `aria-selected`. Native Felder mit expliziter Rolle
  (`<input type="range" role="slider">`, `<input type="checkbox" role="switch">`,
  `<meter>`, `<progress>`) übermitteln ihren Zustand selbst und werden nicht
  gemeldet (auditmysite#656). Neu geprüft: `meter` und der fokussierbare
  `separator` ohne `aria-valuenow`.
- **ARIA:** `aria/reference-missing` prüft auch `aria-activedescendant` und
  meldet leere `aria-controls`, `aria-owns` und `aria-activedescendant`.
- **Bilder:** `images/alt-missing`: Ein `<img>` mit nicht leerem `aria-label`,
  `aria-labelledby` oder `title` hat eine Textalternative (ARIA6, ARIA10, H67).
- **Landmarks:** `landmarks/banner-missing`, `contentinfo-missing`: Ein
  `<header>`/`<footer>` unter einem Vorfahren mit Rolle `article`,
  `complementary`, `main`, `navigation` oder `region` ist keine
  Seiten-Landmark (HTML-AAM, auditmysite#639) — bisher zählte nur der Tag des
  Vorfahren.
- **SVG:** `svg/name-missing`: Ein SVG in einem benannten Link oder Button
  braucht keinen eigenen Namen; `role="none presentation"` gilt als dekorativ.
- **Tastatur:** `keyboard/hidden-focusable`: `disabled` nimmt nur
  Formularfelder aus der Tab-Folge; ein `<a href disabled>` bleibt erreichbar
  und wird gemeldet.
- **Tastatur:** `keyboard/skip-link-missing` erkennt den Sprunglink am Ziel und
  an der Stellung wie axe `isSkipLink`: Fragmentlinks vor dem ersten Link, der
  die Seite verlässt. „Aller au contenu" wurde bisher nicht erkannt
  (auditmysite#642). Die Wortliste bleibt als zweiter Weg.
- **Viewport:** `zoom/viewport-locked`: `content` wird nach CSS Viewport
  zerlegt — Semikolon und Leerraum trennen wie das Komma.
  `width=device-width; maximum-scale=1` blieb bisher unerkannt. Wie alle
  Korrekturen dieser Version aus dem Abgleich mit auditmysite vor dem Umzug
  seiner Regeln (casoon/barrierlab#13, auditmysite#690): Wo die geteilte
  Fassung einen Fall übersah oder zu Unrecht meldete, ist sie nachgezogen.

## [0.13.0] - 2026-09-30

### Breaking

- **API:** `Meta` hat ein Pflichtfeld mehr (`scope`); die Regeln der
  `*_rules()`-Listen laufen im Runner über die interne Sicht. Hosts, die nur
  `run_*` und `*_metas()` benutzen, sind nicht betroffen.

### Added

- **Checkliste:** `manual/*`, Tier 1. Kriterien, die keine Maschine
  entscheiden kann, erscheinen je Seite einmal als `UNTESTED`, sobald die Seite
  etwas enthält, für das sie gelten: `media-alternatives` (1.2.1–1.2.5, bei
  Audio/Video), `image-alternatives` (1.1.1, bei Bildern — auch `alt=""`),
  `visual-structure` (1.3.1, bei Text), `use-of-color` (1.4.1, bei Links und
  Feldern), `timing` (2.2.1, bei Feldern oder `meta refresh`),
  `error-handling` (3.3.1, 3.3.3, bei Feldern), `authentication` (3.3.8, bei
  Passwortfeldern oder Captcha-Spuren). Verortet am Wurzelknoten
  (liveaudit#7).
- **Heuristiken:** Tier 3, alle `REVIEW`, über `Rendering::layout` und
  `bounds` (liveaudit#6): `order/visual-mismatch` (1.3.2, 2.4.3),
  `motion/infinite-animation` (2.2.2; je Gruppe, entfällt bei einem
  Bedienelement zum Anhalten), `reflow/min-width` (1.4.10),
  `keyboard/pointer-only` (2.1.1, 4.1.2; `cursor: pointer` oder `onclick` ohne
  Rolle und tabindex — per JavaScript angehängte Handler sieht keine Seite von
  innen), `focus/obscured` (2.4.11), `targets/size` (2.5.8, mit der
  Abstandsausnahme nach Normtext; Checkbox und Radio im Label zählen mit dem
  Label), `focus/indicator-missing` und `focus/indicator-unmeasured` (2.4.7;
  ohne Messung `UNTESTED`).
- **Heuristiken:** Belegt an barrierlab.eu: auf 237 intakten Seiten 28
  Zielgrößen-Kandidaten, sonst keine Meldung; die absichtlich eingebauten
  Barrieren Reihenfolge, Bewegung, Reflow, Verdeckung und Fokus werden
  gemeldet.

### Changed

- **Formulare:** `forms/label-missing` sieht ein nicht dargestelltes `<label>`
  nicht mehr als Label an, wenn der Host Stile liefert (liveaudit#3).
- **Geltungsbereich:** `Meta` trägt ein neues Feld `scope`
  (`Scope::AccessibilityTree`, `Rendered`, `Markup`), und jede Regel läuft über
  eine Sicht auf das Dokument, in der versteckte Teilbäume fehlen: unter
  `aria-hidden="true"` (nur `AccessibilityTree`) und nicht dargestellt —
  `display: none`/`visibility: hidden`, wo der Host Stile liefert, sonst das
  `hidden`-Attribut. Bisher liefen die Regeln auch über versteckte Elemente;
  die Namensberechnung überspringt versteckten Inhalt zu Recht, der Button im
  versteckten Banner bekam also einen leeren Namen und einen `FAIL`.
- **Geltungsbereich:** Gemessen mit LiveAudit auf barrierlab.eu (237 Seiten,
  29.09.2026): 992 FAILs durch versteckte Elemente (`buttons/`, `links/`,
  `svg/name-missing`, `lists/empty`), danach keiner (liveaudit#1). Hosts mit
  eigenem `is_ignored` ändert das nichts an den Tier-2-Regeln, wohl aber an den
  strukturellen.
- **Geltungsbereich:** Verweise (`aria/reference-missing`, `ids/duplicate`)
  und die dokumentweiten Regeln sehen weiterhin das ganze Markup:
  `aria-labelledby` darf auf Verstecktes zeigen.
- **Tastatur:** `keyboard/hidden-focusable` prüft jedes fokussierbare Element
  unter einem Vorfahren mit `aria-hidden="true"`, nicht nur das Element mit dem
  Attribut (axe: `aria-hidden-focus`). Ausgenommen: `inert`, `tabindex` < 0,
  `<a>` ohne `href`, `<input type="hidden">` (liveaudit#4). Der Befundtext
  nennt den Vorfahren.

## [0.12.2] - 2026-09-29

### Fixed

- **Listen:** `lists/invalid-structure` und `lists/empty` sehen durch `<slot>`
  hindurch: Was unter einem `<slot>` hängt, zählt als Kind der Liste.
  Web-Komponenten bauen ihre Liste im Shadow Root (`<ul><slot></slot></ul>`)
  und bekommen die Einträge aus dem Light DOM (Beleg: sachsen-anhalt.de,
  `muse-link-list`). Voraussetzung ist ein Host, der den flachen Baum liefert —
  siehe `a11y-dom`.
- **Listen:** `<ul>`/`<ol>` mit einer anderen gültigen Rolle als `list` wird
  nicht mehr als Liste geprüft — bisher galt das nur für
  `presentation`/`none`. Eine leere `<ul role="listbox">` (APG-Autocomplete,
  Beleg: gov.uk) ist keine leere Liste.

## [0.12.1] - 2026-09-28

### Added

- **Texte:** Feature `de` (Vorgabe: an) für die deutschen Befundtexte und
  Hinweise. Mit `default-features = false` kommen die deutschen Vorlagen gar
  nicht erst in den Binärcode; `Locale::De` und `Meta::help_de` gibt es dann
  nicht — wer Deutsch verlangt, bekommt einen Compile-Fehler statt stillem
  Englisch. Rein additiv: Mit den Vorgaben ändert sich nichts.

## [0.12.0] - 2026-09-28

### Breaking

- **API:** Regelfunktionen nehmen die Sprache mit
  (`fn(&D, Locale, &mut Vec<Finding>)`), und `Meta` hat ein weiteres Feld. Wer
  nur die `run*`-Einstiege benutzt, merkt davon nichts.

### Added

- **Texte:** Befundtexte auf Deutsch. `Locale` (`En`, `De`; Vorgabe `En`) und
  die Einstiege `run_in`, `run_with_semantics_in`, `run_full_in` und
  `run_with_rendering_in`. Übersetzt ist, was ein Werkzeug einem Menschen
  zeigt: `message`, der Grund eines nicht gelaufenen Vermerks und der Hinweis
  der Deklaration (`Meta::help_de`, `Meta::help_in`). Kennungen, Outcomes,
  Schweregrade und WCAG-Bezüge hängen nicht von der Sprache ab. Die bisherigen
  Einstiege liefern unverändert Englisch.

### Changed

- **IDs:** `ids/duplicate` folgt WCAG 2.2. 4.1.1 (Parsing) ist gestrichen;
  gemeldet wird nur noch eine doppelte ID, auf die ein IDREF zeigt (`for`,
  `form`, `list`, `headers` und die ARIA-Verweise) — dann ist die Beziehung
  nicht eindeutig auflösbar. WCAG-Bezug jetzt 4.1.2, wie axe-core
  `duplicate-id-aria`. Eine Dopplung, auf die niemand zeigt, erzeugt keinen
  Befund mehr. Die Regel lag bisher als Filter in auditmysite; hier gilt sie
  für alle Hosts gleich.

## [0.11.3] - 2026-09-28

### Changed

- **Gleichschritt:** mit `accname` 0.11.3; keine eigene Änderung.

## [0.11.2] - 2026-09-28

### Changed

- **Gleichschritt:** mit `accname` 0.11.2; keine eigene Änderung.

## [0.11.1] - 2026-09-28

### Changed

- **Build:** Edition 2024 statt 2021, Edition und MSRV werden jetzt vom
  Workspace geerbt. Rein intern; die öffentliche Fläche ist unverändert.

## [0.11.0] - 2026-09-23

### Changed

- **Texte:** Befundtexte und Regel-Hinweise auf Englisch. Entstanden im
  Repository `casoon/a11y-core` und hier nachgezogen; ab jetzt ist dieses
  Monorepo die einzige Quelle.

## [0.10.2] - 2026-09-23

### Changed

- **Repository:** Das Crate liegt jetzt im Monorepo `casoon/barrierlab`;
  `repository` und `homepage` zeigen dorthin. Keine Änderung an Code oder
  öffentlicher Fläche.
