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
