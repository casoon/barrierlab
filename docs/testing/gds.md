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
`<h1>` on single-component snippets):

| Tool | Version | Mode / Ruleset | Fail | Review | Total | Fail % | Total % |
|---|---|---|---:|---:|---:|---:|---:|
| **BarrierLab (`a11y-static`)** | `main` (1 Jan 2027) | Static HTML + CSS, no browser | **51** | **42** | **93** | **35.9%** | **65.5%** |
| **Siteimprove Alfa** | `0.84.5` (`alfa-rules 0.121.0`) | Chrome 159, all 89 ACT/WCAG rules | 43 | 3 | 46 | 30.3% | 32.4% |
| **IBM Equal Access** | `4.0.36` (`IBM_Accessibility 7.3`) | Chrome 159, default policy | 37 | 8 | 45 | 26.1% | 31.7% |
| **axe-core** | `4.14.1` | Chrome 159, WCAG 2.2 AA + `best-practice` | 38 | 3 | 41 | 26.8% | 28.9% |
| **Pa11y / HTML_CodeSniffer** | `10.0.0` / `2.6.0` | Chrome 159, WCAG 2 AA + warnings | 31 | 7 | 38 | 21.8% | 26.8% |

Without a browser, `a11y-static` leads all four current open-source browser checkers in both
definite failures (**51** vs. Alfa 43, axe-core 38, IBM 37, Pa11y/HTMLCS 31) and total flagged
barriers (**93** vs. Alfa 46, IBM 45, axe-core 41, Pa11y/HTMLCS 38).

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
