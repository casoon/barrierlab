//! Fixture-Tests je Regel. Jede Fixture bildet eine konkrete, dokumentierte
//! Lage nach; die Belege stehen in `docs/packages/visual-audit.md`.

mod common;

use a11y_report::{NotRun, Outcome, Report};
use common::*;
use visual_audit::{VisualBox, VisualSnapshot, run};

fn findings<'r>(r: &'r Report, id: &str) -> Vec<&'r a11y_report::Finding> {
    r.findings.iter().filter(|f| f.rule_id == id).collect()
}

fn rule_run<'r>(r: &'r Report, id: &str) -> &'r a11y_report::RuleRun {
    r.rule_runs.iter().find(|x| x.rule_id == id).unwrap()
}

fn evidence(f: &a11y_report::Finding, field: &str) -> String {
    f.evidence
        .iter()
        .find(|e| e.field.as_deref() == Some(field))
        .and_then(|e| e.value.clone())
        .unwrap_or_default()
}

// --- text-overlap ----------------------------------------------------------

/// Produktkachel bei 200 % Textgröße: Titel und Preis laufen ineinander.
#[test]
fn text_overlap_flags_title_running_into_price() {
    let boxes = vec![
        text("card-title", rect(16.0, 100.0, 200.0, 48.0)),
        text("card-price", rect(150.0, 120.0, 120.0, 30.0)),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/text-overlap");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].outcome, Outcome::Review);
    assert_eq!(evidence(f[0], "node_a"), "card-title");
    assert_eq!(evidence(f[0], "node_b"), "card-price");
    assert_eq!(f[0].wcag, ["1.4.4", "1.4.12"]);
    assert!(f[0].help.is_some());
}

#[test]
fn text_overlap_ignores_parent_child_and_touching_boxes() {
    let boxes = vec![
        text("p", rect(0.0, 0.0, 200.0, 40.0)),
        text("p-span", rect(10.0, 5.0, 80.0, 20.0)).with_parent("p"),
        text("deep", rect(10.0, 5.0, 30.0, 10.0)).with_parent("p-span"),
        text("next", rect(200.0, 0.0, 100.0, 40.0)), // berührt nur
        text("below", rect(0.0, 40.0, 200.0, 40.0)),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/text-overlap").is_empty());
    assert!(rule_run(&report, "visual/text-overlap").did_run());
}

#[test]
fn text_overlap_ignores_slivers_under_the_threshold() {
    // 4 von 100 Pixeln Höhe der kleineren Box: 4 %.
    let boxes = vec![
        text("a", rect(0.0, 0.0, 100.0, 50.0)),
        text("b", rect(0.0, 46.0, 100.0, 100.0)),
    ];
    assert!(
        findings(
            &run(&snapshot(320.0, 600.0, None, boxes)),
            "visual/text-overlap"
        )
        .is_empty()
    );
}

#[test]
fn text_overlap_aborts_with_errored_on_pathological_stacked_boxes() {
    // 1,000 stacked identical text boxes would otherwise emit 499,500 findings (~1 GiB).
    let boxes: Vec<VisualBox> = (0..1_000)
        .map(|i| text(&format!("t-{i}"), rect(10.0, 10.0, 200.0, 30.0)))
        .collect();
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/text-overlap").is_empty());
    let r = rule_run(&report, "visual/text-overlap");
    assert_eq!(r.not_run, Some(NotRun::Errored));
    assert!(r.reason.as_deref().is_some_and(|s| s.contains("limit")));
}

// --- viewport-overflow -----------------------------------------------------

/// Ein Werbebanner mit fester Breite von 480 px auf 320 px Viewport.
#[test]
fn viewport_overflow_fails_at_320() {
    let boxes = vec![
        VisualBox::new("promo", rect(0.0, 0.0, 480.0, 80.0)),
        VisualBox::new("promo-text", rect(8.0, 8.0, 460.0, 20.0))
            .with_parent("promo")
            .text(),
        VisualBox::new("ok", rect(0.0, 100.0, 320.0, 20.0)),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/viewport-overflow");
    assert_eq!(f.len(), 1, "nur die oberste Box, nicht ihr Kind");
    assert_eq!(f[0].outcome, Outcome::Fail);
    assert_eq!(f[0].location.node.as_deref(), Some("promo"));
    assert_eq!(f[0].wcag, ["1.4.10"]);
    assert_eq!(evidence(f[0], "overflow_px"), "160.0");
}

#[test]
fn viewport_overflow_of_an_image_is_review() {
    let boxes = vec![VisualBox::new("map", rect(0.0, 0.0, 800.0, 600.0)).image()];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/viewport-overflow");
    assert_eq!(f[0].outcome, Outcome::Review);
}

#[test]
fn viewport_overflow_on_a_wider_viewport_is_only_review() {
    let boxes = vec![VisualBox::new("wide", rect(0.0, 0.0, 1500.0, 40.0))];
    let report = run(&snapshot(1280.0, 800.0, None, boxes));
    let f = findings(&report, "visual/viewport-overflow");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].outcome, Outcome::Review);
}

#[test]
fn viewport_overflow_skips_clipped_and_fixed_boxes_and_rounding() {
    let boxes = vec![
        VisualBox::new("track", rect(0.0, 0.0, 320.0, 100.0)).clipping(),
        VisualBox::new("slide", rect(0.0, 0.0, 900.0, 100.0)).with_parent("track"),
        VisualBox::new("drawer", rect(0.0, 0.0, 600.0, 100.0)).fixed(),
        VisualBox::new("pixel", rect(0.0, 200.0, 320.6, 10.0)), // Rundung
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/viewport-overflow").is_empty());
}

// --- container-clipped -----------------------------------------------------

/// Plakette mit fester Höhe 20 px und `overflow: hidden`; bei Zeilenhöhe 1,5
/// braucht die Zeile 24 px (corpus/visual_text_spacing_clipped.html).
#[test]
fn container_clipped_flags_text_taller_than_its_badge() {
    let boxes = vec![
        VisualBox::new("badge", rect(8.0, 200.0, 180.0, 20.0)).clipping(),
        text("badge-text", rect(12.0, 195.0, 150.0, 30.0)).with_parent("badge"),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/container-clipped");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].outcome, Outcome::Review);
    assert_eq!(evidence(f[0], "container"), "badge");
}

#[test]
fn container_clipped_is_quiet_when_the_text_fits_and_n_a_without_text() {
    let fits = vec![
        VisualBox::new("badge", rect(8.0, 200.0, 180.0, 20.0)).clipping(),
        text("t", rect(12.0, 201.0, 150.0, 18.0)).with_parent("badge"),
    ];
    let report = run(&snapshot(320.0, 600.0, None, fits));
    assert!(findings(&report, "visual/container-clipped").is_empty());
    assert!(rule_run(&report, "visual/container-clipped").did_run());

    let none = vec![VisualBox::new("x", rect(0.0, 0.0, 10.0, 10.0))];
    let report = run(&snapshot(320.0, 600.0, None, none));
    assert_eq!(
        rule_run(&report, "visual/container-clipped").not_run,
        Some(NotRun::NotApplicable)
    );
}

/// bild.de: Überschrift in einem 16 px hohen, beschneidenden Container, von dem
/// 25 % der Zeile zu sehen sind — im Screenshot kein Pixel Text. Absichtlich verborgen.
#[test]
fn container_clipped_ignores_text_that_is_hidden_on_purpose() {
    let boxes = vec![
        VisualBox::new("h3", rect(8.0, 100.0, 300.0, 16.0)).clipping(),
        text("hidden", rect(8.0, 104.0, 300.0, 48.0)).with_parent("h3"),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/container-clipped").is_empty());
}

/// Ein Rest von 4 px eines 24-px-Textes überlappt nichts Lesbares.
#[test]
fn text_overlap_ignores_slivers_and_hidden_text() {
    let mut sliver = text("sliver", rect(8.0, 100.0, 200.0, 4.0));
    sliver.font_size_px = Some(24.0);
    let boxes = vec![
        sliver,
        VisualBox::new("h3", rect(8.0, 100.0, 300.0, 16.0)).clipping(),
        text("hidden", rect(8.0, 104.0, 300.0, 48.0)).with_parent("h3"),
        text("other", rect(8.0, 100.0, 200.0, 40.0)),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/text-overlap").is_empty());
}

// --- fixed-obscures-content ------------------------------------------------

/// Cookie-Leiste und fixierter Kopf über Inhalt (corpus/interaction_focus_obscured.html).
#[test]
fn fixed_header_covering_links_is_review() {
    let boxes = vec![
        VisualBox::new("header", rect(0.0, 0.0, 320.0, 60.0)).fixed(),
        VisualBox::new("logo", rect(8.0, 8.0, 40.0, 40.0))
            .with_parent("header")
            .interactive(),
        button("fo-covered", rect(10.0, 10.0, 80.0, 20.0)).with_top_nodes(["header"]),
        button("fo-partial", rect(10.0, 50.0, 80.0, 20.0)).with_top_nodes(["header"]),
        button("fo-clear", rect(10.0, 80.0, 80.0, 20.0)).with_top_nodes(["fo-clear"]),
        text("para", rect(0.0, 20.0, 300.0, 50.0)).with_top_nodes(["header"]), // 40/50 = 80 % verdeckt
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/fixed-obscures-content");
    assert_eq!(f.len(), 3);
    assert!(f.iter().all(|x| x.outcome == Outcome::Review));
    let by = |n: &str| {
        f.iter()
            .find(|x| x.location.node.as_deref() == Some(n))
            .unwrap()
    };
    assert_eq!(by("fo-covered").wcag, ["2.4.11"]);
    assert_eq!(by("fo-partial").wcag, ["2.4.12"]);
    assert!(by("para").wcag.is_empty() && by("para").is_best_practice());
    assert_eq!(evidence(by("fo-covered"), "covered_by"), "header");
}

/// casoon.de, 2026-12-03: eine festgesetzte Hero-Schicht überlappt die Navigation
/// geometrisch, liegt aber darunter. Der Treffertest zeigt die Navigation oben.
#[test]
fn fixed_layer_painting_below_the_content_is_quiet() {
    let boxes = vec![
        VisualBox::new("hero-pin", rect(0.0, 0.0, 320.0, 300.0)).fixed(),
        button("nav-link", rect(10.0, 10.0, 80.0, 20.0)).with_top_nodes(["nav-link"]),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/fixed-obscures-content").is_empty());
    assert!(rule_run(&report, "visual/fixed-obscures-content").did_run());
}

#[test]
fn fixed_layer_behind_ancestor_container_is_not_flagged() {
    // Sticky decorative layer inside `#app`, painted behind `#app` (`top_nodes = ["app"]`).
    let boxes = vec![
        VisualBox::new("app", rect(0.0, 0.0, 320.0, 600.0)),
        VisualBox::new("bg-sticky", rect(0.0, 0.0, 320.0, 300.0))
            .with_parent("app")
            .fixed(),
        button("cta", rect(10.0, 10.0, 80.0, 20.0))
            .with_parent("app")
            .with_top_nodes(["app"]),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/fixed-obscures-content").is_empty());
    assert!(rule_run(&report, "visual/fixed-obscures-content").did_run());
}

/// Ohne Paint-Reihenfolge sagt die Geometrie nicht, ob verdeckt wird.
#[test]
fn fixed_rule_without_paint_order_is_not_run_not_passed() {
    let boxes = vec![
        VisualBox::new("header", rect(0.0, 0.0, 320.0, 60.0)).fixed(),
        button("covered", rect(10.0, 10.0, 80.0, 20.0)),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert!(findings(&report, "visual/fixed-obscures-content").is_empty());
    let r = rule_run(&report, "visual/fixed-obscures-content");
    assert_eq!(r.not_run, Some(NotRun::CapabilityMissing));
    assert!(r.reason.as_deref().is_some_and(|s| s.contains("top_nodes")));
}

#[test]
fn fixed_rule_is_not_applicable_without_a_fixed_box() {
    let boxes = vec![button("a", rect(0.0, 0.0, 30.0, 30.0))];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    assert_eq!(
        rule_run(&report, "visual/fixed-obscures-content").not_run,
        Some(NotRun::NotApplicable)
    );
}

// --- blank-viewport --------------------------------------------------------

/// Weißer Bildschirm nach einem Skriptfehler: das Gerüst steht, nichts ist gezeichnet.
#[test]
fn blank_viewport_flags_an_all_white_screenshot() {
    let canvas = Canvas::new(200, 150, WHITE);
    let report = run(&snapshot(200.0, 150.0, Some(&canvas), Vec::new()));
    let f = findings(&report, "visual/blank-viewport");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].outcome, Outcome::Review);
    assert!(f[0].wcag.is_empty());
    assert_eq!(evidence(f[0], "dominant_color"), "#ffffff");
}

#[test]
fn blank_viewport_picks_dithered_background_over_small_solid_spinner() {
    // 99% dithered white across 64 1-2 LSB shades (~1.55% each), 1% solid black spinner.
    let mut canvas = Canvas::new(100, 100, WHITE);
    let mut idx = 0usize;
    for y in 0..100 {
        for x in 0..100 {
            if x < 10 && y < 10 {
                // 100 pixels = 1.0% solid black
                canvas.set(x, y, BLACK);
            } else {
                let r = 252 + (idx & 3) as u8;
                let g = 252 + ((idx >> 2) & 3) as u8;
                let b = 252 + ((idx >> 4) & 3) as u8;
                canvas.set(x, y, [r, g, b, 255]);
                idx += 1;
            }
        }
    }
    let report = run(&snapshot(100.0, 100.0, Some(&canvas), Vec::new()));
    let f = findings(&report, "visual/blank-viewport");
    assert_eq!(
        f.len(),
        1,
        "dithered white background must be picked over 1% solid black"
    );
    assert_ne!(evidence(f[0], "dominant_color"), "#000000");
}

#[test]
fn blank_viewport_detects_near_uniform_gray_across_coarse_bin_boundary() {
    // "blankcase": gray levels 252 (35 px), 255 (14 px), 249 (26 px), 250 (25 px) —
    // all within ±3 of 252, spanning coarse bins 62 (`248..=251`) and 63 (`252..=255`).
    let mut canvas = Canvas::new(10, 10, WHITE);
    let grays: Vec<u8> = std::iter::repeat_n(252, 35)
        .chain(std::iter::repeat_n(255, 14))
        .chain(std::iter::repeat_n(249, 26))
        .chain(std::iter::repeat_n(250, 25))
        .collect();
    for (idx, g) in grays.into_iter().enumerate() {
        canvas.set((idx % 10) as u32, (idx / 10) as u32, [g, g, g, 255]);
    }
    let report = run(&snapshot(10.0, 10.0, Some(&canvas), Vec::new()));
    let f = findings(&report, "visual/blank-viewport");
    assert_eq!(
        f.len(),
        1,
        "all pixels are within ±3 of gray 252 and must flag blank-viewport"
    );
    assert_eq!(evidence(f[0], "dominant_color"), "#fcfcfc");
}

#[test]
fn blank_viewport_flags_dom_text_that_never_painted() {
    let canvas = Canvas::new(200, 150, WHITE);
    let boxes = vec![text("h1", rect(10.0, 10.0, 100.0, 30.0))];
    let report = run(&snapshot(200.0, 150.0, Some(&canvas), boxes));
    assert_eq!(findings(&report, "visual/blank-viewport").len(), 1);
}

#[test]
fn blank_viewport_spares_a_sparse_but_painted_page() {
    let mut canvas = Canvas::new(200, 150, WHITE);
    canvas.fill(12, 14, 60, 6, BLACK); // eine Überschrift, < 2 % der Fläche
    let boxes = vec![text("h1", rect(10.0, 10.0, 100.0, 30.0))];
    let report = run(&snapshot(200.0, 150.0, Some(&canvas), boxes));
    assert!(findings(&report, "visual/blank-viewport").is_empty());
    assert!(rule_run(&report, "visual/blank-viewport").did_run());
}

#[test]
fn blank_viewport_spares_a_normal_page() {
    let mut canvas = Canvas::new(200, 150, WHITE);
    canvas.fill(0, 0, 200, 30, [20, 60, 120, 255]); // Kopf
    canvas.fill(20, 50, 160, 60, [230, 230, 240, 255]); // Karte
    canvas.fill(0, 130, 200, 20, [40, 40, 40, 255]); // Fuß
    let report = run(&snapshot(200.0, 150.0, Some(&canvas), Vec::new()));
    assert!(findings(&report, "visual/blank-viewport").is_empty());
}

// --- broken-image-box ------------------------------------------------------

#[test]
fn broken_image_box_flags_a_flat_image_and_spares_a_real_one() {
    let mut canvas = Canvas::new(300, 200, WHITE);
    canvas.fill(10, 10, 100, 80, [238, 238, 238, 255]); // leerer Platzhalter
    for y in 100..190 {
        for x in 10..110 {
            // Verlauf statt Fläche
            canvas.set(x, y, [(x * 2) as u8, (y * 2) as u8, 128, 255]);
        }
    }
    let boxes = vec![
        VisualBox::new("hero-broken", rect(10.0, 10.0, 100.0, 80.0)).image(),
        VisualBox::new("hero-ok", rect(10.0, 100.0, 100.0, 90.0)).image(),
        VisualBox::new("icon", rect(200.0, 10.0, 16.0, 16.0)).image(), // zu klein
    ];
    let report = run(&snapshot(300.0, 200.0, Some(&canvas), boxes));
    let f = findings(&report, "visual/broken-image-box");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].location.node.as_deref(), Some("hero-broken"));
    assert_eq!(f[0].outcome, Outcome::Review);
    assert_eq!(evidence(f[0], "color"), "#eeeeee");
}

#[test]
fn broken_image_box_maps_css_to_device_pixels() {
    // dpr 2: Bild bei CSS (10,10,40,40) → Geräte (20,20,80,80); dort ist es grau.
    let mut canvas = Canvas::new(200, 200, WHITE);
    canvas.fill(20, 20, 80, 80, [200, 200, 200, 255]);
    let mut s = snapshot(
        100.0,
        100.0,
        Some(&canvas),
        vec![VisualBox::new("img", rect(10.0, 10.0, 40.0, 40.0)).image()],
    );
    s.device_pixel_ratio = 2.0;
    assert_eq!(findings(&run(&s), "visual/broken-image-box").len(), 1);
    // Mit falsch angenommenem dpr 1 läge die Box auf (10..50) — dort ist es nicht einfarbig.
    s.device_pixel_ratio = 1.0;
    assert!(findings(&run(&s), "visual/broken-image-box").is_empty());
}

#[test]
fn broken_image_rule_is_not_applicable_without_images() {
    let canvas = Canvas::new(50, 50, WHITE);
    let report = run(&snapshot(
        50.0,
        50.0,
        Some(&canvas),
        vec![text("t", rect(0.0, 0.0, 5.0, 5.0))],
    ));
    assert_eq!(
        rule_run(&report, "visual/broken-image-box").not_run,
        Some(NotRun::NotApplicable)
    );
}

// --- NotRun ----------------------------------------------------------------

const PIXEL_RULES: [&str; 2] = ["visual/blank-viewport", "visual/broken-image-box"];
const GEOMETRY_RULES: [&str; 4] = [
    "visual/text-overlap",
    "visual/viewport-overflow",
    "visual/container-clipped",
    "visual/fixed-obscures-content",
];

#[test]
fn no_screenshot_means_pixel_rules_are_not_run_not_passed() {
    let boxes = vec![text("a", rect(0.0, 0.0, 10.0, 10.0))];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    for id in PIXEL_RULES {
        let r = rule_run(&report, id);
        assert_eq!(r.not_run, Some(NotRun::CapabilityMissing), "{id}");
        assert!(
            r.reason
                .as_deref()
                .is_some_and(|s| s.contains("screenshot"))
        );
    }
    for id in GEOMETRY_RULES {
        assert!(
            rule_run(&report, id).not_run != Some(NotRun::CapabilityMissing),
            "{id}"
        );
    }
    assert_eq!(
        report.summary.rules_not_run,
        report.rule_runs.iter().filter(|r| !r.did_run()).count()
    );
}

#[test]
fn no_boxes_means_geometry_rules_are_not_run() {
    let canvas = Canvas::new(50, 50, WHITE);
    let report = run(&snapshot(50.0, 50.0, Some(&canvas), Vec::new()));
    for id in GEOMETRY_RULES.iter().chain(&["visual/broken-image-box"]) {
        let r = rule_run(&report, id);
        assert_eq!(r.not_run, Some(NotRun::CapabilityMissing), "{id}");
        assert!(r.reason.as_deref().is_some_and(|s| s.contains("boxes")));
    }
    // blank-viewport braucht nur den Screenshot und läuft.
    assert!(rule_run(&report, "visual/blank-viewport").did_run());
}

#[test]
fn an_empty_snapshot_reports_everything_as_not_run() {
    let report = run(&snapshot(320.0, 600.0, None, Vec::new()));
    assert!(report.findings.is_empty());
    assert_eq!(report.rule_runs.len(), 6);
    assert!(
        report
            .rule_runs
            .iter()
            .all(|r| r.not_run == Some(NotRun::CapabilityMissing))
    );
    assert_eq!(report.summary.rules_not_run, 6);
}

#[test]
fn unusable_inputs_are_errored_not_silently_passed() {
    let canvas = Canvas::new(50, 50, WHITE);
    let boxes = vec![text("a", rect(0.0, 0.0, 10.0, 10.0))];

    let mut s = snapshot(50.0, 50.0, Some(&canvas), boxes.clone());
    s.device_pixel_ratio = 0.0;
    let report = run(&s);
    for id in PIXEL_RULES {
        assert_eq!(rule_run(&report, id).not_run, Some(NotRun::Errored), "{id}");
    }

    // Hand gebaute Ansicht mit zu kurzem Puffer: kein Panic, sondern Errored.
    let short = vec![0u8; 10];
    let s = VisualSnapshot {
        viewport: rect(0.0, 0.0, 50.0, 50.0),
        device_pixel_ratio: 1.0,
        screenshot: Some(pixel_diff::RgbaView {
            width: 50,
            height: 50,
            data: &short,
        }),
        boxes,
    };
    let report = run(&s);
    for id in PIXEL_RULES {
        assert_eq!(rule_run(&report, id).not_run, Some(NotRun::Errored), "{id}");
    }

    let s = snapshot(0.0, 0.0, None, vec![text("a", rect(0.0, 0.0, 10.0, 10.0))]);
    assert_eq!(
        rule_run(&run(&s), "visual/viewport-overflow").not_run,
        Some(NotRun::Errored)
    );
}

#[test]
fn viewport_origin_shifts_box_coordinates_into_the_screenshot() {
    // Ausschnitt ab y = 1000; das Bild zeigt die Box bei (0,0).
    let mut canvas = Canvas::new(100, 100, WHITE);
    canvas.fill(0, 0, 50, 50, [200, 200, 200, 255]);
    let mut s = snapshot(
        100.0,
        100.0,
        Some(&canvas),
        vec![VisualBox::new("img", rect(0.0, 1000.0, 50.0, 50.0)).image()],
    );
    s.viewport.y = 1000.0;
    assert_eq!(findings(&run(&s), "visual/broken-image-box").len(), 1);
}

/// Der Text passt in die innere Kachel, die Kachel selbst wird vom äußeren
/// Container abgeschnitten: maßgeblich sind alle beschneidenden Vorfahren.
#[test]
fn container_clipped_checks_every_clipping_ancestor() {
    let boxes = vec![
        VisualBox::new("outer", rect(8.0, 100.0, 200.0, 40.0)).clipping(),
        VisualBox::new("inner", rect(8.0, 100.0, 200.0, 80.0))
            .with_parent("outer")
            .clipping(),
        text("t", rect(8.0, 120.0, 150.0, 40.0)).with_parent("inner"),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/container-clipped");
    assert_eq!(f.len(), 1);
    assert_eq!(evidence(f[0], "container"), "outer");
}

#[test]
fn viewport_overflow_reports_a_nested_overflow_once() {
    let boxes = vec![
        VisualBox::new("wide", rect(0.0, 0.0, 600.0, 100.0)),
        VisualBox::new("fits", rect(0.0, 0.0, 300.0, 100.0)).with_parent("wide"),
        VisualBox::new("leaf", rect(0.0, 0.0, 500.0, 20.0)).with_parent("fits"),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/viewport-overflow");
    assert_eq!(f.len(), 1);
    assert_eq!(evidence(f[0], "node"), "wide");
}

#[test]
fn viewport_overflow_inside_two_dimensional_content_is_review() {
    let mut table = VisualBox::new("table", rect(0.0, 0.0, 320.0, 100.0));
    table.two_dimensional = true;
    let boxes = vec![
        table,
        VisualBox::new("cell", rect(0.0, 0.0, 500.0, 20.0)).with_parent("table"),
    ];
    let report = run(&snapshot(320.0, 600.0, None, boxes));
    let f = findings(&report, "visual/viewport-overflow");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].outcome, Outcome::Review);
}
