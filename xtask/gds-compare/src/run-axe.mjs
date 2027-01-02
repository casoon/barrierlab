// axe-core runner: injects axe-core into each page in headless Chrome and
// records violations (-> Fail) and incomplete results (-> Review) for three
// rule selections. Raw output: $OUT_DIR/raw-axe.json.

import axe from 'axe-core';
import puppeteer from 'puppeteer-core';
import { BASE_URL, VIEWPORT, chromePath, packageVersion, pagesToScan, startServer, writeRaw } from './lib.mjs';

const AXE_SOURCE = axe.source;

/** Rule selections. `wcag22aaBp` is the headline configuration. */
export const AXE_MODES = {
  // Untouched axe.run(): default-enabled rules (target-size is disabled by default).
  default: null,
  // WCAG 2.0/2.1/2.2 A+AA plus best practices (enables target-size).
  wcag22aaBp: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'],
  // Upper bound: additionally wcag2aaa.
  allWithAaa: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'wcag2aaa', 'best-practice'],
};

const simplify = (list) =>
  list.map((r) => ({ id: r.id, impact: r.impact, targets: r.nodes.map((n) => n.target.join(' ')) }));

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
    await page.addScriptTag({ content: AXE_SOURCE });
    results[rel] = {};
    for (const [mode, tags] of Object.entries(AXE_MODES)) {
      const r = await page.evaluate(
        (t) => window.axe.run(t ? { runOnly: { type: 'tag', values: t } } : undefined),
        tags,
      );
      results[rel][mode] = { violations: simplify(r.violations), incomplete: simplify(r.incomplete) };
    }
  } catch (e) {
    results[rel] = { error: e.message };
  }
}
const browserVersion = await browser.version();
await browser.close();
server.close();

const out = writeRaw('raw-axe.json', {
  tool: 'axe-core',
  version: packageVersion('axe-core'),
  browser: browserVersion,
  modes: AXE_MODES,
  durationMs: Date.now() - t0,
  results,
});
console.log(`axe-core: ${Object.keys(results).length} pages -> ${out}`);
