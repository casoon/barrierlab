---
title: "a11y-rules"
description: "The rule set, generic over the document model — one implementation for all surfaces."
order: 11
---

The rule set, generic over `a11y-dom`: one implementation for
build time, CI and the live page. The result is always a `Report` from
`a11y-report`.

## Status

On [crates.io](https://crates.io/crates/a11y-rules), versioned in lockstep with the other
three a11y crates. Used by auditmysite (`wcag/shared.rs` calls `run_full_in`, without
computed styles `run_with_semantics_in`, then `run_stylesheets_in`), astro-post-audit and Relief directly, by liveaudit through `a11y-wasm` and by barrierlab-cli
through `a11y-static`. The identifiers are stable across all surfaces and declared in
`Meta::ids`: 116 in tier 1 (structure), 38 in tier 2 (semantics), 25 in tier 3 (rendering),
9 over stylesheets. The
complete list is in the [rule reference](../a11y/reference/regeln.mdx).

## Structure

```mermaid
flowchart LR
  doc["Document\n(a11y-dom)"] --> sel{"which tiers\ndoes the host offer?"}
  sel -->|Document| t1["structure_rules()"]
  sel -->|+ Semantics| t2["semantics_rules()"]
  sel -->|+ Rendering| t3["rendering_rules()"]
  t1 & t2 & t3 --> run["run() / run_with_semantics()\nrun_with_rendering() / run_full()"]
  run --> rep["Report\n(a11y-report)"]
  meta["Meta::ids\nall identifiers, declared up front"] --- t1 & t2 & t3
  sel -->|missing tier| nr["NotRun with reason"]
  nr --> rep
```

## Public surface

| Entry | Purpose |
|---|---|
| `run`, `run_with_semantics`, `run_with_rendering`, `run_full` | one run, depending on the available tiers |
| `run_stylesheets` | extends a report with the rules over stylesheets (`stylesheet-parse`) |
| `evaluate`, `evaluate_with_semantics`, `evaluate_full` | opt-in: outcomes per target instead of findings, see [Evaluations per target](#evaluations-per-target) |
| `structure_rules`, `semantics_rules`, `rendering_rules` | the rules individually, when a host orchestrates itself |
| `structure_metas`, `semantics_metas`, `rendering_metas`, `stylesheet_metas` | all identifiers up front, without running — for coverage reports |
| `catalogue`, `meta_for` | all declarations in one stable list (tier 1, 2, 3, stylesheets) and the lookup by finding ID; with the feature `serde`, `Meta` and `Scope` are `Serialize` |
| `Meta`, `StructureRule`, `SemanticsRule`, `RenderingRule`, `StylesheetRule` | rule types and their declaration |
| `Scope` | which nodes a rule sees: accessibility tree, rendered content or the whole markup |

Two rule groups deliberately do not judge: the **checklist** (`manual/*`,
`UNTESTED` per page and criterion as soon as it is applicable to the page) and
the **heuristics** in tier 3 (`REVIEW`, from `Rendering::layout` and
`bounds`; without this data they report no finding and are recorded as
`NotRun::CapabilityMissing` with a reason, as are the measured presentation
rules whose field the host does not provide: `order/visual-mismatch`,
`motion/infinite-animation`, `motion/long-animation`, `reflow/min-width`, `keyboard/pointer-only`,
`focus/obscured`, `focus/indicator-missing`, `lists/role-redundant`,
`color/link-indistinct`, `keyboard/scrollable-region-not-focusable`,
`images/css-image-text-alternative`, `targets/size` and `targets/size-enhanced`
when there are pointer targets but no element has `bounds`,
`contrast/text-insufficient` and `contrast/text-enhanced` when there is text
and not one colour pair can be determined). A rule that lacks a measurement but
still has findings (`<marquee>`, `onclick`) is recorded as run, with the
reason. `UNTESTED`
findings remain only where a result concerns one element or the page:
`contrast/text-undetermined`, `contrast/control-undetermined`,
`tables/data-undetermined`, `targets/size` (target still animating),
`frames/cross-origin`, `language/part-undetermined` and the `manual/*` items.

## Evaluations per target

`evaluate*` returns `a11y_report::Evaluations` ([model and aggregation](a11y-report.md#evaluations-per-target)):
passed, failed, inapplicable, can't tell or untested. It is a separate run; `run_*` neither
calls it nor pays for it. The result has at least one evaluation for every declared identifier.
These rules report real outcomes so far, using the predicates their findings use:

| ID | Target | Not a plain pass or fail |
|---|---|---|
| `document/lang-missing` | the `<html>` element | inapplicable if the root is not `<html>` |
| `document/lang-invalid` | the `<html>` element with a non-empty `lang` | `cantTell` for a three-letter code that is not known to be wrong: it is not checked against the registry, and there is no finding |
| `aria/attribute-value-invalid` | each non-empty ARIA attribute whose value type the rule checks, and a required `aria-controls`; the evidence names the attribute | `untested` for `aria-current` and `aria-invalid`, which the rule does not judge |
| `buttons/name-missing` | each button | |
| `buttons/generic-name` | each button or image input with a name | `cantTell` for a name on the list, otherwise `untested`: not being on the list does not prove a descriptive name. Never `passed` |
| `frames/negative-tabindex-interactive` | each visible `<iframe>` with a negative `tabindex` | `untested` for each frame the host did not inspect (`Rendering::frame_has_focusable` is `None`) |

Every other identifier is `untested`: with `NotRun::CapabilityMissing` if the entry point lacks
its tier, otherwise because the rule does not report outcomes per target yet. Zero findings are
never turned into `passed` or `inapplicable`. Moving a rule over means extracting its predicate,
using it in both places and adding the identifier to the corpus test
`evaluations_agree_with_findings`.

Applicability is that of the rule and its [`Scope`](#scope), with the same limits: without
styles, content hidden by CSS counts as a target, and a `visibility: visible` descendant of a
hidden element does not. It is not the applicability of an ACT rule.

## Moving content (2.2.2)

Both rules are `REVIEW`, report one finding per group of siblings and stay silent when the page
has a control whose label says pause, stop or motion.

| ID | Hits |
|---|---|
| `motion/infinite-animation` | `Layout::infinite_animation`, and `<marquee>` |
| `motion/long-animation` | `Rendering::finite_animation_s` over five seconds: duration times iteration count of the longest animation that starts by itself, without the delay. Transitions and `:hover`/`:focus` animations are not counted. A pulsing opacity counts as blinking; whether motion is essential is for a person to judge |

An element is reported under one of the two IDs, the endless one first.

## Contrast of dimmed hidden text

Text inside an `aria-hidden="true"` subtree that fails the threshold at an effective opacity
below 1 (`ColorPairs::opacity`), such as a dimmed carousel slide, is not judged: instead of
`contrast/text-insufficient` it is `contrast/text-undetermined` (`UNTESTED`, with ratio and
opacity as evidence), and `contrast/text-enhanced` is `UNTESTED` rather than `FAIL`. The measured
state may not be the presented one; this claims no exemption from 1.4.3. `aria-hidden` alone and
opacity alone change nothing.

## Rules over host measurements

Some facts exist only on a live page and only after the host acted on it. They are default
methods of `Rendering`; the default `None` means "not measured". The rule reads the value and
compares, the host decides whether and how to measure. A rule whose measurement is `None` on
every element it targets does not stay silent and does not pass: the identifier is recorded as
`NotRun::CapabilityMissing` with a reason in `Report::rule_runs`, and it adds no finding (so a
host has nothing to filter). A page with nothing the rule targets counts as run.

| ID | Measurement | Result |
|---|---|---|
| `text-spacing/clipped` | `Rendering::text_spacing_clip` before/after pair per element with own text and a box larger than 2 px | `REVIEW` (1.4.12) when `after && !before`. Overlap and content that disappears otherwise are not detected, so never `FAIL`. Injection blocked or not performed (e.g. CSP `style-src`): `NotRun` |
| `focus/obscured` (2.4.11) | additionally `Rendering::focus_cover`: after a focus pass, `covered == points` | `REVIEW` per control. The probe replaces the static `obscured` bit for that control; without a probe the bit-based rule runs as before. Sampling approximates "entirely", hence no `FAIL` |
| `focus/obscured-enhanced` (2.4.12, AAA) | `Rendering::focus_cover` per tab-reachable control | `REVIEW` when `covered > 0`. Without any probe: `NotRun` (static geometry is not a probe). Which scroll a real Tab produces is not settled; the host records how it scrolled (auditmysite: `scrollIntoView({block:'nearest'})`) |
| `auth/paste-blocked` | `Rendering::paste_probe` on visible, enabled, writable `input[type=password]` and fields with `autocomplete` `one-time-code` or `current-password` (frames and open shadow roots included, by the host) | `FAIL` (3.3.8) when `cancelled && !inserted`; a handler that cancels and inserts the text itself blocks nothing. The event is synthetic (`isTrusted` false): a handler reacting only to trusted events or key presses is not seen. `autocomplete="off"` is not a finding. Failure technique F109 is **not** cited: it concerns split-field entry, not paste handlers |
| `orientation/root-rotated` | `Rendering::box_transform` of `html` and `body`: the computed matrix (`b = sin θ`, `c = -sin θ`, thresholds `abs(b) > 0.01` and `abs(b + c) < 0.01`; `matrix3d` entries 2 and 5) or a `rotate` angle off a multiple of 180° about the z axis | `REVIEW` (1.3.4) per rotated root. One viewport only, and a rotation present in both orientations locks nothing; the comparison of both orientations is `orientation/locked` |
| `media/audio-autoplay-measured` | `Rendering::media_playback` of each `<audio autoplay>`/`<video autoplay>`: playing, muted, duration, audio track | `FAIL` (1.4.2) when it plays with sound for more than three seconds and has no `controls`; `REVIEW` when the audio track or duration is unknown or the page has its own pause or mute button. A measured medium leaves `media/audio-autoplay` (markup, `REVIEW`) |
| `frames/cross-origin` | `Rendering::frame_reachable` per `<iframe>`/`<frame>` (not presentational, not hidden, larger than 1 px) | `UNTESTED` per unreadable frame, no WCAG criterion: a coverage note |

## Normative mapping

A finding with a WCAG criterion and `FAIL` asserts a violation. It may do so
only if the markup proves it. If a rule proves only a recommendation, the
finding is a best-practice finding (`Finding::best_practice`: `REVIEW`, `basis`
`best_practice`, keyword `best-practice`, no criterion) — the list with the reasoning
is `BEST_PRACTICE_RULES` / `best_practice_rule(id)`, so a host needs no
demotion of its own; if it proves
a suspicion that only a reviewer decides, it is `REVIEW`. The yardstick is WCAG
2.2 with Understanding and Techniques (Fxx are failure techniques, everything else
only sufficient), the W3C's ACT rules and, for comparison, axe-core.

All `FAIL` findings with a criterion were reviewed (casoon/auditmysite#779,
first in 0.26.0):

| Rule | Decision | Rationale |
|---|---|---|
| `headings/h1-missing` | Best practice | An h2 is programmatically determinable as a heading (1.3.1); WCAG requires no level. axe `page-has-heading-one` is best practice. |
| `headings/skip-level` | Best practice | 1.3.1 requires determinable levels, not gapless ones; G141 is sufficient, not mandatory. axe `heading-order` is best practice. |
| `headings/none` | 2.4.1 only without any mechanism | Headings (H69), main landmark (ARIA11) and skip link (G1) each suffice on their own. If all three are missing: `FAIL` if navigation or header area are marked up as landmarks, otherwise `REVIEW` — whether blocks repeat across pages is not visible from a single document. |
| `landmarks/main-missing`, `landmarks/main-duplicate` | Best practice | 1.3.1 does not require landmarks, 2.4.1 is also met via headings or a skip link. HTML forbids multiple `<main>`, WCAG does not (4.1.1 was dropped). |
| `landmarks/not-top-level`, `landmarks/banner-duplicate`, `landmarks/contentinfo-duplicate`, `landmarks/content-outside` | Best practice | Like axe `landmark-*-is-top-level`, `landmark-no-duplicate-*`, `region`; no criterion requires landmarks. |
| `zoom/viewport-missing` | Best practice | Without the declaration, zooming remains allowed (1.4.4); 1.4.10 is checked via browser magnification, which the declaration does not affect. |
| `aria/role-redundant`, `lists/role-redundant` | Best practice | The role is correct; 4.1.2 is met. ARIA in HTML merely discourages it. |
| `patterns/tooltip-unreferenced` | Best practice | 1.4.13 governs appearing and disappearing on hover and focus, not the association. |
| `lists/empty` | Best practice | An empty list withholds no information. |
| `tables/header-empty` | Best practice | HTML drops empty cells from every header list, so no association is lost. The corner above the row headers belongs in a `<td>`. axe `empty-table-header` is best practice. |
| `headings/visual-only` | `REVIEW` | F2 covers a paragraph styled as a heading, but whether the text heads a section is not visible from its style. Compared with the `<p>` directly after it: 1.4 times the size, or bolder and 1.15 times. Bold at the same size may be emphasis and is not reported. |
| `lists/visual-only` | `REVIEW` | F2: three or more lines in a row with the same bullet character, separated by `<br>`. Two lines may be footnotes. Numbers and runs of paragraphs are not recognised. |
| `forms/label-multiple` | `REVIEW`, 3.3.2 without 4.1.2 | HTML allows several labels and HTML-AAM joins them into the name, so 4.1.2 is met. Whether one of them belongs to a whole group of fields is for a person to judge. |
| `images/alt-empty-with-title` | `REVIEW` | HTML-AAM: an empty `alt` takes the image out of the tree, and the `title` is not used. H67 calls an image ignorable only without a `title`. Whether the image is decoration is not visible from the markup. |
| `label-in-name/mismatch` | `REVIEW` if the label is only part of a longer word | ACT 2ee8b8 (proposed) compares whole words; the text of 2.5.3 only asks that the name contains the label. Scripts without spaces between words (Thai, Chinese, Japanese) have no such boundary. |
| `media/video-captions-missing` | `REVIEW` | 1.2.2 needs captions only for speech or meaningful sound; they may be burned in or offered by the player, none of which is visible from the markup. A muted video without `controls` is skipped. A `<track>` without `kind` counts as subtitles (the HTML missing value default); an invalid `kind` is `metadata` and does not. |
| `focus/indicator-missing` | `REVIEW`, `FAIL` when the host reports the outline removed | 2.4.7 and F78: a host that runs the cascade for the focused state (`a11y-static`) can tell that the author removed the outline and nothing else changes on focus: `FAIL`, unless an `onfocus` handler may set an indicator by script. A host that only observed no visible change (a browser run) stays at `REVIEW`. |
| `tables/header-missing` | `REVIEW`, `FAIL` for a bold `<td>` header row | F91 applies only to data tables with visible headers; whether one is present is not visible from the markup. When the first row consists only of `<td>` cells whose whole content is `<b>` or `<strong>`, more rows follow and no `<th>` exists, the headers are there in looks only: `FAIL`. Bold set by a stylesheet is not recognised. |
| `keyboard/positive-tabindex` | `REVIEW` | F44 requires a judgment whether the resulting order breaks meaning and operation. axe `tabindex` is best practice. |
| `ids/duplicate` | `REVIEW` | The browser resolves to the first element; whether that is intended is not visible from the markup. |
| `keyboard/click-handler-not-focusable` | `REVIEW` if it contains an element reachable by Tab | The handler then usually only intercepts that element's click (card around its link). Without such an element it remains a violation of 2.1.1. |
| `links/used-as-button` | `REVIEW` | Whether the handler navigates after all is not visible from the markup. |
| `images/server-side-map` | `REVIEW`, 2.1.1 instead of 1.1.1 | The problem is keyboard operation (axe: 2.1.1); equivalent text links next to it satisfy it. |
| `frames/name-missing` | 4.1.2, without 2.4.1 | ACT cae760 lists only 4.1.2; for 2.4.1 the title is one technique among several (H64). |
| `svg/name-missing` | `FAIL` only with an image role, otherwise `REVIEW` | ACT 7d6734 applies only to SVG with an explicit role `img` or `graphics-*`; an SVG without a role may be decoration. |
| `forms/label-missing`, `forms/placeholder-as-label` | Placeholder alone: not `label-missing`, but `REVIEW` | The placeholder provides the name (HTML-AAM, ACT e086e5 passes) and is visible as long as the field is empty. |
| `forms/error-unidentified` | `REVIEW` | A visible error message next to the field satisfies 3.3.1 even without an association (G83). |
| `forms/group-missing`, `forms/group-name-missing` | `REVIEW` | `fieldset` is sufficient (H71), not mandatory; a `fieldset` may also merely style. |
| `forms/no-submit` | `REVIEW` | 3.2.2 is violated only by a change of context on input, not by the missing button (H32 is sufficient). |
| `dialog/focusable-missing` | `REVIEW` | The dialog itself can take focus (`tabindex="-1"`), Escape can close it. |

Unchanged `FAIL` with criterion, because an ACT rule or failure technique supports
the finding: `images/alt-missing`, `images/area-alt-missing`,
`images/input-alt-missing`, `images/role-img-name-missing` (ACT 23a2a8),
`objects/alt-missing`, `names/indicator-name-missing` (1.1.1);
`links/name-missing`, `buttons/name-missing`, `summary/name-missing`,
`dialog/name-missing`, `names/required-missing` (4.1.2, ARIA "Name
Required"); `document/lang-missing`, `document/lang-invalid`,
`document/lang-mismatch` (3.1.1, ACT b5c3f8, bf051a, 5b7ae0);
`document/title-*` (2.4.2, ACT 2779a5); `zoom/viewport-locked` (1.4.4, ACT
b4f0c3); `timing/meta-refresh` (2.2.1, ACT bc659a); `headings/empty` (ACT
ffd0e9); `aria/*` and `popover/*` (4.1.2, ACT 5c01ea, 6a7281, 4e8ab6; context
and owned elements 1.3.1, ACT ff89c9, bc4a75); `keyboard/hidden-focusable` (ACT
6cfa84); `keyboard/scrollable-region-not-focusable` (2.1.1, ACT 0ssw9k);
`inert/dialog-inert` (open `<dialog>`); `context/on-input` (F37 with evidence
in the handler; `REVIEW` with a description on the field, G13); `lists/invalid-structure`, `lists/item-outside-list`,
`lists/term-without-definition`, `tables/header-without-data`,
`tables/headers-attr-invalid`, `tables/presentational-with-headers` (1.3.1,
F46, ACT d0f69e, a25f45); `forms/label-missing` without any name (ACT e086e5);
`forms/autocomplete-invalid` (1.3.5, ACT 73f2c2); `label-in-name/mismatch`
(2.5.3, ACT 2ee8b8); `contrast/*` (measured); `color/link-indistinct` (F73,
measured; `REVIEW` if the link color reaches 3:1 against the text, G183); `focus/outline-removed` (F78, site-wide without replacement);
`status/live-overridden` with `aria-live="off"` (4.1.3).

The `viz/*` and `display/*` rules of the display convention carry
`best-practice` and at the same time the nearest criterion (see below); they report
only on pages that use the convention. This duplication is intentional there
and unchanged here.

## ARIA per WAI-ARIA 1.2

The `aria/*` rules check attribute names, value ranges, allowed and
prohibited attributes per role, as well as context and owned elements. The tables for this
are generated from the specification (one bitmask per role). Context and
owned elements run over the DOM, not over the accessibility tree: an `<li>`
in a list with a foreign role counts as `listitem`, even where Chrome
flattens it (auditmysite#715). Native tables and lists without `role` are checked by the
`tables/*` and `lists/*` rules.

## Names

Besides `links/`, `buttons/`, `svg/` and `tables/name-missing`, the rules `dialog/name-missing`, `summary/name-missing` and `names/required-missing`
check the roles for which WAI-ARIA 1.2 requires a name. An element that is an image only through
`role="img"` (`<div>`, `<span>`, `<canvas>`) reports `images/role-img-name-missing` under 1.1.1
instead (ACT 23a2a8); `<img>` and SVG keep `images/alt-missing` and `svg/name-missing`.
`meter` and `progressbar` (native or ARIA) report `names/indicator-name-missing` under 1.1.1:
WAI-ARIA 1.2 requires a name for both, but they are not operable, so they are non-text content
rather than user interface components in the sense of 4.1.2 (axe files `aria-meter-name` and
`aria-progressbar-name` under 1.1.1 as well; there is no ACT rule). `names/required-missing`
carries 4.1.2 only. `label-in-name/mismatch`
compares the name with the visible text per WCAG 2.5.3, and
`status/live-overridden` compares the `aria-live` value of live regions with the
default of their role.

## Forms

`forms/*` checks labeling, groups, error description (`aria-invalid`),
autofill declarations per the HTML standard, submit elements and repeated
entries; `context/*` checks the change of context on focus and input (3.2.1,
3.2.2), `auth/captcha` a captcha in the login form (3.3.8). Whatever can only be guessed from
wording or handlers — purpose of a field, format requirement,
required marking, repetition, captcha — is `REVIEW`. The paste test
on password fields and reading handlers via `window` remain in the host.

## Display convention

`viz/*` and `display/*` check the static half of the
[display convention](../a11y/concepts/darstellungsmodi.md) (draft v0,
casoon/barrierlab#22): `figure[data-viz]` with text, still-image and
live layers, `html[data-display]` with a switch. The rules live here
and not in `web-checks` because they need the DOM; they are tier 1. They report
only on pages that use the convention, carry the keyword
`best-practice` and attach to the nearest WCAG criterion. What only the live
page shows — computed visibility, the timing of `data-display`, the
text mode — is measured by auditmysite.

## Stylesheets

Nine rules read the page's stylesheets: `focus/outline-removed` (2.4.7),
`motion/reduced-motion-ignored` (2.3.3), `orientation/content-hidden` and
`orientation/locked` (1.3.4), `text-spacing/letter-important`,
`text-spacing/word-important` and `text-spacing/line-height-important` (1.4.12),
`text/justified` and `text/line-height-tight` (1.4.8). The host passes the
CSS text of each sheet to `stylesheet_parse::parse_stylesheet` and the report of a
`run_*` to `run_stylesheets`; without this step the nine appear in the report
with `NotRun::CapabilityMissing`. Where the text comes from is up to the
host: from `document.styleSheets` in the browser or from the files of a build.

A finding that comes from a stylesheet declaration names it as evidence: `source`
`css_property`, `field` `declared_at`, `value` `source:line:column` (line and column of the
property name, from 1). `source` is `Stylesheet::source` if the host sets it (the URL of the
import for a rule that `style_cascade::expand_imports` brought in), else `stylesheet n` after the
sheet's place in the slice passed to `run_stylesheets`, from 1. A finding that rests on several
declarations has one entry per place, each place once:

| Finding | Places |
|---|---|
| `focus/outline-removed` | the `outline` declarations behind the up to three selectors in the message |
| `motion/reduced-motion-ignored` | the `animation` or `transition` declarations behind the up to three examples |
| `orientation/content-hidden` | the `display` or `visibility` declarations behind the up to three examples |
| `orientation/locked` | the `transform` and `rotate` declarations that apply in the two orientations |
| `text/justified` | up to three `text-align` declarations |
| `text/line-height-tight` | the `line-height` declaration of the value in the message |

The place is not in `Location::position`: that enters `Finding::id`, which would then change with
every edit above the declaration. A value from a `style` attribute has no place, so the
`text-spacing/*` findings, which read only that attribute, carry none.

Whether a rule applies on this page is decided by the selector match of
`style-cascade` (subset of Selectors Level 4; states and
pseudo-elements count as satisfied, unknown things such as a nested `:has()` as a possible
match). No cascade with specificity: for body text, the last
matching declaration on the paragraph counts, otherwise on the nearest ancestor.

## Dependencies

Downward: `a11y-dom`, `a11y-report`, `stylesheet-parse`, `style-cascade` (`accname` only in
the tests). Upward: `a11y-static`, `a11y-wasm` and the hosts.

## Scope

Each rule declares in `Meta::scope` which nodes it sees, and runs over
a view of the document in which the others are missing:

| `Scope` | missing from the view | Rules |
|---|---|---|
| `AccessibilityTree` | `aria-hidden="true"`, non-rendered content | the normal case |
| `Rendered` | non-rendered content | `keyboard/positive-tabindex`, `keyboard/hidden-focusable`, `keyboard/click-handler-not-focusable`, contrast, the checklist `manual/*` |
| `Markup` | nothing | document-wide rules, `aria/reference-missing`, `ids/duplicate`, `popover/*`, `patterns/tooltip-unreferenced`, `media/audio-autoplay`, `media/video-captions-missing` (`<track>` is not in the accessibility tree), `viz/*` and `display/*` (`viz/*` skips figures under `hidden`) |

"Not rendered" means, with tier 3, `display: none` or `visibility: hidden`,
excluding the `hidden` attribute. Without styles, anything hidden via CSS stays in the view
— the honest limit of the static case. `visibility` can become `visible` again on a
descendant; such a descendant is dropped as well.

## Rule corpus and mutations

Each identifier from `Meta::ids` has direct cases in `tests/korpus/`: a
hit with exactly the expected result (a `FAIL` does not satisfy a
`REVIEW` case), a similar-looking conforming counterexample and a
document to which the rule is not applicable; for the last two, the
identifier must demonstrably have run. In addition, edge cases on both sides of each
threshold and the variants relevant to the rule (hidden, native/ARIA,
other labeling routes, shadow DOM). Each case names the norm from which
its expectation derives. The corpus host serves all tiers from the case's
HTML: styles from the `style` attribute, geometry via custom properties,
stylesheets from `<style>`.

`tests/mutations/*.toml` lists at least one targeted mutation per identifier
(invert a condition, shift a threshold, suppress a finding) that a case
must kill. `xtask/mutate.py crates/a11y-rules` applies them one after another in the
working tree, builds, runs the identifier's cases and restores
the file. Two gates in `cargo test` fail as soon as an identifier lacks a case
kind or a killing mutation.

Not representable in the corpus: viewport widths (`@media` is not evaluated by
`text/justified` and `text/line-height-tight`; the interface
knows no width) and dynamic states; the host measures both.

## Limits

What a host does not supply is not guessed: if a tier is missing, `NotRun`
with a reason results. The rules are wording-independent — they check structure and
semantics, not text quality. And they do not replace manual review; which
criteria can be decided by machine at all is documented in `docs/a11y/`.
