# GDS comparison runner

Runs current open-source accessibility checkers on the 142 barriers of the
[UK GDS Accessibility Tool Audit](https://github.com/alphagov/accessibility-tool-audit)
and scores them with the same strict method that
[`xtask/gds`](../gds/src/main.rs) uses for BarrierLab (`a11y-static`). The result is
[`results.json`](results.json); the write-up is [`docs/testing/gds.md`](../../docs/testing/gds.md).

This is a self-run benchmark by the BarrierLab authors. It needs Chrome and network access
(npm packages, GDS fixtures, IBM rule archive), so it is **not** part of CI.

## Run it

```bash
python3 xtask/gds/fetch.py target/gds-audit            # GDS fixtures (not committed)
cd xtask/gds-compare
npm ci                                                  # exact versions from package-lock.json
export CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
npm run all                                             # all runners + scorer -> results.json
# or one by one: npm run run:axe | run:pa11y | run:ibm | run:alfa | run:auditmysite, then npm run score
```

`run:auditmysite` needs the separate [auditmysite](https://github.com/casoon/auditmysite)
binary (`AUDITMYSITE=/path/to/auditmysite`, default: on `PATH`); skip it with
`SKIP_AUDITMYSITE=1 npm run all`. The BarrierLab row is copied from
[`xtask/gds/results.json`](../gds/results.json), produced by `xtask/gds`.

Raw tool output goes to `target/gds-compare/` (override with `OUT_DIR`); only the summary
is committed. Other knobs: `GDS_DIR` (fixture cache), `PORT` (static server, default 18742).

## Files

| File | Purpose |
|---|---|
| `src/lib.mjs` | Fixture list (port of `target_file`/`gds_filename` from `xtask/gds`), static server, baseline page |
| `src/run-axe.mjs` | axe-core 4.14.1 in Chrome via puppeteer-core; default, WCAG 2.2 AA + best-practice, and AAA selections |
| `src/run-pa11y.mjs` | Pa11y 10.0.0, HTML_CodeSniffer runner, WCAG2AA, warnings included |
| `src/run-ibm.mjs` | IBM Equal Access `accessibility-checker` 4.0.36, config in `.achecker.yml` (rule archive pinned) |
| `src/run-alfa.mjs` | Siteimprove Alfa (`alfa-rules` 0.121.0 via `alfa-puppeteer` 0.84.5), all rules |
| `src/run-auditmysite.mjs` | auditmysite binary at WCAG 2.2 AA and AAA (optional) |
| `src/score.mjs` | Per-barrier rule mapping for every tool, baseline-noise filter, writes `results.json` |

## Method in short

- Every tool scans every fixture page in headless Chrome at 1280×800, plus a clean copy of the
  GDS wrapper template (`__baseline__.html`).
- A barrier counts for a tool only if a rule listed for that barrier in the tool's mapping in
  `src/score.mjs` fired on its fixture. **Fail** = definite failure reported by a mapped rule;
  **Review** = only review/needs-check results from mapped rules.
- A mapped rule that also fires on the clean baseline wrapper is not credited on wrapper-based
  fixtures, unless an entry in `BASELINE_OVERRIDES` documents why. `results.json` lists the
  baseline rules per tool, the overrides that were applied, and the counts without them.
- Recall only: GDS has no corrected counterpart pages, so false-positive rates are not measured.

This package is deliberately outside the pnpm workspace (`pnpm-workspace.yaml` lists only
`packages/*` and `site`) and uses npm with its own `package-lock.json`.
