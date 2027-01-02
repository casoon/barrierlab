---
title: "Testing a website"
description: "How to test a page with the tools built on BarrierLab: from the terminal, after a build, in the running page and in a pipeline. What they do well, and where they fall short."
order: 0
---

BarrierLab itself checks nothing. It is the rule set and the report model; a tool supplies the
page. To test a website you pick the tool that fits the place where you want to look at it.
The BarrierLab rules carry the same rule ID in each of them, so a finding from one tool can be
matched with a finding from another. The reports themselves differ: see
[Comparing two reports](#comparing-two-reports).

## The first test, from the terminal

Two command-line tools read a page from its address and print a report.

**auditmysite** drives a real Chrome, so it sees the page as a visitor does: after scripts,
with computed styles and the browser's own accessibility tree. It needs a Chrome or Chromium
on the machine.

```bash
curl -fsSL https://raw.githubusercontent.com/casoon/auditmysite/main/install.sh | bash
auditmysite https://example.com
```

**barrierlab-cli** needs no browser. It fetches the HTML and the stylesheets, resolves the
cascade itself and runs the rules on that. It is quicker to set up on a server and sees less.
There is no release yet; it is built from the repository.

```bash
cargo install --git https://github.com/casoon/barrierlab-cli
barrierlab https://example.com
```

Both end with a summary and, below it, three lists: what failed, what needs a person to
decide, and what was not tested. The third list is part of the result, not a footnote.

## Which tool for which place

| Where you look | Tool | What it sees |
|---|---|---|
| A live page, from the terminal or CI | [auditmysite](https://github.com/casoon/auditmysite) | the rendered page in Chrome: DOM after scripts, styles, accessibility tree |
| A live page or a file, without a browser | [barrierlab-cli](https://github.com/casoon/barrierlab-cli) | the markup the server sends, plus its stylesheets |
| An Astro site after `astro build` | [astro-post-audit](https://github.com/casoon/astro-post-audit) | every page in `dist/`, offline, together with links and SEO |
| The running page, on your own site | [liveaudit](https://github.com/casoon/liveaudit) | the page in its current state, findings drawn on the element |
| Your own checker | the crates and `@casoon/a11y-wasm` | whatever your host hands over |

A sensible order: astro-post-audit or barrierlab-cli on every build, because they are fast and
need nothing else; auditmysite for the pages that depend on scripts and for a report you hand
to someone; liveaudit while you fix things in the page.

## What is different

**One rule, one ID.** `contrast/text-insufficient` names the same rule in a build log, a
terminal report and a marker in the browser. It is written once, here, not copied into each
tool.

**"Not run" is not "passed".** A rule that lacks its input, such as contrast without computed
styles or focus visibility without a moving focus, appears in the report as not run, with the
reason. A clean report from a tool that could only see the source says so in its summary
instead of looking like a full pass.

**What a machine cannot decide becomes a checklist.** Whether an alternative text describes
the image, whether errors are explained, whether a time limit can be extended: these appear
as items to check by hand, once per page where they apply.

**Built for pipelines.** Exit codes carry the verdict and the JSON names every finding by its
rule ID. auditmysite and barrierlab-cli are single compiled binaries; neither needs a Node toolchain on the machine
that runs it.

**HTML conformance in the same run.** [html-conform](../html-conform/index.md) checks markup
against the HTML standard in-process, measured against the Nu Html Checker's own test files,
so a validity check does not need a Java service next to the audit.

## Comparing two reports

A shared rule ID says which rule a finding belongs to. It does not make two reports
interchangeable: barrierlab-cli writes the BarrierLab report directly, auditmysite has a format
of its own with rules and scoring of its own, and each tool is released on its own schedule.
Before reading a difference as a difference in the page, check three things:

- **Rule version.** Two tool releases can carry different versions of the same rule.
- **Scope of the run.** Which pages, which modules or rule sets and which WCAG level.
- **Data the tool had.** Page source only, the rendered DOM, computed styles and layout. A rule
  that lacks its input does not run.

## In a pipeline

barrierlab-cli ends with exit code 1 when a rule failed, 0 when none did and 2 when it could
not read the page. That is enough for a CI step:

```bash
barrierlab https://staging.example.com --json > report.json
```

`--fail-on review` makes findings that need review fail the step too. auditmysite writes
JSON or a PDF report (`-f json -o report.json`); astro-post-audit fails the build itself.
Because the rule IDs are stable, a pipeline can compare today's report with yesterday's and
show only what changed.

## External benchmarks

BarrierLab is measured against two independent, publicly maintained accessibility benchmarks
written outside this project:

1. **[W3C ACT Rules test cases](act.md)** (W3C ACT Rules Community Group) — the 1,213 test
   cases of 87 rules the W3C publishes; BarrierLab maps 49 rules (753 counted test cases).
   Counted with the W3C's own code (act-tools, success criteria included), on **1 January
   2027** from the page source alone (`a11y-static` 0.8.0, `a11y-rules` 0.33.0 from `main`)
   BarrierLab implements **23 rules consistently** (19 approved, 4 proposed) and **16
   partially**: 643 cases right, 86 undecided, 24 wrong. Inside Chrome (`auditmysite` 2.5.1,
   built on `a11y-rules` 0.31.12, same day) it reaches **22 consistent** (20 approved, 2
   proposed) and **12 partial**: 608 cases right, 123 undecided, 22 wrong. For comparison, the W3C lists
   axe-core 4.14.1 at 35 consistent (30 approved, 5 proposed) and 9 partial; axe-core is ahead.
   The BarrierLab figures are own runs, not yet on the W3C's list. An earlier own run against
   the Community Group's current test cases, without the success-criterion check, gave 42
   consistent and 8 partial rules; [why the two differ](act.md#why-the-earlier-figure-was-higher).
2. **[UK GDS Accessibility Tool Audit](gds.md)** (UK Government Digital Service,
   `alphagov/accessibility-tool-audit`) — 142 documented accessibility barriers across 19
   categories. BarrierLab detected **34% more definite accessibility failures than axe-core
   4.14.1 (51 vs. 38 of 142)**, using static HTML and CSS analysis without a browser
   (`a11y-static` 0.8.0; axe-core in Chrome 159 with WCAG 2.2 AA + `best-practice`; 1 January
   2027; self-run, reproducible benchmark:
   [`xtask/gds-compare`](https://github.com/casoon/barrierlab/tree/main/xtask/gds-compare)).
   That is an automatic failure rate of **51 / 142 (35.9%)**; including review hints,
   BarrierLab flags **93 / 142 (65.5%)**, and it marks **2** layout/geometry barriers
   explicitly as `not_run`. The other browser checkers of the same run (failures + review
   hints): Siteimprove Alfa 0.84.5: 43 + 3; IBM Equal Access 4.0.36: 37 + 8; Pa11y 10.0 /
   HTML_CodeSniffer 2.6: 31 + 7. Every match is strictly scoped to the rule(s) testing that
   specific barrier. This measures recall only: GDS has no corrected counterpart pages, so
   false-positive rates are not yet measured ([limitations](gds.md#limitations)).

*Note on internal practice pages:* The authors of BarrierLab also maintain a small set of 22
practice pages with paired control pages on [barrierlab.eu](https://barrierlab.eu/tools/coverage/)
for regression checks. Because those fixtures are self-authored rather than an independent
standard, the W3C ACT Rules suite and the UK GDS Accessibility Tool Audit above are the primary
yardsticks.

## Where it falls short

- **Young and small.** The rule set is checked against real pages and its own corpus, but it
  has seen far fewer sites than engines that have been in use for years. Expect false positives that others
  fixed long ago, and report them.
- **barrierlab-cli is not released.** It is built from source with a Rust toolchain; there is
  no binary to download yet.
- **Without a browser, the page is the source.** barrierlab-cli and astro-post-audit do not see
  what scripts build, where things sit on screen, focus, target sizes or reflow. Those rules
  are reported as not run. For a single-page application the result says little.
- **Its own cascade is not a browser.** barrierlab-cli computes styles itself. Container
  queries and a few selectors leave values undetermined, and the computation has not been
  compared with a browser on a large corpus.
- **No browser extension.** liveaudit runs inside your own page, behind a script tag; it is not
  an extension you point at someone else's site.
- **One maintainer, a small community.** Where the project stands is recorded in
  [project state](https://github.com/casoon/barrierlab/blob/main/docs/project-state.md)
  (German).

Every point on this list is an open question, and the good ones become
[issues](https://github.com/casoon/barrierlab/issues). A false positive or a missed barrier on
a real page is the most useful report there is: it comes with a case, and a rule only changes
with a case.
