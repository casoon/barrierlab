/**
 * Ein Fenster mit gestellter Geometrie: jsdom hat kein Layout.
 *
 * `data-rect="x,y,b,h"` gibt den Kasten eines Elements, `data-lines` (mit `;`
 * getrennt) die Zeilenrechtecke seines Texts. Ohne Angabe ist alles 0 × 0.
 */
import { JSDOM } from "jsdom";

function rect(angabe: string | null) {
  const [x = 0, y = 0, width = 0, height = 0] = (angabe ?? "").split(",").map(Number);
  return { x, y, width, height, left: x, top: y, right: x + width, bottom: y + height };
}

export function layoutWindow(html: string): { win: Window; document: Document } {
  const dom = new JSDOM(html);
  const win = dom.window;
  const element = win.Element.prototype as unknown as Record<string, unknown>;
  element.getBoundingClientRect = function (this: Element) {
    return rect(this.getAttribute("data-rect"));
  };
  element.getClientRects = function (this: Element) {
    return [rect(this.getAttribute("data-rect"))];
  };
  Object.defineProperties(win.Element.prototype, {
    clientWidth: { get(this: Element) { return rect(this.getAttribute("data-rect")).width; } },
    clientHeight: { get(this: Element) { return rect(this.getAttribute("data-rect")).height; } },
  });
  const range = win.Range.prototype as unknown as Record<string, unknown>;
  range.getClientRects = function (this: Range) {
    const el = this.startContainer.parentElement ?? (this.startContainer as Element);
    const zeilen = el.getAttribute("data-lines") ?? el.getAttribute("data-rect");
    return (zeilen ?? "").split(";").map(rect);
  };
  (win.document as unknown as Record<string, unknown>).elementFromPoint = () => null;
  return { win: win as unknown as Window, document: win.document };
}

export function elements(document: Document): Map<number, Element> {
  return new Map([...document.querySelectorAll("*")].map((el, i) => [i, el]));
}
