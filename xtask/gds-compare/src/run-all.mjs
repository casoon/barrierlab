// Runs every runner one after another, then the scorer.
// Set SKIP_AUDITMYSITE=1 to leave out the auditmysite binary.

import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { PKG_DIR } from './lib.mjs';

const steps = ['run-axe', 'run-pa11y', 'run-ibm', 'run-alfa'];
if (!process.env.SKIP_AUDITMYSITE) steps.push('run-auditmysite');
steps.push('score');

for (const step of steps) {
  console.log(`\n== ${step} ==`);
  const r = spawnSync(process.execPath, [path.join(PKG_DIR, 'src', `${step}.mjs`), ...process.argv.slice(2)], {
    stdio: 'inherit',
  });
  if (r.status !== 0) process.exit(r.status ?? 1);
}
