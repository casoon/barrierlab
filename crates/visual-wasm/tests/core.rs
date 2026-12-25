//! Der Kern der WASM-Grenze, ohne `wasm_bindgen`: Spalten, Pixel, Fehler.

use a11y_report::{NotRun, Outcome, Report};
use visual_wasm::{
    BaselineResult, Capture, Columns, build_boxes, flag, parse_locale, run_audit_geometry,
    run_audit_geometry_with_font_sizes,
};

const VIEWPORT: [f32; 4] = [0.0, 0.0, 100.0, 100.0];

fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    (0..w * h).flat_map(|_| rgba).collect()
}

fn capture(w: u32, h: u32, dpr: f32, rgba: [u8; 4]) -> Capture {
    Capture::new(w, h, dpr, solid(w, h, rgba)).unwrap()
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

fn rule<'a>(r: &'a Report, id: &str) -> &'a a11y_report::RuleRun {
    r.rule_runs.iter().find(|x| x.rule_id == id).unwrap()
}

/// Zwei Boxen, breiter als der Viewport: `visual/viewport-overflow` greift.
fn two_wide_boxes(flags: [u16; 2]) -> (Vec<String>, Vec<i32>, Vec<f32>, Vec<u16>) {
    (
        ids(&["a", "b"]),
        vec![-1, -1],
        vec![0.0, 0.0, 150.0, 10.0, 0.0, 50.0, 150.0, 10.0],
        flags.to_vec(),
    )
}

fn audit_wide(flags: [u16; 2]) -> Report {
    let (n, p, r, f) = two_wide_boxes(flags);
    let cols = Columns {
        node_ids: &n,
        parent_idx: &p,
        rects_xywh: &r,
        flags: &f,
        ..Columns::default()
    };
    capture(100, 100, 1.0, [255; 4])
        .run_audit(VIEWPORT, &cols, None)
        .unwrap()
}

#[test]
fn constructor_validates_the_buffer_and_dpr() {
    assert!(Capture::new(2, 2, 1.0, vec![0; 16]).is_ok());
    assert!(Capture::new(2, 2, 1.0, vec![0; 15]).is_err());
    assert!(Capture::new(0, 2, 1.0, vec![]).is_err());
    assert!(Capture::new(2, 2, 0.0, vec![0; 16]).is_err());
    assert!(Capture::new(2, 2, f32::NAN, vec![0; 16]).is_err());
}

#[test]
fn backdrops_are_per_rect_luminances_or_none() {
    let c = capture(20, 20, 1.0, [255, 255, 255, 255]);
    let out = c
        .sample_backdrops(&[0.0, 0.0, 10.0, 10.0, 500.0, 500.0, 5.0, 5.0], None)
        .unwrap();
    assert_eq!(out.len(), 2);
    let lum = out[0].as_ref().unwrap();
    assert!(!lum.is_empty() && lum.iter().all(|l| (l - 1.0).abs() < 1e-9));
    assert!(out[1].is_none(), "outside the image: nothing to sample");
}

#[test]
fn backdrops_use_the_dpr_and_the_canvas_for_transparency() {
    // Linke Hälfte (Gerätepixel 0..10) schwarz, rechte transparent.
    let mut data = solid(20, 10, [0, 0, 0, 0]);
    for y in 0..10 {
        for x in 0..10 {
            let i = (y * 20 + x) * 4;
            data[i + 3] = 255;
        }
    }
    let c = Capture::new(20, 10, 2.0, data).unwrap();
    // CSS 0..5 = Gerätepixel 0..10: schwarz.
    let black = c.sample_backdrops(&[0.0, 0.0, 5.0, 5.0], None).unwrap();
    assert!(black[0].as_ref().unwrap().iter().all(|l| *l < 1e-9));
    // CSS 5..10: transparent über der Canvas-Farbe (Vorgabe Weiß, hier Schwarz).
    let white = c.sample_backdrops(&[5.0, 0.0, 5.0, 5.0], None).unwrap();
    assert!(white[0].as_ref().unwrap().iter().all(|l| *l > 0.99));
    let dark = c
        .sample_backdrops(&[5.0, 0.0, 5.0, 5.0], Some(0x000000))
        .unwrap();
    assert!(dark[0].as_ref().unwrap().iter().all(|l| *l < 1e-9));
}

#[test]
fn backdrops_reject_a_ragged_rect_column() {
    let c = capture(4, 4, 1.0, [0; 4]);
    assert!(c.sample_backdrops(&[0.0, 0.0, 1.0], None).is_err());
}

#[test]
fn flags_reach_the_rules() {
    // Ohne Flag: Fail (Viewport 100 px, Boxen 150 px breit).
    let r = audit_wide([0; 2]);
    assert_eq!(r.summary.fail, 2, "{:?}", r.findings);
    // Zweidimensional: Review statt Fail.
    let r = audit_wide([flag::TWO_DIMENSIONAL; 2]);
    assert_eq!(r.summary.fail, 0, "{:?}", r.findings);
    let overflow: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.rule_id == "visual/viewport-overflow")
        .collect();
    assert_eq!(overflow.len(), 2);
    assert!(overflow.iter().all(|f| f.outcome == Outcome::Review));
}

#[test]
fn text_overlap_uses_is_text_and_the_parent_column() {
    let n = ids(&["a", "b"]);
    let rects = [0.0, 0.0, 50.0, 20.0, 0.0, 0.0, 50.0, 20.0];
    let flags = [flag::IS_TEXT; 2];
    let run = |parent: [i32; 2]| {
        let cols = Columns {
            node_ids: &n,
            parent_idx: &parent,
            rects_xywh: &rects,
            flags: &flags,
            ..Columns::default()
        };
        run_audit_geometry(VIEWPORT, &cols, None).unwrap()
    };
    let r = run([-1, -1]);
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule_id == "visual/text-overlap")
    );
    let r = run([-1, 0]);
    assert!(
        r.findings
            .iter()
            .all(|f| f.rule_id != "visual/text-overlap")
    );
}

#[test]
fn without_a_screenshot_the_pixel_rules_are_not_run() {
    let (n, p, r, f) = two_wide_boxes([flag::IS_INTERACTIVE; 2]);
    let cols = Columns {
        node_ids: &n,
        parent_idx: &p,
        rects_xywh: &r,
        flags: &f,
        ..Columns::default()
    };
    let report = run_audit_geometry(VIEWPORT, &cols, None).unwrap();
    for id in ["visual/blank-viewport", "visual/broken-image-box"] {
        let run = rule(&report, id);
        assert_eq!(run.not_run, Some(NotRun::CapabilityMissing), "{id}");
        assert!(run.reason.is_some());
    }
    // Die Geometrie lief trotzdem.
    assert_eq!(report.summary.fail, 2);
}

#[test]
fn with_a_screenshot_the_pixel_rules_ran_or_are_not_applicable() {
    let report = audit_wide([flag::IS_INTERACTIVE; 2]);
    let run = rule(&report, "visual/blank-viewport");
    assert_ne!(run.not_run, Some(NotRun::CapabilityMissing));
}

#[test]
fn the_text_color_column_is_optional_but_checked() {
    let n = ids(&["a", "b"]);
    let p = [-1, -1];
    let r = [0.0; 8];
    let f = [0u16; 2];
    let base = Columns {
        node_ids: &n,
        parent_idx: &p,
        rects_xywh: &r,
        flags: &f,
        ..Columns::default()
    };
    let boxes = build_boxes(&Columns {
        text_colors: &[0xFF8000, -1],
        ..base
    })
    .unwrap();
    let tc = boxes[0].text_color.unwrap();
    assert_eq!((tc.r, tc.g, tc.b, tc.a), (0xFF, 0x80, 0x00, 255));
    assert!(boxes[1].text_color.is_none());

    assert!(
        build_boxes(&Columns {
            text_colors: &[1],
            ..base
        })
        .is_err()
    );
    assert!(
        build_boxes(&Columns {
            text_colors: &[0x1_000_000, -1],
            ..base
        })
        .is_err()
    );
}

#[test]
fn inconsistent_columns_are_errors_not_panics() {
    let n = ids(&["a", "b"]);
    let ok = (vec![-1, -1], vec![0.0f32; 8], vec![0u16; 2]);
    let cols = |p: &[i32], r: &[f32], f: &[u16]| {
        build_boxes(&Columns {
            node_ids: &n,
            parent_idx: p,
            rects_xywh: r,
            flags: f,
            ..Columns::default()
        })
    };
    assert!(cols(&ok.0, &ok.1, &ok.2).is_ok());
    assert!(cols(&[-1], &ok.1, &ok.2).is_err(), "parent length");
    assert!(cols(&ok.0, &ok.1[..7], &ok.2).is_err(), "rect length");
    assert!(cols(&ok.0, &ok.1, &[0]).is_err(), "flags length");
    assert!(cols(&[-1, 2], &ok.1, &ok.2).is_err(), "parent out of range");
    assert!(cols(&[-1, -2], &ok.1, &ok.2).is_err(), "parent negative");
    assert!(cols(&[-1, 1], &ok.1, &ok.2).is_err(), "own parent");
    assert!(cols(&ok.0, &ok.1, &[0, 0x40]).is_err(), "unknown bit");
    let mut nan = ok.1.clone();
    nan[3] = f32::NAN;
    assert!(cols(&ok.0, &nan, &ok.2).is_err(), "non-finite rect");

    let c = Columns {
        node_ids: &n,
        parent_idx: &ok.0,
        rects_xywh: &ok.1,
        flags: &ok.2,
        ..Columns::default()
    };
    assert!(run_audit_geometry([0.0, 0.0, 0.0, 10.0], &c, None).is_err());
    assert!(run_audit_geometry([0.0, 0.0, f32::NAN, 10.0], &c, None).is_err());
}

#[test]
fn locales() {
    assert!(parse_locale(None).is_ok());
    assert!(parse_locale(Some("en")).is_ok());
    assert!(parse_locale(Some("fr")).is_err());
    #[cfg(feature = "de")]
    assert!(parse_locale(Some("de")).is_ok());
    #[cfg(not(feature = "de"))]
    assert!(parse_locale(Some("de")).is_err());
}

fn diff(c: &Capture, base: &[u8], w: u32, h: u32, ignore: &[f32]) -> BaselineResult {
    c.diff_against(base, w, h, 0.1, ignore, None).unwrap()
}

fn verdict(r: &BaselineResult) -> String {
    serde_json::to_value(&r.outcome).unwrap()["verdict"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn baseline_match_regressed_dimension_and_missing() {
    let white = solid(20, 20, [255; 4]);
    let c = Capture::new(20, 20, 1.0, white.clone()).unwrap();
    let same = diff(&c, &white, 20, 20, &[]);
    assert_eq!(verdict(&same), "match");
    assert_eq!(rule(&same.report, "visual/regression").not_run, None);
    assert!(same.report.findings.is_empty());

    let mut other = white.clone();
    for px in other.as_chunks_mut::<4>().0.iter_mut().take(120) {
        px.copy_from_slice(&[0, 0, 0, 255]);
    }
    let r = diff(&c, &other, 20, 20, &[]);
    assert_eq!(verdict(&r), "regressed");
    assert_eq!(r.report.findings.len(), 1);
    assert_eq!(r.report.findings[0].outcome, Outcome::Review);

    let r = diff(&c, &solid(10, 10, [255; 4]), 10, 10, &[]);
    assert_eq!(verdict(&r), "dimension_changed");

    let r = diff(&c, &[], 0, 0, &[]);
    assert_eq!(verdict(&r), "missing_baseline");
    assert_eq!(
        rule(&r.report, "visual/regression").not_run,
        Some(NotRun::CapabilityMissing)
    );
}

#[test]
fn ignore_rects_are_css_pixels_and_mask_the_change() {
    // dpr 2: 20x20 Geräte-Pixel = 10x10 CSS.
    let white = solid(20, 20, [255; 4]);
    let c = Capture::new(20, 20, 2.0, white.clone()).unwrap();
    let mut other = white.clone();
    for y in 0..8 {
        for x in 0..8 {
            let i = (y * 20 + x) * 4;
            other[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    assert_eq!(verdict(&diff(&c, &other, 20, 20, &[])), "regressed");
    // CSS 0..4 = Gerätepixel 0..8 deckt die Änderung ab.
    assert_eq!(
        verdict(&diff(&c, &other, 20, 20, &[0.0, 0.0, 4.0, 4.0])),
        "match"
    );
    // Ein Bereich außerhalb des Bilds ist keine Maske.
    assert_eq!(
        verdict(&diff(&c, &other, 20, 20, &[500.0, 500.0, 4.0, 4.0])),
        "regressed"
    );
}

#[test]
fn baseline_errors() {
    let c = capture(4, 4, 1.0, [255; 4]);
    let base = solid(4, 4, [255; 4]);
    assert!(c.diff_against(&base, 4, 4, 1.5, &[], None).is_err());
    assert!(c.diff_against(&base, 4, 3, 0.1, &[], None).is_err());
    assert!(c.diff_against(&base, 4, 4, 0.1, &[1.0], None).is_err());
    assert!(c.diff_against(&base, 4, 4, 0.1, &[], Some("xx")).is_err());
}

#[test]
fn overlay_layer_and_screenshot_copy() {
    let c = capture(20, 20, 1.0, [255, 255, 255, 255]);
    let json = r#"[{"x":2,"y":2,"width":10,"height":10,"stroke":[0,0,255,255],"stroke_width":1}]"#;
    let on = c.render_overlay(json, true).unwrap();
    let layer = c.render_overlay(json, false).unwrap();
    assert_eq!(on.len(), 20 * 20 * 4);
    assert_eq!(layer.len(), on.len());
    let px = |d: &[u8], x: usize, y: usize| d[(y * 20 + x) * 4..(y * 20 + x) * 4 + 4].to_vec();
    assert_eq!(px(&on, 2, 2), [0, 0, 255, 255]);
    assert_eq!(px(&on, 0, 0), [255; 4]);
    assert_eq!(px(&layer, 2, 2), [0, 0, 255, 255]);
    assert_eq!(px(&layer, 0, 0), [0, 0, 0, 0]);
    // Innen bleibt unberührt.
    assert_eq!(px(&on, 6, 6), [255; 4]);
}

#[test]
fn overlay_uses_the_dpr_and_skips_stray_annotations() {
    let c = capture(20, 20, 2.0, [255; 4]);
    let json = r#"[{"x":1,"y":1,"width":2,"height":2,"stroke_width":1,"badge":3},
                   {"x":900,"y":900,"width":2,"height":2}]"#;
    let on = c.render_overlay(json, false).unwrap();
    // CSS (1,1) = Gerätepixel (2,2); Standardfarbe Rot.
    let i = (2 * 20 + 2) * 4;
    assert_eq!(on[i + 3], 255);
}

#[test]
fn overlay_rejects_bad_json() {
    let c = capture(4, 4, 1.0, [0; 4]);
    assert!(c.render_overlay("nope", true).is_err());
    assert!(c.render_overlay(r#"{"x":1}"#, true).is_err());
    assert!(
        c.render_overlay(r#"[{"x":1,"y":1,"width":1,"height":1,"colour":1}]"#, true)
            .is_err(),
        "unknown field"
    );
    assert_eq!(c.render_overlay("[]", false).unwrap(), vec![0; 64]);
}

#[test]
fn typescript_interface_matches_the_report_fields() {
    use std::collections::BTreeSet;
    const TS: &str = include_str!("../src/report.d.ts");
    let fields = |name: &str| -> BTreeSet<String> {
        let rest = TS
            .split(&format!("export interface {name} {{"))
            .nth(1)
            .unwrap();
        rest.split("\n}")
            .next()
            .unwrap()
            .lines()
            .filter_map(|z| z.trim().split(':').next())
            .filter(|f| !f.is_empty() && !f.starts_with("/**"))
            .map(|f| f.trim_end_matches('?').to_string())
            .collect()
    };
    let keys = |v: &serde_json::Value| -> BTreeSet<String> {
        v.as_object().unwrap().keys().cloned().collect()
    };
    let report = audit_wide([flag::IS_INTERACTIVE; 2]);
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(keys(&json["summary"]), fields("Summary"));
    assert!(keys(&json["rule_runs"][0]).is_subset(&fields("RuleRun")));
    assert!(keys(&json["findings"][0]).is_subset(&fields("Finding")));
    let result = c_baseline_json();
    assert_eq!(keys(&result), fields("BaselineResult"));
}

fn c_baseline_json() -> serde_json::Value {
    let c = capture(4, 4, 1.0, [255; 4]);
    let r = c.diff_against(&[], 0, 0, 0.1, &[], None).unwrap();
    serde_json::to_value(&r).unwrap()
}

// --- Paint-Reihenfolge (top_nodes) ------------------------------------------

/// Eine fixierte Leiste über einem Link: `visual/fixed-obscures-content`.
fn bar_over_link(counts: &[i32], idx: &[i32]) -> Result<Vec<visual_audit::VisualBox>, String> {
    let n = ids(&["bar", "link"]);
    let cols = Columns {
        node_ids: &n,
        parent_idx: &[-1, -1],
        rects_xywh: &[0.0, 0.0, 100.0, 30.0, 10.0, 5.0, 40.0, 20.0],
        flags: &[flag::IS_FIXED_OR_STICKY, flag::IS_INTERACTIVE],
        top_node_counts: counts,
        top_node_idx: idx,
        ..Columns::default()
    };
    build_boxes(&cols)
}

fn bar_report(counts: &[i32], idx: &[i32]) -> Report {
    let n = ids(&["bar", "link"]);
    let cols = Columns {
        node_ids: &n,
        parent_idx: &[-1, -1],
        rects_xywh: &[0.0, 0.0, 100.0, 30.0, 10.0, 5.0, 40.0, 20.0],
        flags: &[flag::IS_FIXED_OR_STICKY, flag::IS_INTERACTIVE],
        top_node_counts: counts,
        top_node_idx: idx,
        ..Columns::default()
    };
    run_audit_geometry(VIEWPORT, &cols, None).unwrap()
}

#[test]
fn top_nodes_columns_decode_to_node_ids() {
    // bar: kein Treffertest; link: zwei Treffer (bar, link).
    let boxes = bar_over_link(&[-1, 2], &[0, 1]).unwrap();
    assert_eq!(boxes[0].top_nodes, None);
    assert_eq!(
        boxes[1].top_nodes.as_deref(),
        Some(&["bar".to_string(), "link".to_string()][..])
    );
    // Null Einträge ist ein Treffertest ohne Treffer, nicht „unbekannt“.
    let boxes = bar_over_link(&[0, 0], &[]).unwrap();
    assert_eq!(boxes[1].top_nodes.as_deref(), Some(&[][..]));
    // Leer: für keine Box bekannt.
    let boxes = bar_over_link(&[], &[]).unwrap();
    assert!(boxes.iter().all(|b| b.top_nodes.is_none()));
}

#[test]
fn top_nodes_drive_fixed_obscures_content() {
    let fixed = "visual/fixed-obscures-content";
    // Ohne Angabe: nicht gelaufen, nie bestanden.
    let r = bar_report(&[], &[]);
    assert_eq!(rule(&r, fixed).not_run, Some(NotRun::CapabilityMissing));
    assert!(rule(&r, fixed).reason.is_some());
    // Die Leiste liegt am Probepunkt des Links zuoberst: Befund.
    let r = bar_report(&[-1, 1], &[0]);
    assert_eq!(rule(&r, fixed).not_run, None);
    assert!(r.findings.iter().any(|f| f.rule_id == fixed));
    // Der Link liegt selbst oben: gelaufen, kein Befund.
    let r = bar_report(&[-1, 1], &[1]);
    assert_eq!(rule(&r, fixed).not_run, None);
    assert!(r.findings.iter().all(|f| f.rule_id != fixed));
}

#[test]
fn inconsistent_top_node_columns_are_errors_not_panics() {
    assert!(bar_over_link(&[-1], &[]).is_err(), "counts length");
    assert!(bar_over_link(&[], &[0]).is_err(), "idx without counts");
    assert!(bar_over_link(&[-1, 2], &[0]).is_err(), "counts exceed idx");
    assert!(
        bar_over_link(&[-1, 1], &[0, 1]).is_err(),
        "idx exceed counts"
    );
    assert!(bar_over_link(&[-1, 1], &[2]).is_err(), "index out of range");
    assert!(bar_over_link(&[-1, 1], &[-1]).is_err(), "negative index");
    assert!(bar_over_link(&[-2, 0], &[]).is_err(), "count below -1");
    assert!(
        bar_over_link(&[i32::MAX, i32::MAX], &[]).is_err(),
        "overflowing counts"
    );
}

/// Ein 4 px hoher Textrest bei 20 px Schrift überlappt nichts Lesbares.
#[test]
fn font_sizes_reach_the_layout_rules() {
    let n = ids(&["a", "b"]);
    let p = [-1, -1];
    let r = [0.0, 0.0, 50.0, 4.0, 0.0, 0.0, 50.0, 4.0];
    let f = [flag::IS_TEXT; 2];
    let cols = Columns {
        node_ids: &n,
        parent_idx: &p,
        rects_xywh: &r,
        flags: &f,
        ..Columns::default()
    };
    let overlaps = |report: Report| {
        report
            .findings
            .iter()
            .any(|x| x.rule_id == "visual/text-overlap")
    };
    assert!(overlaps(run_audit_geometry(VIEWPORT, &cols, None).unwrap()));
    for sizes in [&[20.0f32, 20.0][..], &[]] {
        let geometry = run_audit_geometry_with_font_sizes(VIEWPORT, &cols, sizes, None).unwrap();
        let pixels = capture(100, 100, 1.0, [255; 4])
            .run_audit_with_font_sizes(VIEWPORT, &cols, sizes, None)
            .unwrap();
        assert_eq!(overlaps(geometry), sizes.is_empty());
        assert_eq!(overlaps(pixels), sizes.is_empty());
    }
    for bad in [&[20.0f32][..], &[f32::NAN, 0.0], &[-1.0, 0.0]] {
        assert!(run_audit_geometry_with_font_sizes(VIEWPORT, &cols, bad, None).is_err());
    }
}
