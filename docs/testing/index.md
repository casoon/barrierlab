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

## Next to other engines

The most widely used engine for this work is axe-core, inside Lighthouse, browser extensions
and many test setups. BarrierLab does the same job, so the two are compared whether anyone
intends it or not.

The [test bench](https://barrierlab.eu/tools/coverage/) of barrierlab.eu has practice pages
with 22 known barriers in the web pages (a PDF file with 5 more is not counted here). Its
authors built the pages and maintain BarrierLab; the barriers are a selection, not a sample of
the web. On 12 and 13 November 2026, axe-core 4.13.0 reported 8 of the 22 as failures and handed
1 more to a person; barrierlab-cli 0.1.0 reported 8 and handed 3 more to a person. Neither
flagged anything on the corrected versions of the pages, and no tool in that run reported more
than 10. The bench has published later runs since: barrierlab-cli 0.1.0 on 23 November with 10
failures and 6 for a person, auditmysite 2.3.0 on 17 December with 11 and 6, the latter with
failures on corrected pages that are not there. As of 19 December, 4 barriers of the bench are
reported by none of its tools, neither as a failure nor for review.

These counts hold for these pages. They do not say which share of the barriers on another
website an automated check finds.

The second yardstick is the set of [W3C ACT test cases](act.md), written by neither side. The
runs here cover the 611 test cases of the 43 ACT rules BarrierLab maps, out of 1,134 in all.
From the page source (a11y-static 0.6.1, a11y-rules 0.31.2, 26 November 2026) BarrierLab
implements 36 rules consistently and 5 partially: 563 cases right, 45 undecided, 3 wrong.
Inside Chrome (auditmysite 2.0.2 on a11y-rules 0.30.10, 17 November 2026) it is 41 and 2: 580
right, 31 undecided, none wrong. For axe-core 4.14.1 the W3C lists 35 and 9 (report of 5
December 2026); [other tools](act.md#other-tools) are listed next to it. Those are the W3C's figures and the BarrierLab ones are its own runs, which do
not repeat the W3C's check of the success criteria a tool names. The page has every rule and
every remaining wrong case.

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
