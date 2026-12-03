//! Korpus gerenderter Seiten: je Fall HTML, Screenshot und Boxen, wie
//! `xtask/collect.mjs` sie schreibt, dazu `<fall>.expected.json`.
//!
//! `CORPUS_DUMP=1 cargo test -p visual-audit --test corpus -- --nocapture`
//! druckt, was jede Regel auf jedem Fall tatsächlich ergibt.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use a11y_report::{NotRun, Outcome, Report};
use pixel_diff::png_codec::decode_png;
use serde::Deserialize;
use visual_audit::{BaselinePolicy, METAS, VisualCapture, baseline_report, compare_baseline, run};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

#[derive(Deserialize)]
struct Expected {
    source: String,
    /// Fall, dessen Screenshot die Baseline ist (nur für `visual/regression`).
    #[serde(default)]
    baseline: Option<String>,
    expectations: Vec<Expectation>,
}

#[derive(Deserialize)]
struct Expectation {
    viewport: String,
    rule_id: String,
    /// `violation`, `needs_review`, `pass`, `not_applicable` oder `not_run`
    /// (Eingabe fehlt, z. B. keine Boxen).
    verdict: String,
    /// Kennung der Box, auf die der Befund zeigt (Teilzeichenfolge).
    #[serde(default)]
    node: Option<String>,
}

struct Rendered {
    capture: VisualCapture,
    png: pixel_diff::RgbaImage,
}

fn load(case: &str, viewport: &str) -> Rendered {
    let base = format!("{case}.{viewport}");
    let json = fs::read_to_string(dir().join(format!("{base}.boxes.json"))).expect("boxes.json");
    let capture: VisualCapture = serde_json::from_str(&json).expect("boxes parse");
    let png =
        decode_png(&fs::read(dir().join(format!("{base}.png"))).expect("png")).expect("png decode");
    Rendered { capture, png }
}

/// Ergebnis einer Regel auf einem Fall: Urteil und die Knoten der Befunde.
fn verdict(report: &Report, rule: &str) -> (&'static str, Vec<String>) {
    let nodes: Vec<String> = report
        .findings
        .iter()
        .filter(|f| f.rule_id == rule)
        .filter_map(|f| f.location.node.clone())
        .collect();
    let outcomes: Vec<Outcome> = report
        .findings
        .iter()
        .filter(|f| f.rule_id == rule)
        .map(|f| f.outcome)
        .collect();
    if outcomes.contains(&Outcome::Fail) {
        return ("violation", nodes);
    }
    if !outcomes.is_empty() {
        return ("needs_review", nodes);
    }
    let run = report.rule_runs.iter().find(|r| r.rule_id == rule);
    match run.and_then(|r| r.not_run) {
        None if run.is_some() => ("pass", nodes),
        Some(NotRun::NotApplicable) => ("not_applicable", nodes),
        Some(NotRun::CapabilityMissing) => ("not_run", nodes),
        other => panic!("{rule}: unexpected rule run state {other:?}"),
    }
}

fn evaluate(
    case: &str,
    viewport: &str,
    rule: &str,
    baseline: Option<&str>,
) -> (&'static str, Vec<String>) {
    let r = load(case, viewport);
    if rule == "visual/regression" {
        let base = load(baseline.expect("regression needs a baseline"), viewport);
        let v = compare_baseline(
            Some(base.png.as_view()),
            r.png.as_view(),
            &BaselinePolicy::default(),
        )
        .unwrap();
        return (verdict(&baseline_report(&v), rule).0, Vec::new());
    }
    let snapshot = r.capture.snapshot(Some(r.png.as_view()));
    verdict(&run(&snapshot), rule)
}

fn cases() -> Vec<(String, Expected)> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if let Some(case) = name.strip_suffix(".expected.json") {
            let exp: Expected = serde_json::from_str(&fs::read_to_string(&path).unwrap())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            out.push((case.to_string(), exp));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn corpus_cases_meet_their_expectations() {
    let mut failures = Vec::new();
    for (case, exp) in cases() {
        assert!(!exp.source.is_empty(), "{case}: source missing");
        for e in &exp.expectations {
            let (got, nodes) = evaluate(&case, &e.viewport, &e.rule_id, exp.baseline.as_deref());
            let node_ok = e
                .node
                .as_ref()
                .is_none_or(|n| nodes.iter().any(|x| x.contains(n.as_str())));
            if got != e.verdict || !node_ok {
                failures.push(format!(
                    "{case} @ {} {}: expected {} {:?}, got {got} {nodes:?}",
                    e.viewport, e.rule_id, e.verdict, e.node
                ));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn corpus_covers_every_rule_with_a_hit_and_a_clean_case() {
    let mut hit = BTreeSet::new();
    let mut clean = BTreeSet::new();
    for (_, exp) in cases() {
        for e in &exp.expectations {
            match e.verdict.as_str() {
                "violation" | "needs_review" => hit.insert(e.rule_id.clone()),
                "pass" => clean.insert(e.rule_id.clone()),
                _ => false,
            };
        }
    }
    for m in METAS {
        assert!(
            hit.contains(m.id),
            "{}: no violation/needs_review case",
            m.id
        );
        assert!(clean.contains(m.id), "{}: no clean case", m.id);
    }
}

/// Jede Boxdatei im Korpus gehört zu einem Fall mit HTML und Erwartung, und
/// die Boxen sind in sich stimmig (Eltern existieren, Felder gefüllt).
#[test]
fn corpus_files_are_consistent() {
    let mut stems = BTreeSet::new();
    for entry in fs::read_dir(dir()).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().to_string();
        if let Some(stem) = name.strip_suffix(".boxes.json") {
            stems.insert(stem.to_string());
        }
    }
    assert!(!stems.is_empty());
    for stem in stems {
        let case = stem.split('.').next().unwrap();
        assert!(
            dir().join(format!("{case}.html")).exists(),
            "{stem}: no html"
        );
        assert!(
            dir().join(format!("{case}.expected.json")).exists(),
            "{stem}: no expectations"
        );
        assert!(dir().join(format!("{stem}.png")).exists(), "{stem}: no png");
        let viewport = &stem[case.len() + 1..];
        let r = load(case, viewport);
        let ids: BTreeSet<&str> = r.capture.boxes.iter().map(|b| b.node_id.as_str()).collect();
        assert_eq!(
            ids.len(),
            r.capture.boxes.len(),
            "{stem}: duplicate node ids"
        );
        for b in &r.capture.boxes {
            if let Some(p) = &b.parent_id {
                assert!(ids.contains(p.as_str()), "{stem}: parent {p} missing");
            }
        }
        let dpr = r.capture.device_pixel_ratio;
        assert_eq!(
            r.png.width,
            (r.capture.viewport.width * dpr).round() as u32,
            "{stem}: png width does not match viewport"
        );
    }
}

/// Die Beobachtungen echter Seiten sind Daten ohne Pixel: jede nennt Regel,
/// Datum, Viewport und ein Urteil, und die Regel steht in der Deklaration.
#[test]
fn observations_are_well_formed_and_use_declared_rules() {
    let text = fs::read_to_string(dir().join("observations.json")).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let obs = doc["observations"].as_array().unwrap();
    assert!(!obs.is_empty());
    for o in obs {
        let rule = o["rule_id"].as_str().unwrap();
        assert!(
            METAS.iter().any(|m| m.id == rule) || rule == "visual/text-edge-clip",
            "{rule}"
        );
        assert_eq!(o["date"], "2026-12-03");
        assert!(o["url"].as_str().unwrap().starts_with("https://"));
        assert!(
            [
                "true_positive",
                "false_positive",
                "unverified",
                "undecidable"
            ]
            .contains(&o["verdict"].as_str().unwrap())
        );
        assert!(o["findings"].as_u64().unwrap() > 0);
    }
}

/// Druckt Urteil je Fall und Regel (`CORPUS_DUMP=1`), um Erwartungen zu schreiben.
#[test]
fn dump_corpus() {
    if std::env::var_os("CORPUS_DUMP").is_none() {
        return;
    }
    let mut stems = BTreeSet::new();
    for entry in fs::read_dir(dir()).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().to_string();
        if let Some(stem) = name.strip_suffix(".boxes.json") {
            stems.insert(stem.to_string());
        }
    }
    for stem in stems {
        let (case, viewport) = stem.split_once('.').unwrap();
        for m in METAS.iter().filter(|m| m.id != "visual/regression") {
            let (v, nodes) = evaluate(case, viewport, m.id, None);
            println!("{case} @ {viewport} {} {v} {nodes:?}", m.id);
        }
    }
}
