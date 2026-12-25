import assert from "node:assert/strict";
import { describe, it } from "node:test";

import type { Report } from "../src/report.ts";
import { collectVisual, mergeReports, runVisual, type VisualModule, toRgba } from "../src/visual.ts";
import { elements, layoutWindow } from "./layout.ts";

const leer = (): Report => ({
  schema: 1,
  findings: [],
  rule_runs: [],
  summary: {
    fail: 0,
    review: 0,
    pass: 0,
    untested: 0,
    critical: 0,
    high: 0,
    medium: 0,
    low: 0,
    rules_not_run: 0,
  },
});

describe("visuelle Prüfung", () => {
  it("hängt Befunde und Regelläufe an und addiert die Zusammenfassung", () => {
    const basis = leer();
    basis.summary.fail = 1;
    basis.summary.rules_not_run = 2;
    const visuell = leer();
    visuell.findings.push({
      rule_id: "visual/fixed-obscures-content",
      outcome: "fail",
      severity: "medium",
      message: "m",
    });
    visuell.rule_runs = [];
    visuell.rule_runs.push({
      rule_id: "visual/blank-viewport",
      not_run: "capability_missing",
      findings: 0,
    });
    visuell.summary.fail = 1;
    visuell.summary.rules_not_run = 1;

    const r = mergeReports(basis, visuell);
    assert.equal(r.findings.length, 1);
    assert.equal(r.rule_runs?.[0]?.not_run, "capability_missing");
    assert.equal(r.summary.fail, 2);
    assert.equal(r.summary.rules_not_run, 3);
    assert.equal(basis.summary.fail, 1, "der Regelbericht bleibt unverändert");
  });

  it("reicht fertiges RGBA unverändert durch", async () => {
    const shot = { width: 1, height: 1, rgba: new Uint8Array(4) };
    assert.equal(await toRgba(shot), shot);
  });
});

/** Die Boxen, nach `id` des Elements (Textzeilen als `id::text`). */
function boxen(html: string) {
  const { win, document } = layoutWindow(html);
  const karte = elements(document);
  const cols = collectVisual(karte, win);
  const namen = cols.nodeIds.map((n) => {
    const [index = "", ...rest] = n.split("::");
    return [karte.get(Number(index))?.id, ...rest].join("::");
  });
  return new Map(
    namen.map((name, i) => [
      name,
      {
        flags: cols.flags[i] as number,
        rect: [...cols.rectsXywh.slice(4 * i, 4 * i + 4)],
        parent: namen[cols.parentIdx[i] as number],
      },
    ]),
  );
}

describe("visuelle Spalten", () => {
  it("nimmt fixierte und beschneidende Container ohne eigenen Text", () => {
    const b = boxen(`<body>
      <header id="kopf" style="position: fixed" data-rect="0,0,800,60">
        <span id="marke" data-rect="10,10,100,20">Marke</span></header>
      <div id="kasten" style="overflow-x: hidden; overflow-y: hidden" data-rect="0,100,300,50">
        <p id="absatz" data-rect="0,100,300,80">Text</p></div></body>`);
    assert.equal((b.get("kopf")?.flags ?? 0) & 0x008, 0x008);
    assert.equal((b.get("marke::text")?.flags ?? 0) & 0x009, 0x009, "steht mit dem Kopf fest");
    assert.equal((b.get("kasten")?.flags ?? 0) & 0x010, 0x010);
    assert.equal(b.get("absatz::text")?.parent, "kasten");
  });

  it("behält, was rechts aus dem Fenster ragt", () => {
    const b = boxen(`<body><p id="weit" data-rect="1200,10,300,20">Text</p></body>`);
    assert.ok(b.has("weit::text"));
  });

  it("markiert Text in Datentabellen als zweidimensional", () => {
    const b = boxen(`<body><table><tr><td id="zelle" data-rect="0,0,50,20">1</td></tr></table>
      <table role="presentation"><tr><td id="layout" data-rect="0,40,50,20">2</td></tr></table></body>`);
    assert.equal((b.get("zelle::text")?.flags ?? 0) & 0x020, 0x020);
    assert.equal((b.get("layout::text")?.flags ?? 0) & 0x020, 0);
  });

  it("nimmt Zeilenrechtecke statt der Elementkästen", () => {
    const b = boxen(`<body><span id="s" data-rect="0,0,400,40"
      data-lines="300,0,100,16;0,20,80,16">zwei Zeilen</span></body>`);
    assert.deepEqual(b.get("s::text")?.rect, [300, 0, 100, 16]);
    assert.deepEqual(b.get("s::text#2")?.rect, [0, 20, 80, 16]);
    assert.equal(b.get("s::text#2")?.parent, "s::text");
  });

  it("lässt optisch Verborgenes samt Inhalt aus", () => {
    const b = boxen(`<body><div style="overflow-x: hidden; overflow-y: hidden" data-rect="0,0,1,1">
      <span id="innen" data-rect="0,0,80,16">nur vorgelesen</span></div></body>`);
    assert.equal(b.size, 0);
  });

  it("übergibt Schriftgrößen und meldet Befunde am Element", async () => {
    const { win, document } = layoutWindow(`<body>
      <p style="font-size: 20px" data-rect="0,0,100,24">Text</p></body>`);
    let argumente: unknown[] = [];
    const modul = {
      runAuditGeometry(...a: unknown[]) {
        argumente = a;
        const ids = a[4] as string[];
        const bericht = leer();
        bericht.findings.push({
          rule_id: "visual/text-overlap",
          outcome: "review",
          severity: "medium",
          message: "m",
          location: { node: ids[0] },
        });
        return bericht;
      },
    } as unknown as VisualModule;

    const r = await runVisual(elements(document), win, modul);
    assert.deepEqual([...(argumente[12] as Float32Array)], [20]);
    assert.match(r.report.findings[0]?.location?.node ?? "", /^\d+$/);
  });
});
