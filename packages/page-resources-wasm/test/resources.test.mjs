// Braucht das gebaute `pkg/` (node build.mjs).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { before, test } from "node:test";
import {
  classifyUrls,
  initSync,
  isBlockingScript,
  isBlockingStylesheetMedia,
  rulesetVersion,
} from "../pkg/page_resources_wasm.js";

before(() => {
  initSync({
    module: readFileSync(new URL("../pkg/page_resources_wasm_bg.wasm", import.meta.url)),
  });
});

test("known URLs come back as plain objects, unknown ones as null, in order", () => {
  const got = classifyUrls([
    "https://cdn.example.org/app.js",
    "https://www.google-analytics.com/analytics.js",
    "data:text/plain,x",
  ]);
  assert.equal(got.length, 3);
  assert.equal(got[0], null);
  assert.equal(got[2], null);
  assert.equal(Object.getPrototypeOf(got[1]), Object.prototype);
  assert.equal(got[1].id, "google-analytics");
  assert.equal(got[1].category, "analytics");
  assert.match(got[1].source, /^https:/);
  assert.deepEqual(classifyUrls([]), []);
});

test("a lookalike host is not a match", () => {
  assert.deepEqual(classifyUrls(["https://google-analytics.com.evil.example/a.js"]), [null]);
});

test("render blocking follows the attributes; null and undefined both mean absent", () => {
  assert.equal(isBlockingScript(null, false, false), true);
  assert.equal(isBlockingScript(undefined, false, false), true);
  assert.equal(isBlockingScript("module", false, false), false);
  assert.equal(isBlockingScript(null, true, false), false);
  assert.equal(isBlockingScript(null, false, true), false);
  assert.equal(isBlockingStylesheetMedia(null), true);
  assert.equal(isBlockingStylesheetMedia("print"), false);
});

test("the provider list carries its date", () => {
  assert.match(rulesetVersion(), /^\d{4}-\d{2}-\d{2}$/);
});
