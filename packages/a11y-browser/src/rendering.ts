/**
 * Tier 3: berechnete Stile, gesammelt in einem eigenen Durchgang.
 *
 * Warum nicht im Collector: `getComputedStyle()` kostet ein Vielfaches der
 * Strukturerfassung und wird nicht für jeden Scan gebraucht. Gemessen am
 * 20.09.2026 (`examples/tier3.html`, in `docs/project-state.md` festgehalten)
 * kostet Tier 3 das 1,9- bis 4,6-fache des Collectors.
 *
 * Zwei Befunde aus derselben Messung bestimmen den Aufbau hier:
 *
 * 1. **`getComputedStyle()` kostet pro Aufruf, nicht pro Layout.** Der warme
 *    Wert ist so hoch wie der kalte. Der Hebel ist die Zahl der Aufrufe.
 * 2. **Der effektive Hintergrund ist der größte Einzelposten**, weil die
 *    Traversierung über dieselben Vorfahren immer wieder läuft — 934 ms gegen
 *    111 ms bei `tc39-ecma262`. Die Merkliste unten ist deshalb keine
 *    Optimierung für später, sondern Bedingung.
 */

import { flatParent } from "./collect.ts";

/** Ein Farbwert, gepackt als `0xRRGGBBAA`. */
export type PackedColor = number;

/**
 * Was an einer Stelle steht, an der der Host nichts bestimmen konnte.
 *
 * `a11y-rules` verlangt genau das: Kann der Host eine Farbe nicht auflösen,
 * liefert er nichts, und die Regel meldet `UNTESTED`. Eine Prüfung gegen
 * geratenes Weiß erzeugte ein `PASS`, auf das sich jemand verlässt.
 */
export const UNBESTIMMT: PackedColor = 0;

/**
 * Bit 0: `display: none`. Bit 1: `visibility: hidden`. Bit 2: Stil erfasst.
 * Bit 3: optisch verborgen (`.sr-only`-Muster), siehe `istOptischVerborgen`.
 * Bit 4: `display: inline`. Bit 5: `display: contents`. Bit 6 und 7:
 * `text-transform`, siehe `umwandlung`.
 */
export const FLAG_DISPLAY_NONE = 1;
export const FLAG_VISIBILITY_HIDDEN = 2;
export const FLAG_ERFASST = 4;
export const FLAG_OPTISCH_VERBORGEN = 8;
export const FLAG_INLINE = 16;
export const FLAG_CONTENTS = 32;
const FLAG_TEXT_TRANSFORM_SHIFT = 6;

/** Bits der Spalte für erzeugten Text, passend zu `GENERATED_*` in `a11y-wasm`. */
const GENERATED_TEXT = 1;
const GENERATED_UNDETERMINED = 2;
const GENERATED_SET_APART = 4;
const GENERATED_TRANSFORM_SHIFT = 3;

/**
 * Formatversion der Layout-Spalte für `withLayout` (`@casoon/a11y-wasm` ab 0.18).
 * Version 1 nutzt die Bits 0 bis 7; 8 bis 15 sind reserviert.
 */
export const LAYOUT_VERSION = 1;

/** Bits der Layout-Spalte, passend zu `LAYOUT_*` in `@casoon/a11y-wasm`. */
const LAYOUT_ERFASST = 1;
const LAYOUT_UMGEKEHRT = 2;
const LAYOUT_ZEIGER = 4;
const LAYOUT_ENDLOS = 8;
const LAYOUT_VERDECKT = 16;
const LAYOUT_FOKUS_GEMESSEN = 32;
const LAYOUT_FOKUS_SICHTBAR = 64;
const LAYOUT_VERSTECKT_FOKUS = 128;

/** Die Tier-3-Spalten, parallel zu den Arena-Indizes. */
export interface RenderingColumns {
  color: Uint32Array;
  background: Uint32Array;
  fontSizePx: Float32Array;
  fontWeight: Uint16Array;
  flags: Uint8Array;
  /** Layout für die heuristischen Regeln, Bits `LAYOUT_*`. */
  layoutFlags: Uint16Array;
  order: Int32Array;
  minWidthPx: Float32Array;
  /**
   * Vier Werte je Knoten (x, y, Breite, Höhe) in Dokumentkoordinaten; Breite
   * `NaN` = nicht erhoben.
   */
  bounds: Float32Array;
  /** Text aus `content` an `::before` und `::after`, siehe `imNamen`. */
  before: GeneratedColumn;
  after: GeneratedColumn;
}

/** Erzeugter Text je gemessenem Element; ein Element, das fehlt, ist nicht gemessen. */
export interface GeneratedColumn {
  nodes: Uint32Array;
  flags: Uint8Array;
  text: string[];
}

/** `text-transform` als Zahl: 0 `none`, 1 `uppercase`, 2 `lowercase`, 3 ein anderer Wert. */
function umwandlung(wert: string): number {
  if (wert === "none" || wert === "") return 0;
  return wert === "uppercase" ? 1 : wert === "lowercase" ? 2 : 3;
}

/**
 * Elemente und Rollen, deren Inhalt einen Namen ergibt. Zellen und Zeilen
 * fehlen: An einer Layouttabelle hinge sonst die ganze Seite.
 */
const NAME_AUS_INHALT = new Set(
  "a button summary h1 h2 h3 h4 h5 h6 label legend caption figcaption th".split(" "),
);
const ROLLEN_MIT_NAME_AUS_INHALT = new Set(
  (
    "button checkbox columnheader heading link menuitem menuitemcheckbox menuitemradio option " +
    "radio rowheader sectionhead switch tab tooltip treeitem"
  ).split(" "),
);

/** Elemente, an denen `::before` und `::after` nicht dargestellt werden oder nicht zum Namen zählen. */
const OHNE_PSEUDO = new Set(
  (
    "input textarea select option optgroup img br wbr video audio canvas iframe frame object " +
    "embed meter progress"
  ).split(" "),
);
const SVG_NS = "http://www.w3.org/2000/svg";

function verweisziele(elemente: Iterable<Element>): Set<string> {
  const ids = new Set<string>();
  for (const el of elemente) {
    for (const name of ["aria-labelledby", "aria-describedby"]) {
      for (const id of el.getAttribute(name)?.split(/\s+/) ?? []) ids.add(id);
    }
  }
  return ids;
}

/** Ob hier ein Name aus Inhalt beginnt; die Nachfahren gehören dann dazu. */
function beginntNamen(el: Element, ziele: Set<string>): boolean {
  return (
    NAME_AUS_INHALT.has(el.localName) ||
    (el.id !== "" && ziele.has(el.id)) ||
    (el.getAttribute("role")?.split(/\s+/) ?? []).some((r) => ROLLEN_MIT_NAME_AUS_INHALT.has(r))
  );
}

/**
 * Der Text eines berechneten `content`: der Alternativtext hinter `/`, sonst
 * die Zeichenketten und `attr()`. Bilder (`url()`) tragen nichts bei. `null`,
 * wenn etwas dabei ist, dessen Text der Browser nicht verrät (`counter()`,
 * `open-quote`, unbekannte Werte).
 */
export function inhaltstext(content: string, el: Element): { text: string; alt: boolean } | null {
  let text = "";
  let alt = false;
  let unklar = false;
  let tiefe = 0;
  const teile = content.matchAll(
    /"((?:[^"\\]|\\[^])*)"|attr\(\s*([\w-]+)\s*\)|url\((?:"(?:[^"\\]|\\[^])*"|[^")]*)\)|\S/g,
  );
  for (const [teil, zeichenkette, attribut] of teile) {
    if (zeichenkette !== undefined) {
      text += zeichenkette.replace(/\\(?:([0-9a-f]{1,6})\s?|([^]))/gi, (_, hex, zeichen) =>
        hex === undefined ? zeichen : String.fromCodePoint(Number.parseInt(hex, 16)),
      );
    } else if (attribut !== undefined) {
      text += el.getAttribute(attribut) ?? "";
    } else if (teil === "/" && tiefe === 0) {
      // Ab hier zählt nur noch der Alternativtext.
      text = "";
      alt = true;
      unklar = false;
    } else if (!teil.startsWith("url(")) {
      unklar = true;
      if (teil === "(") tiefe++;
      if (teil === ")") tiefe--;
    }
  }
  return unklar ? null : { text, alt };
}

/** Misst ein Pseudo-Element; ohne lesbares `content` (jsdom) bleibt es ungemessen. */
function missPseudo(
  el: Element,
  pseudo: "::before" | "::after",
  win: Window,
): { flags: number; text: string } | null {
  const stil = win.getComputedStyle(el, pseudo);
  const content = stil.content;
  if (content === "") return null;
  if (
    content === "none" ||
    content === "normal" ||
    stil.display === "none" ||
    stil.visibility === "hidden" ||
    stil.visibility === "collapse"
  ) {
    return { flags: 0, text: "" };
  }
  const inhalt = inhaltstext(content, el);
  if (inhalt === null) return { flags: GENERATED_UNDETERMINED, text: "" };
  if (inhalt.text === "") return { flags: 0, text: "" };
  let flags = GENERATED_TEXT;
  if (stil.display !== "inline" && stil.display !== "contents") flags |= GENERATED_SET_APART;
  // Alternativtext wird nicht dargestellt und deshalb nicht umgewandelt.
  if (!inhalt.alt) flags |= umwandlung(stil.textTransform) << GENERATED_TRANSFORM_SHIFT;
  return { flags, text: inhalt.text };
}

const FORMULARFELDER = new Set(["button", "input", "select", "textarea"]);

/** `disabled` am Feld oder an einem `fieldset`, dessen erste `legend` es nicht enthält. */
function istDeaktiviert(el: Element): boolean {
  if (!FORMULARFELDER.has(el.localName)) return false;
  if (el.hasAttribute("disabled")) return true;
  for (let kind = el, p = el.parentElement; p !== null; kind = p, p = p.parentElement) {
    if (p.localName !== "fieldset" || !p.hasAttribute("disabled")) continue;
    if (kind !== [...p.children].find((k) => k.localName === "legend")) return true;
  }
  return false;
}

/** `tabindex` nach den HTML-Regeln für ganze Zahlen; `null`, wenn keine dasteht. */
export function tabindexWert(el: Element): number | null {
  const m = /^[\t\n\f\r ]*([+-]?[0-9]+)/.exec(el.getAttribute("tabindex") ?? "");
  return m === null ? null : Number(m[1]);
}

function istEditierbar(el: Element): boolean {
  const wert = el.getAttribute("contenteditable")?.toLowerCase();
  return wert === "" || wert === "true" || wert === "plaintext-only";
}

/** Ob die Tabtaste dieses Element erreicht. */
export function perTabErreichbar(el: Element): boolean {
  if (istDeaktiviert(el)) return false;
  const tabindex = tabindexWert(el);
  if (tabindex !== null) return tabindex >= 0;
  if (istEditierbar(el)) return true;
  switch (el.localName) {
    case "a":
    case "area":
      return el.hasAttribute("href");
    case "input":
      return el.getAttribute("type")?.trim().toLowerCase() !== "hidden";
    case "button":
    case "select":
    case "textarea":
    case "summary":
    case "iframe":
      return true;
    case "audio":
    case "video":
      return el.hasAttribute("controls");
    default:
      return false;
  }
}

/** Die Rollen, die `a11y-rules` als Zeigerziel wertet. */
const ZEIGER_ROLLEN = new Set([
  "button",
  "link",
  "checkbox",
  "radio",
  "switch",
  "tab",
  "menuitem",
  "menuitemcheckbox",
  "menuitemradio",
  "option",
  "slider",
  "spinbutton",
  "treeitem",
]);

/** Ein Ziel für Zeigeraktionen, wie `is_pointer_target` in `a11y-rules`. */
function istZeigerziel(el: Element): boolean {
  const name = el.localName;
  if (name === "iframe" || name === "frame" || name === "object" || name === "embed") return false;
  if (perTabErreichbar(el)) return true;
  if ((name === "a" || name === "area") && el.hasAttribute("href")) return true;
  if ((FORMULARFELDER.has(name) || name === "summary") && !el.hasAttribute("disabled")) {
    if (name !== "input" || el.getAttribute("type")?.trim().toLowerCase() !== "hidden") return true;
  }
  const rollen = el.getAttribute("role")?.split(/\s+/) ?? [];
  return rollen.some((r) => ZEIGER_ROLLEN.has(r));
}

/** Ersetzte Elemente, die den Zielbereich eines Ziels darüber vergrößern. */
const ERSETZT = new Set(["img", "svg", "video", "canvas", "picture", "object", "embed"]);

/**
 * Ob eine Regel den Kasten dieses Elements liest: Tabfolge, Zeigerziele, offene
 * Modale und ersetzte Elemente in einem Ziel. Nur an solchen wird gemessen —
 * `getBoundingClientRect()` je Knoten kostet so viel wie der ganze Collector.
 */
function brauchtKasten(el: Element): boolean {
  if (perTabErreichbar(el) || istZeigerziel(el)) return true;
  if (el.localName === "dialog" && el.hasAttribute("open")) return true;
  if (el.getAttribute("aria-modal")?.toLowerCase() === "true") return true;
  if (!ERSETZT.has(el.localName)) return false;
  for (let cur = flatParent(el); cur !== null; cur = flatParent(cur)) {
    if (istZeigerziel(cur)) return true;
  }
  return false;
}

/**
 * Der Kasten in Dokumentkoordinaten. Ein fixiertes Element ganz über oder links
 * vom Fenster ist auch durch Scrollen nicht zu erreichen und behält seine
 * negativen Werte, damit die Regeln es als außerhalb werten.
 */
function imDokument(r: DOMRect, fixiert: boolean, win: Window): [number, number, number, number] {
  const dx = fixiert && r.right <= 0 ? 0 : win.scrollX;
  const dy = fixiert && r.bottom <= 0 ? 0 : win.scrollY;
  return [r.x + dx, r.y + dy, r.width, r.height];
}

/** Elemente, auf denen gerade eine Animation ohne Ende läuft. */
function endloseAnimationen(doc: Document): Set<Element> {
  const treffer = new Set<Element>();
  if (typeof doc.getAnimations !== "function") return treffer;
  for (const animation of doc.getAnimations()) {
    if (animation.playState !== "running") continue;
    const effekt = animation.effect as KeyframeEffect | null;
    const ziel = effekt?.target ?? null;
    if (ziel !== null && effekt?.getComputedTiming().iterations === Number.POSITIVE_INFINITY) {
      treffer.add(ziel);
    }
  }
  return treffer;
}

/**
 * Ob die Mitte von `el` im sichtbaren Bereich liegt und dort ein fremdes,
 * fixiertes oder klebendes Element getroffen wird. Der Inspector-Layer ist
 * `pointer-events: none` und wird dabei nicht getroffen.
 */
function istVerdeckt(el: Element, r: DOMRect, win: Window): boolean {
  // Ohne Fläche gibt es nichts zu verdecken.
  if (r.width === 0 || r.height === 0) return false;
  const x = r.left + r.width / 2;
  const y = r.top + r.height / 2;
  if (x < 0 || y < 0 || x >= win.innerWidth || y >= win.innerHeight) return false;
  const wurzel = el.getRootNode() as Document | ShadowRoot;
  const getroffen = wurzel.elementFromPoint(x, y);
  if (getroffen === null || getroffen === el || el.contains(getroffen) || getroffen.contains(el)) {
    return false;
  }
  for (let cur: Element | null = getroffen; cur !== null; cur = flatParent(cur)) {
    if (cur.contains(el)) return false;
    const position = win.getComputedStyle(cur).position;
    if (position === "fixed" || position === "sticky") return true;
  }
  return false;
}

/**
 * Was `farbleser` für einen vollständig durchsichtigen Wert liefert. Keine
 * gepackte Farbe ist negativ, der Wert landet nie in einer Spalte.
 */
const DURCHSICHTIG = -1;

/**
 * Zerlegt einen `rgb()`- oder `rgba()`-Wert in Kanäle `0…255`, oder `null`.
 *
 * Das ist nur der schnelle Weg: Chrome liefert berechnete Farben im Farbraum,
 * in dem sie geschrieben wurden — `oklch()`, `lab()`, `color(…)`. Die rechnet
 * `farbleser` über eine Leinwand nach sRGB um.
 */
function zerlege(wert: string): [number, number, number, number] | null {
  const m = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:\s*[,/]\s*([\d.%]+))?\s*\)$/.exec(
    wert.trim(),
  );
  if (m === null) return null;

  const kanal = (s: string) => Math.max(0, Math.min(255, Math.round(Number(s))));
  const roh = m[4];
  let a = 255;
  if (roh !== undefined) {
    const zahl = roh.endsWith("%") ? Number(roh.slice(0, -1)) / 100 : Number(roh);
    a = Math.max(0, Math.min(255, Math.round(zahl * 255)));
  }
  return [kanal(m[1] as string), kanal(m[2] as string), kanal(m[3] as string), a];
}

/** Ein `rgb()`/`rgba()`-Wert gepackt; durchsichtig oder anderes ist `UNBESTIMMT`. */
export function parseColor(wert: string): PackedColor {
  const k = zerlege(wert);
  // Vollständig durchsichtig ist keine Farbe, sondern die Abwesenheit einer.
  if (k === null || k[3] === 0) return UNBESTIMMT;
  return packe(k[0], k[1], k[2], k[3]);
}

/** Ob dieser Hintergrundwert deckend genug ist, um die Suche zu beenden. */
function istDeckend(gepackt: PackedColor): boolean {
  return gepackt !== UNBESTIMMT && (gepackt & 0xff) === 0xff;
}

function packe(r: number, g: number, b: number, a: number): PackedColor {
  // 0 ist als Sentinel vergeben; Alpha 0 kommt hier nie an.
  return (((r << 24) | (g << 16) | (b << 8) | a) >>> 0) as PackedColor;
}

/**
 * Liest berechnete Farbwerte in jedem Farbraum, den der Browser kennt.
 *
 * Was nicht `rgb()` ist, malt er auf eine 1×1-Leinwand und liest das Pixel in
 * sRGB zurück — der Browser rechnet um, nicht wir. Die Leinwand ist ein
 * `OffscreenCanvas` und hängt nirgends im Dokument. Je Wert wird einmal
 * gemalt: Eine Seite hat wenige verschiedene Farben, aber viele Elemente.
 *
 * Ohne Leinwand bleibt ein solcher Wert `UNBESTIMMT` — nie geraten.
 */
function farbleser(): (wert: string) => PackedColor | typeof DURCHSICHTIG {
  const gelesen = new Map<string, PackedColor | typeof DURCHSICHTIG>();
  let ctx: OffscreenCanvasRenderingContext2D | null | undefined;

  const male = (wert: string): PackedColor | typeof DURCHSICHTIG => {
    if (ctx === undefined) {
      ctx =
        typeof OffscreenCanvas === "function"
          ? new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true })
          : null;
    }
    if (ctx === null) return UNBESTIMMT;
    ctx.clearRect(0, 0, 1, 1);
    ctx.fillStyle = wert;
    ctx.fillRect(0, 0, 1, 1);
    const [r = 0, g = 0, b = 0, a = 0] = ctx.getImageData(0, 0, 1, 1).data;
    return a === 0 ? DURCHSICHTIG : packe(r, g, b, a);
  };

  return (wert) => {
    const bekannt = gelesen.get(wert);
    if (bekannt !== undefined) return bekannt;
    let ergebnis: PackedColor | typeof DURCHSICHTIG;
    const k = zerlege(wert);
    if (k !== null) ergebnis = k[3] === 0 ? DURCHSICHTIG : packe(k[0], k[1], k[2], k[3]);
    else if (wert === "" || wert === "transparent") ergebnis = DURCHSICHTIG;
    else ergebnis = male(wert);
    gelesen.set(wert, ergebnis);
    return ergebnis;
  };
}

/**
 * Ob der Hintergrund dieses Elements aus etwas besteht, das sich nicht auf eine
 * Farbe reduzieren lässt — Bild, Verlauf, Blend-Modus.
 */
function hatUnbestimmbarenHintergrund(stil: CSSStyleDeclaration): boolean {
  const bild = stil.backgroundImage;
  if (bild !== "" && bild !== "none") return true;
  const blend = stil.backgroundBlendMode;
  return blend !== "" && blend !== "normal";
}

/**
 * Die effektive Hintergrundfarbe, über die Vorfahren aufgelöst.
 *
 * `memo` hält jeden Zwischenstand, damit jedes Element höchstens einen
 * `getComputedStyle`-Aufruf kostet — siehe Modulkopf.
 */
function effektiverHintergrund(
  el: Element,
  win: Window,
  memo: Map<Element, PackedColor>,
  lies: (wert: string) => PackedColor | typeof DURCHSICHTIG,
): PackedColor {
  const kette: Element[] = [];
  let cur: Element | null = el;
  let ergebnis: PackedColor | null = null;

  while (cur !== null) {
    const bekannt = memo.get(cur);
    if (bekannt !== undefined) {
      ergebnis = bekannt;
      break;
    }
    const stil = win.getComputedStyle(cur);
    if (hatUnbestimmbarenHintergrund(stil)) {
      ergebnis = UNBESTIMMT;
      break;
    }
    const eigen = lies(stil.backgroundColor);
    // Nicht lesbar ist nicht durchsichtig: Wer hier weiter aufsteigt, landet
    // beim Weiß des Dokuments und prüft gegen eine Fläche, die nicht da ist.
    if (eigen === UNBESTIMMT) {
      ergebnis = UNBESTIMMT;
      break;
    }
    if (eigen !== DURCHSICHTIG && istDeckend(eigen)) {
      ergebnis = eigen;
      break;
    }
    // Teildurchsichtige Hintergründe über einem Vorfahren zu verrechnen wäre
    // möglich, aber der Fehler bei Schichtung ist schwer zu begrenzen. Ehrlich
    // ist hier UNBESTIMMT — die Regel meldet dann UNTESTED.
    if (eigen !== DURCHSICHTIG) {
      ergebnis = UNBESTIMMT;
      break;
    }
    kette.push(cur);
    cur = flatParent(cur);
  }

  // Oben angekommen ohne Treffer: Das Dokument selbst ist der Hintergrund.
  // Der Browser stellt es weiß dar, wenn nichts anderes gesetzt ist — das ist
  // keine Annahme, sondern die Vorgabe des Initial Containing Block.
  if (ergebnis === null) ergebnis = parseColor("rgb(255, 255, 255)");

  for (const k of kette) memo.set(k, ergebnis);
  if (cur !== null) memo.set(cur, ergebnis);
  return ergebnis;
}

/** Ob ein absolut positioniertes Element selbst etwas malt, das Text darunter betrifft. */
function traegtFlaeche(el: Element, stil: CSSStyleDeclaration): boolean {
  // Was nichts malt, deckt nichts ab: Hover-Glanz und Haarlinien stehen bei `opacity: 0`.
  if (Number.parseFloat(stil.opacity) === 0 || stil.visibility !== "visible") return false;
  if (/^(IMG|VIDEO|CANVAS|SVG|PICTURE)$/i.test(el.tagName)) return true;
  if (stil.backgroundImage !== "" && stil.backgroundImage !== "none") return true;
  const c = stil.backgroundColor;
  return c !== "" && c !== "transparent" && !/,\s*0\)$/.test(c) && !/\/\s*0\)$/.test(c);
}

/**
 * Text über einer absolut positionierten Fläche, die nicht sein Vorfahre ist.
 *
 * Der Aufstieg über die Vorfahren sieht nur, was *hinter* dem Text im Baum
 * liegt. Ein Overlay oder Bild als Geschwister liegt daneben und wird nicht
 * gefunden — der Hintergrund wäre dann geraten. Schneiden sich beide, ist er
 * nicht bestimmbar (`UNTESTED`). Konservativ: auch eine Fläche über dem Text
 * zählt, der Fehler geht Richtung „nicht entschieden".
 */
function markiereUnterlagen(
  idToElement: Map<number, Element>,
  nodes: number,
  unterlagen: Element[],
  background: Uint32Array,
): void {
  const flaechen = unterlagen.map((u) => ({ el: u, r: u.getBoundingClientRect() }));
  for (const [id, el] of idToElement) {
    if (id >= nodes || background[id] === UNBESTIMMT) continue;
    let eigenerText = false;
    for (const k of el.childNodes) {
      if (k.nodeType === 3 && (k.textContent ?? "").trim() !== "") {
        eigenerText = true;
        break;
      }
    }
    if (!eigenerText) continue;
    const r = el.getBoundingClientRect();
    for (const f of flaechen) {
      if (f.el.contains(el) || el.contains(f.el)) continue;
      if (f.r.left < r.right && f.r.right > r.left && f.r.top < r.bottom && f.r.bottom > r.top) {
        background[id] = UNBESTIMMT;
        break;
      }
    }
  }
}

/** Ein fixiertes oder klebendes Element, wie es am oberen Rand steht. */
interface Leiste {
  id: number;
  oben: number;
  unten: number;
}

/**
 * Markiert die Leisten, unter denen ein fokussiertes Element ganz
 * verschwinden kann (WCAG 2.4.11).
 *
 * Tabbt man rückwärts, richtet der Browser das Ziel oben aus — bei
 * `scroll-padding-top`. Decken fixierte und klebende Leisten, lückenlos
 * aneinander, den Streifen ab dieser Kante ab, landet ein niedriges
 * Bedienelement ganz unter ihnen. Eine klebende Leiste zählt an der Stelle, an
 * der sie klebt (`top`), nicht an der, an der sie gerade steht.
 */
function markiereLeisten(leisten: Leiste[], flags: Uint16Array, win: Window): void {
  if (leisten.length === 0) return;
  const kante =
    Number.parseFloat(win.getComputedStyle(win.document.documentElement).scrollPaddingTop) || 0;
  leisten.sort((a, b) => a.oben - b.oben);
  let bis = kante;
  const deckend: Leiste[] = [];
  for (const l of leisten) {
    if (l.unten <= kante + 1) continue;
    if (l.oben > bis + 1) break;
    deckend.push(l);
    bis = Math.max(bis, l.unten);
  }
  for (const l of deckend) flags[l.id] = (flags[l.id] ?? 0) | LAYOUT_VERSTECKT_FOKUS;
}

/**
 * Sammelt die Tier-3-Spalten für eine bereits aufgebaute Arena.
 *
 * `idToElement` stammt aus dem Collector. Knoten ohne Element — Textknoten —
 * bleiben auf `0` und tragen kein `FLAG_ERFASST`.
 */
export function collectRendering(
  idToElement: Map<number, Element>,
  nodes: number,
  win: Window,
): RenderingColumns {
  const color = new Uint32Array(nodes);
  const background = new Uint32Array(nodes);
  const fontSizePx = new Float32Array(nodes);
  const fontWeight = new Uint16Array(nodes);
  const flags = new Uint8Array(nodes);

  const layoutFlags = new Uint16Array(nodes);
  const order = new Int32Array(nodes);
  const minWidthPx = new Float32Array(nodes);
  const bounds = new Float32Array(nodes * 4).fill(Number.NaN);

  const memo = new Map<Element, PackedColor>();
  const lies = farbleser();
  const endlos = endloseAnimationen(win.document);
  const leisten: Leiste[] = [];
  const unterlagen: Element[] = [];
  const verborgen = new Set<Element>();

  // `getComputedStyle` je Pseudo-Element wären zwei weitere Aufrufe je Element.
  // Gemessen wird nur, wo der Text in einen Namen oder eine Beschreibung eingeht.
  const ziele = verweisziele(idToElement.values());
  const imNamen = new Set<Element>();
  // Unter `display: none` nennt `getComputedStyle` weiter Werte, dargestellt wird nichts.
  const ohneAnzeige = new Set<Element>();
  const pseudos = {
    before: { nodes: [] as number[], flags: [] as number[], text: [] as string[] },
    after: { nodes: [] as number[], flags: [] as number[], text: [] as string[] },
  };

  for (const [id, el] of idToElement) {
    if (id >= nodes) continue;
    const stil = win.getComputedStyle(el);

    const eltern = flatParent(el);
    if (stil.display === "none" || (eltern !== null && ohneAnzeige.has(eltern))) {
      ohneAnzeige.add(el);
    }
    if ((eltern !== null && imNamen.has(eltern)) || beginntNamen(el, ziele)) imNamen.add(el);

    let f = FLAG_ERFASST;
    if (!ohneAnzeige.has(el)) f |= umwandlung(stil.textTransform) << FLAG_TEXT_TRANSFORM_SHIFT;
    if (stil.display === "none") f |= FLAG_DISPLAY_NONE;
    if (stil.visibility === "hidden" || stil.visibility === "collapse") {
      f |= FLAG_VISIBILITY_HIDDEN;
    }
    if (
      (el.parentElement !== null && verborgen.has(el.parentElement)) ||
      istOptischVerborgen(stil, el)
    ) {
      verborgen.add(el);
      f |= FLAG_OPTISCH_VERBORGEN;
    }
    if (stil.display === "inline") f |= FLAG_INLINE;
    if (stil.display === "contents") f |= FLAG_CONTENTS;
    flags[id] = f;

    // Unsichtbares kostet keinen Hintergrund-Aufstieg — das ist der billigste
    // Weg, die Zahl der Aufrufe zu senken, auf die es laut Messung ankommt.
    if ((f & (FLAG_DISPLAY_NONE | FLAG_VISIBILITY_HIDDEN)) !== 0) continue;

    if (
      imNamen.has(el) &&
      !ohneAnzeige.has(el) &&
      !OHNE_PSEUDO.has(el.localName) &&
      el.namespaceURI !== SVG_NS
    ) {
      for (const name of ["before", "after"] as const) {
        const gemessen = missPseudo(el, `::${name}`, win);
        if (gemessen === null) continue;
        pseudos[name].nodes.push(id);
        pseudos[name].flags.push(gemessen.flags);
        pseudos[name].text.push(gemessen.text);
      }
    }

    // `-webkit-text-fill-color` überschreibt `color` beim Malen; fehlt es, ist
    // es dasselbe. Durchsichtig heißt hier: nicht bestimmbar, nicht unsichtbar.
    const vorne = lies(stil.webkitTextFillColor || stil.color);
    color[id] = vorne === DURCHSICHTIG ? UNBESTIMMT : vorne;

    let l = LAYOUT_ERFASST;
    if (stil.display.endsWith("flex") && stil.flexDirection.endsWith("-reverse")) {
      l |= LAYOUT_UMGEKEHRT;
    }
    if (stil.cursor === "pointer") l |= LAYOUT_ZEIGER;
    if (endlos.has(el)) l |= LAYOUT_ENDLOS;
    order[id] = Number.parseInt(stil.order, 10) || 0;
    minWidthPx[id] = Number.parseFloat(stil.minWidth) || 0;
    if (brauchtKasten(el)) {
      const r = el.getBoundingClientRect();
      bounds.set(imDokument(r, stil.position === "fixed", win), id * 4);
      if (perTabErreichbar(el) && istVerdeckt(el, r, win)) l |= LAYOUT_VERDECKT;
    }
    if (stil.position === "fixed" || stil.position === "sticky") {
      const r = el.getBoundingClientRect();
      // Nur Leisten über die halbe Breite; ein fixierter Knopf in der Ecke
      // verdeckt keine Zeile.
      if (r.height > 0 && r.width >= win.innerWidth / 2) {
        const oben = stil.position === "sticky" ? Number.parseFloat(stil.top) : r.top;
        if (Number.isFinite(oben)) leisten.push({ id, oben, unten: oben + r.height });
      }
    }
    layoutFlags[id] = l;
    fontSizePx[id] = Number.parseFloat(stil.fontSize) || 0;
    if (stil.position === "absolute" && traegtFlaeche(el, stil)) unterlagen.push(el);
    fontWeight[id] = Number.parseInt(stil.fontWeight, 10) || 0;
    background[id] = effektiverHintergrund(el, win, memo, lies);
  }

  markiereLeisten(leisten, layoutFlags, win);
  if (unterlagen.length > 0) markiereUnterlagen(idToElement, nodes, unterlagen, background);

  const spalte = (p: (typeof pseudos)["before"]): GeneratedColumn => ({
    nodes: Uint32Array.from(p.nodes),
    flags: Uint8Array.from(p.flags),
    text: p.text,
  });
  return {
    before: spalte(pseudos.before),
    after: spalte(pseudos.after),
    color,
    background,
    fontSizePx,
    fontWeight,
    flags,
    layoutFlags,
    order,
    minWidthPx,
    bounds,
  };
}

/**
 * Das `.sr-only`-Muster: absolut positioniert, Kasten von höchstens 1 px mit
 * abgeschnittenem Inhalt (`overflow: hidden`, `clip`, `clip-path`) oder weit
 * außerhalb des Fensters. Der Text ist für Hilfstechnik da, nicht zum Lesen;
 * Kontrast gilt dort nicht. Nur absolut Positioniertes wird gemessen, das hält
 * `getBoundingClientRect` aus dem Normalfall heraus.
 */
export function istOptischVerborgen(stil: CSSStyleDeclaration, el: Element): boolean {
  if (stil.position !== "absolute" && stil.position !== "fixed") return false;
  const r = el.getBoundingClientRect();
  const winzig = r.width <= 1 && r.height <= 1;
  const abgeschnitten =
    stil.overflow === "hidden" ||
    (stil.clip !== "auto" && stil.clip !== "") ||
    (stil.clipPath !== "none" && stil.clipPath !== "");
  if (winzig && abgeschnitten) return true;
  // Außerhalb des Dokuments, nicht nur des Fensters: Nach dem Scrollen steht
  // Gelesenes weit darüber. Fixiertes wandert nicht mit.
  const win = stil.position === "fixed" ? null : el.ownerDocument.defaultView;
  const dx = win?.scrollX ?? 0;
  const dy = win?.scrollY ?? 0;
  return r.right + dx < -1000 || r.bottom + dy < -1000 || r.left > 100000 || r.top > 100000;
}

/**
 * Was sich beim Fokussieren ändern darf, damit der Fokus als sichtbar gilt.
 * Der Rahmen (`outline`) kommt gesondert: Ein Wechsel von `none` auf `solid`
 * bei Breite 0 zeigt nichts.
 */
const FOKUS_EIGENSCHAFTEN = [
  "box-shadow",
  "border-top-color",
  "border-bottom-color",
  "border-left-color",
  "border-right-color",
  "background-color",
  "color",
  "text-decoration-line",
] as const;

function fokusStil(stil: CSSStyleDeclaration): string {
  const rahmen =
    stil.outlineStyle !== "none" && (Number.parseFloat(stil.outlineWidth) || 0) > 0
      ? `${stil.outlineStyle} ${stil.outlineWidth} ${stil.outlineColor}`
      : "none";
  return [rahmen, ...FOKUS_EIGENSCHAFTEN.map((e) => stil.getPropertyValue(e))].join("|");
}

/**
 * Misst, ob der Fokus an jedem erreichbaren Element sichtbar wird.
 *
 * **Das verändert den Zustand der Seite.** Jedes Element wird fokussiert,
 * die Seite bekommt `focus`- und `blur`-Ereignisse und kann darauf reagieren
 * — ein Menü öffnen, etwas nachladen. Deshalb nur auf ausdrücklichen Wunsch
 * (`scan(root, { rendering: true, focus: true })`), und danach steht der
 * Fokus wieder dort, wo er war. Gescrollt wird nicht (`preventScroll`).
 *
 * Fokussiert wird mit `focusVisible: true`: Ob `:focus-visible` greift,
 * hängt sonst davon ab, ob zuletzt Maus oder Tastatur benutzt wurde.
 */
export function measureFocus(
  idToElement: Map<number, Element>,
  columns: RenderingColumns,
  win: Window,
): void {
  const doc = win.document;
  let vorher = doc.activeElement;
  while (vorher?.shadowRoot?.activeElement) vorher = vorher.shadowRoot.activeElement;

  for (const [id, el] of idToElement) {
    if (id >= columns.layoutFlags.length) continue;
    if (((columns.flags[id] ?? 0) & (FLAG_DISPLAY_NONE | FLAG_VISIBILITY_HIDDEN)) !== 0) continue;
    if (!perTabErreichbar(el) || !("focus" in el)) continue;

    const stil = win.getComputedStyle(el);
    const wurzel = el.getRootNode() as Document | ShadowRoot;
    // Sonst verglichen wir den fokussierten Stand mit sich selbst.
    if (wurzel.activeElement === el) (el as HTMLElement).blur();
    if (wurzel.activeElement === el) continue;
    const ohne = fokusStil(stil);
    (el as HTMLElement).focus({ preventScroll: true, focusVisible: true } as FocusOptions);
    if (wurzel.activeElement !== el) continue;
    const mit = fokusStil(stil);

    let l = (columns.layoutFlags[id] ?? 0) | LAYOUT_FOKUS_GEMESSEN;
    if (mit !== ohne) l |= LAYOUT_FOKUS_SICHTBAR;
    columns.layoutFlags[id] = l;
  }

  // Kein `instanceof HTMLElement`: Ein Same-Origin-Rahmen ist ein eigenes
  // Realm mit eigenen Konstruktoren.
  if (vorher !== null && vorher !== doc.body && "focus" in vorher) {
    (vorher as HTMLElement).focus({ preventScroll: true });
  } else if (doc.activeElement !== null && "blur" in doc.activeElement) {
    (doc.activeElement as HTMLElement).blur();
  }
}
