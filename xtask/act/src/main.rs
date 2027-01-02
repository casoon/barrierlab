//! Runs the W3C ACT Rules test cases through `a11y-static` and reports, per
//! ACT rule, how consistent the BarrierLab rules are with the expected results.
//!
//! ```text
//! python3 xtask/act/fetch.py target/act
//! cargo run --release --manifest-path xtask/act/Cargo.toml -- target/act
//! ```
//!
//! Writes `<cache>/earl.json` (an EARL report in the form the ACT Rules
//! Community Group takes implementation reports in) and prints a summary;
//! `--summary <file>` also writes the summary as JSON, `--markdown <file>` the
//! per-rule table for the documentation.
//!
//! With a browser as host, auditmysite renders the test cases in Chrome and
//! the runner reads its per-page reports instead of running `a11y-static`:
//!
//! ```text
//! cargo run --release --manifest-path xtask/act/Cargo.toml -- target/act \
//!   --urls target/act/urls.txt
//! auditmysite --url-file target/act/urls.txt --modules a11y -f json \
//!   --per-page-reports -o target/act/auditmysite
//! cargo run --release --manifest-path xtask/act/Cargo.toml -- target/act \
//!   --auditmysite target/act/auditmysite
//! ```
//!
//! auditmysite reports the BarrierLab rules it has adopted under the same IDs;
//! a rule it has not adopted is listed as not run, and its cases come out
//! `cantTell`. The EARL report is then `<cache>/earl-auditmysite.json`.
//!
//! The outcome of one test case for one ACT rule, from the findings of the
//! mapped BarrierLab rules (see [`MAPPING`]):
//!
//! - `failed`: a mapped rule reported `FAIL`;
//! - `cantTell`: no `FAIL`, but a mapped rule reported `REVIEW` or `UNTESTED`,
//!   or did not run (its input was missing);
//! - `passed`: all mapped rules ran and reported nothing.
//!
//! - `inapplicable`: the test case is not an HTML page (SVG, XHTML, XML) and
//!   the ACT rule applies to HTML pages only (see [`HTML_PAGE_ONLY`]). For the
//!   other rules such a file goes through `a11y-static` like an HTML page: the
//!   HTML parser puts its elements in the SVG or MathML namespace or leaves
//!   them unknown, and rules about HTML elements do not apply to them.
//!
//! An ACT rule without a mapping is `untested`. The categories per rule follow
//! `getConsistency` in `act-rules/act-tools`, the code behind the W3C ACT
//! implementation reports (`w3c/wcag-act-rules`,
//! `.github/scripts/implementation-update.mjs`). If a rule has test cases of
//! the approved rule version, only those count:
//!
//! - **consistent** (`complete` there): no passed or inapplicable example comes
//!   out `failed`, no failed example comes out `passed`, `inapplicable` or
//!   `untested`, no case is `untested`, at least one failed example comes out
//!   `failed`, and the success criteria match (below). `cantTell` on some
//!   examples is allowed;
//! - **partial**: no such false positive, and at least one failed example comes
//!   out `failed` — or some case is `cantTell` and every inapplicable example
//!   comes out `passed` or `inapplicable`;
//! - otherwise **not consistent**.
//!
//! Success criteria (`mapsAllRequirements` there): the criteria named on the
//! `failed` and `cantTell` assertions of a rule must include every WCAG
//! criterion the ACT rule lists as a requirement (not `secondary`), and name
//! none the rule does not list at all. Each assertion names, in
//! `test.isPartOf`, the criteria the BarrierLab rules themselves declare: those
//! of the findings that decided the outcome, otherwise those of the mapped
//! rules (`Meta::wcag`). Nothing is added by hand here; a mismatch shows up in
//! the summary as `wcagCorrect: false`.
//!
//! The EARL report is read the way `act-tools` reads it: assertions are
//! matched to test cases by the rule and test case ID in `subject.source`
//! (hence the W3C copy of the test cases, see `fetch.py`), the procedure name
//! is `test.title` (here the BarrierLab rule IDs), and the assertor's `name`
//! and `release.revision` give the implementation's name and version.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use a11y_report::{Outcome, Report};
use a11y_static::{Environment, Locale, Page, Sheet, StylesheetRef};
use serde_json::{Value, json};

/// The test cases as the W3C publishes them (see `fetch.py`).
const INDEX_URL: &str = "https://www.w3.org/WAI/content-assets/wcag-act-rules/testcases.json";

/// Where the browser host loads the test cases from: the W3C's own build of
/// `w3c/wcag-act-rules` on Netlify, with the same files under the same content
/// hashes (see `fetch.py`). www.w3.org answers a burst of page loads with HTTP
/// 429. The EARL report names the www.w3.org addresses.
const W3C: &str = "https://www.w3.org/WAI/";
const MIRROR: &str = "https://wai-wcag-act-rules.netlify.app/";

fn to_mirror(url: &str) -> String {
    match url.strip_prefix(W3C) {
        Some(rest) => format!("{MIRROR}{rest}"),
        None => url.to_string(),
    }
}

fn from_mirror(url: &str) -> String {
    match url.strip_prefix(MIRROR) {
        Some(rest) => format!("{W3C}{rest}"),
        None => url.to_string(),
    }
}

/// WCAG 2 success criterion → the fragment ID the W3C uses for it
/// (`WCAG2:non-text-content`, i.e. `https://www.w3.org/TR/WCAG22/#non-text-content`).
/// Taken unchanged from `src/data/sc-urls.json` of `act-rules/act-tools`
/// (commit 7d2c200), the table the W3C implementation reports resolve
/// criteria with.
const SC_IDS: &[(&str, &str)] = &[
    ("1.1.1", "non-text-content"),
    ("1.2.1", "audio-only-and-video-only-prerecorded"),
    ("1.2.2", "captions-prerecorded"),
    (
        "1.2.3",
        "audio-description-or-media-alternative-prerecorded",
    ),
    ("1.2.4", "captions-live"),
    ("1.2.5", "audio-description-prerecorded"),
    ("1.2.6", "sign-language-prerecorded"),
    ("1.2.7", "extended-audio-description-prerecorded"),
    ("1.2.8", "media-alternative-prerecorded"),
    ("1.2.9", "audio-only-live"),
    ("1.3.1", "info-and-relationships"),
    ("1.3.2", "meaningful-sequence"),
    ("1.3.3", "sensory-characteristics"),
    ("1.3.4", "orientation"),
    ("1.3.5", "identify-input-purpose"),
    ("1.3.6", "identify-purpose"),
    ("1.4.1", "use-of-color"),
    ("1.4.2", "audio-control"),
    ("1.4.3", "contrast-minimum"),
    ("1.4.4", "resize-text"),
    ("1.4.5", "images-of-text"),
    ("1.4.6", "contrast-enhanced"),
    ("1.4.7", "low-or-no-background-audio"),
    ("1.4.8", "visual-presentation"),
    ("1.4.9", "images-of-text-no-exception"),
    ("1.4.10", "reflow"),
    ("1.4.11", "non-text-contrast"),
    ("1.4.12", "text-spacing"),
    ("1.4.13", "content-on-hover-or-focus"),
    ("2.1.1", "keyboard"),
    ("2.1.2", "no-keyboard-trap"),
    ("2.1.3", "keyboard-no-exception"),
    ("2.1.4", "character-key-shortcuts"),
    ("2.2.1", "timing-adjustable"),
    ("2.2.2", "pause-stop-hide"),
    ("2.2.3", "no-timing"),
    ("2.2.4", "interruptions"),
    ("2.2.5", "re-authenticating"),
    ("2.2.6", "timeouts"),
    ("2.3.1", "three-flashes-or-below-threshold"),
    ("2.3.2", "three-flashes"),
    ("2.3.3", "animation-from-interactions"),
    ("2.4.1", "bypass-blocks"),
    ("2.4.2", "page-titled"),
    ("2.4.3", "focus-order"),
    ("2.4.4", "link-purpose-in-context"),
    ("2.4.5", "multiple-ways"),
    ("2.4.6", "headings-and-labels"),
    ("2.4.7", "focus-visible"),
    ("2.4.8", "location"),
    ("2.4.9", "link-purpose-link-only"),
    ("2.4.10", "section-headings"),
    ("2.4.11", "focus-not-obscured-minimum"),
    ("2.4.12", "focus-not-obscured-enhanced"),
    ("2.4.13", "focus-appearance"),
    ("2.5.1", "pointer-gestures"),
    ("2.5.2", "pointer-cancellation"),
    ("2.5.3", "label-in-name"),
    ("2.5.4", "motion-actuation"),
    ("2.5.5", "target-size-enhanced"),
    ("2.5.6", "concurrent-input-mechanisms"),
    ("2.5.7", "dragging-movements"),
    ("2.5.8", "target-size-minimum"),
    ("3.1.1", "language-of-page"),
    ("3.1.2", "language-of-parts"),
    ("3.1.3", "unusual-words"),
    ("3.1.4", "abbreviations"),
    ("3.1.5", "reading-level"),
    ("3.1.6", "pronunciation"),
    ("3.2.1", "on-focus"),
    ("3.2.2", "on-input"),
    ("3.2.3", "consistent-navigation"),
    ("3.2.4", "consistent-identification"),
    ("3.2.5", "change-on-request"),
    ("3.2.6", "consistent-help"),
    ("3.3.1", "error-identification"),
    ("3.3.2", "labels-or-instructions"),
    ("3.3.3", "error-suggestion"),
    ("3.3.4", "error-prevention-legal-financial-data"),
    ("3.3.5", "help"),
    ("3.3.6", "error-prevention-all"),
    ("3.3.7", "redundant-entry"),
    ("3.3.8", "accessible-authentication-minimum"),
    ("3.3.9", "accessible-authentication-enhanced"),
    ("4.1.1", "parsing"),
    ("4.1.2", "name-role-value"),
    ("4.1.3", "status-messages"),
];

/// ACT rules whose applicability is the `html` element of an HTML page (a
/// document served as `text/html`). A test case in another format has no such
/// element, so the rule is inapplicable there whatever the page contains.
const HTML_PAGE_ONLY: &[&str] = &[
    "2779a5", "5b7ae0", "b5c3f8", "bf051a", "cf77f2", "b40fd1", "e6952f",
];

/// ACT rule → the BarrierLab rule IDs that decide the same question. Only
/// rules whose check is the same as the ACT rule's are listed; an ACT rule
/// that needs judgement (descriptive names, media alternatives) or a running
/// browser that `a11y-static` does not have stays out and is `untested`.
const MAPPING: &[(&str, &[&str])] = &[
    ("5f99a7", &["aria/attribute-unknown"]),
    ("de46e4", &["language/part-invalid"]),
    ("24afc2", &["text-spacing/letter-important"]),
    ("9e45ec", &["text-spacing/word-important"]),
    ("78fd32", &["text-spacing/line-height-important"]),
    ("46ca7f", &["aria/presentation-conflict"]),
    ("307n5z", &["aria/presentational-children-focusable"]),
    ("ff89c9", &["aria/required-parent-missing"]),
    ("bc4a75", &["aria/required-children-missing"]),
    ("6a7281", &["aria/attribute-value-invalid"]),
    (
        "5c01ea",
        &["aria/attribute-not-allowed", "aria/attribute-prohibited"],
    ),
    (
        "4e8ab6",
        &[
            "aria/required-attribute-missing",
            "aria/combobox-popup-missing",
        ],
    ),
    ("674b10", &["aria/role-invalid"]),
    ("73f2c2", &["forms/autocomplete-invalid"]),
    ("97a4e1", &["buttons/name-missing"]),
    ("e086e5", &["forms/label-missing", "names/required-missing"]),
    ("m6b1q3", &["names/required-missing"]),
    ("c487ae", &["links/name-missing", "images/area-alt-missing"]),
    (
        "23a2a8",
        &["images/alt-missing", "images/role-img-name-missing"],
    ),
    ("59796f", &["images/input-alt-missing"]),
    ("8fc3b6", &["objects/alt-missing"]),
    ("7d6734", &["svg/name-missing"]),
    ("cae760", &["frames/name-missing"]),
    ("ffd0e9", &["headings/empty"]),
    ("2ee8b8", &["label-in-name/mismatch"]),
    ("6cfa84", &["keyboard/hidden-focusable"]),
    ("0ssw9k", &["keyboard/scrollable-region-not-focusable"]),
    ("cf77f2", &["headings/none"]),
    ("b5c3f8", &["document/lang-missing"]),
    ("bf051a", &["document/lang-invalid"]),
    ("5b7ae0", &["document/lang-mismatch"]),
    (
        "2779a5",
        &["document/title-missing", "document/title-empty"],
    ),
    ("3ea0c8", &["ids/duplicate"]),
    ("a25f45", &["tables/headers-attr-invalid"]),
    ("d0f69e", &["tables/header-without-data"]),
    ("bc659a", &["timing/meta-refresh"]),
    ("bisz58", &["timing/meta-refresh-enhanced"]),
    ("b4f0c3", &["zoom/viewport-locked"]),
    ("b33eff", &["orientation/locked"]),
    (
        "80f0bf",
        &["media/audio-autoplay", "media/audio-autoplay-measured"],
    ),
    (
        "afw4f7",
        &["contrast/text-insufficient", "contrast/text-undetermined"],
    ),
    (
        "09o5cg",
        // `contrast/text-enhanced` leaves out what already fails 1.4.3; below
        // 4.5:1 is below 7:1 too.
        &[
            "contrast/text-enhanced",
            "contrast/text-insufficient",
            "contrast/text-undetermined",
        ],
    ),
    (
        "oj04fd",
        &["focus/outline-removed", "focus/indicator-missing"],
    ),
    ("akn7bn", &["frames/negative-tabindex-interactive"]),
    ("e6952f", &["markup/duplicate-attribute"]),
    ("a1b64e", &["keyboard/blur-trap"]),
    ("80af7b", &["keyboard/blur-trap"]),
    ("59br37", &["text/overflow-clipped"]),
    ("b40fd1", &["landmarks/main-missing"]),
    ("2eb176", &["media/audio-transcript-missing"]),
    ("e7aa44", &["media/audio-transcript-missing"]),
    ("b20e66", &["links/ambiguous-name"]),
];

fn local(cache: &Path, url: &str) -> PathBuf {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    cache.join("files").join(rest)
}

/// Resolves `href` against `base` (both URLs of the test case site).
fn join(base: &str, href: &str) -> String {
    if href.contains("://") {
        return href.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if let Some(r) = href.strip_prefix("//") {
        return format!("{scheme}://{r}");
    }
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut segs: Vec<&str> = if href.starts_with('/') {
        Vec::new()
    } else {
        let mut s: Vec<&str> = path.split('/').collect();
        s.pop();
        s
    };
    for seg in href.trim_start_matches('/').split('/') {
        match seg {
            "." => {}
            ".." => {
                segs.pop();
            }
            s => segs.push(s),
        }
    }
    format!("{scheme}://{host}/{}", segs.join("/"))
}

fn sheets(page: &Page, cache: &Path, url: &str) -> Vec<Sheet> {
    page.stylesheet_refs()
        .into_iter()
        .filter_map(|r| match r {
            StylesheetRef::Link { href, media } => {
                let path = local(cache, &join(url, &href));
                let sheet = match fs::read_to_string(&path) {
                    Ok(css) => Sheet::new(href, css),
                    Err(_) => Sheet::failed(href, "not in the ACT cache"),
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

/// Rules that decide from a host measurement what a markup rule in the same
/// mapping otherwise leaves as a review. Without the measurement they do not
/// run, and the markup rule still covers every element, so their absence does
/// not make a case undecided.
const MEASUREMENT_SUPPLEMENTS: &[&str] = &["media/audio-autoplay-measured"];

fn must_run(id: &&&str) -> bool {
    !MEASUREMENT_SUPPLEMENTS.contains(id)
}

/// The WCAG criteria the rules `ids` declare (`Meta::wcag`), from the rule
/// registry of the `a11y-rules` this runner is built against.
fn declared_wcag(ids: &[&str]) -> Vec<String> {
    let metas = a11y_rules::structure_metas()
        .iter()
        .chain(a11y_rules::semantics_metas())
        .chain(a11y_rules::rendering_metas())
        .chain(a11y_rules::stylesheet_metas());
    let mut out = Vec::new();
    for m in metas.filter(|m| m.ids.iter().any(|id| ids.contains(id))) {
        out.extend(m.wcag.iter().map(|s| s.to_string()));
    }
    out
}

/// Sorted, without duplicates; the declared criteria when `found` is empty.
fn criteria(found: Vec<String>, ids: &[&str]) -> Vec<String> {
    let mut sc = if found.is_empty() {
        declared_wcag(ids)
    } else {
        found
    };
    sc.sort();
    sc.dedup();
    sc
}

/// The outcome of one test case and the WCAG criteria it names.
type Verdict = (&'static str, Vec<String>);

fn outcome(report: &Report, ids: &[&str]) -> Verdict {
    let mine = |id: &str| ids.contains(&id);
    let findings: Vec<_> = report
        .findings
        .iter()
        .filter(|f| mine(&f.rule_id))
        .collect();
    let wcag = |keep: &dyn Fn(&Outcome) -> bool| -> Vec<String> {
        findings
            .iter()
            .filter(|f| keep(&f.outcome))
            .flat_map(|f| f.wcag.iter().cloned())
            .collect()
    };
    if findings.iter().any(|f| f.outcome == Outcome::Fail) {
        return ("failed", criteria(wcag(&|o| *o == Outcome::Fail), ids));
    }
    if !findings.is_empty() {
        return ("cantTell", criteria(wcag(&|_| true), ids));
    }
    let runs: Vec<_> = report
        .rule_runs
        .iter()
        .filter(|r| mine(&r.rule_id))
        .collect();
    let declared = runs.iter().flat_map(|r| r.wcag.iter().cloned()).collect();
    let ran = ids
        .iter()
        .filter(must_run)
        .all(|id| runs.iter().any(|r| r.rule_id == *id && r.not_run.is_none()));
    (
        if ran { "passed" } else { "cantTell" },
        criteria(declared, ids),
    )
}

/// The WCAG criteria in `wcag` arrays of the JSON objects `items`.
fn wcag_of<'a>(items: impl Iterator<Item = &'a Value>) -> Vec<String> {
    items
        .flat_map(|v| v["wcag"].as_array().into_iter().flatten())
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}

/// The outcome of one test case from an auditmysite page report: the same
/// decision as [`outcome`], over `findings[].contract.outcome` and
/// `rule_outcomes[]` (a rule counts as run when one viewport ran it). The
/// criteria come from auditmysite's report, i.e. from the `a11y-rules` release
/// built into it.
fn outcome_auditmysite(page: &Value, ids: &[&str]) -> Verdict {
    let mine = |v: &Value| v.as_str().is_some_and(|id| ids.contains(&id));
    let findings: Vec<&Value> = page["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| mine(&f["rule_id"]))
        .collect();
    fn verdict<'a>(f: &&'a Value) -> &'a str {
        f["contract"]["outcome"].as_str().unwrap_or("")
    }
    let runs: Vec<&Value> = page["rule_outcomes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| mine(&r["rule_id"]))
        .collect();
    if findings.iter().any(|f| verdict(f) == "fail") {
        let sc = wcag_of(findings.iter().copied().filter(|f| verdict(f) == "fail"));
        return ("failed", criteria(sc, ids));
    }
    if !findings.is_empty() {
        return ("cantTell", criteria(wcag_of(findings.into_iter()), ids));
    }
    // Findings with outcome review land in `accessibility_assessments`, not in
    // `findings[]`; `rule_outcomes` still counts them. A rule that reported
    // something did not pass.
    let reporting: Vec<&Value> = runs
        .iter()
        .copied()
        .filter(|r| r["findings"].as_u64().is_some_and(|n| n > 0))
        .collect();
    if !reporting.is_empty() {
        return ("cantTell", criteria(wcag_of(reporting.into_iter()), ids));
    }
    let ran = ids.iter().filter(must_run).all(|id| {
        runs.iter()
            .any(|r| r["rule_id"] == *id && r.get("not_run").is_none())
    });
    (
        if ran { "passed" } else { "cantTell" },
        criteria(wcag_of(runs.into_iter()), ids),
    )
}

/// The `version` line of a crate manifest in this repository.
fn manifest_version(manifest: &'static str) -> &'static str {
    manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("manifest has a version")
}

/// The releases of `a11y-static` and `a11y-rules` this runner is built
/// against, from their manifests.
fn static_versions() -> (&'static str, &'static str) {
    (
        manifest_version(include_str!("../../../crates/a11y-static/Cargo.toml")),
        manifest_version(include_str!("../../../crates/a11y-rules/Cargo.toml")),
    )
}

/// `WCAG2:<id>` for a criterion number such as `1.1.1`.
fn sc_iri(num: &str) -> String {
    let id = SC_IDS
        .iter()
        .find(|(n, _)| *n == num)
        .unwrap_or_else(|| panic!("unknown WCAG criterion {num}"))
        .1;
    format!("WCAG2:{id}")
}

/// The WCAG criteria an ACT rule lists: (required, allowed), by number.
/// `secondary` criteria are allowed but not required; techniques and WAI-ARIA
/// references are not WCAG criteria (`accessibility-requirements.ts` of
/// act-tools).
fn rule_requirements(case: &Value) -> (Vec<String>, Vec<String>) {
    let (mut required, mut allowed) = (Vec::new(), Vec::new());
    for (key, req) in case["ruleAccessibilityRequirements"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let Some((prefix, num)) = key.split_once(':') else {
            continue;
        };
        let is_wcag = prefix.len() == 6
            && prefix[..5].eq_ignore_ascii_case("wcag2")
            && prefix.as_bytes()[5].is_ascii_digit();
        if !is_wcag || !SC_IDS.iter().any(|(n, _)| *n == num) {
            continue;
        }
        allowed.push(num.to_string());
        if req.get("secondary").is_none() {
            required.push(num.to_string());
        }
    }
    (required, allowed)
}

/// The page reports auditmysite wrote with `--per-page-reports`, by URL.
fn auditmysite_pages(dir: &Path) -> BTreeMap<String, Value> {
    let mut pages = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("auditmysite report directory") {
        let path = entry.expect("directory entry").path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let Ok(report) = serde_json::from_str::<Value>(&fs::read_to_string(&path).unwrap()) else {
            continue;
        };
        // `index.json` lists the same URLs without findings; only full page
        // reports carry `rule_outcomes`.
        for page in report["pages"].as_array().into_iter().flatten() {
            if let Some(url) = page["url"].as_str()
                && page.get("rule_outcomes").is_some()
            {
                pages.insert(from_mirror(url), page.clone());
            }
        }
    }
    pages
}

/// One test case: expected outcome, actual outcome, URL, approved rule
/// version, the WCAG criteria the assertion names.
type Case = (String, &'static str, String, bool, Vec<String>);

/// One ACT rule: name, (required, allowed) WCAG criteria, test cases.
type Rule = (String, (Vec<String>, Vec<String>), Vec<Case>);

fn main() {
    let mut args = std::env::args().skip(1);
    let cache = PathBuf::from(args.next().unwrap_or_else(|| "target/act".into()));
    let mut summary_out = None;
    let mut markdown_out = None;
    let mut urls_out = None;
    let mut auditmysite = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--summary" => summary_out = args.next().map(PathBuf::from),
            "--markdown" => markdown_out = args.next().map(PathBuf::from),
            "--urls" => urls_out = args.next().map(PathBuf::from),
            "--auditmysite" => auditmysite = args.next().map(PathBuf::from),
            _ => {}
        }
    }
    let browser_pages = auditmysite.as_deref().map(auditmysite_pages);
    let mut urls = Vec::new();
    let index: Value = serde_json::from_str(
        &fs::read_to_string(cache.join("testcases.json")).expect("run xtask/act/fetch.py first"),
    )
    .expect("testcases.json");
    let mapping: BTreeMap<&str, &[&str]> = MAPPING.iter().copied().collect();
    let registered = a11y_rules::structure_metas()
        .iter()
        .chain(a11y_rules::semantics_metas())
        .chain(a11y_rules::rendering_metas())
        .chain(a11y_rules::stylesheet_metas())
        .flat_map(|m| m.ids.iter().copied())
        .collect::<Vec<_>>();
    for id in MAPPING.iter().flat_map(|(_, ids)| ids.iter()) {
        assert!(registered.contains(id), "{id} is not a rule of a11y-rules");
    }

    let mut rules: BTreeMap<String, Rule> = BTreeMap::new();
    let mut earl = Vec::new();
    for case in index["testcases"].as_array().expect("testcases") {
        let rule = case["ruleId"].as_str().unwrap().to_string();
        let name = case["ruleName"].as_str().unwrap().to_string();
        let expected = case["expected"].as_str().unwrap().to_string();
        let url = case["url"].as_str().unwrap().to_string();
        let approved = case["approved"].as_bool().unwrap_or(false);
        let (actual, wcag): Verdict = match mapping.get(rule.as_str()) {
            None => ("untested", Vec::new()),
            // SVG, XHTML and XML files: not an HTML page.
            Some(ids) if !url.ends_with(".html") && HTML_PAGE_ONLY.contains(&rule.as_str()) => {
                ("inapplicable", criteria(Vec::new(), ids))
            }
            Some(ids) if browser_pages.is_some() => {
                urls.push(url.clone());
                match browser_pages.as_ref().and_then(|p| p.get(&url)) {
                    Some(page) => outcome_auditmysite(page, ids),
                    // No report: the page did not load in the browser.
                    None => ("cantTell", criteria(Vec::new(), ids)),
                }
            }
            Some(ids) => match fs::read_to_string(local(&cache, &url)) {
                Ok(html) => {
                    urls.push(url.clone());
                    let page = Page::parse(&html);
                    let report = page.audit(
                        &sheets(&page, &cache, &url),
                        Environment::default(),
                        Locale::En,
                    );
                    outcome(&report, ids)
                }
                Err(_) => ("cantTell", criteria(Vec::new(), ids)),
            },
        };
        if let Some(ids) = mapping.get(rule.as_str()) {
            // The procedure: the BarrierLab rules that decide this ACT rule.
            earl.push(json!({
                "@type": "Assertion",
                "mode": "earl:automatic",
                "test": {
                    "@type": "TestCase",
                    "title": ids.join(" + "),
                    "isPartOf": wcag.iter().map(|n| sc_iri(n)).collect::<Vec<_>>(),
                },
                "subject": { "@type": ["TestSubject", "WebPage"], "source": url },
                "result": { "@type": "TestResult", "outcome": format!("earl:{actual}") },
            }));
        }
        let requirements = rule_requirements(case);
        rules
            .entry(rule)
            .or_insert_with(|| (name, requirements, Vec::new()))
            .2
            .push((expected, actual, url, approved, wcag));
    }

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    // The W3C's split: rules with an approved version, and proposed rules.
    let mut w3c: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut per_rule = Vec::new();
    let mut tallies: BTreeMap<&str, usize> = BTreeMap::new();
    for (id, (name, (required, allowed), all_cases)) in &rules {
        let deprecated = name.starts_with("DEPRECATED");
        let approved = all_cases.iter().any(|c| c.3);
        // If the rule has test cases of its approved version, only those count.
        let cases: Vec<&Case> = all_cases.iter().filter(|c| c.3 || !approved).collect();
        // `getConsistency` of act-rules/act-tools (see the module comment).
        let false_positive = cases
            .iter()
            .any(|(e, a, ..)| e != "failed" && *a == "failed");
        let false_negative = cases.iter().any(|(e, a, ..)| {
            e == "failed" && matches!(*a, "passed" | "inapplicable" | "untested")
        });
        let true_positive = cases
            .iter()
            .any(|(e, a, ..)| e == "failed" && *a == "failed");
        let untested = cases.iter().any(|c| c.1 == "untested");
        let cant_tell = cases.iter().any(|c| c.1 == "cantTell");
        let inapplicable_right = cases
            .iter()
            .all(|(e, a, ..)| e != "inapplicable" || matches!(*a, "passed" | "inapplicable"));
        // `mapsAllRequirements`: over every assertion of the rule that is
        // `failed` or `cantTell`, approved or not.
        let mut reported: Vec<String> = all_cases
            .iter()
            .filter(|c| matches!(c.1, "failed" | "cantTell"))
            .flat_map(|c| c.4.iter().cloned())
            .collect();
        reported.sort();
        reported.dedup();
        let wcag_correct = required.iter().all(|n| reported.contains(n))
            && reported.iter().all(|n| allowed.contains(n));
        let consistency = if all_cases.iter().all(|c| c.1 == "untested") {
            "untested"
        } else if false_positive {
            "not consistent"
        } else if wcag_correct && !untested && !false_negative && true_positive {
            "consistent"
        } else if true_positive || (cant_tell && inapplicable_right) {
            "partial"
        } else {
            "not consistent"
        };
        if !deprecated {
            *counts.entry(consistency).or_default() += 1;
            let w3c_name = match consistency {
                "consistent" => "complete",
                "not consistent" => "inconsistent",
                c => c,
            };
            *w3c.entry(if approved {
                "approvedRules"
            } else {
                "proposedRules"
            })
            .or_default()
            .entry(w3c_name)
            .or_default() += 1;
            for (e, a, ..) in cases.iter().filter(|c| c.1 != "untested") {
                let verdict = match (e.as_str(), *a) {
                    (_, "cantTell") => "cantTell",
                    ("failed", "failed") => "correct",
                    ("failed", _) | (_, "failed") => "wrong",
                    _ => "correct",
                };
                *tallies.entry(verdict).or_default() += 1;
            }
        }
        let wrong: Vec<_> = cases
            .iter()
            .filter(|(e, a, ..)| {
                (e == "failed" && matches!(*a, "passed" | "inapplicable"))
                    || (e != "failed" && *a == "failed")
            })
            .map(|(e, a, u, ..)| json!({ "expected": e, "actual": a, "url": u }))
            .collect();
        let mapped = mapping.get(id.as_str());
        println!("{id} {consistency:<14} {name}");
        if mapped.is_some() && !wcag_correct {
            println!(
                "    WCAG: rule requires {required:?}, allows {allowed:?}, reported {reported:?}"
            );
        }
        for w in &wrong {
            println!("    {} → {}  {}", w["expected"], w["actual"], w["url"]);
        }
        per_rule.push(json!({
            "act": id, "name": name, "deprecated": deprecated, "approved": approved,
            "consistency": consistency, "cases": cases.len(), "wrong": wrong,
            "barrierlab": mapped.map(|ids| ids.to_vec()),
            "wcag": mapped.map(|_| json!({
                "required": required, "allowed": allowed, "reported": reported,
                "correct": wcag_correct,
            })),
        }));
    }
    let total: usize = counts.values().sum();
    println!("\n{total} ACT rules (deprecated ones not counted): {counts:?}");
    println!("as the W3C reports them: {w3c:?}");
    println!("test cases of implemented rules: {tallies:?}");

    if let Some(out) = urls_out {
        let list: Vec<String> = urls.iter().map(|u| to_mirror(u)).collect();
        fs::write(out, list.join("\n") + "\n").expect("write URL list");
    }
    let (static_version, rules_version) = static_versions();
    // What produced the results and its installable version: auditmysite's
    // own, from the index it wrote; for the static host the `a11y-static`
    // release (with the `a11y-rules` release it runs).
    let (assertor, earl_file) = match &auditmysite {
        Some(dir) => {
            let version = serde_json::from_str::<Value>(
                &fs::read_to_string(dir.join("index.json")).expect("auditmysite index.json"),
            )
            .expect("auditmysite index.json is JSON")["tool_version"]
                .as_str()
                .expect("auditmysite index.json has tool_version")
                .to_owned();
            (
                json!({
                    "@id": "https://github.com/casoon/auditmysite",
                    "@type": ["Assertor", "Project"],
                    "name": "auditmysite",
                    "shortdesc": format!(
                        "auditmysite {version}: the BarrierLab accessibility rules on the page \
                         rendered in Chrome"
                    ),
                    "homepage": "https://github.com/casoon/auditmysite",
                    "release": { "@type": "Version", "revision": version },
                }),
                "earl-auditmysite.json",
            )
        }
        None => (
            json!({
                "@id": "https://casoon.github.io/barrierlab/#a11y-static",
                "@type": ["Assertor", "Project"],
                "name": "BarrierLab (a11y-static)",
                "shortdesc": format!(
                    "a11y-static {static_version} with a11y-rules {rules_version}: the BarrierLab \
                     accessibility rules on the page source (HTML and CSS), without a browser"
                ),
                "homepage": "https://casoon.github.io/barrierlab/",
                "release": { "@type": "Version", "revision": static_version },
            }),
            "earl.json",
        ),
    };
    for a in &mut earl {
        a["assertedBy"] = assertor["@id"].clone();
    }
    let host = assertor["name"].clone();
    let mut graph = vec![assertor];
    graph.extend(earl);
    let report = json!({
        // The terms of https://www.w3.org/WAI/content-assets/wcag-act-rules/earl-context.json
        // that this report uses, inline so that reading it needs no download.
        "@context": {
            "@vocab": "http://www.w3.org/ns/earl#",
            "earl": "http://www.w3.org/ns/earl#",
            "WCAG2": "http://www.w3.org/TR/WCAG2/#",
            "dct": "http://purl.org/dc/terms/",
            "sch": "https://schema.org/",
            "doap": "http://usefulinc.com/ns/doap#",
            "WebPage": "sch:WebPage",
            "source": "dct:source",
            "title": "dct:title",
            "Project": "doap:Project",
            "Version": "doap:Version",
            "name": "doap:name",
            "shortdesc": "doap:shortdesc",
            "release": "doap:release",
            "revision": "doap:revision",
            "homepage": { "@id": "doap:homepage", "@type": "@id" },
            "assertedBy": { "@type": "@id" },
            "outcome": { "@type": "@id" },
            "mode": { "@type": "@id" },
            "isPartOf": { "@id": "dct:isPartOf", "@type": "@id" },
        },
        "@graph": graph,
    });
    fs::write(
        cache.join(earl_file),
        serde_json::to_string_pretty(&report).unwrap() + "\n",
    )
    .expect("write EARL report");
    if let Some(out) = summary_out {
        let summary = json!({
            "source": INDEX_URL,
            "host": host,
            "testcases": index["count"],
            "rules": total,
            "consistency": counts,
            "w3c": w3c,
            "cases": tallies,
            "perRule": per_rule,
        });
        fs::write(out, serde_json::to_string_pretty(&summary).unwrap() + "\n")
            .expect("write summary");
    }
    if let Some(out) = markdown_out {
        let mut md = String::from(
            "| ACT rule | Result | BarrierLab rules | WCAG named | Wrong cases |\n\
             |---|---|---|---|---|\n",
        );
        for r in per_rule
            .iter()
            .filter(|r| r["consistency"] != "untested" && r["deprecated"] == false)
        {
            let list = |v: &Value, quote: bool| -> String {
                v.as_array()
                    .into_iter()
                    .flatten()
                    .map(|v| {
                        let s = v.as_str().unwrap();
                        if quote {
                            format!("`{s}`")
                        } else {
                            s.to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let id = r["act"].as_str().unwrap();
            let approved = r["approved"] == true;
            // The W3C page of the rule version whose test cases counted.
            let page = format!(
                "https://www.w3.org/WAI/standards-guidelines/act/rules/{id}/{}",
                if approved { "" } else { "proposed/" }
            );
            let mut wcag = list(&r["wcag"]["reported"], false);
            if r["wcag"]["correct"] == false {
                let required = list(&r["wcag"]["required"], false);
                let required = if required.is_empty() {
                    "none".into()
                } else {
                    required
                };
                wcag = format!("{wcag} (rule: {required})");
            }
            md.push_str(&format!(
                "| [{}]({}){} | {} | {} | {} | {} of {} |\n",
                r["name"].as_str().unwrap(),
                page,
                if approved { "" } else { " (proposed)" },
                r["consistency"].as_str().unwrap(),
                list(&r["barrierlab"], true),
                wcag,
                r["wrong"].as_array().map_or(0, Vec::len),
                r["cases"],
            ));
        }
        fs::write(out, md).expect("write markdown");
    }
}
