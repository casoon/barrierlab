// Braucht das gebaute `pkg/` (node build.mjs).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { before, test } from "node:test";
import { Scan, initSync } from "../pkg/a11y_wasm.js";

before(() => {
  initSync({
    module: readFileSync(new URL("../pkg/a11y_wasm_bg.wasm", import.meta.url)),
  });
});

// Ein Baum als flache Spalten, wie ihn ein Collector liefert; kein DOM noetig.
const tags = ["html", "body", "main", "img"];
const attrs = ["src", "alt"];
const tagId = Object.fromEntries(tags.map((t, i) => [t, i]));
const attrId = Object.fromEntries(attrs.map((a, i) => [a, i]));

function columns(spec) {
  const enc = new TextEncoder();
  const chunks = [];
  let blobLen = 0;
  const put = (text) => {
    const bytes = enc.encode(text);
    chunks.push(bytes);
    const at = blobLen;
    blobLen += bytes.length;
    return [at, bytes.length];
  };
  const nodes = spec.map(([tag, parent, attributes = []]) => ({
    tag: tagId[tag],
    parent,
    text: put(""),
    attributes: attributes.map(([n, v]) => [attrId[n], put(v)]),
  }));
  const attrStart = new Uint32Array(nodes.length + 1);
  const name = [];
  const off = [];
  const len = [];
  nodes.forEach((node, i) => {
    attrStart[i] = name.length;
    for (const [n, [o, l]] of node.attributes) {
      name.push(n);
      off.push(o);
      len.push(l);
    }
  });
  attrStart[nodes.length] = name.length;
  const blob = new Uint8Array(blobLen);
  let at = 0;
  for (const c of chunks) {
    blob.set(c, at);
    at += c.length;
  }
  return [
    Uint32Array.from(nodes, (n) => n.tag),
    Int32Array.from(nodes, (n) => n.parent),
    Uint32Array.from(nodes, (n) => n.text[0]),
    Uint32Array.from(nodes, (n) => n.text[1]),
    attrStart,
    Uint32Array.from(name),
    Uint32Array.from(off),
    Uint32Array.from(len),
    blob,
    tags.join("\u0001"),
    attrs.join("\u0001"),
  ];
}

const page = (imgAttrs) => [
  ["html", -1],
  ["body", 0],
  ["main", 1],
  ["img", 2, imgAttrs],
];

test("a scan reports an image without alt in the shared report model", () => {
  const scan = new Scan(...columns(page([["src", "/a.png"]])));
  assert.equal(scan.nodeCount, 4);
  const report = scan.run();
  assert.equal(report.schema, 1);
  assert.ok(report.findings.length > 0);
  assert.ok(report.summary.fail > 0);
  assert.ok(report.findings.every((f) => typeof f.rule_id === "string"));
  scan.free();
});

test("an image with alt produces fewer failures", () => {
  const bad = new Scan(...columns(page([["src", "/a.png"]]))).run();
  const good = new Scan(
    ...columns(page([["src", "/a.png"], ["alt", "A chart"]])),
  ).run();
  assert.ok(good.summary.fail < bad.summary.fail);
});

test("the constructor throws an Error on inconsistent columns", () => {
  const cols = columns(page([]));
  cols[1] = new Int32Array([-1, 0]); // parents: wrong length
  assert.throws(() => new Scan(...cols), (e) => e instanceof Error);
});

test("rules whose layer was not supplied are reported as not run", () => {
  const report = new Scan(...columns(page([["src", "/a.png"]]))).run();
  assert.ok(Array.isArray(report.rule_runs));
  assert.ok(report.rule_runs.some((r) => r.not_run && r.reason));
});

// Layout-Spalten: Formatversion 1, flags als Uint16Array.
function withRendering(scan, n) {
  scan.withRendering(
    new Uint32Array(n).fill(0x333333ff),
    new Uint32Array(n).fill(0xffffffff),
    new Float32Array(n).fill(16),
    new Uint16Array(n).fill(400),
    new Uint8Array(n),
  );
}

function layoutArgs(n, flags) {
  return [
    flags,
    new Int32Array(n),
    new Float32Array(n),
    new Float32Array(n * 4).fill(NaN),
  ];
}

test("withLayout accepts version 1 and the existing bits keep their meaning", () => {
  const n = 4;
  const run = (flags) => {
    const scan = new Scan(...columns(page([["src", "/a.png"]])));
    withRendering(scan, n);
    scan.withLayout(1, ...layoutArgs(n, flags));
    return scan.run();
  };
  const ids = (r) => r.findings.map((f) => f.rule_id);
  const base = new Uint16Array(n).fill(1); // bit 0: captured
  assert.ok(!ids(run(base)).includes("motion/infinite-animation"));
  const endless = base.slice();
  endless[3] = 1 | 8; // captured + infinite animation (bit 3)
  assert.ok(ids(run(endless)).includes("motion/infinite-animation"));
});

test("withLayout rejects an unknown or missing version", () => {
  const n = 4;
  const scan = new Scan(...columns(page([["src", "/a.png"]])));
  for (const version of [0, 2, 99]) {
    assert.throws(
      () => scan.withLayout(version, ...layoutArgs(n, new Uint16Array(n))),
      (e) => e instanceof Error && /unsupported layout version/.test(e.message),
    );
  }
  // Old call shape (no version, Uint8Array flags first) must not pass silently.
  assert.throws(() =>
    scan.withLayout(...layoutArgs(n, new Uint8Array(n)), undefined),
  );
});

test("withLayout rejects reserved flag bits in version 1", () => {
  const n = 4;
  const scan = new Scan(...columns(page([["src", "/a.png"]])));
  const flags = new Uint16Array(n).fill(1);
  flags[2] = 1 | 0x100;
  assert.throws(
    () => scan.withLayout(1, ...layoutArgs(n, flags)),
    (e) => e instanceof Error && /flags\[2\].*reserved/.test(e.message),
  );
});
