//! Die Deklaration ist vollständig und wird eingehalten.

mod common;

use std::collections::BTreeSet;

use a11y_report::{Outcome, Report};
use common::*;
use visual_audit::{
    BaselinePolicy, BaselineVerdict, METAS, VisualBox, VisualSnapshot, baseline_report,
    compare_baseline, meta, run,
};

/// Eine Seite, auf der möglichst jede Regel etwas findet.
fn busy_snapshot(canvas: &Canvas) -> VisualSnapshot<'_> {
    let mut boxes = vec![
        text("a", rect(16.0, 100.0, 200.0, 48.0)),
        text("b", rect(150.0, 120.0, 120.0, 30.0)),
        VisualBox::new("banner", rect(0.0, 300.0, 480.0, 40.0)),
        VisualBox::new("badge", rect(8.0, 200.0, 180.0, 20.0)).clipping(),
        text("badge-text", rect(12.0, 198.0, 150.0, 24.0)).with_parent("badge"),
        button("s1", rect(100.0, 400.0, 16.0, 16.0)),
        button("s2", rect(116.0, 400.0, 16.0, 16.0)),
        VisualBox::new("hdr", rect(0.0, 0.0, 320.0, 60.0)).fixed(),
        button("covered", rect(10.0, 10.0, 80.0, 20.0)),
        VisualBox::new("img", rect(10.0, 500.0, 100.0, 80.0)).image(),
        text("clip", rect(10.0, 600.0, 100.0, 20.0))
            .clipping()
            .with_text_color(color(BLACK)),
    ];
    boxes.sort_by(|a, b| a.node_id.cmp(&b.node_id));
    snapshot(320.0, 700.0, Some(canvas), boxes)
}

fn declared() -> BTreeSet<&'static str> {
    METAS.iter().map(|m| m.id).collect()
}

fn assert_declared(report: &Report) {
    let ids = declared();
    for f in &report.findings {
        assert!(
            ids.contains(f.rule_id.as_str()),
            "undeclared finding {}",
            f.rule_id
        );
    }
    for r in &report.rule_runs {
        assert!(
            ids.contains(r.rule_id.as_str()),
            "undeclared rule run {}",
            r.rule_id
        );
    }
}

#[test]
fn no_undeclared_id_is_ever_emitted() {
    let white = Canvas::new(320, 700, WHITE);
    let report = run(&busy_snapshot(&white));
    assert_declared(&report);
    // Die Fixture löst tatsächlich viele Regeln aus.
    let hit: BTreeSet<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
    for id in [
        "visual/text-overlap",
        "visual/viewport-overflow",
        "visual/container-clipped",
        "visual/target-size-minimum",
        "visual/fixed-obscures-content",
        "visual/blank-viewport",
    ] {
        assert!(hit.contains(id), "{id} not triggered");
    }

    assert_declared(&run(&snapshot(320.0, 600.0, None, Vec::new())));
    assert_declared(&run(&busy_snapshot(&white).with_no_screenshot()));

    let a = Canvas::new(8, 8, WHITE);
    let b = Canvas::new(8, 8, BLACK);
    for verdict in [
        compare_baseline(Some(a.view()), b.view(), &BaselinePolicy::default()).unwrap(),
        compare_baseline(None, b.view(), &BaselinePolicy::default()).unwrap(),
        BaselineVerdict::Match,
        BaselineVerdict::DimensionChanged {
            baseline: (1, 1),
            current: (2, 2),
        },
    ] {
        assert_declared(&baseline_report(&verdict));
    }
}

trait NoShot {
    fn with_no_screenshot(self) -> Self;
}
impl NoShot for VisualSnapshot<'_> {
    fn with_no_screenshot(mut self) -> Self {
        self.screenshot = None;
        self
    }
}

#[test]
fn every_rule_has_exactly_one_run_entry_per_run() {
    let white = Canvas::new(320, 700, WHITE);
    let report = run(&busy_snapshot(&white));
    for m in METAS.iter().filter(|m| m.id != "visual/regression") {
        let n = report
            .rule_runs
            .iter()
            .filter(|r| r.rule_id == m.id)
            .count();
        assert_eq!(n, 1, "{}", m.id);
        let rr = report.rule_runs.iter().find(|r| r.rule_id == m.id).unwrap();
        assert_eq!(rr.wcag, m.wcag, "{}", m.id);
        // rule_runs.findings zählt die Befunde derselben Kennung.
        let count = report.findings.iter().filter(|f| f.rule_id == m.id).count();
        if rr.did_run() {
            assert_eq!(rr.findings, count, "{}", m.id);
        } else {
            assert_eq!(count, 0, "{}", m.id);
        }
    }
    assert_eq!(report.rule_runs.len(), METAS.len() - 1);
}

#[test]
fn only_declared_may_fail_rules_ever_fail() {
    let white = Canvas::new(320, 700, WHITE);
    let report = run(&busy_snapshot(&white));
    let mut failing = BTreeSet::new();
    for f in &report.findings {
        let m = meta(&f.rule_id).unwrap();
        if f.outcome == Outcome::Fail {
            assert!(m.may_fail, "{} must not Fail", f.rule_id);
            failing.insert(f.rule_id.clone());
        }
        // Kein Befund ohne Hinweis und, wo Kriterium, mit Stufe.
        assert!(f.help.is_some());
        if f.basis.is_criterion() {
            assert!(
                !f.wcag.is_empty() && f.wcag_level.is_some(),
                "{}",
                f.rule_id
            );
        }
    }
    assert!(failing.contains("visual/viewport-overflow"));
    assert!(failing.contains("visual/target-size-minimum"));
    // Heuristiken sind in der Deklaration nie `may_fail`.
    for id in [
        "visual/text-overlap",
        "visual/container-clipped",
        "visual/fixed-obscures-content",
        "visual/blank-viewport",
        "visual/broken-image-box",
        "visual/text-edge-clip",
        "visual/regression",
    ] {
        assert!(!meta(id).unwrap().may_fail, "{id}");
    }
}

#[test]
fn metas_are_consistent() {
    let mut seen = BTreeSet::new();
    for m in METAS {
        assert!(seen.insert(m.id), "duplicate {}", m.id);
        assert!(m.id.starts_with("visual/"));
        match m.primary_wcag {
            Some(p) => {
                assert!(m.wcag.contains(&p), "{}", m.id);
                assert!(m.level().is_some(), "{}", m.id);
            }
            None => assert!(m.wcag.is_empty(), "{}", m.id),
        }
        for c in m.wcag {
            assert!(a11y_report::WcagLevel::of_criterion(c).is_some(), "{c}");
        }
        assert!(!m.help.is_empty());
        #[cfg(feature = "de")]
        assert!(!m.help_de.is_empty());
        #[cfg(not(feature = "de"))]
        assert!(m.help_de.is_empty());
        assert!(m.needs_boxes || m.needs_screenshot);
    }
}

#[test]
fn output_is_deterministic() {
    let white = Canvas::new(320, 700, WHITE);
    let a = run(&busy_snapshot(&white));
    let b = run(&busy_snapshot(&white));
    assert_eq!(a, b);
    assert_eq!(serde_json_len(&a), serde_json_len(&b));
}

fn serde_json_len(r: &Report) -> usize {
    serde_json::to_string(r).unwrap().len()
}

#[test]
fn five_thousand_boxes_run_in_reasonable_time() {
    // 100 × 50 Textboxen in einem Raster ohne Überlappung, dazu 100 Ziele.
    let mut boxes = Vec::new();
    for row in 0..50 {
        for col in 0..100 {
            boxes.push(text(
                &format!("t{row}-{col}"),
                rect(col as f32 * 12.0, row as f32 * 12.0, 10.0, 10.0),
            ));
        }
    }
    for i in 0..100 {
        boxes.push(button(
            &format!("b{i}"),
            rect(i as f32 * 60.0, 700.0, 48.0, 48.0),
        ));
    }
    let start = std::time::Instant::now();
    let report = run(&snapshot(6000.0, 800.0, None, boxes));
    assert!(report.findings.is_empty());
    assert!(start.elapsed().as_secs() < 5);
}

#[cfg(feature = "de")]
#[test]
fn german_texts_switch_with_the_locale() {
    use visual_audit::{Locale, run_in};
    let white = Canvas::new(320, 700, WHITE);
    let s = busy_snapshot(&white);
    let en = run_in(&s, Locale::En);
    let de = run_in(&s, Locale::De);
    let get = |r: &Report| {
        r.findings
            .iter()
            .find(|f| f.rule_id == "visual/text-overlap")
            .unwrap()
            .clone()
    };
    assert!(get(&en).message.contains("overlap by"));
    assert!(get(&de).message.contains("überlappen sich"));
    // Kennungen, Outcomes und WCAG hängen nicht von der Sprache ab.
    assert_eq!(get(&en).wcag, get(&de).wcag);
    assert_eq!(get(&en).outcome, get(&de).outcome);
    assert_ne!(get(&en).help, get(&de).help);
    let reasons = |r: &Report| {
        r.rule_runs
            .iter()
            .filter_map(|x| x.reason.clone())
            .collect::<Vec<_>>()
    };
    let none = |loc| reasons(&run_in(&snapshot(320.0, 600.0, None, Vec::new()), loc));
    assert_ne!(none(Locale::En), none(Locale::De));
}
