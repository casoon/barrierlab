//! Runs the UK GDS Accessibility Tool Audit test cases through `a11y-static`
//! and classifies each of the 142 barriers transparently.
//!
//! ```text
//! python3 xtask/gds/fetch.py target/gds-audit
//! cargo run --release --manifest-path xtask/gds/Cargo.toml -- target/gds-audit \
//!   --summary xtask/gds/results.json --markdown target/gds-audit/table.md
//! ```
//!
//! Each GDS test case is published in `alphagov/accessibility-tool-audit` as a
//! standalone HTML file under `tests/<slug>.html` (and, for 10 document-level
//! barriers such as missing `<title>` or invalid `lang`, as a link to a
//! dedicated full-page fixture under `example-pages/*.html`).
//!
//! To prevent findings from the shared GDS wrapper template (missing viewport,
//! landmarks, skip link) or incidental features of an example from falsely
//! crediting an unrelated barrier, each GDS test case is matched **only**
//! against the BarrierLab rule IDs in [`MAPPING`] that directly test that
//! barrier:
//!
//! - `fail`: at least one mapped rule reported `Outcome::Fail`
//! - `review`: no mapped rule reported `Outcome::Fail`, and at least one
//!   reported `Outcome::Review`
//! - `not_run`: no mapped rule reported `Fail` or `Review`, and at least one
//!   mapped rule was recorded in `report.rule_runs` with `not_run`
//!   (`NotRun::CapabilityMissing`), because static page-source analysis lacks
//!   browser layout/geometry or live focus measurements
//! - `none`: no mapped rule detected the barrier (or BarrierLab has no
//!   automated rule for that barrier — e.g. human-judgment, scripting, or
//!   obsolete-HTML-only checks)

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use a11y_report::{Outcome, Report};
use a11y_static::{Environment, Locale, Page, Sheet, StylesheetRef};
use serde_json::{Value, json};

/// Explicit, auditable mapping from `(GDS category, GDS test name)` to the
/// BarrierLab rule IDs that directly test that specific barrier.
///
/// Any test case not listed here has no direct automated rule in `a11y-static`
/// (e.g. human judgment, plain language, JavaScript interaction, or deprecated
/// HTML syntax outside WCAG) and is classified as `none`.
const MAPPING: &[((&str, &str), &[&str])] = &[
    // --- Buttons ---
    (
        ("Buttons", "Empty alt attribute on image button"),
        &["images/input-alt-missing", "buttons/name-missing"],
    ),
    (("Buttons", "Empty button"), &["buttons/name-missing"]),
    (
        ("Buttons", "Image button has no alt attribute"),
        &["images/input-alt-missing", "buttons/name-missing"],
    ),
    (
        (
            "Buttons",
            "Uninformative alt attribute value on image button",
        ),
        &["images/alt-suspicious", "buttons/generic-name"],
    ),
    // --- CSS ---
    (
        (
            "CSS",
            "Content is not readable and functional when text is increased",
        ),
        &["text-spacing/clipped", "text/overflow-clipped"],
    ),
    (
        ("CSS", "Non-decorative content inserted using CSS"),
        &["css/generated-content"],
    ),
    (
        ("CSS", "Page zoom - boxes that don't expand with the text"),
        &["text-spacing/clipped", "text/overflow-clipped"],
    ),
    // --- Colour and Contrast ---
    (
        ("Colour and Contrast", "Focus not visible"),
        &["focus/indicator-missing", "focus/outline-removed"],
    ),
    (
        (
            "Colour and Contrast",
            "Small text does not have a contrast ratio of at least 4.5:1 so does not meet AA",
        ),
        &["contrast/text-insufficient"],
    ),
    (
        (
            "Colour and Contrast",
            "Large text does not have a contrast ratio of at least 3:1 so does not meet AA",
        ),
        &["contrast/text-insufficient"],
    ),
    (
        (
            "Colour and Contrast",
            "Small text does not have a contrast ratio of at least 7:1 so does not meet AAA",
        ),
        &["contrast/text-enhanced", "contrast/text-insufficient"],
    ),
    (
        (
            "Colour and Contrast",
            "Large text does not have a contrast ratio of at least 4.5:1 so does not meet AAA",
        ),
        &["contrast/text-enhanced", "contrast/text-insufficient"],
    ),
    // --- Content ---
    (
        (
            "Content",
            "Content is not in correct reading order in source code",
        ),
        &["order/visual-mismatch"],
    ),
    (
        (
            "Content",
            "Content is not organised into well-defined groups or chunks, using headings, lists, and other visual mechanisms",
        ),
        &["headings/none"],
    ),
    (
        ("Content", "First instance of abbreviation not expanded"),
        &["language/abbreviation-unexpanded"],
    ),
    // --- Forms ---
    (
        ("Forms", "Empty label found"),
        &["names/required-missing", "forms/label-missing"],
    ),
    (("Forms", "Empty legend"), &["forms/group-name-missing"]),
    (
        (
            "Forms",
            "Error messages - no suggestion for corrections given, e.g. required format",
        ),
        &["forms/instructions-missing"],
    ),
    (
        ("Forms", "Errors are not identified"),
        &["forms/error-unidentified"],
    ),
    (
        ("Forms", "Errors identified with a poor colour contrast"),
        &["contrast/text-insufficient"],
    ),
    (
        ("Forms", "Fieldset without a legend"),
        &["forms/group-name-missing"],
    ),
    (
        ("Forms", "Form control that changes context without warning"),
        &["context/on-input", "forms/no-submit"],
    ),
    (
        ("Forms", "Form element has no label"),
        &["forms/label-missing", "names/required-missing"],
    ),
    (
        ("Forms", "Group of check boxes not enclosed in a fieldset"),
        &["forms/group-missing"],
    ),
    (
        ("Forms", "Group of radio buttons not enclosed in a fieldset"),
        &["forms/group-missing"],
    ),
    (
        (
            "Forms",
            "Label element with for= attribute but not matching id= attribute of form control",
        ),
        &["forms/label-missing", "names/required-missing"],
    ),
    (
        (
            "Forms",
            "Labels missing when they would look clumsy for some form controls",
        ),
        &["forms/label-missing", "names/required-missing"],
    ),
    (
        ("Forms", "Missing labels in checkboxes"),
        &["forms/label-missing", "names/required-missing"],
    ),
    (
        ("Forms", "Non-unique field label found"),
        &["forms/duplicate-label"],
    ),
    (
        ("Forms", "Placeholder no label"),
        &["forms/placeholder-as-label", "forms/label-missing"],
    ),
    (
        ("Forms", "Two unique labels, but identical for= attributes"),
        &["forms/label-multiple"],
    ),
    // --- Frames ---
    (
        ("Frames", "iframe is missing a title attribute"),
        &["frames/name-missing"],
    ),
    // --- HTML ---
    (("HTML", "Duplicate id"), &["ids/duplicate"]),
    (("HTML", "Invalid ARIA role names"), &["aria/role-invalid"]),
    // --- Headings ---
    (("Headings", "Empty heading"), &["headings/empty"]),
    (
        (
            "Headings",
            "Headings not structured in a hierarchical manner",
        ),
        &["headings/skip-level"],
    ),
    (("Headings", "Missing H1"), &["headings/h1-missing"]),
    (
        (
            "Headings",
            "Text formatting used instead of an actual heading",
        ),
        &["headings/visual-only"],
    ),
    // --- Images ---
    (
        (
            "Images",
            "Background image that conveys information does not have a text alternative",
        ),
        &["images/css-image-text-alternative"],
    ),
    (
        ("Images", "Image alt attribute contains image file name"),
        &["images/alt-suspicious"],
    ),
    (
        ("Images", "Image has alt and title that are different"),
        &["images/alt-title-mismatch"],
    ),
    (
        ("Images", "Image has empty alt and non-empty title"),
        &["images/alt-empty-with-title"],
    ),
    (
        ("Images", "Image with no alt attribute"),
        &["images/alt-missing"],
    ),
    (
        ("Images", "Image with presentation role has non-empty alt"),
        &["images/presentation-with-alt"],
    ),
    // --- Keyboard Access ---
    (
        ("Keyboard Access", "Accesskey attribute used"),
        &["keyboard/accesskey-used"],
    ),
    (
        (
            "Keyboard Access",
            "Concertina items don't get keyboard focus",
        ),
        &[
            "keyboard/pointer-only",
            "keyboard/click-handler-not-focusable",
        ],
    ),
    (
        ("Keyboard Access", "Fake button is not keyboard accessible"),
        &[
            "keyboard/pointer-only",
            "keyboard/click-handler-not-focusable",
        ],
    ),
    (
        ("Keyboard Access", "Focus order in wrong order"),
        &["order/visual-mismatch"],
    ),
    (
        (
            "Keyboard Access",
            "Keyboard focus assigned to a non focusable element using tabindex=0",
        ),
        &["keyboard/focusable-no-role"],
    ),
    (
        (
            "Keyboard Access",
            "Keyboard focus is not indicated visually",
        ),
        &["focus/indicator-missing", "focus/outline-removed"],
    ),
    (
        (
            "Keyboard Access",
            "Link with a role=button does not work with space bar",
        ),
        &["links/role-button"],
    ),
    (
        ("Keyboard Access", "Tabindex greater than 0"),
        &["keyboard/positive-tabindex"],
    ),
    // --- Language of content ---
    (
        (
            "Language of content",
            "Text language changed without required change in direction",
        ),
        &["language/direction-mismatch"],
    ),
    (
        (
            "Language of content",
            "Text language is in the wrong direction",
        ),
        &["language/direction-mismatch"],
    ),
    (
        (
            "Language of content",
            "html element has lang attribute set to wrong language",
        ),
        &["document/lang-content-mismatch"],
    ),
    (
        (
            "Language of content",
            "html element has an empty lang attribute",
        ),
        &["document/lang-missing", "document/lang-invalid"],
    ),
    (
        (
            "Language of content",
            "html element has an invalid value in the lang attribute",
        ),
        &["document/lang-invalid"],
    ),
    (
        (
            "Language of content",
            "html element is missing a lang attribute",
        ),
        &["document/lang-missing"],
    ),
    (
        (
            "Language of content",
            "lang attribute not used to identify change of language",
        ),
        &["language/part-unmarked"],
    ),
    (
        (
            "Language of content",
            "lang attribute used to identify change of language, but with invalid value",
        ),
        &["language/part-invalid"],
    ),
    // --- Links ---
    (
        ("Links", "Adjacent links going to the same destination"),
        &["links/adjacent-same-href"],
    ),
    (("Links", "Blank link text"), &["links/name-missing"]),
    (
        ("Links", "Identifying links by colour alone"),
        &["color/link-indistinct"],
    ),
    (
        ("Links", "Image link alt text repeats text in the link"),
        &["links/image-alt-duplicates-text"],
    ),
    (
        ("Links", "Image link with no alternative text"),
        &["links/name-missing", "images/alt-missing"],
    ),
    (
        ("Links", "Link contains only a full stop"),
        &["links/single-character-name"],
    ),
    (
        ("Links", "Link launches new window with no warning"),
        &["links/new-window-unannounced"],
    ),
    (
        (
            "Links",
            "Link not clearly identifiable and distinguishable from surrounding text",
        ),
        &["color/link-indistinct"],
    ),
    (
        ("Links", "Link text does not make sense out of context"),
        &["links/purpose-link-only", "links/generic-name"],
    ),
    (
        ("Links", "Link text with identical title"),
        &["names/description-duplicates-name"],
    ),
    (
        ("Links", "Link to #, invalid hypertext reference"),
        &["links/invalid-href"],
    ),
    (
        (
            "Links",
            "Link to PDF does not include information on file format and file size",
        ),
        &["links/file-format-unannounced"],
    ),
    (
        ("Links", "Link to a multimedia file, no transcript"),
        &["links/file-format-unannounced"],
    ),
    (
        ("Links", "Link to an image, no text alternative"),
        &["links/file-format-unannounced"],
    ),
    (
        ("Links", "Link to javascript, invalid hypertext reference"),
        &["links/invalid-href"],
    ),
    (
        ("Links", "Links to a sound file, no transcript"),
        &["links/file-format-unannounced"],
    ),
    (
        ("Links", "Links with the same text go to different pages"),
        &["links/ambiguous-name"],
    ),
    (
        ("Links", "Non-specific link text"),
        &["links/generic-name", "links/purpose-link-only"],
    ),
    (
        ("Links", "Uninformative link text"),
        &["links/generic-name", "links/purpose-link-only"],
    ),
    // --- Lists ---
    (
        (
            "Lists",
            "DT or DD elements that are not contained within a DL element",
        ),
        &["lists/invalid-structure", "lists/item-outside-list"],
    ),
    (
        ("Lists", "Improperly nested lists"),
        &["lists/invalid-structure"],
    ),
    (
        ("Lists", "LI element with no parent"),
        &["lists/item-outside-list"],
    ),
    (
        ("Lists", "List not marked up as a list"),
        &["lists/visual-only"],
    ),
    // --- Multimedia ---
    (
        (
            "Multimedia",
            "Embedded audio file is missing text alternative",
        ),
        &["media/audio-transcript-missing"],
    ),
    (
        (
            "Multimedia",
            "Embedded video file is missing text alternative",
        ),
        &["media/video-captions-missing"],
    ),
    // --- Navigation ---
    (
        ("Navigation", "Inadequately-sized clickable targets found"),
        &["targets/size", "targets/size-enhanced"],
    ),
    // --- Page Layout ---
    (
        (
            "Page Layout",
            "Wide page forces users to scroll horizontally",
        ),
        &[
            "reflow/min-width",
            "keyboard/scrollable-region-not-focusable",
        ],
    ),
    // --- Page Title ---
    (
        ("Page Title", "Empty page title"),
        &["document/title-empty"],
    ),
    (
        ("Page Title", "Missing page title"),
        &["document/title-missing"],
    ),
    // --- Tables ---
    (
        ("Tables", "Table has an empty table header"),
        &["tables/header-empty"],
    ),
    (
        ("Tables", "Table has no scope attributes"),
        &["tables/header-without-data"],
    ),
    (
        ("Tables", "Table has no table headings"),
        &["tables/header-missing"],
    ),
    (
        ("Tables", "Table is missing a caption"),
        &["tables/name-missing"],
    ),
    (("Tables", "Table nested within table"), &["tables/nested"]),
    (
        ("Tables", "Table nested within table header"),
        &["tables/nested"],
    ),
    (
        ("Tables", "Table that only has TH elements in it"),
        &["tables/header-without-data"],
    ),
    (
        ("Tables", "Table with column headers and double row headers"),
        &["tables/complex-headers-unassociated"],
    ),
    // --- Typography ---
    (("Typography", "All caps text found"), &["text/all-caps"]),
    (
        ("Typography", "Blink element found"),
        &["motion/blink-element"],
    ),
    (
        ("Typography", "Inadequate line height used"),
        &["text/line-height-tight"],
    ),
    (
        ("Typography", "Italics used on long sections of text"),
        &["text/italic-long"],
    ),
    (("Typography", "Justified text found"), &["text/justified"]),
    (
        ("Typography", "Marquee element found"),
        &["motion/infinite-animation"],
    ),
    (
        ("Typography", "Very small text found"),
        &["text/small-font"],
    ),
];

fn gds_filename(category: &str, name: &str) -> String {
    let mut s = format!("{}-{}", category.to_lowercase(), name.to_lowercase());
    // Replicates JS build/generate.js getFilename (non-global replaces first):
    if let Some(pos) = s
        .char_indices()
        .find(|&(_, c)| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == ' '))
        .map(|(i, _)| i)
    {
        let ch = s[pos..].chars().next().unwrap();
        s.replace_range(pos..pos + ch.len_utf8(), "");
    }
    if let Some(pos) = s.find('/') {
        s.replace_range(pos..pos + 1, " ");
    }
    if let Some(pos) = s.find(':') {
        s.replace_range(pos..pos + 1, "-");
    }
    let mut collapsed = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !in_ws {
                collapsed.push('-');
                in_ws = true;
            }
        } else {
            collapsed.push(c);
            in_ws = false;
        }
    }
    let mut out = String::with_capacity(collapsed.len());
    let mut prev_dash = false;
    for c in collapsed.chars() {
        if c == '-' {
            if !prev_dash {
                out.push('-');
                prev_dash = true;
            }
        } else {
            out.push(c);
            prev_dash = false;
        }
    }
    out
}

fn load_sheets(page: &Page, html_dir: &Path) -> Vec<Sheet> {
    page.stylesheet_refs()
        .into_iter()
        .filter_map(|r| match r {
            StylesheetRef::Link { href, media } => {
                let path = html_dir.join(&href);
                let sheet = match fs::read_to_string(&path) {
                    Ok(css) => Sheet::new(href, css),
                    Err(_) => Sheet::failed(href, "not in GDS cache"),
                };
                Some(match media {
                    Some(m) => sheet.with_media(m),
                    None => sheet,
                })
            }
            _ => None,
        })
        .collect()
}

fn target_file(root: &Path, cat: &str, name: &str, example: &str) -> PathBuf {
    // Document-level test cases link to a standalone example page (not an <iframe>).
    if !example.contains("<iframe")
        && let Some(start) = example.find("example-pages/")
    {
        let rest = &example[start..];
        let end = rest.find(['"', '\'', ' ', '>']).unwrap_or(rest.len());
        return root.join(&rest[..end]);
    }
    root.join("tests")
        .join(format!("{}.html", gds_filename(cat, name)))
}

fn crate_version(manifest: &str) -> &str {
    manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("manifest has a version")
}

fn classify(report: &Report, ids: &[&str]) -> (&'static str, Vec<String>, Vec<String>) {
    let mut fail_rules = Vec::new();
    let mut review_rules = Vec::new();
    for f in &report.findings {
        if !ids.contains(&f.rule_id.as_str()) {
            continue;
        }
        match f.outcome {
            Outcome::Fail if !fail_rules.contains(&f.rule_id) => {
                fail_rules.push(f.rule_id.clone());
            }
            Outcome::Review if !review_rules.contains(&f.rule_id) => {
                review_rules.push(f.rule_id.clone());
            }
            _ => {}
        }
    }
    let not_run_rules: Vec<String> = report
        .rule_runs
        .iter()
        .filter(|r| ids.contains(&r.rule_id.as_str()) && r.not_run.is_some())
        .map(|r| r.rule_id.clone())
        .collect();

    if !fail_rules.is_empty() {
        ("fail", fail_rules, not_run_rules)
    } else if !review_rules.is_empty() {
        ("review", review_rules, not_run_rules)
    } else if !not_run_rules.is_empty() {
        ("not_run", Vec::new(), not_run_rules)
    } else {
        ("none", Vec::new(), Vec::new())
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let cache = PathBuf::from(args.next().unwrap_or_else(|| "target/gds-audit".into()));
    let mut summary_out = None;
    let mut markdown_out = None;
    let mut debug_case: Option<String> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--summary" => summary_out = args.next().map(PathBuf::from),
            "--markdown" => markdown_out = args.next().map(PathBuf::from),
            "--debug" => debug_case = args.next(),
            _ => {}
        }
    }

    let tests: Value = serde_json::from_str(
        &fs::read_to_string(cache.join("tests.json")).expect("run xtask/gds/fetch.py first"),
    )
    .expect("tests.json");

    let commit_meta: Option<Value> = fs::read_to_string(cache.join("commit.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let commit_sha = commit_meta
        .as_ref()
        .and_then(|v| v["sha"].as_str())
        .map(str::to_owned);
    let commit_date = commit_meta
        .as_ref()
        .and_then(|v| v["commit"]["committer"]["date"].as_str())
        .map(str::to_owned);

    let mapping: BTreeMap<(&str, &str), &[&str]> = MAPPING.iter().copied().collect();

    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_category: BTreeMap<String, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut per_case = Vec::new();

    for (cat, cases) in tests.as_object().expect("top-level object") {
        for (name, data) in cases.as_object().expect("category object") {
            let example = data["example"].as_str().unwrap_or("");
            let path = target_file(&cache, cat, name, example);
            let rel_path = path
                .strip_prefix(&cache)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let html = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("missing {}: {e}", path.display()));
            let page = Page::parse(&html);
            let sheets = load_sheets(&page, path.parent().unwrap());
            let report = page.audit(&sheets, Environment::default(), Locale::En);

            if let Some(filter) = &debug_case
                && (name.to_lowercase().contains(&filter.to_lowercase())
                    || cat.to_lowercase().contains(&filter.to_lowercase()))
            {
                println!("=== [{cat}] {name} ({rel_path}) ===");
                for f in &report.findings {
                    println!(
                        "  FINDING {:?} {} — {} (line={:?})",
                        f.outcome,
                        f.rule_id,
                        f.message,
                        f.location.position.map(|p| p.line)
                    );
                }
                for r in report.rule_runs.iter().filter(|r| r.not_run.is_some()) {
                    println!(
                        "  NOT_RUN {} — {:?}",
                        r.rule_id,
                        r.reason.as_deref().unwrap_or("")
                    );
                }
            }

            let mapped = mapping.get(&(cat.as_str(), name.as_str())).copied();
            let (status, matched_rules, not_run_rules) = match mapped {
                Some(ids) => classify(&report, ids),
                None => ("none", Vec::new(), Vec::new()),
            };

            *totals.entry(status).or_default() += 1;
            *by_category
                .entry(cat.clone())
                .or_default()
                .entry(status)
                .or_default() += 1;

            per_case.push(json!({
                "category": cat,
                "name": name,
                "fixture": rel_path,
                "status": status,
                "mappedRules": mapped.map(|ids| ids.to_vec()),
                "matchedRules": matched_rules,
                "notRunRules": not_run_rules,
            }));
        }
    }

    let total: usize = totals.values().sum();
    let fail = totals.get("fail").copied().unwrap_or(0);
    let review = totals.get("review").copied().unwrap_or(0);
    let not_run = totals.get("not_run").copied().unwrap_or(0);
    let none = totals.get("none").copied().unwrap_or(0);

    println!(
        "UK GDS Accessibility Tool Audit ({total} barriers): fail={fail}, review={review}, flagged={}, not_run={not_run}, none={none}",
        fail + review
    );
    println!();
    println!(
        "{:<22} {:>5} {:>5} {:>6} {:>7} {:>5}",
        "Category", "Total", "Fail", "Review", "NotRun", "None"
    );
    let mut cat_summary = Vec::new();
    for (cat, counts) in &by_category {
        let ct: usize = counts.values().sum();
        let cf = counts.get("fail").copied().unwrap_or(0);
        let cr = counts.get("review").copied().unwrap_or(0);
        let cn = counts.get("not_run").copied().unwrap_or(0);
        let c0 = counts.get("none").copied().unwrap_or(0);
        println!("{cat:<22} {ct:>5} {cf:>5} {cr:>6} {cn:>7} {c0:>5}");
        cat_summary.push(json!({
            "category": cat,
            "total": ct,
            "fail": cf,
            "review": cr,
            "flagged": cf + cr,
            "not_run": cn,
            "none": c0,
        }));
    }

    let static_ver = crate_version(include_str!("../../../crates/a11y-static/Cargo.toml"));
    let rules_ver = crate_version(include_str!("../../../crates/a11y-rules/Cargo.toml"));

    if let Some(out) = summary_out {
        let summary = json!({
            "source": "https://github.com/alphagov/accessibility-tool-audit",
            "upstreamCommit": commit_sha,
            "upstreamDate": commit_date,
            "host": "BarrierLab a11y-static",
            "a11yStaticVersion": static_ver,
            "a11yRulesVersion": rules_ver,
            "total": total,
            "counts": {
                "fail": fail,
                "review": review,
                "flagged": fail + review,
                "not_run": not_run,
                "none": none,
            },
            "byCategory": cat_summary,
            "cases": per_case,
        });
        fs::write(out, serde_json::to_string_pretty(&summary).unwrap() + "\n")
            .expect("write summary");
    }

    if let Some(out) = markdown_out {
        let mut md = String::from(
            "| Category | Barriers | Fail | Review | Flagged | Not run (needs browser) | Not detected |\n|---|---:|---:|---:|---:|---:|---:|\n",
        );
        for c in &cat_summary {
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                c["category"].as_str().unwrap(),
                c["total"],
                c["fail"],
                c["review"],
                c["flagged"],
                c["not_run"],
                c["none"],
            ));
        }
        md.push_str(&format!(
            "| **Total** | **{total}** | **{fail}** | **{review}** | **{}** | **{not_run}** | **{none}** |\n",
            fail + review
        ));
        fs::write(out, md).expect("write markdown");
    }
}
