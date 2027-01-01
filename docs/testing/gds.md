---
title: "UK GDS Accessibility Tool Audit"
description: "How BarrierLab (a11y-static) performs on the 142 accessibility barriers of the independent UK Government Digital Service audit, broken down by category."
order: 2
---

The [Accessibility Tool Audit](https://github.com/alphagov/accessibility-tool-audit) by the UK
Government Digital Service (GDS) is an independent, public collection of **142 documented
accessibility barriers** across 19 categories, originally built to evaluate how much of
accessibility testing automated checkers can cover and where human review remains essential.
The test cases are maintained outside BarrierLab and released under the MIT License
(Crown Copyright, Government Digital Service).

**BarrierLab detected 34% more definite accessibility failures than axe-core 4.14.1 (51 vs. 38
of 142) on the public UK GDS test suite, using static HTML and CSS analysis without a
browser.** BarrierLab: `a11y-static` 0.8.0 / `a11y-rules` 0.33.0 on the page source; axe-core:
4.14.1 in headless Chrome 159 with the WCAG 2.2 AA and `best-practice` tags. Measured on
1 January 2027 in a self-run, reproducible benchmark
([`xtask/gds-compare`](https://github.com/casoon/barrierlab/tree/main/xtask/gds-compare),
see [Limitations](#limitations)).

- **Automatic failure rate:** 51 of 142 barriers (35.9%) reported as definite failures.
- **Total coverage, including review hints:** 93 of 142 (65.5%) — the 51 failures plus 42
  targeted review findings that hand a barrier to a person.

## Result

Run of **1 January 2027** against all 142 test cases of
`alphagov/accessibility-tool-audit` (upstream commit `e9e46115caf5`, 22 May 2019), using
`a11y-static` 0.8.0 and `a11y-rules` 0.33.0 on the HTML source and linked CSS (`tests.css`),
without a browser:

| Classification | Barriers | Share |
|---|---:|---:|
| Reported as failure (`Fail`) | 51 | 35.9% |
| Handed to a person (`Review`) | 42 | 29.6% |
| **Total flagged (`Fail` + `Review`)** | **93** | **65.5%** |
| Explicitly `not_run` (requires browser layout/geometry) | 2 | 1.4% |
| Not detected (`None`) | 47 | 33.1% |
| **Total** | **142** | **100%** |

Without a browser, `a11y-static` flags **93 of 142** barriers (51 definite failures and 42
targeted review findings) and explicitly records **2** further layout/geometry barriers as
`not_run` (`targets/size` / `targets/size-enhanced` and
`reflow/min-width` / `keyboard/scrollable-region-not-focusable`) instead of treating them as
passed.

The remaining 47 barriers are not detected statically. Most of them inherently require a live
browser, JavaScript execution, visual inspection, or human judgment (plain language, reading
order via CSS floats, lightbox focus trapping and ESC handling, animated GIFs, descriptive alt
text, link destinations, colour-only meaning, or deprecated non-WCAG HTML syntax such as
`<center>` and `<font>`).

## Breakdown by category

| Category | Barriers | Fail | Review | Flagged | Not run (needs browser) | Not detected |
|---|---:|---:|---:|---:|---:|---:|
| Buttons | 4 | 3 | 1 | 4 | 0 | 0 |
| CSS | 5 | 0 | 3 | 3 | 0 | 2 |
| Colour and Contrast | 6 | 5 | 0 | 5 | 0 | 1 |
| Content | 5 | 0 | 1 | 1 | 0 | 4 |
| Forms | 19 | 10 | 5 | 15 | 0 | 4 |
| Frames | 2 | 1 | 0 | 1 | 0 | 1 |
| HTML | 11 | 1 | 0 | 1 | 0 | 10 |
| Headings | 4 | 1 | 3 | 4 | 0 | 0 |
| Images | 10 | 4 | 1 | 5 | 0 | 5 |
| Keyboard Access | 16 | 1 | 5 | 6 | 0 | 10 |
| Language of content | 9 | 6 | 1 | 7 | 0 | 2 |
| Links | 20 | 6 | 12 | 18 | 0 | 2 |
| Lists | 4 | 3 | 1 | 4 | 0 | 0 |
| Multimedia | 3 | 0 | 2 | 2 | 0 | 1 |
| Navigation | 1 | 0 | 0 | 0 | 1 | 0 |
| Page Layout | 1 | 0 | 0 | 0 | 1 | 0 |
| Page Title | 3 | 2 | 0 | 2 | 0 | 1 |
| Tables | 11 | 6 | 2 | 8 | 0 | 3 |
| Typography | 8 | 2 | 5 | 7 | 0 | 1 |
| **Total** | **142** | **51** | **42** | **93** | **2** | **47** |

## Methodology and strict matching criteria

Each barrier in `alphagov/accessibility-tool-audit` is published as an isolated HTML page under
`tests/<slug>.html` (with 10 document-level barriers such as missing `<title>`, invalid `lang`,
missing `<h1>`, unorganised content, and keyboard trap pointing to standalone fixtures under
`example-pages/*.html`). The runner parses each fixture and loads its linked stylesheets
(`assets/stylesheets/tests.css`) via `a11y_static::Sheet::new`.

To avoid overcounting, a barrier is **never** credited just because *some* finding occurred on
its page. The GDS single-test wrapper template lacks `<meta name="viewport">`, landmarks, and a
skip link, and several examples carry incidental issues unrelated to the barrier under test (such
as an `<h4>` inside a reading-order snippet, a missing submit button on an error-identification
form, or AAA contrast on a hint text). Therefore:

- Every test case is matched strictly against an explicit, auditable rule mapping (`MAPPING` in
  [`xtask/gds/src/main.rs`](https://github.com/casoon/barrierlab/blob/main/xtask/gds/src/main.rs))
  containing only the BarrierLab rule ID(s) that directly test that barrier.
- **Fail**: at least one mapped rule reported `Outcome::Fail`.
- **Review**: no mapped rule reported `Outcome::Fail`, and at least one reported `Outcome::Review`.
- **Not run**: no mapped rule reported `Fail` or `Review`, and at least one mapped rule appeared
  in `report.rule_runs` with `NotRun::CapabilityMissing`.
- **Not detected**: neither a mapped finding nor a mapped `not_run` note was emitted, or
  BarrierLab has no automated rule for the barrier.

### Conservative exclusions and notable cases

- **`CSS: display:none` / `visibility:hidden` hiding text from screen readers** — On
  `<a href="football.html">Read more <span style="display:none"> about football</span></a>`,
  `a11y-static` omits the hidden span when computing the accessible name and flags `"Read more"`
  via `links/generic-name` (`Review`). Both cases are **excluded** from the count because no rule
  directly checks whether CSS hiding removes intended screen-reader text (a non-generic visible
  prefix would not have fired).
- **`HTML: Duplicate id`** — `<div id="nav">` appears twice without being referenced by `for`,
  `aria-labelledby`, `aria-describedby`, or `headers`. Because WCAG 2.2 removed 4.1.1 Parsing,
  BarrierLab's `ids/duplicate` only flags *referenced* duplicate IDs (matching axe-core's
  `duplicate-id-aria`), so this case is honestly counted as **not detected**.
- **`HTML` obsolete elements and parse errors** — `<center>`, `<font>`, and mismatched closing
  tags are HTML conformance errors checked by [`html-conform`](../html-conform/index.md), not
  WCAG rules in `a11y-static`, and are counted as **not detected** here.
- **`Tables: Table used for layout`** — **Excluded** even though `tables/name-missing` and
  `tables/header-missing` fire, because those rules assume a data table rather than identifying
  a layout table. (`Table nested within table` and `Table nested within table header` are flagged
  specifically by `tables/nested`.)
- **`Tables: Table has no scope attributes`** — Counted as `Fail` via
  `tables/header-without-data`: in GDS's two-axis table with an empty `<td>` corner cell,
  omitting `scope` leaves all five `<th>` headers unassigned to any data cell under the WHATWG
  HTML table header algorithm. Adding `scope="col"` and `scope="row"` clears all five failures.

## Same-day head-to-head comparison (1 January 2027)

To compare against current tool versions rather than 2017–2019 figures, we ran four current
open-source browser checkers in headless Google Chrome (`159.0.8154.113`) on the exact same
142 GDS fixtures on **1 January 2027**, using the same anti-noise methodology (running each tool
on a clean GDS baseline wrapper first and crediting only findings that directly target the
barrier under test, excluding wrapper-template noise such as missing landmarks, viewport, or
`<h1>` on single-component snippets). The runner, with pinned tool versions, the per-barrier
rule mapping for every tool and the per-case results, is
[`xtask/gds-compare`](https://github.com/casoon/barrierlab/tree/main/xtask/gds-compare)
([`results.json`](https://github.com/casoon/barrierlab/blob/main/xtask/gds-compare/results.json)).
The table is sorted by definite failures:

| Tool | Version | Mode / Ruleset | Fail | Review | Total | Fail % | Total % |
|---|---|---|---:|---:|---:|---:|---:|
| **BarrierLab (`a11y-static`)** | `0.8.0` (`a11y-rules 0.33.0`) | Static HTML + CSS, no browser | **51** | **42** | **93** | **35.9%** | **65.5%** |
| **Siteimprove Alfa** | `0.84.5` (`alfa-rules 0.121.0`) | Chrome 159, all 89 ACT/WCAG rules | 43 | 3 | 46 | 30.3% | 32.4% |
| **axe-core** | `4.14.1` | Chrome 159, WCAG 2.2 AA + `best-practice` | 38 | 3 | 41 | 26.8% | 28.9% |
| **IBM Equal Access** | `4.0.36` (`IBM_Accessibility 7.3`) | Chrome 159, default policy | 37 | 8 | 45 | 26.1% | 31.7% |
| **Pa11y / HTML_CodeSniffer** | `10.0.0` / `2.6.0` | Chrome 159, WCAG 2 AA + warnings | 31 | 7 | 38 | 21.8% | 26.8% |

In this run, `a11y-static` without a browser reports more definite failures than each of the
four browser checkers (**51** vs. Alfa 43, axe-core 38, IBM 37, Pa11y/HTMLCS 31). Including
review hints it flags **93** barriers (vs. Alfa 46, IBM 45, axe-core 41, Pa11y/HTMLCS 38);
review hints are weaker evidence than failures, and tools differ in how readily they emit them,
so the failure column is the fairer comparison.

Two notes from the runner: axe-core's untouched default `axe.run()` scores 37 + 3 (the
`target-size` rule is off by default), and with `wcag2aaa` added 38 + 4. Alfa's 43 includes
*Inadequate line height used* via `sia-r73`, a rule that also fires on the clean baseline
wrapper; the runner keeps that credit as a documented override (the flagged paragraph is the
example with `line-height: 90%`) and reports 42 + 3 without it. For reference, the published
`auditmysite` 2.5.1 binary (BarrierLab rules inside Chrome, an older rule set than
`a11y-static` 0.8.0) scores 36 + 19 at WCAG 2.2 AA and 36 + 24 at AAA.

## Limitations

- **Recall only.** The GDS suite contains only pages *with* barriers and no corrected
  counterpart pages, so it measures how many barriers a tool finds, not how often it raises
  false alarms. False-positive rates are not yet measured here; for paired passing/failing
  cases see the [W3C ACT Rules results](act.md).
- **Self-run by the BarrierLab authors.** The GDS fixtures are independent, but the comparison
  runs, the rule mappings and the scoring are ours. They are published so anyone can rerun and
  challenge them.
- **Comparison tools configured as documented.** Each tool runs with the configuration listed
  in the table and in the runner (e.g. axe-core with WCAG 2.2 AA + `best-practice` tags,
  HTML_CodeSniffer WCAG2AA with warnings, IBM default policy with a pinned rule archive,
  all Alfa rules). Other configurations give other numbers.
- **One barrier, one credit.** A barrier counts if at least one mapped rule fires on its
  fixture; the number of findings per page is not compared.

## Historical context from the GDS study

The GDS repository also includes its original historical evaluation (`analysis.json`) of 13
automated tools tested between 2017 and 2019 (mostly inside a browser or via hosted crawlers).
In that study, individual tools reported between **18 and 57** errors/warnings and between
**23 and 71** total issues when manual checks were included (for example: SortSite 57 + 0,
Tenon 48 + 0, WAVE 43 + 12, axe-core 41 + 2, Siteimprove 41 + 10, FAE 40 + 31, Asqatasun
35 + 32, HTML_CodeSniffer 29 + 19). Note that several of SortSite's 57 historical errors are
best-practice or HTML-conformance checks (`Missing H1`, `target="_blank"`, `Very small text`,
`Plain language`, unreferenced `Duplicate id`, `<center>`, `<font>`, mismatched tags) that
BarrierLab intentionally classifies as `Review` or delegates to `html-conform`.

## Run it yourself

```bash
python3 xtask/gds/fetch.py target/gds-audit
cargo run --release --manifest-path xtask/gds/Cargo.toml -- target/gds-audit \
  --summary xtask/gds/results.json --markdown target/gds-audit/table.md
```

The first command fetches the upstream GDS repository archive into `target/gds-audit` (the
third-party test files are not committed to this repository). The second runs `a11y-static` over
all 142 test cases, prints the per-category summary, and writes the machine-readable per-case
results to [`xtask/gds/results.json`](https://github.com/casoon/barrierlab/blob/main/xtask/gds/results.json).

To rerun the head-to-head comparison (needs Node.js 20+, Chrome and network access; not part
of CI):

```bash
python3 xtask/gds/fetch.py target/gds-audit
cd xtask/gds-compare
npm ci
export CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
npm run all          # SKIP_AUDITMYSITE=1 npm run all without the auditmysite binary
```

This runs axe-core, Pa11y, IBM Equal Access, Siteimprove Alfa and (optionally) auditmysite
over every fixture, writes the raw output to `target/gds-compare/` and the scored summary to
[`xtask/gds-compare/results.json`](https://github.com/casoon/barrierlab/blob/main/xtask/gds-compare/results.json).
The per-barrier rule mapping for each tool is in `xtask/gds-compare/src/score.mjs`.
