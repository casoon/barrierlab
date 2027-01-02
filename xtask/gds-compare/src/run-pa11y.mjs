// Pa11y runner: HTML_CodeSniffer runner, WCAG2AA standard, errors (-> Fail)
// and warnings (-> Review); notices are not collected. Raw output:
// $OUT_DIR/raw-pa11y.json.
//
// Pa11y drives the browser through its own puppeteer dependency, so the
// browser is launched from `puppeteer` (the version pa11y resolves), not from
// puppeteer-core.

import puppeteer from 'puppeteer';
import pa11y from 'pa11y';
import { BASE_URL, VIEWPORT, chromePath, packageVersion, pagesToScan, startServer, writeRaw } from './lib.mjs';

export const PA11Y_OPTIONS = {
  runners: ['htmlcs'],
  standard: 'WCAG2AA',
  includeWarnings: true,
  includeNotices: false,
  timeout: 12000,
  viewport: VIEWPORT,
};

const server = await startServer();
const browser = await puppeteer.launch({ executablePath: chromePath(), headless: true, args: ['--no-sandbox'] });

const t0 = Date.now();
const pages = pagesToScan();
const results = {};
let next = 0;
async function worker() {
  while (next < pages.length) {
    const rel = pages[next++];
    try {
      const res = await pa11y(BASE_URL + rel, { ...PA11Y_OPTIONS, browser });
      results[rel] = {
        issues: res.issues.map((x) => ({ type: x.type, code: x.code, selector: x.selector })),
      };
    } catch (e) {
      results[rel] = { error: e.message };
    }
  }
}
await Promise.all(Array.from({ length: 6 }, worker));
const browserVersion = await browser.version();
await browser.close();
server.close();

const out = writeRaw('raw-pa11y.json', {
  tool: 'pa11y',
  version: packageVersion('pa11y'),
  htmlcsVersion: packageVersion('@pa11y/html_codesniffer'),
  browser: browserVersion,
  options: PA11Y_OPTIONS,
  durationMs: Date.now() - t0,
  results,
});
console.log(`pa11y: ${Object.keys(results).length} pages -> ${out}`);
