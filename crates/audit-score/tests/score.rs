use a11y_report::{Finding, NotRun, Report, RuleRun, Severity};
use audit_score::*;

fn fail(id: &str, sev: Severity) -> Finding {
    Finding::fail(id, "m").with_severity(sev)
}

fn report(findings: Vec<Finding>, runs: Vec<RuleRun>) -> Report {
    let mut r = Report::new();
    r.extend(findings);
    for run in runs {
        r.record(run);
    }
    r.finish()
}

fn ran(n: usize) -> Vec<RuleRun> {
    (0..n).map(|i| RuleRun::ran(format!("r{i}"), 0)).collect()
}

fn custom(cap: Option<f64>) -> ScoringProfile {
    ScoringProfile {
        name: "custom".into(),
        fail_penalties: SeverityWeights {
            critical: 10.0,
            high: 5.0,
            medium: 2.0,
            low: 1.0,
        },
        review_penalties: SeverityWeights::ZERO,
        max_penalty_per_rule: cap,
        prefix_weights: vec![],
    }
}

#[test]
fn empty_report_has_no_nan() {
    for p in [
        ScoringProfile::wcag_strict(),
        ScoringProfile::balanced(),
        ScoringProfile::visual_focus(),
    ] {
        let r = evaluate(&Report::new(), &p);
        assert_eq!(r.coverage, 0.0);
        assert!(!r.coverage.is_nan() && !r.score.is_nan());
        assert_eq!(r.score, 100.0);
        assert_eq!(r.executed_rules, 0);
        assert!(r.breakdown.is_empty());
    }
}

#[test]
fn clean_full_run() {
    let r = evaluate(&report(vec![], ran(4)), &ScoringProfile::balanced());
    assert_eq!((r.score, r.coverage), (100.0, 1.0));
}

#[test]
fn half_not_run_keeps_score_and_lowers_coverage() {
    let mut runs = ran(2);
    runs.push(RuleRun::not_run("a", NotRun::CapabilityMissing));
    runs.push(RuleRun::not_run("b", NotRun::Errored));
    let r = evaluate(&report(vec![], runs), &ScoringProfile::balanced());
    assert_eq!(r.score, 100.0);
    assert_eq!(r.coverage, 0.5);
    assert_eq!((r.executed_rules, r.not_run_rules), (2, 2));
}

#[test]
fn only_not_run_is_zero_coverage() {
    let runs = vec![RuleRun::not_run("a", NotRun::Disabled)];
    let r = evaluate(&report(vec![], runs), &ScoringProfile::balanced());
    assert_eq!(r.coverage, 0.0);
    assert_eq!(r.score, 100.0);
}

#[test]
fn not_applicable_is_no_gap() {
    let mut runs = ran(1);
    runs.push(RuleRun::not_run("form", NotRun::NotApplicable));
    let r = evaluate(&report(vec![], runs), &ScoringProfile::balanced());
    assert_eq!(r.coverage, 1.0);
    assert_eq!(
        (r.executed_rules, r.not_run_rules, r.not_applicable_rules),
        (1, 0, 1)
    );
}

#[test]
fn mass_rule_is_capped_exactly() {
    let f: Vec<_> = (0..100).map(|_| fail("alt", Severity::Medium)).collect();
    let r = evaluate(&report(f, ran(1)), &custom(Some(15.0)));
    assert_eq!(r.score, 85.0);
    let d = &r.breakdown[0];
    assert_eq!(d.rule_id, "alt");
    assert_eq!(d.finding_count, 100);
    assert_eq!(d.raw_deduction, 200.0);
    assert_eq!(d.capped_deduction, 15.0);
    assert!(d.raw_deduction > d.capped_deduction);
}

#[test]
fn cap_boundary_raw_equal_cap_is_not_capped() {
    // 5 x 2.0 = 10.0 == cap
    let f: Vec<_> = (0..5).map(|_| fail("a", Severity::Medium)).collect();
    let r = evaluate(&report(f, vec![]), &custom(Some(10.0)));
    assert_eq!(
        r.breakdown[0].raw_deduction,
        r.breakdown[0].capped_deduction
    );
    assert_eq!(r.score, 90.0);
    // one more: 12 raw, 10 capped
    let f: Vec<_> = (0..6).map(|_| fail("a", Severity::Medium)).collect();
    let r = evaluate(&report(f, vec![]), &custom(Some(10.0)));
    assert_eq!(r.breakdown[0].raw_deduction, 12.0);
    assert_eq!(r.score, 90.0);
}

#[test]
fn negative_cap_is_treated_as_zero() {
    let r = evaluate(
        &report(vec![fail("a", Severity::High)], vec![]),
        &custom(Some(-5.0)),
    );
    assert_eq!(r.score, 100.0);
}

#[test]
fn overflow_clamps_to_zero() {
    let f: Vec<_> = (0..30)
        .map(|i| fail(&format!("r{i}"), Severity::Critical))
        .collect();
    let r = evaluate(&report(f, vec![]), &custom(None));
    assert_eq!(r.total_deduction, 300.0);
    assert_eq!(r.score, 0.0);
}

#[test]
fn exactly_100_deduction_is_zero_and_99_95_rounds() {
    let f: Vec<_> = (0..10)
        .map(|i| fail(&format!("r{i}"), Severity::Critical))
        .collect();
    assert_eq!(evaluate(&report(f, vec![]), &custom(None)).score, 0.0);
    let p = ScoringProfile {
        fail_penalties: SeverityWeights {
            critical: 0.04,
            ..SeverityWeights::ZERO
        },
        ..custom(None)
    };
    // 100 - 0.04 = 99.96 -> 100.0
    assert_eq!(
        evaluate(&report(vec![fail("a", Severity::Critical)], vec![]), &p).score,
        100.0
    );
    let p = ScoringProfile {
        fail_penalties: SeverityWeights {
            critical: 0.06,
            ..SeverityWeights::ZERO
        },
        ..custom(None)
    };
    // 99.94 -> 99.9
    assert_eq!(
        evaluate(&report(vec![fail("a", Severity::Critical)], vec![]), &p).score,
        99.9
    );
}

#[test]
fn breakdown_sorted_by_deduction_desc_then_rule_asc() {
    let f = vec![
        fail("b", Severity::High),
        fail("a", Severity::High),
        fail("c", Severity::Critical),
        fail("z", Severity::Low),
    ];
    let r = evaluate(&report(f, vec![]), &custom(None));
    let ids: Vec<_> = r.breakdown.iter().map(|d| d.rule_id.as_str()).collect();
    assert_eq!(ids, ["c", "a", "b", "z"]);
}

#[test]
fn outcomes_map_as_documented() {
    let f = vec![
        Finding::review("rv", "m").with_severity(Severity::High),
        Finding::best_practice("bp", "m").with_severity(Severity::High),
        Finding::untested("ut", "m").with_severity(Severity::Critical),
        Finding::pass("ok", "m").with_severity(Severity::Critical),
        fail("f", Severity::Low),
    ];
    let r = evaluate(&report(f, vec![]), &ScoringProfile::balanced());
    assert_eq!(r.open_reviews, 1);
    assert_eq!(r.best_practice_notes, 1);
    assert_eq!(r.untested_findings, 1);
    assert_eq!(
        r.fail_counts,
        SeverityCounts {
            low: 1,
            ..Default::default()
        }
    );
    // review high 1.0 + fail low 0.5
    assert_eq!(r.total_deduction, 1.5);
    assert_eq!(r.score, 98.5);
    let ids: Vec<_> = r.breakdown.iter().map(|d| d.rule_id.as_str()).collect();
    assert_eq!(ids, ["rv", "f"]);
}

#[test]
fn strict_ignores_reviews_zero_weight_not_in_breakdown() {
    let f = vec![Finding::review("rv", "m").with_severity(Severity::Critical)];
    let r = evaluate(&report(f, vec![]), &ScoringProfile::wcag_strict());
    assert_eq!(r.open_reviews, 1);
    assert_eq!(r.score, 100.0);
    assert!(r.breakdown.is_empty());
}

#[test]
fn profiles_differ_on_same_report() {
    let f = vec![
        fail("x", Severity::Critical),
        fail("visual/y", Severity::High),
    ];
    let rep = report(f, ran(1));
    assert_eq!(evaluate(&rep, &ScoringProfile::wcag_strict()).score, 70.0);
    assert_eq!(evaluate(&rep, &ScoringProfile::balanced()).score, 85.0);
    // x: 10*0.75 = 7.5, visual/y: 5*1.5 = 7.5
    assert_eq!(evaluate(&rep, &ScoringProfile::visual_focus()).score, 85.0);
    assert_eq!(
        evaluate(&rep, &ScoringProfile::visual_focus()).profile,
        "visual_focus"
    );
}

#[test]
fn longest_prefix_wins() {
    let p = ScoringProfile {
        prefix_weights: vec![
            ("v".into(), 2.0),
            ("visual/".into(), 3.0),
            ("visual/x".into(), 4.0),
            ("visual/x".into(), 9.0),
        ],
        ..custom(None)
    };
    assert_eq!(p.prefix_weight("visual/xy"), 4.0);
    assert_eq!(p.prefix_weight("visual/a"), 3.0);
    assert_eq!(p.prefix_weight("vx"), 2.0);
    assert_eq!(p.prefix_weight("other"), 1.0);
    let r = evaluate(
        &report(vec![fail("visual/a", Severity::Medium)], vec![]),
        &p,
    );
    assert_eq!(r.total_deduction, 6.0);
}

#[test]
fn negative_prefix_weight_never_adds_points() {
    let p = ScoringProfile {
        prefix_weights: vec![("".into(), -3.0)],
        ..custom(None)
    };
    let r = evaluate(&report(vec![fail("a", Severity::High)], vec![]), &p);
    assert_eq!(r.score, 100.0);
}

#[test]
fn rule_runs_per_viewport_count_separately() {
    let runs = vec![
        RuleRun::ran("a", 0).in_viewport("desktop"),
        RuleRun::not_run("a", NotRun::CapabilityMissing).in_viewport("mobile"),
    ];
    assert_eq!(
        evaluate(&report(vec![], runs), &ScoringProfile::balanced()).coverage,
        0.5
    );
}

#[test]
fn result_is_deterministic_and_serde_roundtrips() {
    let f = vec![fail("b", Severity::High), fail("a", Severity::High)];
    let rep = report(f, ran(2));
    let a = evaluate(&rep, &ScoringProfile::balanced());
    assert_eq!(a, evaluate(&rep, &ScoringProfile::balanced()));
    let json = serde_json::to_string(&a).unwrap();
    assert_eq!(serde_json::from_str::<ScoreResult>(&json).unwrap(), a);
    for p in [
        ScoringProfile::wcag_strict(),
        ScoringProfile::visual_focus(),
    ] {
        let j = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<ScoringProfile>(&j).unwrap(), p);
    }
    let g = GatePolicy::default();
    let j = serde_json::to_string(&g).unwrap();
    assert_eq!(serde_json::from_str::<GatePolicy>(&j).unwrap(), g);
    // optional fields may be omitted
    let g: GatePolicy = serde_json::from_str(r#"{"blocking_severity":"critical"}"#).unwrap();
    assert_eq!(g.min_score, None);
    // blocking_severity may be omitted too and then means `High`
    let g: GatePolicy = serde_json::from_str(r#"{"min_score":99.0}"#).unwrap();
    assert_eq!(g.blocking_severity, Severity::High);
    assert_eq!(g.min_score, Some(99.0));
}

#[test]
fn default_profile_is_balanced() {
    assert_eq!(ScoringProfile::default(), ScoringProfile::balanced());
}

// ---- GatePolicy ----

fn res(score: f64, coverage: f64, counts: SeverityCounts) -> ScoreResult {
    ScoreResult {
        profile: "t".into(),
        score,
        coverage,
        executed_rules: 0,
        not_run_rules: 0,
        not_applicable_rules: 0,
        open_reviews: 0,
        best_practice_notes: 0,
        untested_findings: 0,
        fail_counts: counts,
        total_deduction: 0.0,
        breakdown: vec![],
    }
}

fn pol() -> GatePolicy {
    GatePolicy {
        min_score: Some(70.0),
        warn_score: Some(90.0),
        min_coverage: Some(0.5),
        warn_coverage: Some(0.8),
        max_blocking_fails: Some(0),
        blocking_severity: Severity::High,
    }
}

fn dec(score: f64, cov: f64) -> GateDecision {
    pol()
        .decide(&res(score, cov, SeverityCounts::default()))
        .decision
}

#[test]
fn gate_score_boundaries() {
    assert_eq!(dec(69.9, 1.0), GateDecision::Fail);
    assert_eq!(dec(70.0, 1.0), GateDecision::Warn); // == min passes the fail check
    assert_eq!(dec(89.9, 1.0), GateDecision::Warn);
    assert_eq!(dec(90.0, 1.0), GateDecision::Pass); // == warn passes
}

#[test]
fn gate_coverage_boundaries() {
    assert_eq!(dec(100.0, 0.49), GateDecision::Fail);
    assert_eq!(dec(100.0, 0.5), GateDecision::Warn);
    assert_eq!(dec(100.0, 0.79), GateDecision::Warn);
    assert_eq!(dec(100.0, 0.8), GateDecision::Pass);
}

#[test]
fn gate_blocking_fails_boundary_and_severity() {
    let p = pol();
    let c = |critical, high, medium| SeverityCounts {
        critical,
        high,
        medium,
        low: 0,
    };
    assert_eq!(
        p.decide(&res(100.0, 1.0, c(0, 0, 5))).decision,
        GateDecision::Pass
    );
    assert_eq!(
        p.decide(&res(100.0, 1.0, c(0, 1, 0))).decision,
        GateDecision::Fail
    );
    assert_eq!(
        p.decide(&res(100.0, 1.0, c(1, 0, 0))).decision,
        GateDecision::Fail
    );
    let p = GatePolicy {
        max_blocking_fails: Some(2),
        ..pol()
    };
    assert_eq!(
        p.decide(&res(100.0, 1.0, c(1, 1, 0))).decision,
        GateDecision::Pass
    ); // 2 == max
    assert_eq!(
        p.decide(&res(100.0, 1.0, c(2, 1, 0))).decision,
        GateDecision::Fail
    );
    let p = GatePolicy {
        blocking_severity: Severity::Critical,
        ..pol()
    };
    assert_eq!(
        p.decide(&res(100.0, 1.0, c(0, 9, 0))).decision,
        GateDecision::Pass
    );
    let p = GatePolicy {
        blocking_severity: Severity::Low,
        ..pol()
    };
    assert_eq!(
        p.decide(&res(
            100.0,
            1.0,
            SeverityCounts {
                low: 1,
                ..Default::default()
            }
        ))
        .decision,
        GateDecision::Fail
    );
}

#[test]
fn gate_reasons_and_worst_wins() {
    let g = pol().decide(&res(
        60.0,
        0.6,
        SeverityCounts {
            critical: 1,
            ..Default::default()
        },
    ));
    assert_eq!(g.decision, GateDecision::Fail);
    assert_eq!(g.reasons.len(), 3);
    assert_eq!(
        g.reasons[0],
        GateReason {
            check: GateCheck::Score,
            level: GateDecision::Fail,
            actual: 60.0,
            threshold: 70.0,
        }
    );
    assert_eq!(g.reasons[1].check, GateCheck::Coverage);
    assert_eq!(g.reasons[1].level, GateDecision::Warn);
    assert_eq!(g.reasons[2].check, GateCheck::BlockingFails);
    let pass = pol().decide(&res(100.0, 1.0, SeverityCounts::default()));
    assert!(pass.reasons.is_empty());
    assert_eq!(pass.decision, GateDecision::Pass);
}

#[test]
fn gate_disabled_checks_pass() {
    let p = GatePolicy {
        min_score: None,
        warn_score: None,
        min_coverage: None,
        warn_coverage: None,
        max_blocking_fails: None,
        blocking_severity: Severity::High,
    };
    let c = SeverityCounts {
        critical: 9,
        ..Default::default()
    };
    assert_eq!(p.decide(&res(0.0, 0.0, c)).decision, GateDecision::Pass);
}

#[test]
fn gate_end_to_end_high_score_low_coverage() {
    let runs = vec![
        RuleRun::ran("a", 0),
        RuleRun::not_run("b", NotRun::CapabilityMissing),
    ];
    let (r, g) = evaluate_gate(
        &report(vec![], runs),
        &ScoringProfile::balanced(),
        &GatePolicy::default(),
    );
    assert_eq!((r.score, r.coverage), (100.0, 0.5));
    assert_eq!(g.decision, GateDecision::Warn);
}

#[test]
fn decision_ordering() {
    assert!(GateDecision::Pass < GateDecision::Warn && GateDecision::Warn < GateDecision::Fail);
}

// ---- Pinned values and survivors of the mutation catalogue ----

fn weights(critical: f64, high: f64, medium: f64, low: f64) -> SeverityWeights {
    SeverityWeights {
        critical,
        high,
        medium,
        low,
    }
}

#[test]
fn negative_cap_gives_zero_capped_deduction() {
    let r = evaluate(
        &report(vec![fail("a", Severity::High)], vec![]),
        &custom(Some(-5.0)),
    );
    assert_eq!(r.breakdown[0].capped_deduction, 0.0);
    assert_eq!(r.total_deduction, 0.0);
}

#[test]
fn prefix_must_match_at_the_start() {
    let p = ScoringProfile {
        prefix_weights: vec![("visual/".into(), 2.0)],
        ..custom(None)
    };
    assert_eq!(p.prefix_weight("visual/contrast"), 2.0);
    assert_eq!(p.prefix_weight("x/visual/contrast"), 1.0);
}

#[test]
fn fail_counts_are_kept_per_severity() {
    let mut f = vec![fail("a", Severity::Critical)];
    for (i, n) in [
        (Severity::High, 2),
        (Severity::Medium, 3),
        (Severity::Low, 4),
    ] {
        for k in 0..n {
            f.push(fail(&format!("{i:?}{k}"), i));
        }
    }
    let c = evaluate(&report(f, vec![]), &custom(None)).fail_counts;
    assert_eq!((c.critical, c.high, c.medium, c.low), (1, 2, 3, 4));
}

#[test]
fn at_least_counts_from_the_given_severity_up() {
    let c = SeverityCounts {
        critical: 1,
        high: 2,
        medium: 4,
        low: 8,
    };
    assert_eq!(c.at_least(Severity::Critical), 1);
    assert_eq!(c.at_least(Severity::High), 3);
    assert_eq!(c.at_least(Severity::Medium), 7);
    assert_eq!(c.at_least(Severity::Low), 15);
}

#[test]
fn default_gate_policy_values_are_pinned() {
    let p = GatePolicy::default();
    assert_eq!(p.min_score, Some(70.0));
    assert_eq!(p.warn_score, Some(90.0));
    assert_eq!(p.min_coverage, Some(0.5));
    assert_eq!(p.warn_coverage, Some(0.8));
    assert_eq!(p.max_blocking_fails, Some(0));
    assert_eq!(p.blocking_severity, Severity::High);
}

#[test]
fn builtin_profile_numbers_are_pinned() {
    let s = ScoringProfile::wcag_strict();
    assert_eq!(s.fail_penalties, weights(20.0, 10.0, 5.0, 1.0));
    assert_eq!(s.review_penalties, SeverityWeights::ZERO);
    assert_eq!(s.max_penalty_per_rule, Some(50.0));
    let b = ScoringProfile::balanced();
    assert_eq!(b.fail_penalties, weights(10.0, 5.0, 2.0, 0.5));
    assert_eq!(b.review_penalties, weights(2.0, 1.0, 0.5, 0.0));
    assert_eq!(b.max_penalty_per_rule, Some(15.0));
}

#[test]
fn nan_threshold_does_not_pass() {
    let ok = res(100.0, 1.0, SeverityCounts::default());
    let off = GatePolicy {
        min_score: None,
        warn_score: None,
        min_coverage: None,
        warn_coverage: None,
        max_blocking_fails: None,
        ..GatePolicy::default()
    };
    let nan = Some(f64::NAN);
    for (policy, check, level) in [
        (
            GatePolicy {
                min_score: nan,
                ..off.clone()
            },
            GateCheck::Score,
            GateDecision::Fail,
        ),
        (
            GatePolicy {
                warn_score: nan,
                ..off.clone()
            },
            GateCheck::Score,
            GateDecision::Warn,
        ),
        (
            GatePolicy {
                min_coverage: nan,
                ..off.clone()
            },
            GateCheck::Coverage,
            GateDecision::Fail,
        ),
        (
            GatePolicy {
                warn_coverage: nan,
                ..off.clone()
            },
            GateCheck::Coverage,
            GateDecision::Warn,
        ),
    ] {
        let g = policy.decide(&ok);
        assert_eq!(g.decision, level);
        assert_eq!(g.reasons.len(), 1);
        assert_eq!(g.reasons[0].check, check);
    }
}
