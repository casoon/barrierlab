use a11y_corpus::cases;
use std::collections::HashSet;

#[test]
fn every_case_parses_and_has_a_page() {
    let all = cases();
    assert!(all.len() > 200, "corpus looks empty: {}", all.len());
    for c in &all {
        assert!(!c.html.trim().is_empty(), "{}: empty page", c.name);
        assert!(!c.expectations.is_empty(), "{}: no expectations", c.name);
    }
}

#[test]
fn no_orphan_files() {
    // cases() panics on an .expected.json without a page; a page without
    // expectations would be silently ignored, so count both sides.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let pages: HashSet<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".html").map(str::to_owned))
        .collect();
    let named: HashSet<String> = cases().into_iter().map(|c| c.name).collect();
    assert_eq!(pages, named);
}
