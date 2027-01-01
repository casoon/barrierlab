// Shared helpers for the GDS comparison runners: paths, fixture list, static
// server, Chrome path and raw-output writing.
//
// Everything that varies between machines comes from the environment:
//
//   CHROME       absolute path of the Chrome/Chromium binary (required by the
//                browser-based runners)
//   GDS_DIR      GDS fixture cache (default: <repo>/target/gds-audit, filled by
//                `python3 xtask/gds/fetch.py target/gds-audit`)
//   OUT_DIR      raw output directory (default: <repo>/target/gds-compare)
//   PORT         static server port (default: 18742)

import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const PKG_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const REPO_ROOT = path.resolve(PKG_DIR, '..', '..');
export const GDS_DIR = path.resolve(process.env.GDS_DIR ?? path.join(REPO_ROOT, 'target', 'gds-audit'));
export const OUT_DIR = path.resolve(process.env.OUT_DIR ?? path.join(REPO_ROOT, 'target', 'gds-compare'));
export const PORT = Number(process.env.PORT ?? 18742);
export const BASE_URL = `http://127.0.0.1:${PORT}/`;

/** Path of the synthetic clean wrapper page (see BASELINE_HTML). */
export const BASELINE_REL = '__baseline__.html';

/** Viewport used by every browser-based runner. */
export const VIEWPORT = { width: 1280, height: 800 };

export function chromePath() {
  const chrome = process.env.CHROME;
  if (!chrome || !fs.existsSync(chrome)) {
    console.error(
      'Set CHROME to a Chrome binary, e.g.\n' +
        '  CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"',
    );
    process.exit(2);
  }
  return chrome;
}

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/**
 * Port of `gds_filename` in xtask/gds/src/main.rs, which replicates
 * `getFilename` in the upstream build/generate.js (its `.replace()` calls
 * without the global flag only replace the first occurrence).
 */
export function gdsFilename(category, name) {
  let s = `${category.toLowerCase()}-${name.toLowerCase()}`;
  s = s.replace(/[^a-z0-9\- ]/, '');
  s = s.replace('/', ' ');
  s = s.replace(':', '-');
  s = s.replace(/\s+/g, '-');
  s = s.replace(/-+/g, '-');
  return s;
}

/**
 * Port of `target_file` in xtask/gds/src/main.rs: document-level cases link
 * to a standalone page under example-pages/, all others have their own
 * tests/<slug>.html wrapped in the common GDS template.
 */
function fixtureFor(category, name, example) {
  if (!example.includes('<iframe')) {
    const start = example.indexOf('example-pages/');
    if (start >= 0) {
      const rest = example.slice(start);
      const end = rest.search(/["' >]/);
      return end >= 0 ? rest.slice(0, end) : rest;
    }
  }
  return `tests/${gdsFilename(category, name)}.html`;
}

/** The 142 GDS barriers in upstream tests.json order. */
export function loadFixtures() {
  const testsPath = path.join(GDS_DIR, 'tests.json');
  if (!fs.existsSync(testsPath)) {
    console.error(`${testsPath} missing; run: python3 xtask/gds/fetch.py target/gds-audit`);
    process.exit(2);
  }
  const tests = JSON.parse(fs.readFileSync(testsPath, 'utf8'));
  const fixtures = [];
  for (const [category, cases] of Object.entries(tests)) {
    for (const [name, data] of Object.entries(cases)) {
      const fixture = fixtureFor(category, name, data.example ?? '');
      if (!fs.existsSync(path.join(GDS_DIR, fixture))) {
        throw new Error(`fixture missing in GDS cache: ${fixture}`);
      }
      fixtures.push({ id: `${category}::${name}`, category, name, fixture });
    }
  }
  return fixtures;
}

/** Pages to scan: the baseline wrapper first, then each distinct fixture page once. */
export function pagesToScan() {
  const rels = [BASELINE_REL];
  for (const f of loadFixtures()) if (!rels.includes(f.fixture)) rels.push(f.fixture);
  return rels;
}

export function gdsCommit() {
  try {
    const c = JSON.parse(fs.readFileSync(path.join(GDS_DIR, 'commit.json'), 'utf8'));
    return { sha: c.sha, date: c.commit.committer.date };
  } catch {
    return { sha: null, date: null };
  }
}

// ---------------------------------------------------------------------------
// Static server
// ---------------------------------------------------------------------------

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.gif': 'image/gif',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.mp3': 'audio/mpeg',
  '.mp4': 'video/mp4',
  '.ogg': 'audio/ogg',
  '.pdf': 'application/pdf',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
};

/**
 * Clean baseline page: the same GDS wrapper template as every tests/*.html
 * fixture (lang, title, scripts, tests.css, h1, main) with one harmless
 * paragraph and no barrier. Whatever a tool reports here is wrapper noise,
 * not a detection; score.mjs uses it for the baseline-noise check.
 */
export const BASELINE_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <title>Accessibility tools audit test - Baseline - GDS accessibility team</title>
  <script src="assets/javascript/jquery-1.12.0.min.js"></script>
  <script src="assets/javascript/main.js"></script>
  <link rel="stylesheet" href="assets/stylesheets/tests.css" />
</head>
<body>
  <h1>Baseline test</h1>
  <main>
    <p>This is a clean baseline paragraph with no accessibility issues.</p>
  </main>
</body>
</html>`;

/** Serves GDS_DIR plus the baseline page on 127.0.0.1:PORT. Resolves to the server. */
export function startServer() {
  const server = http.createServer((req, res) => {
    const urlPath = decodeURIComponent(req.url.split('?')[0]);
    if (urlPath === `/${BASELINE_REL}`) {
      res.writeHead(200, { 'Content-Type': MIME['.html'] });
      res.end(BASELINE_HTML);
      return;
    }
    const fp = path.join(GDS_DIR, urlPath);
    if (!fp.startsWith(GDS_DIR) || !fs.existsSync(fp) || !fs.statSync(fp).isFile()) {
      res.writeHead(404);
      res.end('Not found');
      return;
    }
    const type = MIME[path.extname(fp).toLowerCase()] ?? 'application/octet-stream';
    res.writeHead(200, { 'Content-Type': type });
    fs.createReadStream(fp).pipe(res);
  });
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(PORT, '127.0.0.1', () => resolve(server));
  });
}

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

export function packageVersion(name) {
  const p = path.join(PKG_DIR, 'node_modules', ...name.split('/'), 'package.json');
  return JSON.parse(fs.readFileSync(p, 'utf8')).version;
}

export function writeRaw(file, data) {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const out = path.join(OUT_DIR, file);
  fs.writeFileSync(out, JSON.stringify({ runAt: new Date().toISOString(), ...data }, null, 2));
  return out;
}

export function readRaw(file) {
  const p = path.join(OUT_DIR, file);
  if (!fs.existsSync(p)) throw new Error(`${p} missing; run the corresponding runner first`);
  return JSON.parse(fs.readFileSync(p, 'utf8'));
}
