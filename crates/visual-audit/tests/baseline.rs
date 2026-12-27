mod common;

use a11y_report::{NotRun, Outcome};
use common::*;
use pixel_diff::PixelRect;
use visual_audit::{
    BaselinePolicy, BaselineVerdict, IgnoreRegion, baseline_report, compare_baseline,
};

fn page() -> Canvas {
    let mut c = Canvas::new(100, 100, WHITE);
    c.fill(10, 10, 80, 20, [30, 60, 140, 255]);
    c.fill(10, 50, 80, 40, [220, 220, 230, 255]);
    c
}

#[test]
fn identical_images_match() {
    let (a, b) = (page(), page());
    let v = compare_baseline(Some(a.view()), b.view(), &BaselinePolicy::default()).unwrap();
    assert_eq!(v, BaselineVerdict::Match);
    let report = baseline_report(&v);
    assert!(report.findings.is_empty());
    assert!(report.rule_runs[0].did_run());
}

#[test]
fn change_under_tolerance_matches() {
    let a = page();
    let mut b = page();
    b.fill(0, 0, 2, 2, BLACK); // 4 von 10 000 Pixeln: 0,04 %
    let policy = BaselinePolicy {
        max_diff_ratio: 0.001,
        min_ssim: None,
        ..BaselinePolicy::default()
    };
    assert_eq!(
        compare_baseline(Some(a.view()), b.view(), &policy).unwrap(),
        BaselineVerdict::Match
    );
}

#[test]
fn change_over_tolerance_regresses_with_a_finding() {
    let a = page();
    let mut b = page();
    b.fill(10, 50, 80, 40, [30, 30, 30, 255]); // die Karte kippt ins Dunkle
    let v = compare_baseline(Some(a.view()), b.view(), &BaselinePolicy::default()).unwrap();
    let BaselineVerdict::Regressed {
        diff_ratio,
        ssim,
        clusters,
    } = &v
    else {
        panic!("expected Regressed, got {v:?}");
    };
    assert!(*diff_ratio > 0.3);
    assert!(*ssim < 0.99);
    assert_eq!(clusters, &[PixelRect::new(10, 50, 80, 40)]);

    let report = baseline_report(&v);
    assert_eq!(report.findings.len(), 1);
    let f = &report.findings[0];
    assert_eq!(f.rule_id, "visual/regression");
    assert_eq!(f.outcome, Outcome::Review);
    assert!(f.help.is_some());
    assert_eq!(report.rule_runs[0].findings, 1);
}

#[test]
fn ssim_alone_can_regress() {
    // Wenige, aber strukturell starke Abweichungen: ratio bleibt klein, SSIM fällt.
    let a = page();
    let mut b = page();
    b.fill(10, 10, 80, 20, [140, 60, 30, 255]); // Farbwechsel im Kopfband
    let policy = BaselinePolicy {
        max_diff_ratio: 1.0,
        min_ssim: Some(0.999),
        ..BaselinePolicy::default()
    };
    assert!(matches!(
        compare_baseline(Some(a.view()), b.view(), &policy).unwrap(),
        BaselineVerdict::Regressed { .. }
    ));
    let policy = BaselinePolicy {
        min_ssim: None,
        ..policy
    };
    assert_eq!(
        compare_baseline(Some(a.view()), b.view(), &policy).unwrap(),
        BaselineVerdict::Match
    );
}

#[test]
fn ignore_regions_apply_to_ratio_and_ssim() {
    let a = page();
    let mut b = page();
    b.fill(0, 0, 100, 8, [255, 0, 0, 255]); // eine „Uhr“ im Kopfstreifen
    let strict = BaselinePolicy::default();
    assert!(matches!(
        compare_baseline(Some(a.view()), b.view(), &strict).unwrap(),
        BaselineVerdict::Regressed { .. }
    ));
    let ignoring = BaselinePolicy {
        ignore_regions: vec![IgnoreRegion {
            name: "clock".into(),
            rect: PixelRect::new(0, 0, 100, 8),
        }],
        ..BaselinePolicy::default()
    };
    assert_eq!(
        compare_baseline(Some(a.view()), b.view(), &ignoring).unwrap(),
        BaselineVerdict::Match
    );
}

#[test]
fn different_sizes_are_a_dimension_change() {
    let a = Canvas::new(100, 100, WHITE);
    let b = Canvas::new(100, 120, WHITE);
    let v = compare_baseline(Some(a.view()), b.view(), &BaselinePolicy::default()).unwrap();
    assert_eq!(
        v,
        BaselineVerdict::DimensionChanged {
            baseline: (100, 100),
            current: (100, 120)
        }
    );
    let report = baseline_report(&v);
    assert_eq!(report.findings[0].outcome, Outcome::Review);
}

#[test]
fn a_missing_baseline_is_not_run_not_matched() {
    let b = page();
    let v = compare_baseline(None, b.view(), &BaselinePolicy::default()).unwrap();
    assert_eq!(v, BaselineVerdict::MissingBaseline);
    let report = baseline_report(&v);
    assert!(report.findings.is_empty());
    assert_eq!(report.rule_runs[0].not_run, Some(NotRun::CapabilityMissing));
    assert!(report.rule_runs[0].reason.is_some());
    assert_eq!(report.summary.rules_not_run, 1);
}

#[test]
fn broken_images_are_errors_not_panics() {
    let short = [0u8; 12];
    let bad = pixel_diff::RgbaView {
        width: 10,
        height: 10,
        data: &short,
    };
    let good = Canvas::new(10, 10, WHITE);
    assert!(compare_baseline(Some(bad), good.view(), &BaselinePolicy::default()).is_err());
    assert!(compare_baseline(Some(good.view()), bad, &BaselinePolicy::default()).is_err());
    let policy = BaselinePolicy {
        threshold: 7.0,
        ..BaselinePolicy::default()
    };
    assert!(compare_baseline(Some(good.view()), good.view(), &policy).is_err());
}

#[test]
fn verdict_and_policy_round_trip_through_json() {
    let v = BaselineVerdict::Regressed {
        diff_ratio: 0.25,
        ssim: 0.8,
        clusters: vec![PixelRect::new(1, 2, 3, 4)],
    };
    let json = serde_json::to_value(&v).unwrap();
    assert_eq!(json["verdict"], "regressed");
    assert_eq!(serde_json::from_value::<BaselineVerdict>(json).unwrap(), v);
    assert_eq!(
        serde_json::to_value(BaselineVerdict::Match).unwrap()["verdict"],
        "match"
    );

    let policy = BaselinePolicy {
        ignore_regions: vec![IgnoreRegion {
            name: "ad".into(),
            rect: PixelRect::new(0, 0, 5, 5),
        }],
        ..BaselinePolicy::default()
    };
    let back: BaselinePolicy =
        serde_json::from_value(serde_json::to_value(&policy).unwrap()).unwrap();
    assert_eq!(back, policy);
    // Fehlende Felder fallen auf die Vorgaben zurück.
    let partial: BaselinePolicy = serde_json::from_str(r#"{"max_diff_ratio": 0.5}"#).unwrap();
    assert_eq!(partial.max_diff_ratio, 0.5);
    assert_eq!(partial.min_ssim, BaselinePolicy::default().min_ssim);
}

#[cfg(feature = "de")]
#[test]
fn german_texts_come_with_the_de_feature() {
    use visual_audit::{Locale, baseline_report_in};
    let v = BaselineVerdict::DimensionChanged {
        baseline: (1, 1),
        current: (2, 2),
    };
    let de = baseline_report_in(&v, Locale::De);
    assert!(de.findings[0].message.contains("Baseline"));
    assert!(
        de.findings[0]
            .message
            .contains("lassen sich nicht vergleichen")
    );
    let en = baseline_report_in(&v, Locale::En);
    assert!(en.findings[0].message.contains("cannot be compared"));
}

/// Ausgesparte Fenster zählen nicht als „gleich“: eine große Aussparung darf
/// die SSIM des Rests nicht anheben.
#[test]
fn ignored_windows_do_not_raise_the_ssim() {
    let a = page();
    let mut b = page();
    b.fill(10, 10, 80, 20, [140, 60, 30, 255]);
    let ssim_of = |regions: Vec<IgnoreRegion>| {
        let policy = BaselinePolicy {
            max_diff_ratio: 0.0,
            ignore_regions: regions,
            ..BaselinePolicy::default()
        };
        match compare_baseline(Some(a.view()), b.view(), &policy).unwrap() {
            BaselineVerdict::Regressed { ssim, .. } => ssim,
            v => panic!("{v:?}"),
        }
    };
    let lower = IgnoreRegion {
        name: "unchanged lower half".into(),
        rect: PixelRect::new(0, 48, a.w, a.h - 48),
    };
    assert!(ssim_of(vec![lower]) < ssim_of(Vec::new()));
}

#[test]
fn ignoring_everything_is_not_a_match() {
    let a = page();
    for min_ssim in [Some(0.99), None] {
        let policy = BaselinePolicy {
            min_ssim,
            ignore_regions: vec![IgnoreRegion {
                name: "all".into(),
                rect: PixelRect::new(0, 0, a.w, a.h),
            }],
            ..BaselinePolicy::default()
        };
        assert!(compare_baseline(Some(a.view()), a.view(), &policy).is_err());
    }
}

#[test]
fn a_nan_tolerance_never_passes() {
    let a = page();
    let nan_ratio = BaselinePolicy {
        max_diff_ratio: f64::NAN,
        ..BaselinePolicy::default()
    };
    let nan_ssim = BaselinePolicy {
        min_ssim: Some(f64::NAN),
        ..BaselinePolicy::default()
    };
    for policy in [nan_ratio, nan_ssim] {
        assert!(compare_baseline(Some(a.view()), a.view(), &policy).is_err());
    }
}
