import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  collectRendering,
  inhaltstext,
  measureFocus,
  perTabErreichbar,
} from "../src/rendering.ts";
import { scan } from "../src/scan.ts";
import { initWasm } from "./helpers.ts";
import { elements, layoutWindow } from "./layout.ts";

/** Die Spalten und eine Suche nach `id` darin. */
function sammle(html: string, scrollY = 0) {
  const { win, document } = layoutWindow(html);
  Object.defineProperty(win, "scrollY", { value: scrollY });
  const karte = elements(document);
  const spalten = collectRendering(karte, karte.size, win);
  const index = (id: string) => [...karte].find(([, el]) => el.id === id)?.[0] as number;
  return {
    flags: (id: string) => spalten.flags[index(id)] as number,
    bounds: (id: string) => [...spalten.bounds.slice(index(id) * 4, index(id) * 4 + 4)],
  };
}

describe("Rendering-Spalten", () => {
  it("trägt inline und contents in den Flags", () => {
    const s = sammle(`<body><div id="block"></div><span id="inline"></span>
      <div id="contents" style="display: contents"></div></body>`);
    assert.equal(s.flags("block") & 48, 0);
    assert.equal(s.flags("inline") & 48, 16);
    assert.equal(s.flags("contents") & 48, 32);
  });

  it("misst, was die Regeln über Geometrie lesen", () => {
    const s = sammle(`<body>
      <div id="modal" role="dialog" aria-modal="true" data-rect="0,0,0,0"></div>
      <button id="roving" tabindex="-1" data-rect="1,2,10,10"></button>
      <div id="tab" role="tab" tabindex="-1" data-rect="1,2,10,10"></div>
      <a id="link" href="/a" data-rect="1,2,10,10"><img id="bild" data-rect="1,2,40,40"></a>
      <img id="frei" data-rect="1,2,40,40">
      <p id="absatz" data-rect="1,2,40,40">Text</p></body>`);
    assert.deepEqual(s.bounds("modal"), [0, 0, 0, 0]);
    assert.deepEqual(s.bounds("roving"), [1, 2, 10, 10]);
    assert.deepEqual(s.bounds("tab"), [1, 2, 10, 10]);
    assert.deepEqual(s.bounds("bild"), [1, 2, 40, 40]);
    assert.ok(Number.isNaN(s.bounds("frei")[2]));
    assert.ok(Number.isNaN(s.bounds("absatz")[2]));
  });

  it("gibt Kästen in Dokumentkoordinaten", () => {
    // Nach 3000 px Scrollen liegt beides weit über dem Fenster, aber im Dokument.
    const s = sammle(
      `<body><button id="oben" data-rect="5,-2900,30,30"></button>
        <span id="absolut" style="position: absolute" data-rect="5,-2500,100,20">x</span></body>`,
      3000,
    );
    assert.deepEqual(s.bounds("oben"), [5, 100, 30, 30]);
    assert.equal(s.flags("absolut") & 8, 0, "nicht optisch verborgen");
  });
});

/**
 * jsdom kennt keine Pseudo-Elemente. `data-before` und `data-after` geben das
 * berechnete `content`, `data-pseudo` weitere Stilwerte als JSON; ohne Angabe
 * steht dort `none`, wie in Chrome.
 */
function mitPseudos(html: string) {
  const { win, document } = layoutWindow(html);
  const echt = win.getComputedStyle.bind(win);
  const gefragt = new Set<string>();
  win.getComputedStyle = ((el: Element, pseudo?: string) => {
    if (pseudo === undefined) return echt(el);
    gefragt.add(el.id);
    return {
      content: el.getAttribute(pseudo === "::before" ? "data-before" : "data-after") ?? "none",
      display: "inline",
      visibility: "visible",
      textTransform: "none",
      ...JSON.parse(el.getAttribute("data-pseudo") ?? "{}"),
    };
  }) as typeof win.getComputedStyle;
  return { win, document, gefragt };
}

describe("Text aus Pseudo-Elementen", () => {
  const text = (content: string) => {
    const { document } = layoutWindow(`<body><p id="x" data-t="Wert"></p></body>`);
    return inhaltstext(content, document.getElementById("x") as Element);
  };

  it("liest Zeichenketten, attr() und Alternativtext", () => {
    assert.deepEqual(text('" vor "'), { text: " vor ", alt: false });
    assert.deepEqual(text('"a" attr(data-t) attr(fehlt) "b"'), { text: "aWertb", alt: false });
    assert.deepEqual(text('"\\"x\\" \\\\ / \\a y"'), { text: '"x" \\ / \ny', alt: false });
    assert.deepEqual(text('"→" / "weiter"'), { text: "weiter", alt: true });
    assert.deepEqual(text('"→" / ""'), { text: "", alt: true });
    assert.deepEqual(text('counter(n) / "drei"'), { text: "drei", alt: true });
  });

  it("gibt Bildern ohne Alternativtext keinen Text", () => {
    assert.deepEqual(text('url("https://x.example/a)b.png")'), { text: "", alt: false });
    assert.deepEqual(text('url("a.png") / "Logo"'), { text: "Logo", alt: true });
  });

  it("erfindet nichts, wo der Text nicht ermittelbar ist", () => {
    for (const content of [
      "counter(n)",
      '"Nr. " counters(n, ".")',
      "open-quote",
      '"" / counter(n)',
      'attr(data-t, "x")',
      "linear-gradient(rgb(0 0 0 / 0.5), red)",
    ]) {
      assert.equal(text(content), null, content);
    }
  });

  it("misst nur, wo der Text in einen Namen eingeht", () => {
    const { win, document, gefragt } = mitPseudos(`<body><p id="absatz"></p>
      <button id="knopf"><i id="icon"></i><img id="bild"><svg id="svg"></svg></button>
      <label id="label"><input id="feld"></label>
      <div role="tab" id="tab"></div><p id="ziel"></p><nav aria-labelledby="fehlt ziel"></nav>
      <h2 id="weg" style="display: none"><b id="darin"></b></h2></body>`);
    const karte = elements(document);
    collectRendering(karte, karte.size, win);
    assert.deepEqual([...gefragt], ["knopf", "icon", "label", "tab", "ziel"]);
  });

  it("trennt keinen Text, nicht ermittelbar und nicht gemessen", () => {
    const { win, document } = mitPseudos(`<body><p data-before='"x"'></p>
      <a data-before='"x"' data-pseudo='{"textTransform":"uppercase"}'></a>
      <a data-before='"x" / "y"' data-pseudo='{"textTransform":"uppercase","display":"block"}'></a>
      <a data-before="counter(n)"></a><a></a>
      <a data-before='"x"' data-pseudo='{"visibility":"hidden"}'></a>
      <a data-before='"x"' data-pseudo='{"display":"none"}'></a></body>`);
    const karte = elements(document);
    const { before } = collectRendering(karte, karte.size, win);
    assert.deepEqual([...before.flags], [1 | (1 << 3), 1 | 4, 2, 0, 0, 0]);
    assert.deepEqual(before.text, ["x", "y", "", "", "", ""]);
    assert.ok(!before.nodes.includes([...karte].find(([, e]) => e.localName === "p")?.[0] ?? -1));
  });

  it("trägt text-transform in den Flags, nicht unter display: none", () => {
    const s = sammle(`<body><b id="gross" style="text-transform: uppercase"></b>
      <b id="klein" style="text-transform: lowercase"></b>
      <b id="wort" style="text-transform: capitalize"></b><b id="ohne"></b>
      <p style="display: none"><b id="weg" style="text-transform: uppercase"></b></p></body>`);
    assert.deepEqual(
      ["gross", "klein", "wort", "ohne", "weg"].map((id) => s.flags(id) >> 6),
      [1, 2, 3, 0, 0],
    );
  });

  it("erreicht die Regeln, aber nur mit rendering", () => {
    initWasm();
    const { document } = mitPseudos(`<html lang="de"><body>
      <button id="text" data-before='"Schließen"'></button>
      <button id="zaehler" data-before="counter(n)"></button>
      <button id="bild" data-before='url("x.png")'></button></body></html>`);
    const ohneNamen = (rendering: boolean) => {
      const dokument = scan(document.documentElement, { rendering }).documents[0];
      assert.equal(dokument?.renderingError, undefined);
      return dokument?.report.findings
        .filter((f) => f.rule_id === "buttons/name-missing")
        .map((f) => dokument.idToElement.get(Number(f.location.node))?.id);
    };
    assert.deepEqual(ohneNamen(true), ["zaehler", "bild"]);
    assert.deepEqual(ohneNamen(false), ["text", "zaehler", "bild"]);
  });
});

describe("Kästen fixierter Elemente", () => {
  it("lässt Fixiertes über dem Fenster auch nach dem Scrollen außerhalb", () => {
    const s = sammle(
      `<body><a id="sprung" href="#x" style="position: fixed" data-rect="0,-100,80,40">s</a>
        <a id="kopf" href="/" style="position: fixed" data-rect="0,0,80,40">k</a></body>`,
      500,
    );
    assert.deepEqual(s.bounds("sprung"), [0, -100, 80, 40]);
    assert.deepEqual(s.bounds("kopf"), [0, 500, 80, 40]);
  });
});

describe("perTabErreichbar", () => {
  const erreichbar = (html: string) => {
    const { document } = layoutWindow(`<body>${html}</body>`);
    return perTabErreichbar(document.getElementById("x") as Element);
  };

  it("lässt disabled an Formularfeldern vor tabindex gelten", () => {
    assert.equal(erreichbar(`<button id="x" disabled tabindex="0"></button>`), false);
    assert.equal(erreichbar(`<a id="x" href="/" disabled></a>`), true);
  });

  it("kennt fieldset disabled samt Ausnahme für die erste legend", () => {
    assert.equal(erreichbar(`<fieldset disabled><input id="x"></fieldset>`), false);
    assert.equal(
      erreichbar(`<fieldset disabled><legend><input id="x"></legend></fieldset>`),
      true,
    );
    assert.equal(
      erreichbar(`<fieldset disabled><legend></legend><legend><input id="x"></legend></fieldset>`),
      false,
    );
  });

  it("zählt contenteditable und Medien mit Bedienelementen", () => {
    assert.equal(erreichbar(`<div id="x" contenteditable></div>`), true);
    assert.equal(erreichbar(`<div id="x" contenteditable="false"></div>`), false);
    assert.equal(erreichbar(`<video id="x" controls></video>`), true);
    assert.equal(erreichbar(`<audio id="x" controls></audio>`), true);
    assert.equal(erreichbar(`<video id="x"></video>`), false);
  });

  it("liest tabindex nach den HTML-Regeln für ganze Zahlen", () => {
    assert.equal(erreichbar(`<div id="x" tabindex="Infinity"></div>`), false);
    assert.equal(erreichbar(`<div id="x" tabindex=" +2px"></div>`), true);
    assert.equal(erreichbar(`<div id="x" tabindex="-0x10"></div>`), true);
    assert.equal(erreichbar(`<div id="x" tabindex="-1"></div>`), false);
    assert.equal(erreichbar(`<button id="x" tabindex="1e"></button>`), true);
  });
});

describe("measureFocus", () => {
  it("misst ein bereits fokussiertes Element gegen seinen unfokussierten Stand", () => {
    const { win, document } = layoutWindow(`<body><button id="a">A</button></body>`);
    const button = document.getElementById("a") as HTMLButtonElement;
    const karte = elements(document);
    const spalten = collectRendering(karte, karte.size, win);
    const echt = win.getComputedStyle.bind(win);
    // jsdom wendet `:focus` nicht an.
    (win as { getComputedStyle: unknown }).getComputedStyle = (el: Element) => {
      const stil = echt(el);
      return {
        get outlineStyle() {
          return document.activeElement === el ? "solid" : "none";
        },
        outlineWidth: "2px",
        outlineColor: "black",
        getPropertyValue: (name: string) => stil.getPropertyValue(name),
      };
    };
    button.focus();
    measureFocus(karte, spalten, win);

    const id = [...karte].find(([, el]) => el === button)?.[0] as number;
    assert.equal((spalten.layoutFlags[id] as number) & 96, 96, "gemessen und sichtbar");
    assert.equal(document.activeElement, button);
  });
});
