// Siteimprove Alfa runner: every rule of @siteimprove/alfa-rules evaluated on
// the live Chrome DOM via @siteimprove/alfa-puppeteer; outcome `failed`
// (-> Fail) and `cantTell` (-> Review). Raw output: $OUT_DIR/raw-alfa.json.
//
// alfa-puppeteer converts handles of its own puppeteer dependency, so the
// browser is launched from `puppeteer` (the version Alfa resolves).

import puppeteer from 'puppeteer';
import { Puppeteer } from '@siteimprove/alfa-puppeteer';
import { Audit, Outcome } from '@siteimprove/alfa-act';
import rules from '@siteimprove/alfa-rules';
import { BASE_URL, VIEWPORT, chromePath, packageVersion, pagesToScan, startServer, writeRaw } from './lib.mjs';

function targetPath(outcome) {
  try {
    if (typeof outcome.target?.path === 'function') return outcome.target.path();
    return outcome.target ? String(outcome.target).slice(0, 120) : '';
  } catch {
    return '';
  }
}

const server = await startServer();
const browser = await puppeteer.launch({ executablePath: chromePath(), headless: true, args: ['--no-sandbox'] });
const page = await browser.newPage();
await page.setViewport(VIEWPORT);
page.on('dialog', (d) => d.dismiss().catch(() => {}));

const t0 = Date.now();
const results = {};
for (const rel of pagesToScan()) {
  try {
    await page.goto(BASE_URL + rel, { waitUntil: 'load', timeout: 8000 }).catch(() => {});
    const document = await page.evaluateHandle(() => window.document);
    const alfaPage = await Puppeteer.toPage(document);
    const outcomes = await Audit.of(alfaPage, rules).evaluate();
    const issues = [];
    for (const outcome of outcomes) {
      const failed = Outcome.isFailed(outcome);
      if (!failed && !Outcome.isCantTell(outcome)) continue;
      issues.push({
        outcome: failed ? 'failed' : 'cantTell',
        ruleId: outcome.rule.uri.split('/').pop(),
        target: targetPath(outcome),
      });
    }
    results[rel] = { issues };
    await document.dispose();
  } catch (e) {
    results[rel] = { error: e.message };
  }
}
const browserVersion = await browser.version();
await browser.close();
server.close();

const out = writeRaw('raw-alfa.json', {
  tool: 'siteimprove-alfa',
  cliVersion: packageVersion('@siteimprove/alfa-cli'),
  rulesVersion: packageVersion('@siteimprove/alfa-rules'),
  ruleCount: [...rules].length,
  browser: browserVersion,
  durationMs: Date.now() - t0,
  results,
});
console.log(`Alfa: ${Object.keys(results).length} pages -> ${out}`);
process.exit(0);
