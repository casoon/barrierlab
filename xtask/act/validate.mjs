#!/usr/bin/env node
// Reads an EARL report the way the W3C ACT implementation reports do and
// prints what they would show: the implementation's name and version, the
// consistent / partial / inconsistent rules (approved and proposed apart) and
// every rule whose success criteria do not match.
//
// It calls `getActImplementationReport` of act-rules/act-tools with the
// testcases.json of a w3c/wcag-act-rules checkout, as that repository's
// `.github/scripts/implementation-update.mjs` does for each registered
// implementation:
//
//   git clone --depth 1 https://github.com/w3c/wcag-act-rules target/actval/wcag-act-rules
//   (cd target/actval/wcag-act-rules && npm ci)
//   node xtask/act/validate.mjs target/actval/wcag-act-rules target/act/earl.json
//
// `npm ci` installs act-tools at the commit that repository pins.
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const [checkout, earlPath, outPath] = process.argv.slice(2);
if (!checkout || !earlPath) {
  console.error('usage: node xtask/act/validate.mjs <wcag-act-rules checkout> <earl.json> [mapping.json]');
  process.exit(2);
}
const require = createRequire(resolve(checkout, 'package.json'));
const { getActImplementationReport } = require('act-tools');
const { testcases } = JSON.parse(
  readFileSync(resolve(checkout, 'content-assets/wcag-act-rules/testcases.json'), 'utf8'),
);
const earl = JSON.parse(readFileSync(earlPath, 'utf8'));
const report = await getActImplementationReport(earl, testcases, {});
if (outPath) writeFileSync(outPath, JSON.stringify(report, null, 2) + '\n');

console.log(`${report.name} ${report.version}`);
console.log('approved rules:', JSON.stringify(report.approvedRules));
console.log('proposed rules:', JSON.stringify(report.proposedRules));
let results = 0;
let mismatches = 0;
for (const rule of report.actRuleMapping) {
  if (!rule.procedureNames.length) continue;
  results += rule.testCaseResults.filter((t) =>
    t.procedureResults.some((p) => !p.outcomes.includes('untested')),
  ).length;
  const sc = rule.accessibilityRequirements;
  const wrong = sc && sc.correct === false;
  if (wrong) mismatches++;
  console.log(
    `${rule.ruleId} ${rule.ruleApproved ? 'approved' : 'proposed'} ${String(rule.consistency ?? 'inconsistent').padEnd(12)} ${rule.procedureNames.join(' | ')}` +
      (wrong ? `\n    criteria: rule ${JSON.stringify(sc.expected)}, reported ${JSON.stringify(sc.reported)}` : ''),
  );
}
console.log(`${results} test case results matched, ${mismatches} rules with mismatching success criteria`);
