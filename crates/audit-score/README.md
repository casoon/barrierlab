# audit-score

Transparent, profile-based scoring over an [`a11y-report`](https://crates.io/crates/a11y-report)
`Report` — an opt-in for hosts that need a number (dashboards, CI gates).

`a11y-report` stays score-free on purpose: one percentage would flatten the four
outcome states and the question whether a rule ran at all. This crate therefore
returns **two separate numbers that are never merged**:

- `score` (`0.0..=100.0`, one decimal) — deductions from the findings of rules
  that actually ran, weighted by severity and outcome, with a per-rule cap so
  fifty missing `alt` attributes do not hide everything else.
- `coverage` (`0.0..=1.0`) — share of rules that actually ran. "100 points at
  35 % coverage" stays visible. No rule runs recorded: `0.0`, never `NaN`.

Every deduction is listed in `breakdown`, sorted by capped deduction
(descending), then rule id.

```rust
use a11y_report::{Finding, Report, Severity};
use audit_score::{GatePolicy, ScoringProfile, evaluate};

let mut report = Report::new();
report.push(Finding::fail("images/alt-missing", "no alt").with_severity(Severity::High));
let report = report.finish();

let result = evaluate(&report, &ScoringProfile::balanced());
let gate = GatePolicy::default().decide(&result);
println!("{} / coverage {} -> {:?}", result.score, result.coverage, gate.decision);
```

Profiles: `wcag_strict()`, `balanced()`, `visual_focus()`, or your own
(`ScoringProfile` is serde-capable). `GatePolicy` turns a result into
`Pass | Warn | Fail` from minimum score, minimum coverage and the number of
blocking fails (default: any `critical` or `high` fail).

Nothing is fetched, read or timed: no filesystem, no clock, no unsafe code;
builds for `wasm32-unknown-unknown`.

## License

MIT
