import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { collectRendering, measureFocus, perTabErreichbar } from "../src/rendering.ts";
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
