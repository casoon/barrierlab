#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 CASOON
// SPDX-License-Identifier: MIT
//
// Entwicklerwerkzeug, nicht Teil des veröffentlichten Crates: rendert eine
// Seite in Chromium und schreibt, was `visual_audit` braucht — einen
// Screenshot (PNG) und die Layout-Boxen (`VisualBox` als JSON).
//
//   node collect.mjs <url|datei> --out DIR --name STEM \
//        [--viewport 320x640,1280x800] [--dpr 1] [--chromium PFAD] [--settle MS]
// (Browser: $CHROME, Vorgabe Google Chrome unter macOS.)
//
// Je Viewport entstehen `DIR/STEM.<BxH>[@2x].png` und `….boxes.json`.
// Keine Abhängigkeiten; braucht Node >= 22 (eingebautes WebSocket) und
// Chromium. Gesprochen wird das DevTools-Protokoll direkt.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

// ---------------------------------------------------------------- Aufruf ---

function parseArgs(argv) {
  const args = { viewports: ["1280x800"], dpr: 1, settle: 800, chromium: process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" };
  const rest = [];
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    const next = () => argv[++i];
    if (a === "--out") args.out = next();
    else if (a === "--name") args.name = next();
    else if (a === "--viewport") args.viewports = next().split(",");
    else if (a === "--dpr") args.dpr = Number(next());
    else if (a === "--settle") args.settle = Number(next());
    else if (a === "--chromium") args.chromium = next();
    else if (a === "--eval") args.eval = next(); // Ausdruck im Seitenkontext; Ergebnis auf stdout
    else rest.push(a);
  }
  if (rest.length !== 1 || !args.out || !args.name) {
    console.error("usage: collect.mjs <url|file> --out DIR --name STEM [--viewport WxH,...] [--dpr N]");
    process.exit(2);
  }
  if (!existsSync(args.chromium)) {
    console.error(`browser not found: ${args.chromium}; set CHROME or pass --chromium PATH`);
    process.exit(2);
  }
  args.target = /^[a-z][a-z0-9+.-]*:/i.test(rest[0]) ? rest[0] : pathToFileURL(resolve(rest[0])).href;
  return args;
}

// ------------------------------------------------------------------- CDP ---

class Cdp {
  constructor(ws) {
    this.ws = ws;
    this.id = 0;
    this.pending = new Map();
    this.listeners = [];
    ws.addEventListener("message", (e) => {
      const m = JSON.parse(e.data);
      if (m.id && this.pending.has(m.id)) {
        const { resolve, reject } = this.pending.get(m.id);
        this.pending.delete(m.id);
        m.error ? reject(new Error(`${m.error.message} (${JSON.stringify(m.error.data ?? "")})`)) : resolve(m.result);
      } else if (m.method) {
        this.listeners.forEach((l) => l(m));
      }
    });
  }
  send(method, params = {}, sessionId) {
    const id = ++this.id;
    this.ws.send(JSON.stringify({ id, method, params, sessionId }));
    return new Promise((resolve, reject) => this.pending.set(id, { resolve, reject }));
  }
  once(method, sessionId, ms) {
    return new Promise((resolve) => {
      const t = setTimeout(() => resolve(null), ms);
      const l = (m) => {
        if (m.method === method && m.sessionId === sessionId) {
          clearTimeout(t);
          this.listeners = this.listeners.filter((x) => x !== l);
          resolve(m.params);
        }
      };
      this.listeners.push(l);
    });
  }
}

async function launch(chromium) {
  const dir = mkdtempSync(join(tmpdir(), "visual-audit-"));
  const child = spawn(
    chromium,
    [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${dir}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--hide-scrollbars",
      "--force-color-profile=srgb",
      "--disable-background-networking",
      "about:blank",
    ],
    { stdio: "ignore" },
  );
  // Port 0: Chromium sucht sich einen freien und schreibt ihn in DevToolsActivePort.
  let version;
  for (let i = 0; i < 150 && !version; i++) {
    try {
      const [port] = readFileSync(join(dir, "DevToolsActivePort"), "utf8").split("\n");
      version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
    } catch {
      await new Promise((r) => setTimeout(r, 100));
    }
  }
  if (!version) throw new Error("Chromium did not start");
  const ws = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((res, rej) => {
    ws.addEventListener("open", res, { once: true });
    ws.addEventListener("error", rej, { once: true });
  });
  const close = async () => {
    try { ws.close(); } catch {}
    const exited = new Promise((r) => child.once("exit", r));
    child.kill("SIGKILL");
    await exited;
    rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  };
  return { cdp: new Cdp(ws), close };
}

// ------------------------------------------------------- Sammler (Seite) ---
// Läuft im Browser. Ergebnis: { scroll_width, scroll_height, boxes: [...] }.
// Jede Entscheidung, die das Rohmodell verlässt, ist hier kommentiert.

function collectInPage() {
  const SKIP = new Set(["SCRIPT", "STYLE", "NOSCRIPT", "TEMPLATE", "HEAD", "META", "LINK", "TITLE", "BR", "WBR"]);
  const INTERACTIVE_ROLES = new Set([
    "button", "link", "checkbox", "radio", "tab", "menuitem", "menuitemcheckbox", "menuitemradio",
    "switch", "option", "slider", "spinbutton", "textbox", "combobox", "searchbox",
  ]);
  // Inhalt, für den 1.4.10 waagerechtes Scrollen zulässt.
  const TWO_D = new Set(["TABLE", "SVG", "CANVAS", "VIDEO", "IFRAME", "OBJECT", "EMBED", "MAP"]);

  const boxes = [];
  const boxEls = []; // das Element zu jeder Box, gleicher Index
  const elId = new Map(); // Element -> Kennung seiner (ersten) Box
  const nameCount = new Map();
  const cs = (el) => getComputedStyle(el);

  const rectOf = (r) => ({ x: r.left, y: r.top, width: r.width, height: r.height });
  const intersects = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
  const clipRect = (a, b) => {
    const x = Math.max(a.x, b.x), y = Math.max(a.y, b.y);
    const x2 = Math.min(a.x + a.width, b.x + b.width), y2 = Math.min(a.y + a.height, b.y + b.height);
    return x2 > x && y2 > y ? { x, y, width: x2 - x, height: y2 - y } : null;
  };

  // Pfad bis zum nächsten eindeutigen `id`, auch über Shadow-Grenzen hinweg
  // (`/` trennt Host und Shadow-Inhalt).
  function selectorOf(el) {
    const parts = [];
    for (let e = el; e && e.nodeType === 1; ) {
      let seg = e.localName;
      if (e.id && /^[A-Za-z][\w-]*$/.test(e.id) && e.getRootNode().querySelectorAll(`#${e.id}`).length === 1 && e.getRootNode() === document) {
        parts.unshift(`${seg}#${e.id}`);
        break;
      }
      const p = e.parentNode;
      if (p && p.children) {
        const same = [...p.children].filter((c) => c.localName === e.localName);
        if (same.length > 1) seg += `:nth-of-type(${same.indexOf(e) + 1})`;
      }
      parts.unshift(seg);
      if (e.parentElement) e = e.parentElement;
      else if (e.getRootNode() instanceof ShadowRoot) {
        parts.unshift("/");
        e = e.getRootNode().host;
      } else break;
    }
    return parts.join(">").replace(/>\/>/g, "/");
  }

  const usedIds = new Set();
  function uniqueId(el) {
    let id = selectorOf(el);
    for (let n = 2; usedIds.has(id); n++) id = `${selectorOf(el)}~${n}`;
    usedIds.add(id);
    return id;
  }

  function color(str) {
    const m = str.match(/rgba?\(([^)]+)\)/);
    if (!m) return null;
    const v = m[1].split(/[ ,/]+/).filter(Boolean).map(Number);
    return { r: Math.round(v[0]), g: Math.round(v[1]), b: Math.round(v[2]), a: Math.round((v[3] ?? 1) * 255) };
  }

  function isInteractive(el) {
    const t = el.localName;
    if (t === "a" || t === "area") return el.hasAttribute("href");
    if (t === "input") return el.type !== "hidden" && !el.disabled;
    if (t === "button" || t === "select" || t === "textarea") return !el.disabled;
    if (t === "summary") return true;
    const role = el.getAttribute("role");
    if (role && INTERACTIVE_ROLES.has(role)) return true;
    if (el.isContentEditable && el.getAttribute("contenteditable") !== null) return true;
    const ti = el.getAttribute("tabindex");
    return ti !== null && Number(ti) >= 0 && el.matches("[onclick], [role]");
  }

  function visible(el) {
    return el.checkVisibility({ opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true });
  }

  // Karussells zeigen Folien absichtlich angeschnitten (Kalibrierung: tagesschau,
  // spiegel). Als Beschneider bleiben sie (sonst meldet der Überlauf bei 320 px
  // fälschlich), ihr Inhalt zählt aber nur im sichtbaren Teil.
  const carouselLike = (e) =>
    /swiper|slick|carousel|slider|splide|glide|marquee|ticker|scroll-container/i.test(`${e.localName} ${e.getAttribute("class") ?? ""}`) ||
    e.getAttribute("aria-roledescription") === "carousel";

  // Die sichtbaren Ränder aller beschneidenden oder scrollenden Vorfahren.
  function clippers(el, includeSelf = false) {
    const out = [];
    for (let p = includeSelf ? el : el.parentElement; p; p = p.parentElement) {
      const s = cs(p);
      const hidden = (v) => v === "hidden" || v === "clip";
      const scroll = (v) => v === "auto" || v === "scroll";
      const clipsX = hidden(s.overflowX) || scroll(s.overflowX);
      const clipsY = hidden(s.overflowY) || scroll(s.overflowY);
      if (!clipsX && !clipsY) continue;
      if (p === document.body || p === document.documentElement) {
        // `overflow-x: hidden` an html/body beschneidet an der Fensterbreite: die Seite
        // scrollt nicht waagerecht (Kalibrierung: apple, heise). Nur diese Achse zählt.
        if (hidden(s.overflowX)) out.push({ box: { x: 0, y: -1e5, width: window.innerWidth, height: 2e5 }, scrolls: true });
        continue;
      }
      const r = p.getBoundingClientRect();
      const box = { x: r.left + p.clientLeft, y: r.top + p.clientTop, width: p.clientWidth, height: p.clientHeight };
      if (clipsX && !clipsY) {
        // Nur die x-Achse beschneidet (`overflow-x: clip`, y sichtbar): Inhalt rechts davon
        // ist weg, nach unten nicht (Kalibrierung: apple).
        out.push({ box: { ...box, y: -1e5, height: 2e5 }, scrolls: true });
        continue;
      }
      // Ellipse und Zeilenbegrenzung kürzen mit Absicht: nur der sichtbare Teil zählt.
      const intentional = s.textOverflow === "ellipsis" || s.getPropertyValue("-webkit-line-clamp") !== "none";
      out.push({ box, scrolls: scroll(s.overflowX) || scroll(s.overflowY) || intentional || carouselLike(p) });
    }
    return out;
  }

  // Die Zeilen des eigenen Textes eines Elements: je Zeile die Hülle der
  // Textfragmente. Eine Hülle über mehrere Zeilen würde Geschwister
  // überlappen, die in der Lücke einer umbrochenen Zeile stehen.
  function ownTextLines(el) {
    const rects = [];
    const range = document.createRange();
    for (const n of el.childNodes) {
      if (n.nodeType !== 3 || !/\S/.test(n.data)) continue;
      range.selectNodeContents(n);
      for (const r of range.getClientRects()) {
        if (r.width >= 0.5 && r.height >= 0.5) rects.push({ x0: r.left, y0: r.top, x1: r.right, y1: r.bottom });
      }
    }
    rects.sort((p, q) => p.y0 - q.y0 || p.x0 - q.x0);
    const lines = [];
    for (const r of rects) {
      const l = lines.find((l) => Math.min(l.y1, r.y1) - Math.max(l.y0, r.y0) > 0.5 * Math.min(l.y1 - l.y0, r.y1 - r.y0));
      if (l) {
        l.x0 = Math.min(l.x0, r.x0); l.y0 = Math.min(l.y0, r.y0);
        l.x1 = Math.max(l.x1, r.x1); l.y1 = Math.max(l.y1, r.y1);
      } else lines.push({ ...r });
    }
    // Range-Rechtecke sind die Schriftbox (Ascent+Descent); bei Schriften mit
    // großem Zeilenspiel (Noto Sans: ~1,75 em) überlappen sie sichtbar getrennte
    // Zeilen. Auf 1,2 em um die Mitte begrenzt, nähert sich die Box der Tinte.
    const cap = 1.2 * parseFloat(cs(el).fontSize);
    return lines.map((l) => {
      const h = l.y1 - l.y0;
      const y = h > cap ? l.y0 + (h - cap) / 2 : l.y0;
      return { x: l.x0, y, width: l.x1 - l.x0, height: Math.min(h, cap) };
    });
  }

  function inRunningText(el, s) {
    if (s.display !== "inline") return false;
    const p = el.parentElement;
    if (!p) return false;
    for (const n of p.childNodes) {
      if (n.nodeType === 3 && /\p{L}{2,}/u.test(n.data)) return true;
    }
    return false;
  }

  // Ergibt Eltern-Kennung für Kinder; `anchor` ist die tiefste ausgegebene Box.
  function walk(el, anchor, inFixed = false) {
    if (SKIP.has(el.tagName)) return;
    const s = cs(el);
    if (s.display === "none") return;
    const contents = s.display === "contents";
    const rects = contents ? [] : el.getClientRects();
    if (!contents && rects.length === 0) return;
    const bb = contents ? null : el.getBoundingClientRect();
    const ok = !contents && visible(el);

    // Nur für Screenreader da: ein-Pixel-Container, die ihren Inhalt beschneiden.
    if (bb && (s.overflowX === "hidden" || s.overflowX === "clip") && (bb.width <= 2 || bb.height <= 2)) return;

    let here = anchor;
    const id = uniqueId(el);
    const dataTable = (t) => !!t && !/^(presentation|none)$/.test(t.getAttribute("role") || "");
    const twoD = (TWO_D.has(el.tagName.toUpperCase()) && (el.localName !== "table" || dataTable(el))) || dataTable(el.closest("table"));
    const interactive = ok && isInteractive(el);
    // Eingebettete Rahmen gelten als Bild: ihr Inhalt ist hier nicht einsehbar, sie dürfen aber
    // nicht als „leere Fläche" gelten (Kalibrierung: nytimes, Sperrseite im iframe).
    const image = ok && ["img", "video", "canvas", "iframe", "embed", "object"].includes(el.localName) && bb.width * bb.height > 0;
    const position = s.position;
    const fixedSelf = position === "fixed" || position === "sticky";
    const fixed = ok && (fixedSelf || inFixed); // Nachfahren eines fixierten Elements stehen mit ihm fest
    const bothHidden = (v) => v === "hidden" || v === "clip";
    // Ellipsen und Zeilenbegrenzung sind gewollte Kürzungen, kein Beschneiden.
    const intentional = s.textOverflow === "ellipsis" || s.getPropertyValue("-webkit-line-clamp") !== "none";
    const clips = ok && bothHidden(s.overflowX) && bothHidden(s.overflowY) && !intentional;
    const textLines = ok ? ownTextLines(el) : [];
    const textRect = textLines.length > 0;

    const common = () => {
      const fw = parseInt(s.fontWeight, 10);
      return {
        font_size_px: parseFloat(s.fontSize),
        font_weight: Number.isFinite(fw) ? fw : null,
        text_color: color(s.color),
      };
    };

    // Box des Elements selbst (interaktiv, Bild, fixiert, beschneidend).
    if (interactive || image || fixed || clips) {
      let rect = rectOf(bb);
      if (clips) {
        // Beschneidungskante = Padding-Box.
        rect = { x: bb.left + el.clientLeft, y: bb.top + el.clientTop, width: el.clientWidth, height: el.clientHeight };
      }
      const cl = clippers(el);
      let keep = rect.width > 0 && rect.height > 0;
      for (const c of cl) if (keep && !intersects(rect, c.box)) keep = false; // gar nicht zu sehen
      if (keep) {
        for (const c of cl) if (c.scrolls) rect = clipRect(rect, c.box) ?? rect; // nur der sichtbare Teil
        const inline = s.display.startsWith("inline");
        const running = interactive && inRunningText(el, s);
        const href = el.localName === "a" || el.localName === "area" ? el.getAttribute("href") : null;
        const box = {
          node_id: id,
          parent_id: anchor,
          rect,
          is_text: clips && textRect,
          is_interactive: interactive,
          is_image: image,
          is_fixed_or_sticky: fixed,
          overflow_clips: clips,
          ...common(),
          in_running_text: running,
          inline_level: interactive && inline && !running,
          native_control: false, // nicht ermittelt: braucht den Vergleich mit dem Vorgabestil
          essential: false, // der Browser kennt „wesentlich" nicht
          destination: href && !href.startsWith("#") ? el.href : null,
          two_dimensional: twoD,
        };
        boxes.push(box);
        boxEls.push(el);
        elId.set(el, id);
        here = id;
      }
    }

    // Eigener Text als Boxen, eine je Zeile; jede Zeile hängt an der vorigen,
    // damit Zeilen eines Elements und seine Kinder als verwandt gelten.
    if (textRect) {
      const cl = clippers(el, true);
      // Ganz verborgener Text (Karussell-Folie außerhalb) ist kein Verlust; ist
      // aber irgendeine Zeile zu sehen, zählen alle — die verborgenen sind der Befund.
      const anyVisible = textLines.some((line) => cl.every((c) => intersects(line, c.box)));
      textLines.forEach((line, k) => {
        let rect = line;
        if (!anyVisible) return;
        for (const c of cl) {
          if (!c.scrolls) continue;
          rect = rect && clipRect(rect, c.box); // ganz außerhalb eines scrollenden/gekürzten Bereichs: nicht zu sehen
        }
        if (!rect) return;
        if (rect.x + rect.width <= 0 || rect.y + rect.height <= 0) return;
        const tid = k === 0 ? `${id}::text` : `${id}::text#${k + 1}`;
        boxes.push({
          node_id: tid,
          parent_id: here,
          rect,
          is_text: true,
          is_interactive: false,
          is_image: false,
          is_fixed_or_sticky: fixed,
          overflow_clips: false,
          ...common(),
          in_running_text: false,
          inline_level: false,
          native_control: false,
          essential: false,
          destination: null,
          two_dimensional: twoD,
        });
        boxEls.push(el);
        if (!elId.has(el)) elId.set(el, tid);
        here = tid;
      });
    }

    for (const child of el.children) walk(child, here, inFixed || fixedSelf);
    if (el.shadowRoot) for (const child of el.shadowRoot.children) walk(child, here, inFixed || fixedSelf);
  }

  const root = document.body;
  if (root) for (const child of root.children) walk(child, null);

  // Paint-Reihenfolge per Treffertest: wer liegt an Mitte und vier Ecken der
  // Box (im sichtbaren Ausschnitt) zuoberst? Elemente mit `pointer-events: none`
  // treffen nie; eine solche Schicht erscheint also nicht als Verdecker.
  const vw = window.innerWidth, vh = window.innerHeight;
  const emittedId = (e) => {
    for (; e; e = e.parentElement || (e.getRootNode() instanceof ShadowRoot ? e.getRootNode().host : null)) {
      if (elId.has(e)) return elId.get(e);
    }
    return null;
  };
  boxes.forEach((b, i) => {
    if (b.is_fixed_or_sticky || !(b.is_interactive || b.is_text)) return;
    const r = clipRect(b.rect, { x: 0, y: 0, width: vw, height: vh });
    if (!r) return;
    const inset = Math.min(2, r.width / 4, r.height / 4);
    const pts = [
      [r.x + r.width / 2, r.y + r.height / 2],
      [r.x + inset, r.y + inset], [r.x + r.width - inset, r.y + inset],
      [r.x + inset, r.y + r.height - inset], [r.x + r.width - inset, r.y + r.height - inset],
    ];
    const root = boxEls[i].getRootNode();
    const tops = new Set();
    for (const [x, y] of pts) {
      const hit = root.elementsFromPoint ? root.elementsFromPoint(x, y)[0] : null;
      const id = hit ? emittedId(hit) : null;
      if (id) tops.add(id);
    }
    b.top_nodes = [...tops];
  });
  return {
    scroll_width: document.documentElement.scrollWidth,
    scroll_height: document.documentElement.scrollHeight,
    boxes,
  };
}

// -------------------------------------------------------------- Ablauf ----

async function capture(cdp, sessionId, args, viewport) {
  const [w, h] = viewport.split("x").map(Number);
  const send = (m, p) => cdp.send(m, p, sessionId);
  await send("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: args.dpr, mobile: false });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
  const loaded = cdp.once("Page.loadEventFired", sessionId, 45000);
  await send("Page.navigate", { url: args.target });
  await loaded;
  await send("Runtime.evaluate", { expression: "document.fonts.ready.then(() => true)", awaitPromise: true });
  await new Promise((r) => setTimeout(r, args.settle));
  const res = await send("Runtime.evaluate", {
    expression: `(${collectInPage.toString()})()`,
    returnByValue: true,
  });
  if (res.exceptionDetails) throw new Error(`collector failed: ${res.exceptionDetails.exception?.description}`);
  if (args.eval) {
    const r = await send("Runtime.evaluate", { expression: args.eval, returnByValue: true });
    console.log(JSON.stringify(r.result.value, null, 1));
  }
  const data = res.result.value;
  const shot = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
  const stem = `${args.name}.${w}x${h}${args.dpr !== 1 ? `@${args.dpr}x` : ""}`;
  mkdirSync(args.out, { recursive: true });
  writeFileSync(join(args.out, `${stem}.png`), Buffer.from(shot.data, "base64"));
  const doc = {
    source: args.target.startsWith("file:") ? undefined : args.target,
    collected_on: new Date().toISOString().slice(0, 10),
    viewport: { x: 0, y: 0, width: w, height: h },
    device_pixel_ratio: args.dpr,
    scroll_width: data.scroll_width,
    scroll_height: data.scroll_height,
    boxes: data.boxes,
  };
  writeFileSync(join(args.out, `${stem}.boxes.json`), JSON.stringify(doc) + "\n");
  console.log(`${stem}: ${data.boxes.length} boxes, scrollWidth ${data.scroll_width}`);
}

const args = parseArgs(process.argv.slice(2));
const { cdp, close } = await launch(args.chromium);
try {
  const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
  await cdp.send("Page.enable", {}, sessionId);
  for (const vp of args.viewports) await capture(cdp, sessionId, args, vp);
} finally {
  await close();
}
