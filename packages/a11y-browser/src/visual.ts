/**
 * Die visuelle Prüfung: Spalten aus dem Live-DOM, Screenshot, `@casoon/visual-wasm`.
 *
 * Das Paket ist optional und wird nur geladen, wenn der Aufrufer `visual`
 * anfordert — der Start von `@casoon/a11y-wasm` bleibt davon unberührt. Hier
 * steht nur die Übersetzung: Die Regeln liegen in `visual-audit` in barrierlab,
 * der Bericht ist derselbe `a11y-report` wie beim Regelbestand.
 *
 * **Ein Screenshot ist keine Selbstverständlichkeit.** Ein Script-Tag auf der
 * Seite kann keinen machen (`getDisplayMedia` braucht eine Nutzergeste, ein
 * Canvas der Seite kennt das gerenderte Bild nicht). Den Screenshot liefert der
 * Host — eine Erweiterung über `chrome.tabs.captureVisibleTab`, ein Test über
 * Playwright. Fehlt er oder ist er nicht lesbar (verseuchtes Canvas), läuft nur
 * die Geometrie (`runAuditGeometry`) und die Pixelregeln stehen als
 * `capability_missing` im Bericht, nie als bestanden.
 */

import type * as VisualWasm from "@casoon/visual-wasm";

import { flatParent } from "./collect.ts";
import { istOptischVerborgen, parseColor } from "./rendering.ts";
import type { Report, Summary } from "./report.ts";

/** Das geladene Modul `@casoon/visual-wasm` (initialisiert). */
export type VisualModule = Pick<typeof VisualWasm, "VisualScan" | "runAuditGeometry">;

/** Ein Screenshot als rohes RGBA8 in Gerätepixeln. */
export interface VisualScreenshot {
  width: number;
  height: number;
  rgba: Uint8Array | Uint8ClampedArray;
}

/**
 * Was ein Host als Screenshot liefern darf. Ein `Blob`, eine `data:`-URL (so
 * liefert `chrome.tabs.captureVisibleTab`) oder ein `ImageBitmap` wird über ein
 * `OffscreenCanvas` in RGBA gewandelt; verseuchte Quellen werfen dabei.
 */
export type ScreenshotSource = VisualScreenshot | Blob | ImageBitmap | string;

export interface VisualOptions {
  /**
   * Liefert den Screenshot des sichtbaren Bereichs, genau wie die Seite ihn
   * jetzt zeigt. `null` oder ein Fehler heißt: kein Screenshot. Ohne diese
   * Funktion läuft nur die Geometrie.
   */
  screenshot?: () => ScreenshotSource | null | Promise<ScreenshotSource | null>;
  /** Sprache der Meldungen, `"en"` (Vorgabe) oder `"de"`. */
  locale?: "en" | "de";
}

/** Bits der Flag-Spalte, passend zur Tabelle in `@casoon/visual-wasm`. */
const F_TEXT = 0x001;
const F_INTERACTIVE = 0x002;
const F_IMAGE = 0x004;
const F_FIXED = 0x008;
const F_CLIPS = 0x010;
const F_TWO_DIM = 0x020;

// Die Auswahl folgt `crates/visual-audit/xtask/collect.mjs`, mit dem die Regeln
// kalibriert sind.
const UEBERGANGEN = new Set(
  "script style noscript template head meta link title br wbr".split(" "),
);
const BILD_TAGS = new Set(["img", "video", "canvas", "iframe", "embed", "object"]);
/** Inhalt, für den 1.4.10 waagerechtes Scrollen zulässt. */
const ZWEI_D = new Set(["table", "svg", "canvas", "video", "iframe", "object", "embed", "map"]);
const INTERAKTIV_ROLLEN = new Set([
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
  "textbox",
  "combobox",
  "searchbox",
]);
/** Karussells zeigen Folien absichtlich angeschnitten. */
const KARUSSELL = /swiper|slick|carousel|slider|splide|glide|marquee|ticker|scroll-container/i;

/** Die Spalten, die über die WASM-Grenze gehen. */
export interface VisualColumns {
  /**
   * Arena-Index des Elements als Text — darüber löst die Oberfläche das Element
   * auf. Textzeilen hängen `::text`, `::text#2`, … an; im Bericht von
   * `runVisual` steht wieder der Index allein.
   */
  nodeIds: string[];
  parentIdx: Int32Array;
  rectsXywh: Float32Array;
  flags: Uint16Array;
  textColors: Int32Array;
  /** Schriftgröße je Box in CSS-Pixeln, `0` = unbekannt. */
  fontSizes: Float32Array;
  /** Je Box: Anzahl der Treffer in `topNodeIdx`, `-1` = kein Treffertest. Leer, wenn keine Daten. */
  topNodeCounts: Int32Array;
  /** Die obersten Knoten je Box (Indizes in `nodeIds`), in Boxreihenfolge aneinandergehängt. */
  topNodeIdx: Int32Array;
}

/** Ein Kasten in Fensterkoordinaten. */
interface Kasten {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Ein Vorfahre, der beschneidet oder scrollt; `kuerzt`: nur der sichtbare Teil zählt. */
interface Beschneider {
  kasten: Kasten;
  kuerzt: boolean;
}

function schneiden(a: Kasten, b: Kasten): Kasten | null {
  const x = Math.max(a.x, b.x);
  const y = Math.max(a.y, b.y);
  const width = Math.min(a.x + a.width, b.x + b.width) - x;
  const height = Math.min(a.y + a.height, b.y + b.height) - y;
  return width > 0 && height > 0 ? { x, y, width, height } : null;
}

function istDatentabelle(el: Element | null): boolean {
  return el !== null && !/^(presentation|none)$/.test(el.getAttribute("role") ?? "");
}

function istInteraktiv(el: Element): boolean {
  const name = el.localName;
  if (name === "a" || name === "area") return el.hasAttribute("href");
  if (name === "input") {
    return (el as HTMLInputElement).type !== "hidden" && !el.hasAttribute("disabled");
  }
  if (name === "button" || name === "select" || name === "textarea") {
    return !el.hasAttribute("disabled");
  }
  if (name === "summary") return true;
  if (INTERAKTIV_ROLLEN.has(el.getAttribute("role") ?? "")) return true;
  const editierbar = el.getAttribute("contenteditable");
  if (editierbar !== null && editierbar !== "false") return true;
  const tabindex = el.getAttribute("tabindex");
  return tabindex !== null && Number(tabindex) >= 0 && el.matches("[onclick], [role]");
}

function istSichtbar(el: Element, stil: CSSStyleDeclaration): boolean {
  if (stil.visibility === "hidden" || stil.visibility === "collapse") return false;
  if (typeof el.checkVisibility !== "function") return true;
  return el.checkVisibility({
    opacityProperty: true,
    visibilityProperty: true,
    contentVisibilityAuto: true,
  });
}

/** Der Beschneider, den `el` für seinen Inhalt bildet, oder `null`. */
function beschneider(el: Element, win: Window): Beschneider | null {
  const stil = win.getComputedStyle(el);
  const verdeckt = (v: string) => v === "hidden" || v === "clip";
  const scrollt = (v: string) => v === "auto" || v === "scroll";
  const x = verdeckt(stil.overflowX) || scrollt(stil.overflowX);
  const y = verdeckt(stil.overflowY) || scrollt(stil.overflowY);
  if (!x && !y) return null;
  if (el.localName === "body" || el.localName === "html") {
    // Die Seite scrollt nicht waagerecht; nur diese Achse zählt.
    if (!verdeckt(stil.overflowX)) return null;
    return { kasten: { x: 0, y: -1e5, width: win.innerWidth, height: 2e5 }, kuerzt: true };
  }
  const r = el.getBoundingClientRect();
  const kasten = {
    x: r.left + el.clientLeft,
    y: r.top + el.clientTop,
    width: el.clientWidth,
    height: el.clientHeight,
  };
  // Nur die x-Achse: nach unten geht nichts verloren.
  if (x && !y) return { kasten: { ...kasten, y: -1e5, height: 2e5 }, kuerzt: true };
  const gewollt =
    stil.textOverflow === "ellipsis" ||
    !["", "none"].includes(stil.getPropertyValue("-webkit-line-clamp"));
  const karussell =
    KARUSSELL.test(`${el.localName} ${el.getAttribute("class") ?? ""}`) ||
    el.getAttribute("aria-roledescription") === "carousel";
  return {
    kasten,
    kuerzt: scrollt(stil.overflowX) || scrollt(stil.overflowY) || gewollt || karussell,
  };
}

/**
 * Die Zeilen des eigenen Texts: je Zeile die Hülle der Textfragmente. Eine Hülle
 * über mehrere Zeilen überlappte, was in der Lücke eines Umbruchs steht.
 */
function textZeilen(el: Element, stil: CSSStyleDeclaration): Kasten[] {
  const stuecke: Kasten[] = [];
  let range: Range | undefined;
  for (const k of el.childNodes) {
    if (k.nodeType !== 3 || !/\S/.test(k.textContent ?? "")) continue;
    range ??= el.ownerDocument.createRange();
    range.selectNodeContents(k);
    for (const r of range.getClientRects()) {
      if (r.width >= 0.5 && r.height >= 0.5) {
        stuecke.push({ x: r.left, y: r.top, width: r.width, height: r.height });
      }
    }
  }
  stuecke.sort((a, b) => a.y - b.y || a.x - b.x);
  const zeilen: Kasten[] = [];
  for (const s of stuecke) {
    const z = zeilen.find(
      (z) =>
        Math.min(z.y + z.height, s.y + s.height) - Math.max(z.y, s.y) >
        0.5 * Math.min(z.height, s.height),
    );
    if (z === undefined) {
      zeilen.push({ ...s });
      continue;
    }
    const rechts = Math.max(z.x + z.width, s.x + s.width);
    const unten = Math.max(z.y + z.height, s.y + s.height);
    z.x = Math.min(z.x, s.x);
    z.y = Math.min(z.y, s.y);
    z.width = rechts - z.x;
    z.height = unten - z.y;
  }
  // Range-Rechtecke sind die Schriftbox; auf 1,2 em um die Mitte begrenzt,
  // nähern sie sich der Tinte.
  const grenze = 1.2 * Number.parseFloat(stil.fontSize);
  return zeilen.map((z) =>
    z.height > grenze ? { ...z, y: z.y + (z.height - grenze) / 2, height: grenze } : z,
  );
}

/**
 * Hebt die Spalten für die visuelle Prüfung aus dem Dokument.
 *
 * Boxen haben Bedienelemente, Bilder, fixierte und beschneidende Elemente sowie
 * jede Textzeile — auch außerhalb des Fensters, sonst sähe
 * `visual/viewport-overflow` nichts. Koordinaten sind die des Fensters
 * (`getBoundingClientRect`), der Ursprung des Screenshots liegt also bei
 * `(0, 0)`. `idToElement` steht in Baumreihenfolge.
 */
export function collectVisual(idToElement: Map<number, Element>, win: Window): VisualColumns {
  const vw = win.innerWidth;
  const vh = win.innerHeight;

  const nodeIds: string[] = [];
  const rects: number[] = [];
  const flags: number[] = [];
  const colors: number[] = [];
  const fontSizes: number[] = [];
  const boxEl: Element[] = [];
  const parents: number[] = [];
  const indexOf = new Map<Element, number>();
  // Die tiefste Box, unter der die Kinder eines Elements stehen.
  const anker = new Map<Element, number>();
  const ausgelassen = new Set<Element>();
  const feststehend = new Set<Element>();
  const merkliste = new Map<Element, Beschneider | null>();

  const beschneiderUeber = (von: Element | null): Beschneider[] => {
    const liste: Beschneider[] = [];
    for (let cur = von; cur !== null; cur = flatParent(cur)) {
      let b = merkliste.get(cur);
      if (b === undefined) {
        b = beschneider(cur, win);
        merkliste.set(cur, b);
      }
      if (b !== null) liste.push(b);
    }
    return liste;
  };

  for (const [id, el] of idToElement) {
    const eltern = flatParent(el);
    const ln = el.localName;
    if (UEBERGANGEN.has(ln) || (eltern !== null && ausgelassen.has(eltern))) {
      ausgelassen.add(el);
      continue;
    }
    const stil = win.getComputedStyle(el);
    const contents = stil.display === "contents";
    if (stil.display === "none" || (!contents && el.getClientRects().length === 0)) {
      ausgelassen.add(el);
      continue;
    }
    const bb = contents ? null : el.getBoundingClientRect();
    // Nur für Screenreader da, samt Inhalt.
    if (
      bb !== null &&
      (((stil.overflowX === "hidden" || stil.overflowX === "clip") &&
        (bb.width <= 2 || bb.height <= 2)) ||
        istOptischVerborgen(stil, el))
    ) {
      ausgelassen.add(el);
      continue;
    }

    let hier = eltern === null ? -1 : (anker.get(eltern) ?? -1);
    const selbstFest = stil.position === "fixed" || stil.position === "sticky";
    const stehtFest = selbstFest || (eltern !== null && feststehend.has(eltern));
    if (stehtFest) feststehend.add(el);
    if (bb === null || !istSichtbar(el, stil)) {
      anker.set(el, hier);
      continue;
    }

    const interaktiv = istInteraktiv(el);
    const bild = BILD_TAGS.has(ln) && bb.width * bb.height > 0;
    const verdeckt = (v: string) => v === "hidden" || v === "clip";
    // Ellipsen und Zeilenbegrenzung sind gewollte Kürzungen, kein Beschneiden.
    const gewollt =
      stil.textOverflow === "ellipsis" ||
      !["", "none"].includes(stil.getPropertyValue("-webkit-line-clamp"));
    const beschneidet = verdeckt(stil.overflowX) && verdeckt(stil.overflowY) && !gewollt;
    const zeilen = textZeilen(el, stil);
    const tabelle = el.closest("table");
    const zweiD =
      (ZWEI_D.has(ln) && (ln !== "table" || istDatentabelle(el))) || istDatentabelle(tabelle);

    // Halbdurchsichtiger oder nicht lesbarer Text: unbekannt, nie geraten.
    const farbe = parseColor(stil.webkitTextFillColor || stil.color);
    const textfarbe = farbe !== 0 && (farbe & 0xff) === 0xff ? (farbe >>> 8) & 0xffffff : -1;
    const schrift = Number.parseFloat(stil.fontSize) || 0;

    const box = (nodeId: string, k: Kasten, f: number): void => {
      if (!indexOf.has(el)) indexOf.set(el, nodeIds.length);
      parents.push(hier);
      hier = nodeIds.length;
      nodeIds.push(nodeId);
      boxEl.push(el);
      rects.push(k.x, k.y, k.width, k.height);
      flags.push(f | (stehtFest ? F_FIXED : 0) | (zweiD ? F_TWO_DIM : 0));
      colors.push(textfarbe);
      fontSizes.push(schrift);
    };
    // Links oder über dem Dokument, nicht bloß weggescrollt.
    const imDokument = (k: Kasten) =>
      k.x + k.width + win.scrollX > 0 && k.y + k.height + win.scrollY > 0;

    const wurzel = ln === "html" || ln === "body";
    if (!wurzel && (interaktiv || bild || stehtFest || beschneidet)) {
      // Die Beschneidungskante ist die Padding-Box.
      let k: Kasten = beschneidet
        ? {
            x: bb.left + el.clientLeft,
            y: bb.top + el.clientTop,
            width: el.clientWidth,
            height: el.clientHeight,
          }
        : { x: bb.x, y: bb.y, width: bb.width, height: bb.height };
      const ueber = beschneiderUeber(eltern);
      if (k.width > 0 && k.height > 0 && ueber.every((b) => schneiden(k, b.kasten) !== null)) {
        for (const b of ueber) if (b.kuerzt) k = schneiden(k, b.kasten) ?? k;
        let f = 0;
        if (beschneidet) f |= F_CLIPS | (zeilen.length > 0 ? F_TEXT : 0);
        if (interaktiv) f |= F_INTERACTIVE;
        if (bild) f |= F_IMAGE;
        if (imDokument(k)) box(String(id), k, f);
      }
    }

    if (zeilen.length > 0) {
      const ueber = beschneiderUeber(el);
      // Ganz verborgener Text ist kein Verlust; ist eine Zeile zu sehen, zählen
      // alle — die verborgenen sind der Befund.
      const eineSichtbar = zeilen.some((z) => ueber.every((b) => schneiden(z, b.kasten) !== null));
      zeilen.forEach((zeile, n) => {
        if (!eineSichtbar) return;
        let k: Kasten | null = zeile;
        for (const b of ueber) if (b.kuerzt) k &&= schneiden(k, b.kasten);
        if (k === null || !imDokument(k)) return;
        box(n === 0 ? `${id}::text` : `${id}::text#${n + 1}`, k, F_TEXT);
      });
    }
    anker.set(el, hier);
  }

  const parentIdx = Int32Array.from(parents);

  // Paint-Reihenfolge für `visual/fixed-obscures-content`: Wer liegt an fünf
  // Punkten jeder Text-/Bedienbox obenauf? Feste Boxen und Boxen anderer Art
  // bekommen keinen Treffertest (-1).
  const counts = new Int32Array(nodeIds.length).fill(-1);
  const hits: number[] = [];
  for (let i = 0; i < nodeIds.length; i++) {
    const f = flags[i] ?? 0;
    if ((f & F_FIXED) !== 0 || (f & (F_TEXT | F_INTERACTIVE)) === 0) continue;
    const el = boxEl[i] as Element;
    const x0 = Math.max(rects[4 * i] as number, 0);
    const y0 = Math.max(rects[4 * i + 1] as number, 0);
    const x1 = Math.min((rects[4 * i] as number) + (rects[4 * i + 2] as number), vw);
    const y1 = Math.min((rects[4 * i + 1] as number) + (rects[4 * i + 3] as number), vh);
    const w = x1 - x0;
    const h = y1 - y0;
    if (!(w > 0 && h > 0)) continue;
    const root = el.getRootNode() as Document | ShadowRoot;
    if (typeof root.elementsFromPoint !== "function") continue;
    const inset = Math.min(2, w / 4, h / 4);
    const punkte: [number, number][] = [
      [x0 + w / 2, y0 + h / 2],
      [x0 + inset, y0 + inset],
      [x1 - inset, y0 + inset],
      [x0 + inset, y1 - inset],
      [x1 - inset, y1 - inset],
    ];
    const gefunden = new Set<number>();
    for (const [x, y] of punkte) {
      let cur: Element | null = root.elementsFromPoint(x, y)[0] ?? null;
      while (cur !== null) {
        const k = indexOf.get(cur);
        if (k !== undefined) {
          gefunden.add(k);
          break;
        }
        cur = flatParent(cur);
      }
    }
    counts[i] = gefunden.size;
    hits.push(...gefunden);
  }

  return {
    nodeIds,
    parentIdx,
    rectsXywh: Float32Array.from(rects),
    flags: Uint16Array.from(flags),
    textColors: Int32Array.from(colors),
    fontSizes: Float32Array.from(fontSizes),
    topNodeCounts: counts,
    topNodeIdx: Int32Array.from(hits),
  };
}

function istRgba(q: ScreenshotSource): q is VisualScreenshot {
  return typeof q === "object" && q !== null && "rgba" in q && "width" in q;
}

/** Wandelt eine Screenshot-Quelle in rohes RGBA. Wirft bei verseuchter oder unlesbarer Quelle. */
export async function toRgba(quelle: ScreenshotSource): Promise<VisualScreenshot> {
  if (istRgba(quelle)) return quelle;

  let bitmap: ImageBitmap;
  if (typeof quelle === "string") {
    const antwort = await fetch(quelle);
    bitmap = await createImageBitmap(await antwort.blob());
  } else if (quelle instanceof Blob) {
    bitmap = await createImageBitmap(quelle);
  } else {
    bitmap = quelle;
  }
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (ctx === null) throw new Error("no 2d context for the screenshot");
  ctx.drawImage(bitmap, 0, 0);
  const data = ctx.getImageData(0, 0, bitmap.width, bitmap.height);
  return { width: data.width, height: data.height, rgba: new Uint8Array(data.data.buffer) };
}

/** Das Ergebnis der visuellen Prüfung eines Dokuments. */
export interface VisualRun {
  report: Report;
  /** `true`, wenn die Pixelregeln liefen; sonst nur Geometrie. */
  withScreenshot: boolean;
  /** Warum kein Screenshot da war, soweit er angefordert wurde und scheiterte. */
  screenshotError?: string;
  boxes: number;
}

/** Befunde an Textzeilen gelten dem Element: der Ort ist wieder sein Arena-Index. */
function amElement(report: Report): Report {
  for (const f of report.findings) {
    if (f.location?.node !== undefined) f.location.node = f.location.node.split("::")[0];
  }
  return report;
}

/**
 * Läuft die visuelle Prüfung für ein Dokument.
 *
 * Mit Screenshot: Pixel- und Geometrieregeln. Ohne — oder wenn er sich nicht in
 * RGBA wandeln lässt — nur die Geometrie; die Pixelregeln stehen dann als
 * `capability_missing` im Bericht.
 */
export async function runVisual(
  idToElement: Map<number, Element>,
  win: Window,
  modul: VisualModule,
  options: VisualOptions = {},
): Promise<VisualRun> {
  const cols = collectVisual(idToElement, win);
  const vw = win.innerWidth;
  const vh = win.innerHeight;
  const args = [
    cols.nodeIds,
    cols.parentIdx,
    cols.rectsXywh,
    cols.flags,
    cols.textColors,
    cols.topNodeCounts,
    cols.topNodeIdx,
    options.locale,
    cols.fontSizes,
  ] as const;

  let shot: VisualScreenshot | null = null;
  let screenshotError: string | undefined;
  if (options.screenshot !== undefined) {
    try {
      const quelle = await options.screenshot();
      if (quelle !== null) shot = await toRgba(quelle);
    } catch (fehler) {
      screenshotError = String((fehler as Error)?.message ?? fehler).slice(0, 200);
    }
  }

  if (shot === null) {
    // Die Typen des installierten `@casoon/visual-wasm` 0.1.0 kennen die letzte
    // Spalte noch nicht; diese Version übergeht sie.
    const geometrie = modul.runAuditGeometry as (...a: unknown[]) => Report;
    const report = amElement(geometrie(0, 0, vw, vh, ...args));
    return { report, withScreenshot: false, screenshotError, boxes: cols.nodeIds.length };
  }

  // Das Verhältnis folgt dem Bild, nicht `devicePixelRatio`: Der Screenshot ist
  // das, was die Pixelregeln lesen, und er kann gezoomt oder skaliert sein.
  const scan = new modul.VisualScan(
    shot.width,
    shot.height,
    shot.width / vw,
    new Uint8Array(shot.rgba.buffer, shot.rgba.byteOffset, shot.rgba.byteLength),
  );
  try {
    const pruefe = scan.runAudit.bind(scan) as (...a: unknown[]) => Report;
    const report = amElement(pruefe(0, 0, vw, vh, ...args));
    return { report, withScreenshot: true, boxes: cols.nodeIds.length };
  } finally {
    scan.free();
  }
}

const SUMMARY_KEYS: (keyof Summary)[] = [
  "fail",
  "review",
  "pass",
  "untested",
  "critical",
  "high",
  "medium",
  "low",
  "rules_not_run",
];

/** Hängt den visuellen Bericht an den Regelbericht; die Zusammenfassung wird addiert. */
export function mergeReports(base: Report, visual: Report): Report {
  const summary = { ...base.summary };
  for (const k of SUMMARY_KEYS) summary[k] += visual.summary[k] ?? 0;
  // `a11y-report` lässt leere Listen weg.
  const inputs = [...(base.inputs ?? []), ...(visual.inputs ?? [])];
  return {
    ...base,
    findings: [...base.findings, ...visual.findings],
    rule_runs: [...(base.rule_runs ?? []), ...(visual.rule_runs ?? [])],
    ...(inputs.length > 0 && { inputs }),
    summary,
  };
}
