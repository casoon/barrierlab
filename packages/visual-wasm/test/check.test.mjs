// Braucht das gebaute `pkg/` (node build.mjs).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { before, test } from "node:test";
import { VisualScan, initSync, runAuditGeometry } from "../pkg/visual_wasm.js";

before(() => {
  initSync({
    module: readFileSync(new URL("../pkg/visual_wasm_bg.wasm", import.meta.url)),
  });
});

const solid = (w, h, rgba) => {
  const data = new Uint8Array(w * h * 4);
  for (let i = 0; i < w * h; i++) data.set(rgba, i * 4);
  return data;
};

// Zwei Boxen, 150 px breit auf einem 100-px-Viewport: viewport-overflow.
const columns = (flags) => [
  ["a", "b"],
  new Int32Array([-1, -1]),
  new Float32Array([0, 0, 150, 10, 0, 50, 150, 10]),
  new Uint16Array(flags),
  new Int32Array(), // text colours
  new Int32Array(), // topNodeCounts
  new Int32Array(), // topNodeIdx
];
const FIXED = 1 << 3;
const INTERACTIVE = 1 << 1;
const TWO_DIMENSIONAL = 1 << 5;

test("the constructor rejects a buffer of the wrong length", () => {
  assert.throws(() => new VisualScan(2, 2, 1, new Uint8Array(15)), /buffer length/);
  assert.throws(() => new VisualScan(2, 2, 0, new Uint8Array(16)), /device pixel ratio/);
});

test("backdrops are luminance arrays, null where nothing can be sampled", () => {
  const scan = new VisualScan(20, 20, 1, solid(20, 20, [255, 255, 255, 255]));
  const out = scan.sampleBackdrops(new Float32Array([0, 0, 10, 10, 500, 500, 5, 5]));
  assert.equal(out.length, 2);
  assert.ok(out[0].length > 0 && out[0].every((l) => Math.abs(l - 1) < 1e-9));
  assert.equal(out[1], null);
  assert.throws(() => scan.sampleBackdrops(new Float32Array([1, 2, 3])), /multiple of 4/);
});

test("runAudit returns the shared report; flags reach the rules", () => {
  const scan = new VisualScan(100, 100, 1, solid(100, 100, [255, 255, 255, 255]));
  const report = scan.runAudit(0, 0, 100, 100, ...columns([0, 0]));
  assert.equal(report.schema, 1);
  assert.equal(report.summary.fail, 2);
  assert.ok(report.findings.every((f) => f.rule_id.startsWith("visual/")));
  const exempt = scan.runAudit(
    0, 0, 100, 100,
    ...columns([TWO_DIMENSIONAL, TWO_DIMENSIONAL]),
  );
  assert.equal(exempt.summary.fail, 0);
  assert.equal(exempt.findings.filter((f) => f.rule_id === "visual/viewport-overflow" && f.outcome === "review").length, 2);
});

test("without a screenshot the pixel rules are not run, not passed", () => {
  const report = runAuditGeometry(0, 0, 100, 100, ...columns([0, 0]));
  const pixel = report.rule_runs.filter((r) => r.not_run === "capability_missing");
  assert.ok(pixel.map((r) => r.rule_id).includes("visual/blank-viewport"));
  assert.ok(pixel.map((r) => r.rule_id).includes("visual/broken-image-box"));
  assert.equal(report.summary.fail, 2);
});

test("column mismatches are errors, not traps", () => {
  const scan = new VisualScan(10, 10, 1, solid(10, 10, [0, 0, 0, 255]));
  assert.throws(
    () => scan.runAudit(0, 0, 10, 10, ["a"], new Int32Array([-1, -1]), new Float32Array(4), new Uint16Array(1), new Int32Array(), new Int32Array(), new Int32Array()),
    /parent_idx/,
  );
  assert.throws(
    () => scan.runAudit(0, 0, 10, 10, ["a"], new Int32Array([-1]), new Float32Array(4), new Uint16Array([0x8000]), new Int32Array(), new Int32Array(), new Int32Array()),
    /unknown flag/,
  );
  // The instance is still usable after an error.
  assert.equal(scan.sampleBackdrops(new Float32Array([0, 0, 5, 5])).length, 1);
});

// Eine fixierte Leiste ("bar") über einem Link ("link").
const barOverLink = (counts, idx) => [
  ["bar", "link"],
  new Int32Array([-1, -1]),
  new Float32Array([0, 0, 100, 30, 10, 5, 40, 20]),
  new Uint16Array([FIXED, INTERACTIVE]),
  new Int32Array(),
  new Int32Array(counts),
  new Int32Array(idx),
];

test("paint order from topNodes drives fixed-obscures-content", () => {
  const fixed = (r) => r.rule_runs.find((x) => x.rule_id === "visual/fixed-obscures-content");
  const none = runAuditGeometry(0, 0, 100, 100, ...barOverLink([], []));
  assert.equal(fixed(none).not_run, "capability_missing");
  const above = runAuditGeometry(0, 0, 100, 100, ...barOverLink([-1, 1], [0]));
  assert.equal(fixed(above).not_run, undefined);
  assert.ok(above.findings.some((f) => f.rule_id === "visual/fixed-obscures-content"));
  const under = runAuditGeometry(0, 0, 100, 100, ...barOverLink([-1, 1], [1]));
  assert.ok(under.findings.every((f) => f.rule_id !== "visual/fixed-obscures-content"));
});

test("inconsistent topNodes are errors, not traps", () => {
  assert.throws(() => runAuditGeometry(0, 0, 100, 100, ...barOverLink([-1], [])), /top_node_counts/);
  assert.throws(() => runAuditGeometry(0, 0, 100, 100, ...barOverLink([-1, 1], [2])), /out of range/);
  assert.throws(() => runAuditGeometry(0, 0, 100, 100, ...barOverLink([-1, 2], [0])), /top_node_idx/);
  assert.throws(() => runAuditGeometry(0, 0, 100, 100, ...barOverLink([], [0])), /top_node_idx/);
});

test("German texts are available", () => {
  const scan = new VisualScan(10, 10, 1, solid(10, 10, [255, 255, 255, 255]));
  const report = scan.runAudit(0, 0, 10, 10, [], new Int32Array(), new Float32Array(), new Uint16Array(), new Int32Array(), new Int32Array(), new Int32Array(), "de");
  assert.ok(report.rule_runs.some((r) => /keine Layout-Boxen/.test(r.reason ?? "")));
  assert.throws(() => scan.runAudit(0, 0, 10, 10, [], new Int32Array(), new Float32Array(), new Uint16Array(), new Int32Array(), new Int32Array(), new Int32Array(), "fr"), /locale/);
});

test("diffAgainst: match, regressed, missing baseline", () => {
  const white = solid(20, 20, [255, 255, 255, 255]);
  const scan = new VisualScan(20, 20, 1, white);
  const same = scan.diffAgainst(white, 20, 20, 0.1, new Float32Array());
  assert.equal(same.outcome.verdict, "match");

  const changed = white.slice();
  for (let i = 0; i < 120; i++) changed.set([0, 0, 0, 255], i * 4);
  const r = scan.diffAgainst(changed, 20, 20, 0.1, new Float32Array());
  assert.equal(r.outcome.verdict, "regressed");
  assert.equal(r.report.findings[0].rule_id, "visual/regression");
  const masked = scan.diffAgainst(changed, 20, 20, 0.1, new Float32Array([0, 0, 20, 6]));
  assert.equal(masked.outcome.verdict, "match");

  const none = scan.diffAgainst(new Uint8Array(), 0, 0, 0.1, new Float32Array());
  assert.equal(none.outcome.verdict, "missing_baseline");
  assert.equal(none.report.rule_runs[0].not_run, "capability_missing");
});

test("overlays are raw RGBA of the screenshot size", () => {
  const scan = new VisualScan(20, 20, 1, solid(20, 20, [255, 255, 255, 255]));
  const json = JSON.stringify([{ x: 2, y: 2, width: 10, height: 10, stroke: [0, 0, 255, 255], stroke_width: 1 }]);
  const on = scan.renderOverlay(json);
  const layer = scan.renderOverlayLayer(json);
  assert.equal(on.length, 20 * 20 * 4);
  assert.deepEqual([...on.slice((2 * 20 + 2) * 4, (2 * 20 + 2) * 4 + 4)], [0, 0, 255, 255]);
  assert.deepEqual([...layer.slice(0, 4)], [0, 0, 0, 0]);
  assert.throws(() => scan.renderOverlay("nope"), /annotations/);
});
