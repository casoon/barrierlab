// IBM Equal Access runner (accessibility-checker): default policy
// IBM_Accessibility; level `violation` (-> Fail), `potentialviolation` and
// `manual` (-> Review). Raw output: $OUT_DIR/raw-ibm.json.
//
// Configuration comes from xtask/gds-compare/.achecker.yml, which pins the
// rule archive (the checker otherwise downloads "latest" from able.ibm.com at
// run time) and sends the checker's own per-page reports to target/.

import { createRequire } from 'node:module';
import puppeteer from 'puppeteer-core';
import { BASE_URL, PKG_DIR, VIEWPORT, chromePath, packageVersion, pagesToScan, startServer, writeRaw } from './lib.mjs';

// accessibility-checker reads .achecker.yml from the working directory.
process.chdir(PKG_DIR);
const aChecker = createRequire(import.meta.url)('accessibility-checker');

const server = await startServer();
const cfg = await aChecker.getConfig();
const browser = await puppeteer.launch({ executablePath: chromePath(), headless: true, args: ['--no-sandbox'] });
const page = await browser.newPage();
await page.setViewport(VIEWPORT);
page.on('dialog', (d) => d.dismiss().catch(() => {}));

const t0 = Date.now();
const results = {};
let i = 0;
for (const rel of pagesToScan()) {
  try {
    await page.goto(BASE_URL + rel, { waitUntil: 'load', timeout: 8000 }).catch(() => {});
    const res = await aChecker.getCompliance(page, `gds-${i++}`);
    const list = res.report?.results ?? [];
    results[rel] = {
      issues: list
        .filter((r) => r.level !== 'pass')
        .map((r) => ({ level: r.level, ruleId: r.ruleId, reasonId: r.reasonId, domPath: r.path?.dom })),
    };
  } catch (e) {
    results[rel] = { error: e.message };
  }
}
await aChecker.close();
const browserVersion = await browser.version();
await browser.close();
server.close();

const out = writeRaw('raw-ibm.json', {
  tool: 'accessibility-checker',
  version: packageVersion('accessibility-checker'),
  browser: browserVersion,
  policies: cfg.policies,
  ruleArchive: cfg.ruleArchive,
  ruleArchiveVersion: cfg.ruleArchiveVersion ?? null,
  durationMs: Date.now() - t0,
  results,
});
console.log(`IBM Equal Access: ${Object.keys(results).length} pages -> ${out}`);
process.exit(0);
