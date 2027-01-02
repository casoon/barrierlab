---
title: "a11y-report"
description: "The shared finding model: four outcome states, severity, WCAG mapping, JSON contract."
order: 5
---

The finding model all tools share: four outcome states, severity,
WCAG mapping and a stable JSON contract. It evaluates nothing itself. The cargo feature
`sarif` adds a [SARIF 2.1.0 export](#sarif-export).

## Status

On [crates.io](https://crates.io/crates/a11y-report), versioned in lockstep with the other
three a11y crates. Used by auditmysite, astro-post-audit, Relief and barrierlab-cli directly
and by liveaudit through `a11y-wasm` — the package that is really in use everywhere.

## Structure

```mermaid
flowchart LR
  rule["Rule in a11y-rules\nor in a host"] --> f[Finding]
  f --> ev[Evidence]
  f --> loc[Location]
  f --> ex[Extra]
  f --> rep[Report]
  nr[NotRun] --> rep
  rr[RuleRun] --> rep
  rep --> sum[Summary]
  rep --> json["JSON\n(stable contract)"]
  rep --> sarif["SARIF 2.1.0\n(feature sarif)"]
```

## Public surface

| Type | Purpose |
|---|---|
| `Outcome` | the four states of a finding. That a rule did not run is not an outcome: `RuleRun::not_run` holds the `NotRun` reason, so it cannot pass for "passed" |
| `Basis` | criterion or recommendation: a best-practice finding (`Finding::best_practice`) is `REVIEW` with `Basis::BestPractice`, never a WCAG failure |
| `Severity`, `WcagLevel` | classification of a finding; `WcagLevel::of_criterion("1.4.3")` gives the level of a WCAG 2.2 criterion |
| `Finding`, `Evidence`, `Location`, `SourcePosition` | a finding and what it is anchored to; `Location::end` is the exclusive end of a source range, `Finding::id()` the stable id (selector, else file and start position) |
| `Report`, `RuleRun`, `NotRun`, `Summary` | what a run produced, including the rules that did not run |
| `InputNote`, `InputKind` | `Report::inputs`: the host notes that an input was incomplete (stylesheet unavailable or unresolved, partial document). Rules do not read these notes; with `stylesheet_unavailable` present, treat the contrast rules as untested |
| `Extra` | host-specific additional fields, without breaking the contract |
| `FindingId`, `RootCauseId`, `normalize_selector` | stable identifier of a finding (rule + element pattern) and of a cause, the same across pages and across runs |
| `CauseConfidence`, `ImpactArea`, `EvidenceBasis` | how well a shared cause and an impact are supported |
| `CriterionState` | state of an assessment criterion; "not detected" is not "not met" |
| `Evaluation`, `EvaluationTarget`, `TargetKind`, `EvaluationOutcome` | opt-in: what a rule established at one target, see [Evaluations per target](#evaluations-per-target) |
| `Evaluations`, `EvaluationSummary` | all evaluations of a run with its input notes, and the result per rule and viewport |
| `sarif::SarifBuilder` with `Level`, `RuleMetadata`, `Notification`, `Artifact`, `ColumnKind` | SARIF 2.1.0 log from findings and reports (feature `sarif`) |

### Extensibility decisions

- `Report`, `Finding`, `RuleRun`, `Summary`, `Evidence`, `Location`, `InputNote`, `NotRun` (and `Meta` in `a11y-rules`) are `#[non_exhaustive]`: the crate produces them, hosts only read or build them through constructors, so new fields are not breaking.
- `Outcome`, `Severity` and `WcagLevel` stay exhaustive: they are closed vocabularies, and a new member would change what a verdict means, so a `match` that breaks is the intended signal.
- The evaluation types, including `EvaluationOutcome` and `TargetKind`, are `#[non_exhaustive]` while the model is being rolled out.
- The host-input types `ComputedStyle`, `Layout`, `Rect`, `Color` and `Backdrop` stay exhaustive: hosts fill them completely, and a field added silently would be left at a default instead of being supplied.
- `sarif::RuleMetadata`, `Notification`, `Artifact` and `ColumnKind` are `#[non_exhaustive]`; `sarif::Level` is exhaustive, its three members are the levels the export writes.
- `SourcePosition` stays exhaustive: line, column and byte offset are the complete position a parser reports, and the producer fills all three.
- `Evidence::source` stays a free string: the set of sources is open (`ax_tree`, `dom_attribute`, `computed`, `meta`, `http_header`, and what hosts add), it is part of the JSON contract, and an enum would need an `Other(String)` escape that gives no more safety than the string.

## Finding ids

`Finding::id()` is built from the rule id and the selector, else from file and
start position, else it stands for the whole page. Node ids never enter it, so
findings of one rule that set only `Location::node` share one id. A host that
needs one id per element fills `Location::selector` before calling `id()`.

## Evaluations per target

A `Report` is a diagnosis: a rule that ran with zero findings does not say whether there was
anything to check, or whether the expectation was evaluated. An `Evaluation` says so, for one
rule id and one target (the document, or an element with the same `Location` as a finding).
Evaluations are a separate result a host asks for; they are not part of `Report`, and its JSON,
the SARIF export and the scoring do not change.

| `EvaluationOutcome` | JSON | EARL (`as_earl`) | Established when |
|---|---|---|---|
| `Passed` | `passed` | `earl:passed` | the rule applies to the target, its expectation was evaluated and holds |
| `Failed` | `failed` | `earl:failed` | the expectation is violated; corresponds to a `Fail` finding |
| `Inapplicable` | `inapplicable` | `earl:inapplicable` | applicability was fully evaluated and there is no target |
| `CantTell` | `cantTell` | `earl:cantTell` | evaluated, but not decidable by machine; a `Review` finding is always this |
| `Untested` | `untested` | `earl:untested` | not evaluated, or not completely |

Passed and failed carry evidence, the other three a reason. `not_run` keeps the `NotRun` cause
of an untested rule. A `NotRun` note never establishes `inapplicable`, not even
`NotRun::NotApplicable`. `Evaluation::id()` equals `Finding::id()` for the same rule and place,
with the same limit: a location with only `node` does not tell elements apart.

**Aggregation.** `Evaluations::summaries()` gives one result per rule id and viewport, with the
count of each outcome. The first line that applies decides:

1. `failed`, if any target failed;
2. `cantTell`, if any target could not be decided;
3. `untested`, if any target was not tested, so partial coverage stays visible;
4. `passed`, if at least one target passed;
5. `inapplicable`, if nothing else was established.

No evaluation at all is `untested`. `EvaluationOutcome::aggregate` applies the same order to any
set of outcomes. A rule that passed establishes neither a success criterion nor the conformance
of a page.

**Runs that are not complete.** `set_not_run` replaces everything known about a rule the host
switched off or that aborted by `untested`. `note_input` records an incomplete input and turns
`passed` and `inapplicable` of the affected rules into `untested`; failures stay, as the
findings do.

Not there yet: an ACT/EARL exporter (only the names are mapped), a benchmark adapter and a
binding in `a11y-wasm`. Aggregation for composite rules is not defined beyond
`EvaluationOutcome::aggregate`; no rule is composite today.

## SARIF export

`a11y_report::sarif` writes one run, for GitHub Code Scanning and other SARIF consumers.
It is behind the cargo feature `sarif`, which adds the dependency `serde_json`; the JSON
contract of `Report` is the same with and without it.

```toml
a11y-report = { version = "0.33", features = ["sarif"] }
```

```rust
use a11y_report::sarif::{Level, SarifBuilder};
use a11y_report::{Finding, Location, Report, Severity};

let mut report = Report::new();
report.push(
    Finding::fail("images/alt-missing", "The image has no alt attribute.")
        .with_severity(Severity::Low)
        .at(Location::file("about/index.html").with_selector("main > img")),
);

let mut sarif = SarifBuilder::new("my-tool")
    .version("1.0.0")
    .level(|f| Level::from_severity(f.severity))
    .fingerprint("myTool/v1");
sarif.report(&report);
let log = sarif.build();
assert_eq!(log["runs"][0]["results"][0]["level"], "note");
println!("{log:#}");
```

| Input | In the log |
|---|---|
| `Fail`, `Review` finding | a `result`; its rule is listed in `tool.driver.rules`, sorted by id, and referenced by `ruleIndex` |
| `Untested` finding | `toolExecutionNotifications`, level `note` |
| `RuleRun` with `not_run` | notification: `error` for `errored`, `warning` for `capability_missing`, `note` for `disabled` and `not_applicable` |
| `InputNote` | notification, level `warning` |
| `Pass` finding, rule run that ran | nothing |

`invocations[0].executionSuccessful` is `false` when a notification has level `error`.
`report()` adds a whole report; `finding()` and `notification()` add single entries, for
hosts that filter or word notifications themselves (`Notification::not_run` and
`Notification::input` give the default ones).

The host decides:

- **Level** (`level`): by default from the outcome, `Fail` is `error` and `Review` is
  `warning`. `Level::from_severity` maps `critical`/`high` to `error`, `medium` to
  `warning`, `low` to `note`; any other mapping is a closure over the finding.
- **Rules** (`rules`): name, descriptions, help, help URI, default level, tags and
  properties. By default the short description is `rule_name` (else the id), with `help`
  and `help_url` of the first finding.
- **Tool and run**: `version`, `information_uri`, `column_kind`, `run_property`,
  `artifact`, `result_properties`.
- **Locations**: `file` becomes a percent-encoded URI relative to `%SRCROOT%` (an absolute
  path a `file://` URI), `position`/`end` the region, `selector` a logical location
  (`without_logical_locations` leaves it out). `artifact_uri` replaces the URI, for
  instance by a relative pseudo path for an audited URL: `url` is never used as the URI,
  because GitHub rejects a scheme other than the checkout's.
- **Fingerprints**: none unless asked for. `fingerprint(key)` uses the default derivation,
  `fingerprint_with(key, closure)` the host's own; a host with published alerts keeps its
  old derivation there, since a changed fingerprint reopens every alert.

The default fingerprint is `<id>:<n>`: `<id>` is `FindingId::new(rule, selector)`, that is
`Finding::id()` without the source position, so that edits above a finding do not change
it; `<n>` counts the results of one artifact with that id, in the order added. Node ids,
position and message do not enter it, and digits in a selector are normalised. Findings of
one rule in one file that have only a node or a position, or selectors differing only in
digits, are told apart by `<n>` alone: fixing one can shift the numbers of the others.

Example: `cargo run -p a11y-report --features sarif --example sarif`.

## Dependencies

Downward: `serde`, and `serde_json` with the feature `sarif`. Upward: `a11y-rules`, `a11y-static`, `html-conform`, `a11y-wasm`,
`html-conform-wasm`, all hosts.

## Mutations

`tests/mutations/model.toml` lists targeted mutations of the counters, severity and
level order, defaults, wire names and the finding-id keys (including the pinned hash
values); the crate's unit tests must kill each. There is no corpus here, so entries
name their test filter in `killed_by = "lib:<filter>"` (or `"test:<file>"`) and
`xtask/mutate.py crates/a11y-report` runs it. Not part of CI; run it before changing
counting, ordering or id logic.

## Limits

The model says nothing about how a finding was found and whether the
measurement was suitable. Anyone who supplies no evidence gets a finding without
evidence — the model does not enforce it.
