//! Pages of some megabytes, shaped like the output of LaTeXML: sections full of
//! formulas in presentation and content markup, lists, tables and inline SVG.
//!
//! The vnu corpus has one small file per rule, and its MathML files contain no
//! content markup, which is how two errors in the compiled schema went unnoticed
//! (casoon/barrierlab#366). These pages use the schema the way a long paper does.

// Reads the deprecated `Finding::rule_id`, like `differential.rs`.
#![allow(deprecated)]

#[path = "common/vnu.rs"]
mod vnu;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use html_conform::check;

/// A formula as LaTeXML writes it: presentation markup, the same as content markup, and
/// the TeX source. `content` is what stands in `annotation-xml`.
fn formula(id: &str, content: &str) -> String {
    format!(
        "<math id=\"{id}\" class=\"ltx_Math\" alttext=\"x\" display=\"inline\"><semantics>\
         <mrow><mi>x</mi><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></mrow>\
         <annotation-xml encoding=\"MathML-Content\">{content}</annotation-xml>\
         <annotation encoding=\"application/x-tex\">x+y^{{2}}</annotation></semantics></math>"
    )
}

/// Content markup from both files of the MathML 3 schema: `cn`, `ci`, `apply`,
/// `csymbol` and `bind` are in the strict part, which the other one includes under
/// the MathML prefix; `list` has to be quoted there.
const CONTENT: [&str; 5] = [
    "<apply><plus/><ci>x</ci><apply><power/><ci>y</ci><cn type=\"integer\">2</cn></apply></apply>",
    "<apply><forall/><bvar><ci>x</ci></bvar><apply><in/><ci>x</ci><reals/></apply></apply>",
    "<list><cn>1</cn><cn>2</cn></list>",
    "<set><bvar><ci>x</ci></bvar><condition><apply><lt/><ci>x</ci><cn>1</cn></apply></condition><ci>x</ci></set>",
    "<apply><csymbol cd=\"arith1\">gcd</csymbol><ci>a</ci><ci>b</ci></apply>",
];

/// Section `n`, one construct per line. Every id and link is unique.
fn section(n: usize) -> String {
    let mut out = format!("<section id=\"S{n}\" class=\"ltx_section\">\n<h2>Section {n}</h2>\n");
    for (index, content) in CONTENT.iter().enumerate() {
        writeln!(
            out,
            "<p id=\"S{n}.p{index}\">See <a href=\"#S{n}.p{index}\" class=\"ltx_ref\">here</a>:&nbsp;{}.</p>",
            formula(&format!("S{n}.m{index}"), content)
        )
        .expect("writes to a string");
    }
    writeln!(
        out,
        "<ul id=\"S{n}.l\"> <li>one</li> <li>two<ol><li>nested</li></ol></li> </ul>\n\
         <dl> <dt>term</dt> <dd>meaning</dd> </dl>\n\
         <table id=\"S{n}.t\"><caption>Values</caption><thead><tr><th scope=\"col\">a</th><th scope=\"col\">b</th></tr></thead>\
         <tbody><tr><td>{n}</td><td>&nbsp;</td></tr></tbody></table>\n\
         <figure id=\"S{n}.f\"><svg width=\"10\" height=\"10\" viewBox=\"0 0 10 10\"><g><path d=\"M0 0L10 10\"/><text x=\"1\" y=\"9\">{n}</text></g></svg>\
         <figcaption>Figure {n}</figcaption></figure>\n\
         <p><time datetime=\"2026-02-28\">28 February</time></p>\n</section>"
    )
    .expect("writes to a string");
    out
}

/// In one section `from` becomes `to`; the findings are on the line of the change.
const DEFECTS: [(&str, &str, &str); 9] = [
    (
        "no-break space in a list",
        "<ul id=\"S#.l\"> <li>",
        "<ul id=\"S#.l\">&nbsp;<li>",
    ),
    ("no-break space in a dl", "<dl> <dt>", "<dl>&nbsp;<dt>"),
    ("unknown content element", "<plus/>", "<pluss/>"),
    (
        "content element with a child",
        "<power/>",
        "<power><ci>x</ci></power>",
    ),
    (
        "bound variable without a name",
        "<bvar><ci>x</ci></bvar><apply><in/>",
        "<bvar></bvar><apply><in/>",
    ),
    (
        "list item in a dl",
        "<dd>meaning</dd> </dl>",
        "<dd>meaning</dd> <li>stray</li></dl>",
    ),
    (
        "unknown attribute",
        "<td>#</td>",
        "<td colour=\"red\">#</td>",
    ),
    ("wrong SVG attribute", "<g><path d=", "<g><path href="),
    ("impossible date", "2026-02-28", "2026-02-31"),
];

/// A page of `sections` sections with `DEFECTS` spread over it, and their lines.
fn page(sections: usize, defects: &[(&str, &str, &str)]) -> (String, BTreeSet<u32>) {
    let mut html = String::from(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"><title>Paper</title></head>\n\
         <body>\n<main>\n<h1>Paper</h1>\n",
    );
    let mut lines = BTreeSet::new();
    let step = sections / (defects.len() + 1);
    assert!(step > 0, "one section per defect");
    for n in 0..sections {
        let mut text = section(n);
        if n > 0 && n % step == 0 && n / step <= defects.len() {
            let (name, from, to) = defects[n / step - 1];
            let [from, to] = [from, to].map(|part| part.replace('#', &n.to_string()));
            let at = text
                .find(&from)
                .unwrap_or_else(|| panic!("{name}: nothing to replace"));
            let before = html.matches('\n').count() + text[..at].matches('\n').count();
            lines.insert(u32::try_from(before + 1).expect("line number"));
            text.replace_range(at..at + from.len(), &to);
        }
        html.push_str(&text);
        html.push('\n');
    }
    html.push_str("</main>\n</body>\n</html>\n");
    (html, lines)
}

fn lines_with_findings(html: &str) -> BTreeSet<u32> {
    let report = check(html).expect("the page is checked");
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    report
        .findings
        .iter()
        .map(|finding| {
            finding
                .location
                .unwrap_or_else(|| panic!("no location: {finding:?}"))
                .line
        })
        .collect()
}

/// About 50,000 elements and 1 MB.
const SECTIONS: usize = 400;

#[test]
fn a_long_paper_is_clean() {
    let (html, _) = page(SECTIONS, &[]);
    assert!(html.len() > 1_000_000, "{} bytes", html.len());
    let report = check(&html).expect("the page is checked");
    assert_eq!(report.findings, []);
}

#[test]
fn defects_in_a_long_paper_are_found_on_their_lines() {
    let (html, lines) = page(SECTIONS, &DEFECTS);
    assert_eq!(lines.len(), DEFECTS.len());
    assert_eq!(lines_with_findings(&html), lines);
}

/// vnu on the same pages: nothing on the clean one, and findings on the same lines of the
/// other. Needs `xtask/.cache/vnu-26.12.22.jar` and Java, see `xtask/README.md`.
#[test]
#[ignore = "needs vnu.jar and Java; run with `cargo test --release -p html-conform --test large_documents -- --ignored`"]
fn vnu_agrees_on_the_long_papers() {
    let directory = std::env::temp_dir().join(format!("html-conform-large-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("temporary directory");
    // vnu names files by their real path (`/tmp` is a link on macOS).
    let directory = directory.canonicalize().expect("temporary directory");
    let files = ["clean.html", "defects.html"].map(|name| directory.join(name));
    let (clean, _) = page(SECTIONS, &[]);
    let (broken, lines) = page(SECTIONS, &DEFECTS);
    for (file, html) in files.iter().zip([&clean, &broken]) {
        std::fs::write(file, html).expect("page written");
    }
    let messages = vnu::messages(&vnu::CONTENT_MATHML, &files);
    std::fs::remove_dir_all(&directory).expect("own directory");
    let messages = messages.expect("vnu runs");
    assert_eq!(messages[&files[0]], Vec::<serde_json::Value>::new());
    let theirs: BTreeSet<u32> = messages[&files[1]]
        .iter()
        .map(|message| {
            let line = message["lastLine"].as_u64().expect("a line");
            u32::try_from(line).expect("line number")
        })
        .collect();
    assert_eq!(theirs, lines);
}
