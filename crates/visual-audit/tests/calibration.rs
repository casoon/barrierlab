//! Kalibrierung an echten Seiten, nicht Teil des regulären Laufs:
//!
//! ```text
//! VISUAL_CALIBRATION_DIR=/pfad/zu/captures cargo test -p visual-audit \
//!     --test calibration -- --ignored --nocapture
//! ```
//!
//! Das Verzeichnis enthält Paare `<name>.<BxH>.png` und `.boxes.json` aus
//! `xtask/collect.mjs`. Gedruckt wird je Befund eine Zeile. Die Aufnahmen
//! fremder Seiten gehören nicht ins Repository; festgehalten wird nur das
//! Urteil (`tests/corpus/observations.json`).

use std::fs;
use std::path::PathBuf;

use pixel_diff::png_codec::decode_png;
use visual_audit::{VisualCapture, run};

#[test]
#[ignore = "needs captures of real pages in VISUAL_CALIBRATION_DIR"]
fn print_findings_for_captures() {
    let dir =
        PathBuf::from(std::env::var("VISUAL_CALIBRATION_DIR").expect("VISUAL_CALIBRATION_DIR"));
    let mut stems: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let n = e.unwrap().file_name().to_string_lossy().to_string();
            n.strip_suffix(".boxes.json").map(str::to_string)
        })
        .collect();
    stems.sort();
    for stem in stems {
        let json = fs::read_to_string(dir.join(format!("{stem}.boxes.json"))).unwrap();
        let capture: VisualCapture = serde_json::from_str(&json).unwrap();
        let png = decode_png(&fs::read(dir.join(format!("{stem}.png"))).unwrap()).unwrap();
        let report = run(&capture.snapshot(Some(png.as_view())));
        for f in &report.findings {
            println!(
                "{stem}\t{}\t{:?}\t{}\t{}",
                f.rule_id,
                f.outcome,
                f.location.node.clone().unwrap_or_default(),
                f.message.replace('\n', " ")
            );
        }
    }
}
