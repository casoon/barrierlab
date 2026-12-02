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

/// `requires` names the data tier of the rule, so a host that has no
/// rendering or semantics layer skips the expectation instead of failing it.
#[test]
fn requires_names_the_tier_of_each_rule() {
    for c in cases() {
        for e in &c.expectations {
            let meta = a11y_rules::meta_for(&e.rule_id)
                .unwrap_or_else(|| panic!("{}: unknown rule {}", c.name, e.rule_id));
            let tier: Vec<&String> = e
                .requires
                .iter()
                .filter(|r| r.starts_with("tier:"))
                .collect();
            match meta.tier.as_str() {
                "structure" => assert!(tier.is_empty(), "{}: {}", c.name, e.rule_id),
                t => assert_eq!(tier, [&format!("tier:{t}")], "{}: {}", c.name, e.rule_id),
            }
        }
    }
}
