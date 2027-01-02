---
title: "W3C ACT test cases"
description: "How the BarrierLab rules fare on the public test cases of the W3C ACT Rules, counted with the W3C's own code: per rule, with every wrong result and every mismatching success criterion."
order: 1
---

The [ACT Rules](https://www.w3.org/WAI/standards-guidelines/act/) of the W3C describe
accessibility checks precisely enough that two tools can be held to the same answer. Each rule
comes with test cases: small pages that must pass, must fail, or to which the rule does not
apply. The W3C publishes, per tool, how many rules it implements consistently with those cases.
It is the most neutral yardstick there is for an automated checker: the cases are written by
the ACT Rules Community Group, not by the tool's maker.

## Result

Run of **1 January 2027** against the 1,213 test cases of 87 ACT rules that the W3C publishes
(`content-assets/wcag-act-rules/testcases.json` of
[w3c/wcag-act-rules](https://github.com/w3c/wcag-act-rules); 37 rules have an approved
version), with `a11y-static` 0.8.0 and `a11y-rules` 0.33.0 from `main` (the BarrierLab rules on
the page source, no browser). The EARL report was read by
[act-tools](https://github.com/act-rules/act-tools), the code behind the W3C implementation
reports, the same way the W3C reads a registered implementation (see
[Checked with the W3C's code](#checked-with-the-w3cs-code)):

| | BarrierLab, page source (own run, 1 Jan 2027) | axe-core 4.14.1 (W3C report) |
|---|---|---|
| WCAG (approved) rules: consistent / partial / inconsistent | 19 / 8 / 6 | 30 / 0 / 2 |
| Proposed rules: consistent / partial / inconsistent | 4 / 8 / 4 | 5 / 9 / 4 |
| **Together: consistent / partial** | **23 / 16** | **35 / 9** |

axe-core is ahead. BarrierLab maps 49 of the 87 rules; of their 753 counted test cases 643 come
out right, 86 undecided and 24 wrong. The BarrierLab figures are this repository's own run,
computed with the W3C's code but not (yet) on the W3C's list; the axe-core figures are the
W3C's, from its [implementation report](https://www.w3.org/WAI/standards-guidelines/act/implementations/axe-core/).

The measured rules are the state of `main` (PRs #429 and #430 and the two success-criterion
corrections below), which is not released yet: the report names `a11y-static` 0.8.0 /
`a11y-rules` 0.33.0, the versions in the manifests. Before it goes to the W3C it has to be
regenerated from the release that contains these rules.

### Why the earlier figure was higher

An earlier own run of the same day gave **42 consistent and 8 partial** rules (626 cases right,
86 undecided, 3 wrong): an own run against the Community Group's current test cases on
act-rules.github.io, without the success-criterion check. It is not comparable with the W3C's
figures for other tools, for three reasons:

1. **Success criteria.** The W3C counts a rule as consistent only if the criteria a tool names
   on its failed and undecided results include every criterion the ACT rule requires and none
   it does not list. Seven rules that are otherwise consistent are partial for that reason
   alone (`46ca7f`, `e086e5`, `c487ae`, `307n5z`, `6cfa84`, `a1b64e`, `ffd0e9`); see
   [Success criteria](#success-criteria).
2. **Approved rule versions.** For a rule with an approved version the W3C counts only that
   version's test cases. The approved text-spacing rules (`24afc2`, `9e45ec`, `78fd32`) accept
   `!important` spacing that is wide enough; the BarrierLab rules follow the Community Group's
   newer versions, which reject any `!important` spacing. Five passing examples come out failed,
   so the three rules are inconsistent.
3. **Different test cases.** The W3C's copy is not the Community Group's site: the test case IDs
   differ, and several rules carry other versions or new examples. `2ee8b8` has 36 cases instead
   of 13 (9 come out wrong), `80af7b` counts a page as passed that was a failed example before,
   and `8fc3b6`, `akn7bn` and `cae760` have inapplicable examples the rules flag. Three mapped
   rules (`3ea0c8`, `5b7ae0`, `e6952f`) are not in the W3C's set at all.

Every wrong case is listed in [Wrong cases](#wrong-cases).

## In a browser

The same rules run inside a browser when a host hands them the rendered page.
[auditmysite](https://github.com/casoon/auditmysite) does that in Chrome: computed styles,
layout, scroll extents, the colours text is drawn with, the playback of autoplaying media. Run
of **1 January 2027** with auditmysite 2.5.1 across the 782 test case pages of the mapped
rules, `--level aaa` so that the AAA rules run too, counted the same way:

| | BarrierLab, page source | BarrierLab in auditmysite 2.5.1 | axe-core 4.14.1 (W3C report) |
|---|---|---|---|
| WCAG (approved) rules: consistent / partial / inconsistent | 19 / 8 / 6 | 20 / 7 / 6 | 30 / 0 / 2 |
| Proposed rules: consistent / partial / inconsistent | 4 / 8 / 4 | 2 / 5 / 9 | 5 / 9 / 4 |
| **Together: consistent / partial** | **23 / 16** | **22 / 12** | **35 / 9** |
| test cases right / undecided / wrong | 643 / 86 / 24 | 608 / 123 / 22 | — |

auditmysite 2.5.1 is built with `a11y-rules` 0.31.12 and `style-cascade` 0.4.5, not with the
rule set measured above: the rules added or corrected since (among them `keyboard/blur-trap`,
`frames/negative-tabindex-interactive`, `text/overflow-clipped`, `markup/duplicate-attribute`
and the two success-criterion corrections) reach it with its next release. A rule it has not
taken up yet is undecided in this run. Because it runs in Chrome, it turns `09o5cg` and `afw4f7`
(contrast, including script-built shadow roots) into consistent rules, while `97a4e1` (older
SC set) and the unshipped rules stay partial or inconsistent.

The previous browser run (17 November 2026, auditmysite 2.0.2 on `a11y-rules` 0.30.10, against
the Community Group's test cases and without the success-criterion check) gave 41 consistent and
2 partial rules; like the 42 above, that figure is not comparable with the W3C's.

To repeat the run:

```bash
cargo run --manifest-path xtask/act/Cargo.toml -- target/act --urls target/act/urls.txt
auditmysite --url-file target/act/urls.txt --modules a11y --level aaa -f json --per-page-reports -o target/act/auditmysite
cargo run --manifest-path xtask/act/Cargo.toml -- target/act --auditmysite target/act/auditmysite --summary xtask/act/results-auditmysite.json
```

The URL list points at the W3C's own build of w3c/wcag-act-rules on Netlify
(`wai-wcag-act-rules.netlify.app`, the copy the axe-core report is run against, with the same
files under the same content hashes): www.w3.org answers a burst of page loads with HTTP 429.
The runner maps the addresses back, so the EARL report names the www.w3.org test cases. A finding
auditmysite files as a review hint is undecided, never passed.

## Other tools

The W3C [lists the implementations](https://www.w3.org/WAI/standards-guidelines/act/implementations/)
it has data for. These are the fully automated tools as of 27 December 2026, by the number of ACT
rules they implement consistently, with the two BarrierLab runs next to them:

| Tool | WCAG rules | Proposed rules | Together |
|---|---:|---:|---:|
| Webmate Accessibility Workbench | 33 | 15 | 48 |
| SortSite 2026.62 | 34 | 9 | 43 |
| Total Validator (+Browser) 17.4.0 | 33 | 10 | 43 |
| UsableNet AQA 2026.03 | 32 | 6 | 38 |
| axe-core 4.14.1 | 30 | 5 | 35 |
| QualWeb 3.0.0 | 23 | 9 | 32 |
| Alfa 0.118.0 | 27 | 3 | 30 |
| *BarrierLab, page source (`a11y-static` 0.8.0 / `main`, own run)* | *19* | *4* | *23* |
| IBM Equal Access Accessibility Checker 3.1.42-rc.0 | 21 | 2 | 23 |
| *BarrierLab in auditmysite 2.5.1 (own run)* | *20* | *2* | *22* |
| @accesslint/core 0.21.0 | 5 | 0 | 5 |

The BarrierLab rows are computed with the W3C's code from the published EARL reports, but they
are not on the W3C's list. The counts say how many rules a tool gets right on these test cases,
not how many barriers it finds on a website.

## Categories

The categories follow `getConsistency` in
[act-rules/act-tools](https://github.com/act-rules/act-tools). If a rule has test cases of an
approved version, only those count:

- **consistent**: no passing or inapplicable example is reported as failing, no failing example
  is reported as passing or inapplicable, every case has a result, at least one failing example
  is found, and the success criteria match (below). Undecided is allowed on some examples;
- **partial**: no false alarm, and at least one failing example is found — or some case is
  undecided and every inapplicable example is reported as passing or inapplicable;
- **not consistent**: anything else.

A test case counts as failing for BarrierLab when one of the mapped rules reports `FAIL`; as
undecided when they only report `REVIEW` or `UNTESTED`, or did not run; as passing otherwise.
A test case that is not an HTML page (SVG, XHTML, XML) is inapplicable for rules that apply
to HTML pages only, and otherwise goes through the same check as an HTML page. ACT rules that
need human judgement (descriptive names, media alternatives) or a browser are not mapped and
count as untested.

## Success criteria

Each assertion in the EARL report names, in `test.isPartOf`, the WCAG criteria the BarrierLab
rules declare themselves (those on the findings that decided the case, otherwise `Meta::wcag`
of the mapped rules), as `WCAG2:<id>` in the W3C's notation. Nothing is chosen per ACT rule.
The W3C requires the criteria named on failed and undecided results to cover every criterion
the ACT rule requires and to name none it does not list. Where they differ:

| ACT rule | BarrierLab names | The ACT rule lists | Note |
|---|---|---|---|
| `46ca7f` Element marked as decorative is not exposed | 1.3.1, 4.1.2 | no WCAG criterion | BarrierLab treats the conflict as a failure of both |
| `307n5z` Presentational children, no focusable content | 1.3.1, 4.1.2 | 4.1.2 | 1.3.1 added by BarrierLab |
| `6cfa84` aria-hidden, no focusable content | 1.3.1, 4.1.2 | 4.1.2 | 1.3.1 added by BarrierLab |
| `e086e5` Form field has non-empty accessible name | 1.3.1, 3.3.2, 4.1.2 | 4.1.2 | `forms/label-missing` also claims 1.3.1 and 3.3.2 |
| `c487ae` Link has non-empty accessible name | 1.1.1, 2.4.4, 4.1.2 | 2.4.4, 4.1.2 (2.4.9 secondary) | `images/area-alt-missing` claims 1.1.1 |
| `ff89c9` ARIA required context role (proposed) | 1.3.1, 4.1.2 | 1.3.1 | 4.1.2 added by BarrierLab |
| `bc4a75` ARIA required owned elements (proposed) | 1.3.1, 4.1.2 | 1.3.1 | 4.1.2 added by BarrierLab |
| `2eb176` Audio element content has transcript (proposed) | 1.2.1 | no WCAG criterion | the proposed rule lists none |
| `a1b64e` No keyboard trap via standard navigation (proposed) | 2.1.2 | no WCAG criterion | the proposed rule lists none |
| `b40fd1` Landmark with non-repeated content (proposed) | 1.3.1, 2.4.1 | no WCAG criterion | the proposed rule lists none |
| `ffd0e9` Heading has non-empty accessible name (proposed) | 1.3.1, 2.4.6 | no WCAG criterion | the proposed rule lists none |
| `b20e66` Links with identical names, equivalent purpose (proposed) | 2.4.4 | 2.4.9 | `links/ambiguous-name` is a 2.4.4 check mapped to an AAA rule |

These stay as they are: each is a claim the BarrierLab rule makes on purpose, and the report
states it as made. Two were gaps and are corrected in `a11y-rules`: `images/input-alt-missing`
now also names 4.1.2 (ACT `59796f` requires 1.1.1 and 4.1.2) and
`keyboard/scrollable-region-not-focusable` also 2.1.3 (ACT `0ssw9k` requires 2.1.1 and 2.1.3).

## Wrong cases

| ACT rule | Case | Expected → BarrierLab | Cause |
|---|---|---|---|
| `24afc2` | letter-spacing 0.2em `!important` | passed → failed | rule version: the approved version accepts wide enough `!important` spacing |
| `9e45ec` | word-spacing 2px on 10px text / 0.2em `!important` (2 cases) | passed → failed | rule version, as above |
| `78fd32` | line-height 15px on 10px text / 1.5em `!important` (2 cases) | passed → failed | rule version, as above |
| `4e8ab6` | `role="heading"` without `aria-level` | failed → passed | rule version: the approved version requires `aria-level`; WAI-ARIA 1.2 gives headings a default level |
| `80af7b` (proposed) | refocus on blur via `setTimeout` | passed → failed | rule version: the same page is a failed example of `a1b64e` and was one of `80af7b`; `keyboard/blur-trap` cannot tell the two rules apart |
| `2ee8b8` (proposed) | `aria-label="Search by date"`, text with a bracketed format hint | passed → failed | rule version: the newer version ignores the bracketed part |
| `2ee8b8` (proposed) | 8 cases such as `aria-label="just ice"` for "justice", "W C A G" for "WCAG" | failed → passed | rule version: the newer version compares spaces and digits exactly; `label-in-name/mismatch` normalises them away |
| `8fc3b6` | `<object>` with a broken `data` URL and an `<img alt>` fallback | inapplicable → failed | a11y-rules: the fallback is what renders; from the source alone this should be undecided |
| `akn7bn` | `<iframe tabindex="-1" inert>` | inapplicable → failed | a11y-rules: `inert` on the iframe is not honoured |
| `cae760` (proposed) | `<iframe role="none">` | inapplicable → failed | a11y-rules: `role="none"` on the iframe is not honoured |
| `bc4a75` (proposed) | list items inside a `group` inside a `list`; `<ul>` holding only `<div>`s | failed → passed | a11y-rules: not detected under the current proposed version |
| `09o5cg`, `afw4f7` | text put into a shadow root by script | failed → passed | needs script execution |
| `ff89c9` (proposed) | `aria-owns` pointing into a shadow root built by script | failed → passed | needs script execution |

## Per rule

| ACT rule | Result | BarrierLab rules | WCAG named | Wrong cases |
|---|---|---|---|---|
| [Text has enhanced contrast](https://www.w3.org/WAI/standards-guidelines/act/rules/09o5cg/) | partial | `contrast/text-enhanced`, `contrast/text-insufficient`, `contrast/text-undetermined` | 1.4.3, 1.4.6 | 1 of 34 |
| [Scrollable content can be reached with sequential focus navigation](https://www.w3.org/WAI/standards-guidelines/act/rules/0ssw9k/) | not consistent | `keyboard/scrollable-region-not-focusable` | 2.1.1, 2.1.3 | 0 of 10 |
| [Image has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/23a2a8/) | consistent | `images/alt-missing`, `images/role-img-name-missing` | 1.1.1 | 0 of 18 |
| [Important letter spacing in style attributes is wide enough](https://www.w3.org/WAI/standards-guidelines/act/rules/24afc2/) | not consistent | `text-spacing/letter-important` | 1.4.12 | 1 of 19 |
| [HTML page has non-empty title](https://www.w3.org/WAI/standards-guidelines/act/rules/2779a5/) | consistent | `document/title-missing`, `document/title-empty` | 2.4.2 | 0 of 11 |
| [Audio element content has transcript](https://www.w3.org/WAI/standards-guidelines/act/rules/2eb176/proposed/) (proposed) | partial | `media/audio-transcript-missing` | 1.2.1 (rule: none) | 0 of 11 |
| [Visible label is part of accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/2ee8b8/proposed/) (proposed) | not consistent | `label-in-name/mismatch` | 2.5.3 | 9 of 36 |
| [Element with presentational children has no focusable content](https://www.w3.org/WAI/standards-guidelines/act/rules/307n5z/) | partial | `aria/presentational-children-focusable` | 1.3.1, 4.1.2 (rule: 4.1.2) | 0 of 7 |
| [Element marked as decorative is not exposed](https://www.w3.org/WAI/standards-guidelines/act/rules/46ca7f/) | partial | `aria/presentation-conflict` | 1.3.1, 4.1.2 (rule: none) | 0 of 10 |
| [Element with role attribute has required states and properties](https://www.w3.org/WAI/standards-guidelines/act/rules/4e8ab6/) | partial | `aria/required-attribute-missing`, `aria/combobox-popup-missing` | 4.1.2 | 1 of 14 |
| [Image button has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/59796f/) | consistent | `images/input-alt-missing` | 1.1.1, 4.1.2 | 0 of 12 |
| [Zoomed text node is not clipped with CSS overflow](https://www.w3.org/WAI/standards-guidelines/act/rules/59br37/proposed/) (proposed) | consistent | `text/overflow-clipped` | 1.4.4 | 0 of 14 |
| [ARIA state or property is permitted](https://www.w3.org/WAI/standards-guidelines/act/rules/5c01ea/proposed/) (proposed) | consistent | `aria/attribute-not-allowed`, `aria/attribute-prohibited` | 4.1.2 | 0 of 17 |
| [ARIA attribute is defined in WAI-ARIA](https://www.w3.org/WAI/standards-guidelines/act/rules/5f99a7/) | consistent | `aria/attribute-unknown` | 4.1.2 | 0 of 7 |
| [Role attribute has valid value](https://www.w3.org/WAI/standards-guidelines/act/rules/674b10/) | consistent | `aria/role-invalid` | 4.1.2 | 0 of 10 |
| [ARIA state or property has valid value](https://www.w3.org/WAI/standards-guidelines/act/rules/6a7281/) | consistent | `aria/attribute-value-invalid` | 4.1.2 | 0 of 21 |
| [Element with aria-hidden has no content in sequential focus navigation](https://www.w3.org/WAI/standards-guidelines/act/rules/6cfa84/) | partial | `keyboard/hidden-focusable` | 1.3.1, 4.1.2 (rule: 4.1.2) | 0 of 15 |
| [`autocomplete` attribute has valid value](https://www.w3.org/WAI/standards-guidelines/act/rules/73f2c2/) | consistent | `forms/autocomplete-invalid` | 1.3.5 | 0 of 28 |
| [Important line height in style attributes is wide enough](https://www.w3.org/WAI/standards-guidelines/act/rules/78fd32/) | not consistent | `text-spacing/line-height-important` | 1.4.12 | 2 of 24 |
| [SVG element with explicit role has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/7d6734/) | consistent | `svg/name-missing` | 1.1.1 | 0 of 10 |
| [Focusable element has no keyboard trap](https://www.w3.org/WAI/standards-guidelines/act/rules/80af7b/proposed/) (proposed) | not consistent | `keyboard/blur-trap` | 2.1.2 | 1 of 16 |
| [Audio or video element avoids automatically playing audio](https://www.w3.org/WAI/standards-guidelines/act/rules/80f0bf/proposed/) (proposed) | not consistent | `media/audio-autoplay`, `media/audio-autoplay-measured` | 1.4.2 | 0 of 8 |
| [Object element rendering non-text content has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/8fc3b6/) | not consistent | `objects/alt-missing` | 1.1.1 | 1 of 18 |
| [Button has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/97a4e1/) | consistent | `buttons/name-missing` | 4.1.2 | 0 of 17 |
| [Important word spacing in style attributes is wide enough](https://www.w3.org/WAI/standards-guidelines/act/rules/9e45ec/) | not consistent | `text-spacing/word-important` | 1.4.12 | 2 of 19 |
| [Focusable element has no keyboard trap via standard navigation](https://www.w3.org/WAI/standards-guidelines/act/rules/a1b64e/proposed/) (proposed) | partial | `keyboard/blur-trap` | 2.1.2 (rule: none) | 0 of 11 |
| [Headers attribute specified on a cell refers to cells in the same table element](https://www.w3.org/WAI/standards-guidelines/act/rules/a25f45/) | consistent | `tables/headers-attr-invalid` | 1.3.1 | 0 of 17 |
| [Text has minimum contrast](https://www.w3.org/WAI/standards-guidelines/act/rules/afw4f7/) | partial | `contrast/text-insufficient`, `contrast/text-undetermined` | 1.4.3 | 1 of 32 |
| [Iframe with interactive elements is not excluded from tab-order](https://www.w3.org/WAI/standards-guidelines/act/rules/akn7bn/) | not consistent | `frames/negative-tabindex-interactive` | 2.1.1 | 1 of 9 |
| [Links with identical accessible names have equivalent purpose](https://www.w3.org/WAI/standards-guidelines/act/rules/b20e66/proposed/) (proposed) | partial | `links/ambiguous-name` | 2.4.4 (rule: 2.4.9) | 0 of 21 |
| [Orientation of the page is not restricted using CSS transforms](https://www.w3.org/WAI/standards-guidelines/act/rules/b33eff/) | consistent | `orientation/locked` | 1.3.4 | 0 of 12 |
| [Document has a landmark with non-repeated content](https://www.w3.org/WAI/standards-guidelines/act/rules/b40fd1/proposed/) (proposed) | partial | `landmarks/main-missing` | 1.3.1, 2.4.1 (rule: none) | 0 of 8 |
| [Meta viewport allows for zoom](https://www.w3.org/WAI/standards-guidelines/act/rules/b4f0c3/) | consistent | `zoom/viewport-locked` | 1.4.4 | 0 of 11 |
| [HTML page has lang attribute](https://www.w3.org/WAI/standards-guidelines/act/rules/b5c3f8/) | consistent | `document/lang-missing` | 3.1.1 | 0 of 7 |
| [ARIA required owned elements](https://www.w3.org/WAI/standards-guidelines/act/rules/bc4a75/proposed/) (proposed) | partial | `aria/required-children-missing` | 1.3.1, 4.1.2 (rule: 1.3.1) | 2 of 24 |
| [Meta element has no refresh delay](https://www.w3.org/WAI/standards-guidelines/act/rules/bc659a/) | consistent | `timing/meta-refresh` | 2.2.1 | 0 of 15 |
| [HTML page `lang` attribute has valid language tag](https://www.w3.org/WAI/standards-guidelines/act/rules/bf051a/) | consistent | `document/lang-invalid` | 3.1.1 | 0 of 7 |
| [Meta element has no refresh delay (no exception)](https://www.w3.org/WAI/standards-guidelines/act/rules/bisz58/) | consistent | `timing/meta-refresh-enhanced` | 2.2.4, 3.2.5 | 0 of 13 |
| [Link has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/c487ae/) | partial | `links/name-missing`, `images/area-alt-missing` | 1.1.1, 2.4.4, 4.1.2 (rule: 2.4.4, 4.1.2) | 0 of 28 |
| [Iframe element has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/cae760/proposed/) (proposed) | not consistent | `frames/name-missing` | 4.1.2 | 1 of 11 |
| [Bypass Blocks of Repeated Content](https://www.w3.org/WAI/standards-guidelines/act/rules/cf77f2/proposed/) (proposed) | consistent | `headings/none` | 2.4.1 | 0 of 14 |
| [Table header cell has assigned cells](https://www.w3.org/WAI/standards-guidelines/act/rules/d0f69e/proposed/) (proposed) | consistent | `tables/header-without-data` | 1.3.1 | 0 of 16 |
| [Element with lang attribute has valid language tag](https://www.w3.org/WAI/standards-guidelines/act/rules/de46e4/) | consistent | `language/part-invalid` | 3.1.2 | 0 of 19 |
| [Form field has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/e086e5/) | partial | `forms/label-missing`, `names/required-missing` | 1.3.1, 3.3.2, 4.1.2 (rule: 4.1.2) | 0 of 19 |
| [Audio element content has text alternative](https://www.w3.org/WAI/standards-guidelines/act/rules/e7aa44/proposed/) (proposed) | partial | `media/audio-transcript-missing` | 1.2.1 | 0 of 8 |
| [ARIA required context role](https://www.w3.org/WAI/standards-guidelines/act/rules/ff89c9/proposed/) (proposed) | partial | `aria/required-parent-missing` | 1.3.1, 4.1.2 (rule: 1.3.1) | 1 of 15 |
| [Heading has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/ffd0e9/proposed/) (proposed) | partial | `headings/empty` | 1.3.1, 2.4.6 (rule: none) | 0 of 15 |
| [Menuitem has non-empty accessible name](https://www.w3.org/WAI/standards-guidelines/act/rules/m6b1q3/) | consistent | `names/required-missing` | 4.1.2 | 0 of 8 |
| [Element in sequential focus order has visible focus](https://www.w3.org/WAI/standards-guidelines/act/rules/oj04fd/) | consistent | `focus/outline-removed`, `focus/indicator-missing` | 2.4.7 | 0 of 7 |

## Checked with the W3C's code

The W3C fetches every registered implementation's EARL report from its address several times
a day and maps it with `getActImplementationReport` of act-tools
([implementation-update.mjs](https://github.com/w3c/wcag-act-rules/blob/main/.github/scripts/implementation-update.mjs)).
`xtask/act/validate.mjs` does the same locally:

```bash
git clone --depth 1 https://github.com/w3c/wcag-act-rules target/actval/wcag-act-rules
(cd target/actval/wcag-act-rules && npm ci)
node xtask/act/validate.mjs target/actval/wcag-act-rules site/public/act/earl-a11y-static.json
node xtask/act/validate.mjs target/actval/wcag-act-rules site/public/act/earl-auditmysite.json
```

It prints the same counts as the runner. What act-tools reads from a report:

- assertions are matched to test cases by the rule and test case ID in `subject.source`, so the
  report has to use the W3C's test cases (the Community Group's site hashes its copies
  differently);
- the procedure name is `test.title` (here the BarrierLab rule IDs), the criteria are
  `test.isPartOf`;
- the name and version come from the `Assertor`'s `name` and `release.revision`.

The reports published before this run were read as empty: they nested the assertions under the
assertor with `assertions`, which the ACT context defines as the reverse of `subject`, so every
assertion had two subjects and was dropped; and their test case IDs were the Community Group's.

## Run it yourself

```bash
python3 xtask/act/fetch.py target/act
cargo run --release --manifest-path xtask/act/Cargo.toml -- target/act \
  --summary xtask/act/results.json --markdown target/act/table.md
```

The first command downloads the test cases into `target/act` (they are not part of this
repository). The second runs them, prints every wrong case and every mismatching criterion and
writes `target/act/earl.json`, an EARL report in the form the W3C takes implementation reports
in. The mapping from ACT rules to BarrierLab rule IDs is the table `MAPPING` in
[`xtask/act/src/main.rs`](https://github.com/casoon/barrierlab/blob/main/xtask/act/src/main.rs).

The published reports are copies of `earl.json` and `earl-auditmysite.json` in
`site/public/act/`, at [earl-a11y-static.json](https://casoon.github.io/barrierlab/act/earl-a11y-static.json)
and [earl-auditmysite.json](https://casoon.github.io/barrierlab/act/earl-auditmysite.json).
After a new run, copy both there and push: once registered, the W3C fetches an implementation's
report from its address.
