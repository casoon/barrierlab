# Changelog

Alle nennenswerten Änderungen an `style-cascade` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.7.0] - 2027-01-02

### Changed

- **Kaskade:** `revert-layer` wird aufgelöst (CSS Cascade 5 §7.3.5), statt immer unbestimmt zu sein: Die Kaskade gilt ohne die Ebene der gewinnenden Angabe, auch für `!important`, das `style`-Attribut, Kurzschreibweisen und `var()`. Hängt das Ergebnis an einem unsicheren Selektor, einer unsicheren Bedingung oder Ebene oder einem offenen `@import`, bleibt es unbestimmt (casoon/barrierlab#438).

### Fixed

- **Fokusindikator:** `focus_indicator` erkennt als fehlende Fokusänderung, wenn `:focus` einen bestehenden Rahmen lediglich geometrie- und farbgleich in Rahmen plus `outline` ohne Versatz aufteilt (`border_outline_identical`).

## [0.6.0] - 2026-12-31

### Breaking

- **Abhängigkeiten:** baut auf `stylesheet-parse` 0.3 und `a11y-dom` 0.33, deren Typen in der öffentlichen API stehen.

### Changed

- **Performance:** Kurzschluss-Auswertung beim Selektorabgleich (`zusammen`, `hat`, `komplex_liste`), `O(1)`-Abgleich für `:first-child` und `:only-child`, Ausschluss garantiert nicht treffender `:host`-Regeln beim Laden des `RuleSet` sowie Cache-Suche ohne Schlüssel-Allokation in `Cascade::specified` (kompakte Liste bis 16 Einträge pro Knoten, darüber `HashMap` mit `O(1)`-Zugriff auch bei vielen Custom Properties).

### Fixed

- **Importe:** `@import "grün.css"` bricht nicht mehr mit einem Panic ab, wenn das vierte Byte mitten in einem Zeichen liegt.
- **Selektoren:** Ketten wie `.x div div div div p` kosten in tiefen Dokumenten nicht mehr alle Wege durch den Baum, sondern jedes Element einmal je Glied. Dasselbe gilt für `~` und für Ketten in `:has()`.
- **Selektoren:** Tief geschachtelte `:is()`, `:not()` und `:where()` lassen den Stapel nicht mehr überlaufen; ab der 33. Ebene ist das Argument unbestimmt. `of S` in `:nth-child()` wird zwei Ebenen tief gelesen.
- **Selektoren:** `:nth-child(An+B)` rechnet überlaufsicher in `i128` (kein Panic bei `i64::MIN`), prüft Token-Grenzen in `An+B` (`o d d`, `2 n` abgelehnt), erkennt `of`-Selektoren ohne folgendes Leerzeichen (`of.foo`, `of[x]`), trennt `(` und `[` in Pseudoklassen-Argumenten (`:is(])`), entschlüsselt CSS-Escapes in `[attr="…"]`, prüft Attribut-Flags strikt (`i`/`s` ASCII, andere abgelehnt), schluckt nach Hex-Escapes höchstens einen CSS-Leerraum statt Unicode-NBSP (`U+00A0`, CSS Syntax 3 §4.3.7) und behandelt elternlose Elemente (einschließlich `<html>`) bei Kind-Index-Pseudoklassen (`:first-child`, `:last-child`, `:only-child`, `:nth-child`, `:nth-last-child`, `:first-of-type`, `:last-of-type`, `:only-of-type`) nach Selectors 4 §13.3 als 1 von 1.
- **Variablen & Farben:** Ein Wert, der durch `var()` länger als 1 MiB würde, ist unbestimmt (wenige Zeilen CSS konnten ihn exponentiell wachsen lassen). Direkte Zykluserkennung über den aktiven Variablenstapel, Prüfung auf gültige `--`-Namen, Schutz vor `var(` in String-Literalen, `turn`/`rad`/`grad`/`none` in `hsl()`, gültige `[0%, 100%]`-Prozente in `color-mix()`, Ablehnung von `none` in der alten Komma-Schreibweise (CSS Color 4 §4.4), Kappen endlicher übergroßer Zahlen in `rgb()` (z. B. `rgb(1e39 0 0)` statt `None`) bei Ablehnung literaler `inf`/`nan`-Schlüsselwörter und überlaufender Winkel (`1e38turn`), sowie Tiefenbegrenzung für `color-mix()`, `light-dark()` und `calc()` in `parse_color`.
- **Schriftgröße:** Tief geschachtelte `min()`, `max()` und `clamp()` und ebensolche Bedingungen in `@media` lassen den Stapel nicht mehr überlaufen.
- **Rahmen & Fokus:** `border`, `border-left`, `border-right` und `border-{width,style,color}` zerlegen alle vier Seiten und zählen in `focus_indicator` als Hinweis; `border-top-width` lehnt `%` ab und nutzt für `rem` die tatsächliche Wurzel-Schriftgröße.

## [0.5.2] - 2026-12-29

### Changed

- **Kaskade:** Die Selektoren einer Stilregel teilen sich ihre Deklarationen, statt je eine Kopie zu halten.

## [0.5.1] - 2026-12-26

### Fixed

- **Verläufe:** `gradient_stops` nimmt die dunkelste Stelle zwischen zwei deckenden Stufen auf, wenn sie dunkler ist als beide. Schwarzer Text auf `linear-gradient(red, cyan)` galt als bestanden (5,2:1 an den Stufen und in der Mitte), obwohl er dazwischen nur 4:1 erreicht; er ist jetzt ein Prüfhinweis. Umgekehrt gilt heller Text dort nicht mehr sicher als verfehlt. Nur für Verläufe, die in sRGB interpolieren (casoon/barrierlab#349).

## [0.5.0] - 2026-12-25

### Breaking

- **Abhängigkeiten:** baut auf `stylesheet-parse` 0.2, `media-query-parse` 0.3 und `a11y-dom` 0.32, deren Typen in der öffentlichen API stehen.

### Added

- **Selektoren:** `:has()` wird abgeglichen (relative Selektoren mit Nachfahre, `>`, `+`, `~`; Spezifität des spezifischsten Arguments). In Ketten (`:has(> a b)`) hängt das linke Ende mit seinem Kombinator am Bezugselement. `:has()` in `:has()` ist unbestimmt (casoon/barrierlab#368).
- **Herkunft bei Importen:** `expand_imports` schreibt die URL des `@import` als `StyleRule::source` an die eingesetzten Regeln, deren Positionen in der importierten Datei zählen.

### Fixed

- **Zweites Dokument:** Eine Kaskade, die nacheinander oder abwechselnd nach mehreren Dokumenten gefragt wird, liefert nicht mehr die Werte des ersten. Voraussetzung ist `Node::document_identity`; ohne sie gehört eine Kaskade weiter zu einem Dokument (casoon/barrierlab#375).
- **Anfangswert:** `font-size: initial` ist `medium` (16 px) und `font-weight: initial` ist `normal` (400), nicht mehr der Elternwert; `specified` meldet dafür `Set` statt `Unset`.
- **Kurzschreibweisen:** In `border` und `outline` ist eine Rechenfunktion wie `calc()` die Breite, nicht die Farbe.
- **Fokus:** `focus_indicator` meldet `Unknown` statt `Removed`, wenn ein Fokuszustand in `:has()` steht oder in `:is()`/`:not()`/`:where()` ein anderes Element als das Subjekt meint, und ebenso, wenn statt des Elements ein Vorfahre mit `:focus-within` sein Aussehen ändert.
- **SVG-Kontrast:** `defs`, `clipPath`, `mask`, `pattern`, `symbol`, `marker`, Verläufe, Filter und `display: none` machen Text nicht mehr unbestimmt. `image`, `use`, `foreignObject`, Formen eines äußeren `svg` und HTML-Text in einem `foreignObject` ohne deckende Fläche werden nicht mehr gegen den HTML-Hintergrund gemessen; `effective_background` und `backdrop_luminances` sind dann ebenfalls unbestimmt.
- **SVG-Textfarbe:** `fill: initial` ist schwarz, `inherit`, `unset` und `revert` berücksichtigen Präsentationsattribute der Vorfahren, `fill-opacity` geht in das Alpha ein, und das Attribut `color` wird gelesen.
- **Vererbung:** Tiefe Dokumente machen geerbte Werte nicht mehr unbestimmt und lassen den Stapel nicht überlaufen; die Tiefengrenze gilt nur für `var()`-Verweise.
- **Kaskade:** Ein CSS-weites Schlüsselwort, das erst durch `var()` entsteht, wirkt als dieses. `revert` geht zum Browser-Stylesheet, sonst verhält es sich wie `unset`, statt den Anfangswert auch für geerbte Eigenschaften zu setzen; `revert-layer` ist unbestimmt.
- **Selektoren:** Klammern in Zeichenketten beenden das Argument einer Pseudoklasse nicht mehr. Eine Regel mit unlesbarem Selektor verliert nur noch durch Wichtigkeit oder Ebene sicher, nicht durch Spezifität. `:only-of-type` zählt (0,1,0), ein unlesbares `:where()` nichts.
- **Medienabfragen:** Absteigende Intervalle (`1400px >= width >= 1000px`) werden richtig herum ausgewertet; eine leere Liste (`@media {}`) gilt.
- **Medienabfragen:** `any-pointer` und `any-hover` sagen nur zu, was das Hauptgerät belegt, sonst sind sie unbestimmt; `prefers-contrast: less` und `custom` gelten bei festgelegtem Kontrastwunsch nicht.
- **`@supports`:** Eine eingeklammerte oder verschachtelte Verneinung (`(not (display: grid))`) gilt nicht.
- **Kurzschreibweisen:** `inherit`, `initial`, `unset`, `revert` und `revert-layer` gelten für jede Einzeleigenschaft; `outline: revert` zählte als entfernter Fokusrahmen.
- **Kurzschreibweise `font`:** Leerraum um `/` und eine Größe aus `calc()`, `min()`, `max()` oder `clamp()` werden gelesen.
- **Farben:** `hwb()` liest Zahlen wie Prozentwerte (0 bis 100); die Verlaufsstufe `tomato` gilt nicht mehr als Richtungsangabe.

## [0.4.5] - 2026-12-12

### Added

- **Kontrast:** `Cascade::visually_hidden` erkennt beschnittenen Screenreader-Text einschließlich seiner Nachkommen (#179 in astro-post-audit).

### Fixed

- **Kontrast:** Bei `background-clip: text` (auch `-webkit-`, auch als `text` in der Kurzschreibweise `background`) ist der Hintergrund die Füllung des Texts, nicht der Grund dahinter. `color_pairs` misst am Element des Texts bei durchsichtiger Füllung (`-webkit-text-fill-color: transparent`) je Stufe und Mitte des Verlaufs gegen den Grund der Vorfahren, bei deckender Füllung die Textfarbe; liegt der Text auf der Füllung eines Vorfahren, ist er nicht bestimmbar. Bisher galt der eigene Verlauf als Grund und Verlaufsüberschriften fielen mit 1,51:1 durch (casoon/barrierlab#342).
- **Kontrast:** `background-clip` wirkt je Bildebene (die Liste wiederholt sich auf die Zahl der Ebenen). Mehrere Ebenen auf den Text beschnitten: alle Stufen zählen als Füllung. Teils Text, teils Kasten, abweichende `-webkit-`-Schreibweise oder durchsichtige Stufen: nicht bestimmbar. Verlaufstext über einem Verlauf-Grund: jede Textstufe gegen jede Stufe und Mitte des Grunds, weil die Lage unbekannt ist (casoon/barrierlab#342).
- **Kontrast:** Text in einem Nachfahren eines Elements mit `background-clip: text` liegt auf dessen Füllung und wird wie der Text am Element selbst gemessen, wenn dazwischen keine eigene Fläche, kein `float`, `transform` oder `overflow` liegt; sonst bleibt er nicht bestimmbar (casoon/barrierlab#348).
- **Kaskade:** `-webkit-background-clip` ist derselbe Eigenschaftsname wie `background-clip`; die spätere Deklaration gilt (casoon/barrierlab#350).
- **Kaskade:** `-webkit-text-fill-color` erbt; die Kurzschreibweise `background` setzt `background-clip` mit.

## [0.4.4] - 2026-12-10

### Fixed

- **Selektoren:** Ein Selektor, der auf ein Pseudo-Element endet (`::placeholder`, `::before`, `::after`, `::-webkit-calendar-picker-indicator`, jedes `::-vendor-…`), gestaltet nur dieses Pseudo-Element und trifft das Ursprungselement in keinem Modus mehr (Selectors 4 §3.6); Zustands-Pseudoklassen wie `:hover` bleiben unverändert. Tailwind-v4-Preflight enthält `::-webkit-calendar-picker-indicator { line-height: 1 }`, wodurch jeder Absatz mit Zeilenhöhe 1 galt (casoon/astro-post-audit#164).
- **Selektoren:** `:host`, `:host()` und `:host-context()` treffen im Dokument kein Element, statt als unbekannt zu gelten. Tailwind v4 schreibt sein Theme als `:root, :host { … }`; bisher machte der unbekannte `:host`-Teil alle Theme-Variablen unbestimmt, und der Kontrast ganzer Seiten blieb ungeprüft.

## [0.4.3] - 2026-12-07

### Added

- **`Cascade::font_size_min_px`:** eine sichere Untergrenze der Schriftgröße, wo die genaue Größe vom Viewport abhängt: `MIN` von `clamp()` (CSS Values 4 §10.2), das größte auflösbare Argument von `max()`, `min()` nur, wenn jedes Argument begrenzt ist; Kinder mit `em`, `%` oder ohne eigene Größe erben sie anteilig. `font_size_px` bleibt bei solchen Werten `None` (casoon/barrierlab#302).
- **Kurzschreibweise `inset`:** wird in `top`, `right`, `bottom` und `left` zerlegt (ein bis vier Werte, CSS Logical Properties 1 §4.3), auch mit `var()` (casoon/barrierlab#303).

### Fixed

- **Hinterlegung neben der Kette:** Ein Geschwister des Elements oder eines Vorfahren bis zur ersten deckenden Fläche mit `position: absolute|fixed`, allen vier Versätzen höchstens 0 (`inset: 0`, auch Tailwind-v4-`calc(var(--spacing) * 0)`) und eigenem Hintergrund (Farbe, Bild, Verlauf) oder Bildinhalt, das nach CSS 2.1 Anhang E unter dem Text gemalt wird, macht `effective_background`, `backdrop_luminances` und `color_pairs` unbestimmt statt den Hintergrund des Vorfahren zu nennen (casoon/barrierlab#303).

## [0.4.2] - 2026-12-03

### Deprecated

- **`luminance` und `over`:** WCAG-Leuchtdichte und Überlagerung kommen aus `a11y_dom::Color::relative_luminance` und `Color::composite_over`; die beiden Funktionen leiten nur noch dorthin weiter. Ergebnisse unverändert (geprüft über alle Graustufen und 2,4 Mio. Farben, keine Schwelle 3,0/4,5/7,0 kippt), die Überlagerung rechnet jetzt in f64.

## [0.4.1] - 2026-11-26

### Added

- **`Cascade::generated_images`:** `content: url(…)` auf `::before` und `::after` und `background-image: url(…)` je Element; ein `content` mit Textersatz (`url(x) / "Name"`) zählt nicht, bei unaufgelöstem `@import` gibt es `None` (casoon/barrierlab#273).

## [0.4.0] - 2026-11-23

### Breaking

- **Abhängigkeit:** baut auf `a11y-dom` 0.31.0 (dessen Typen stehen in der öffentlichen Fläche).
- **`selector::Mode`:** neue Variante `Mode::Focused(NodeId)`; wer `Mode` erschöpfend abgleicht, muss sie ergänzen (casoon/barrierlab#228, A1).

### Added

- **Fokus je Element:** `Cascade::focus_indicator` rechnet die Kaskade ein zweites Mal mit `:focus`, `:focus-visible` und `:focus-within` für ein Element und sagt als `FocusIndicator`, ob dabei ein Hinweis sichtbar wird (`Shown`), der Autor den Rahmen ohne Ersatz entfernt hat (`Removed`, F78) oder es nicht bestimmbar ist (`Unknown`: unbekannter Selektor, `@import`, ein Fokuszustand vor einem Kombinator) (casoon/barrierlab#228, A1).
- **Kurzschreibweise:** `outline` wird in `outline-width`, `outline-style` und `outline-color` zerlegt.
- **Farbpaare:** `color_pairs` und `compose_color_pairs` füllen `ColorPairs::opacity` mit der aufsummierten Deckkraft (casoon/barrierlab#261).

## [0.3.3] - 2026-11-17

### Added

- **Kurzschreibweisen:** `animation` wird in `animation-name`, `-duration`, `-iteration-count` und `-play-state` zerlegt, `flex-flow` in `flex-direction` und `flex-wrap` (casoon/barrierlab#228).

## [0.3.2] - 2026-11-16

### Added

- **Farbpaare:** `compose_color_pairs`, `PaintLayer`, `gradient_stops` und `shadow_colors` verrechnen Hintergrund, Verlauf, `opacity` und `text-shadow` zu den Farbpaaren für `Rendering::color_pairs`, auch aus berechneten Werten eines Browsers. `Cascade::color_pairs` rechnet seitdem über dieselbe Funktion, mit unverändertem Ergebnis.

## [0.3.1] - 2026-11-14

### Added

- **Kaskade:** `Cascade::color_pairs` liefert die Farbpaare eines Textes aus Verlaufsstufen, `opacity` (gemischt nach CSS Color 4) und `text-shadow`.

### Fixed

- **Kaskade:** `text-shadow` wird vererbt.

## [0.3.0] - 2026-11-11

### Breaking

- **Abhängigkeit:** baut auf `a11y-dom` 0.30.0 (aus demselben Grund wie 0.2.0: die Typen und Traits von `a11y-dom` stehen in der öffentlichen Fläche). Keine eigene API-Änderung.

## [0.2.0] - 2026-11-09

### Breaking

- **Abhängigkeit:** baut auf `a11y-dom` 0.29.0. Die Typen und Traits von `a11y-dom` stehen in der öffentlichen Fläche (`Document`, `Node`, `ComputedStyle`), 0.1.2 war an `a11y-dom` 0.28 gebunden und lässt sich mit `a11y-rules` 0.29.0 nicht kombinieren, weil dann zwei Kopien von `a11y-dom` im Graphen liegen. Keine eigene API-Änderung.

## [0.1.2] - 2026-11-08

### Added

- **Geteilter Regelsatz:** `RuleSet` (gelesene, indizierte Regeln; unveränderlich, `Send + Sync`) und `Cascade::with_rules(Arc<RuleSet>)`: Seiten mit denselben Stylesheets bauen den Satz einmal und legen je Seite nur die Zwischenspeicher an. `Cascade::new` bleibt, wie es war (casoon/barrierlab#145).
- **Import-Auflösung:** `expand_imports`, `Resolution`, `ExpandedImports`, `imports_in` und `wrap_media` (aus `a11y-static` hierher verschoben). `Resolution::Inert` lässt der Host einen Import fallen, von dem er weiß, dass er nur `@font-face` enthält, statt dass er alles unbestimmt macht (casoon/barrierlab#145).
- **Farbschema:** `Cascade::is_dark` und die Auswertung von `color-scheme` (CSS Color Adjustment 1 §2) samt `<meta name=color-scheme>`; `parse_color` liest die Systemfarben `Canvas`, `CanvasText`, `LinkText`, `VisitedText`, `ActiveText`, `ButtonFace`, `ButtonText`, `Field`, `FieldText` (casoon/barrierlab#145).

### Changed

- **UA-Farben (Verhalten):** `Cascade::specified` liefert für die UA-Farbe von Links, Formularfeldern und Schaltflächen die Systemfarbe (`linktext`, `fieldtext`, `buttontext`, `field`, `buttonface`) statt eines Hex-Werts; `Cascade::color` und `computed_style` lösen sie auf.

### Fixed

- **Farbschema:** `color-scheme: dark` kippt jetzt die UA-Standardfarben (Text, Links, Formularfelder, Leinwand); vorher blieb ein Link `#0000ee` auf dunklem Grund, was im Dunkeltest einen Kontrast-Fehlalarm ergab. `light-dark()` folgt dem verwendeten Farbschema des Elements statt der Vorliebe der Umgebung: ohne `color-scheme` gilt der helle Zweig auch bei dunkler Vorliebe (casoon/barrierlab#145).

## [0.1.1] - 2026-11-07

### Added

- **`@import`:** `Import::parse` und `Import::wrap` legen die Regeln eines gelieferten Imports in die Ebene (`layer`, `layer(x)`, anonym), unter `supports()` und die Medienliste (CSS Cascade 5 §6.4.1); ohne gelieferte Datei bleibt es bei `Unknown`. Siehe `docs/packages/style-cascade.md`.

### Fixed

- **Ebenen:** Ebenennamen werden vor dem Vergleich unescaped (CSS Syntax 3 §4.3.7): `@layer \61` und `@layer a` sind dieselbe Ebene, ein maskierter Punkt (`a\.b`) trennt keine Unterebene.

## [0.1.0] - 2026-11-06

### Added

- **Kaskade:** `Cascade::unresolved_imports` nennt die unaufgelösten `@import`-Regeln; der Host ersetzt sie durch die Regeln des importierten Blatts, um Antworten zu bekommen.
- **Kaskade:** `Cascade` ordnet Angaben nach Wichtigkeit, Ebene, `style`-Attribut, Spezifität und Reihenfolge; Vererbung, `var()`, `@media` und die Kurzschreibweisen `background`, `font`, `border*`, `text-decoration` und `list-style`. Unbestimmbares bleibt `Unknown`.
- **Berechnete Stile:** `Cascade::computed_style` liefert das `ComputedStyle` des Darstellungs-Tiers; `effective_background` und `backdrop_luminances` bestimmen den Hintergrund hinter dem Text, auch über Verläufe.
- **Selektoren:** `selector::Selector` mit `Specificity` und zwei Abgleichsmodi (`Resting` für die Kaskade, `Possible` für „kann diese Regel greifen?"); liest CSS-Escapes im Bezeichner (`.bg-error\/20`).
- **Darstellungsattribute:** `bgcolor`, `background`, `<font color>`, `<font size>`, `<body text>` und `<body link>` zählen wie eine Angabe mit Spezifität 0.
- **Farben:** `parse_color` liest Hex, `rgb()`, `hsl()`, `hwb()`, `oklab()`, `oklch()`, `lab()`, `lch()`, `color(srgb …)`, `light-dark()` und `color-mix()` in srgb und oklab.

### Changed

- **Selektoren:** Im Ruhezustand sind `:disabled`, `:enabled`, `:checked`, `:required`, `:optional`, `:read-only` und `:read-write` (HTML §4.16.3, `contenteditable` inklusive) aus den Attributen entschieden (inkl. `fieldset`-Vererbung und `legend`-Ausnahme) statt `Unknown`; `:nth-child()`, `:nth-last-child()` (mit `of S`), `:nth-of-type()`, `:nth-last-of-type()`, `:first-of-type`, `:last-of-type` und `:only-of-type` werden ausgewertet.
- **Medien:** `hover`, `pointer`, `prefers-contrast` und `forced-colors` sind `Unknown`, solange `Environment` sie nicht festlegt. `Environment` hat dafür die Felder `hover`, `fine_pointer`, `contrast_more` und `forced_colors` (je `Option<bool>`); wer `Environment` ohne `..Default::default()` als Literal baut, muss sie ergänzen.

### Fixed

- **Kaskade:** Verschachtelte Ebenen (`@layer a { @layer b {} }`, `@layer a.b`, anonyme Blöcke) werden nach CSS Cascade 5 §6.4 geordnet statt eingeebnet: Unterebenen stehen in ihrer Ebene, deren eigene Regeln schlagen sie (bei `!important` umgekehrt), und die Reihenfolge folgt dem ersten Auftreten in Dokumentreihenfolge, nicht mehr den vorab gelesenen `@layer`-Anweisungen. Eine Ebene, die nur unter einer Bedingung mit unbekanntem Ausgang oder mit ungültigem Namen vorkommt, macht die betroffenen Eigenschaften `Unknown`.
- **Kaskade:** Das `style`-Attribut steht über allen Ebenen, auch bei `!important`; Darstellungsattribute (`bgcolor` usw.) verlieren gegen jede Autorenregel, auch in einer `@layer` (CSS Cascade 5 §6.1, §6.5).
- **Kaskade:** Ein unaufgelöstes `@import` wurde stillschweigend ignoriert und ergab sichere Antworten; jetzt ist die Antwort `Unknown`, außer sie kommt aus einem `!important` im `style`-Attribut.
