// auditmysite runner (optional): runs the published auditmysite binary
// (BarrierLab rules inside a live Chrome session) over the same pages at
// WCAG 2.2 AA and AAA. auditmysite is a separate product with its own
// repository; it is not installed by npm.
//
//   AUDITMYSITE  path of the auditmysite binary (default: `auditmysite` on PATH)
//
// Raw output (large, ~16 MB each): $OUT_DIR/raw-ams-aa.json, raw-ams-aaa.json.

import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { BASE_URL, OUT_DIR, chromePath, pagesToScan, startServer } from './lib.mjs';

const bin = process.env.AUDITMYSITE ?? 'auditmysite';
const chrome = chromePath();
fs.mkdirSync(OUT_DIR, { recursive: true });
const urlFile = path.join(OUT_DIR, 'urls.txt');
fs.writeFileSync(urlFile, pagesToScan().map((rel) => BASE_URL + rel).join('\n') + '\n');

const version = execFileSync(bin, ['--version'], { encoding: 'utf8' }).trim();

// The child must run asynchronously so the in-process server keeps serving.
function run(args) {
  return new Promise((resolve, reject) => {
    const child = spawn(bin, args, { stdio: 'inherit' });
    child.on('error', reject);
    child.on('exit', (code) => (code === 0 ? resolve() : reject(new Error(`${bin} exited with ${code}`))));
  });
}

const server = await startServer();
try {
  for (const level of ['aa', 'aaa']) {
    const out = path.join(OUT_DIR, `raw-ams-${level}.json`);
    const args = ['--url-file', urlFile, '--modules', 'a11y', '-l', level, '-f', 'json', '-o', out,
      '--browser-path', chrome,
      // exit 0 once the report is written; otherwise the exit code encodes the FAIL verdict
      '--report-mode'];
    console.log(`${bin} ${args.join(' ')}`);
    await run(args);
    console.log(`${version} (${level}) -> ${out}`);
  }
} finally {
  server.close();
}
