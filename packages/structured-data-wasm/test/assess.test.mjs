// Braucht das gebaute `pkg/` (node build.mjs).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { before, test } from "node:test";
import {
  assess,
  assessSiteProfile,
  collectTypes,
  initSync,
  rulesetVersion,
  schemaOrgVersion,
  siteProfiles,
} from "../pkg/structured_data_wasm.js";

before(() => {
  initSync({
    module: readFileSync(
      new URL("../pkg/structured_data_wasm_bg.wasm", import.meta.url),
    ),
  });
});

const ld = (node) => JSON.stringify({ "@context": "https://schema.org", ...node });

test("versions are strings and appear in the result", () => {
  const page = assess([]);
  assert.match(rulesetVersion(), /^\d{4}-\d{2}-\d{2}$/);
  assert.ok(schemaOrgVersion().length > 0);
  assert.equal(page.ruleset_version, rulesetVersion());
  assert.equal(page.schema_org_version, schemaOrgVersion());
  assert.deepEqual(page.blocks, []);
});

test("a node yields plain objects with missing paths per feature", () => {
  const page = assess([
    ld({ "@type": "CreativeWorkSeries", "@id": "https://x.example/#s", name: "Reihe" }),
  ]);
  const node = page.blocks[0].nodes[0];
  assert.equal(Object.getPrototypeOf(node), Object.prototype);
  assert.equal(node.id, "https://x.example/#s");
  const [a] = node.assessments;
  assert.equal(a.feature, "creative_work");
  assert.equal(a.requirement_status, "recommendations_only");
  assert.ok(a.missing_recommended.includes("hasPart"));
  assert.equal(JSON.parse(JSON.stringify(page)).blocks[0].index, 0);
});

test("structure, vocabulary and duplicates are reported", () => {
  const page = assess([
    "{nope",
    ld({ "@type": "Persn", name: "A" }),
    ld({ "@type": "Person", name: "A" }),
    ld({ "@type": "Person", name: "B" }),
  ]);
  assert.deepEqual(page.blocks[0].issues, ["invalid_json"]);
  assert.equal(page.blocks[1].nodes[0].vocab_issues[0].kind, "unknown_type");
  assert.deepEqual(page.duplicate_types, [{ schema_type: "Person", blocks: [2, 3] }]);
});

test("product context is honoured and an unknown value throws", () => {
  const product = ld({ "@type": "Product", name: "G" });
  const status = (context) =>
    assess([product], context).blocks[0].nodes[0].assessments.map((a) => a.requirement_status);
  assert.ok(status().includes("not_evaluated"));
  assert.ok(status("merchant_product_detail").includes("missing_required_properties"));
  assert.throws(() => assess([product], "bogus"), /unknown product context/);
});

test("collectTypes lists the types of one page, nested ones included", () => {
  const types = collectTypes([
    "{nope",
    ld({ "@graph": [{ "@type": "Event", organizer: { "@type": "Person" } }, { "@type": "WebSite" }] }),
  ]);
  assert.deepEqual(types, ["Event", "Person", "WebSite"]);
  assert.deepEqual(collectTypes([]), []);
});

test("assessSiteProfile reports what the whole build lacks", () => {
  const found = ["ProfessionalService", "WebSite", "Service", "ContactPage", "BreadcrumbList", "Person"];
  const missing = assessSiteProfile("company", found);
  assert.equal(Object.getPrototypeOf(missing[0]), Object.prototype);
  assert.deepEqual(missing.map((m) => m.alternatives), [["AboutPage"]]);
  assert.ok(missing[0].reason.length > 0);
  assert.deepEqual(assessSiteProfile("company", found, ["AboutPage"]), []);
  assert.deepEqual(assessSiteProfile("none", []), []);
  assert.equal(assessSiteProfile("company", []).length, 7);
});

test("assessSiteProfile throws on an unknown profile", () => {
  assert.throws(() => assessSiteProfile("localBusiness", []), /unknown site profile/);
});

test("siteProfiles lists every profile with its expectations, none last", () => {
  const profiles = siteProfiles();
  assert.deepEqual(
    profiles.map((p) => p.profile),
    ["company", "local_business", "blog", "shop", "software", "agency", "docs", "event", "association", "person", "none"],
  );
  assert.deepEqual(profiles.at(-1).expectations, []);
  assert.deepEqual(profiles[0].expectations[2].alternatives, ["Service", "Product"]);
  for (const p of profiles) {
    assert.deepEqual(assessSiteProfile(p.profile, []), p.expectations);
  }
});
