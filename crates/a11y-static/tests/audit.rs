use a11y_report::{InputKind, Outcome, Report};
use a11y_static::{Environment, Page, Sheet, StylesheetRef, audit};

const PAGE: &str = include_str!("page.html");

fn failed(r: &Report, id: &str) -> bool {
    r.findings
        .iter()
        .any(|f| f.rule_id == id && f.outcome == Outcome::Fail)
}

fn doc(head: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>t</title>{head}</head><body>{body}</body></html>"
    )
}

const LOW: &str = "<p>We answer within two days.</p>";

fn sheet(source: &str, css: &str) -> Sheet {
    Sheet::new(source, css)
}

#[test]
fn example_page_matches_cli_readme() {
    let r = audit(PAGE, &[], Environment::default());
    for id in [
        "images/alt-missing",
        "links/name-missing",
        "contrast/text-insufficient",
    ] {
        assert!(failed(&r, id), "{id} missing");
    }
    assert!(r.summary.fail >= 5);
    assert!(r.inputs.is_empty());
}

#[test]
fn low_contrast_from_inline_style() {
    let html = doc("<style>body{background:#fff;color:#999}</style>", LOW);
    assert!(failed(
        &audit(&html, &[], Environment::default()),
        "contrast/text-insufficient"
    ));
    let ok = doc("<style>body{background:#fff;color:#000}</style>", LOW);
    assert!(!failed(
        &audit(&ok, &[], Environment::default()),
        "contrast/text-insufficient"
    ));
}

fn contrast(r: &Report, outcome: Outcome) -> bool {
    r.findings
        .iter()
        .any(|f| f.rule_id.starts_with("contrast/") && f.outcome == outcome)
}

#[test]
fn missing_link_sheet_makes_contrast_untested() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let r = audit(&html, &[], Environment::default());
    let note = r
        .inputs
        .iter()
        .find(|n| n.kind == InputKind::StylesheetUnavailable)
        .expect("note");
    assert_eq!(note.subject.as_deref(), Some("a.css"));
    assert!(!contrast(&r, Outcome::Fail));
    assert!(!contrast(&r, Outcome::Pass));
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule_id == "contrast/text-undetermined" && f.outcome == Outcome::Untested),
        "{:?}",
        r.findings
    );
}

#[test]
fn complete_styles_still_decide_contrast() {
    let html = doc("<style>body{background:#fff;color:#000}</style>", LOW);
    let r = audit(&html, &[], Environment::default());
    assert!(!contrast(&r, Outcome::Untested));
}

#[test]
fn supplied_link_sheet_applies() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let s = sheet("a.css", "body{background:#fff;color:#999}");
    let r = audit(&html, &[s], Environment::default());
    assert!(r.inputs.is_empty());
    assert!(failed(&r, "contrast/text-insufficient"));
}

#[test]
fn alternate_disabled_and_print_do_not_apply() {
    let low = "background:#fff;color:#999";
    for head in [
        format!("<link rel=\"alternate stylesheet\" href=a.css><style>p{{{low}}}</style>"),
        format!("<link rel=stylesheet href=a.css disabled><style>p{{{low}}}</style>"),
    ] {
        // the link is not even a reference
        let page = Page::parse(&doc(&head, LOW));
        assert_eq!(page.stylesheet_refs().len(), 1);
    }
    let alt = doc("<link rel=\"alternate stylesheet\" href=a.css>", LOW);
    let r = audit(
        &alt,
        &[sheet("a.css", "p{background:#fff;color:#999}")],
        Environment::default(),
    );
    assert!(r.inputs.is_empty());
    assert!(!failed(&r, "contrast/text-insufficient"));

    let dis = doc("<link rel=stylesheet href=a.css disabled>", LOW);
    let r = audit(
        &dis,
        &[sheet("a.css", "p{background:#fff;color:#999}")],
        Environment::default(),
    );
    assert!(!failed(&r, "contrast/text-insufficient"));

    let print = doc(
        "<style media=print>body{background:#fff;color:#999}</style>",
        LOW,
    );
    assert!(!failed(
        &audit(&print, &[], Environment::default()),
        "contrast/text-insufficient"
    ));
    let print_link = doc("<link rel=stylesheet href=a.css media=print>", LOW);
    let r = audit(
        &print_link,
        &[sheet("a.css", "body{background:#fff;color:#999}")],
        Environment::default(),
    );
    assert!(!failed(&r, "contrast/text-insufficient"));
    let screen = doc(
        "<style media=screen>body{background:#fff;color:#999}</style>",
        LOW,
    );
    assert!(failed(
        &audit(&screen, &[], Environment::default()),
        "contrast/text-insufficient"
    ));
}

#[test]
fn import_is_noted() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let s = sheet("a.css", "@import url(b.css); p{color:#999}");
    let r = audit(&html, &[s], Environment::default());
    assert!(
        r.inputs
            .iter()
            .any(|n| n.kind == InputKind::StylesheetUnresolved),
        "{:?}",
        r.inputs
    );
}

#[test]
fn hidden_attribute_and_aria_hidden_are_not_audited() {
    let html = doc(
        "",
        "<img src=a.png hidden><div aria-hidden=true><img src=b.png></div>",
    );
    assert!(!failed(
        &audit(&html, &[], Environment::default()),
        "images/alt-missing"
    ));
}

#[test]
fn refs_in_document_order() {
    let html = doc(
        "<link rel=stylesheet href=a.css media=\"screen\"><style>p{}</style>\
         <link rel=\"preload stylesheet\" href=b.css><link rel=stylesheet href=\"\">\
         <link rel=icon href=i.png><style media=\" print \">q{}</style>",
        "",
    );
    assert_eq!(
        Page::parse(&html).stylesheet_refs(),
        vec![
            StylesheetRef::Link {
                href: "a.css".into(),
                media: Some("screen".into())
            },
            StylesheetRef::Inline {
                css: "p{}".into(),
                media: None
            },
            StylesheetRef::Link {
                href: "b.css".into(),
                media: None
            },
            StylesheetRef::Inline {
                css: "q{}".into(),
                media: Some("print".into())
            },
        ]
    );
}

fn untested_with(r: &Report, kind: InputKind, detail: &str) {
    let note = r.inputs.iter().find(|n| n.kind == kind).expect("note");
    assert_eq!(note.detail.as_deref(), Some(detail), "{:?}", r.inputs);
    assert!(!contrast(r, Outcome::Fail) && !contrast(r, Outcome::Pass));
    assert!(contrast(r, Outcome::Untested), "{:?}", r.findings);
}

#[test]
fn failure_reason_reaches_the_note() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let r = audit(
        &html,
        &[Sheet::failed("a.css", "HTTP 404")],
        Environment::default(),
    );
    let note = &r.inputs[0];
    assert_eq!(note.subject.as_deref(), Some("a.css"));
    untested_with(&r, InputKind::StylesheetUnavailable, "HTTP 404");
}

#[test]
fn failed_sheet_text_is_not_used() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let mut s = Sheet::failed("a.css", "too large");
    s.css = "body{background:#fff;color:#000}".into();
    let r = audit(&html, &[s], Environment::default());
    untested_with(&r, InputKind::StylesheetUnavailable, "too large");
}

#[test]
fn imported_sheet_clears_the_note() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let a = Sheet::new("a.css", "@import url(b.css); p{color:#999}")
        .with_imports(vec![Sheet::new("b.css", "p{background:#fff}")]);
    let r = audit(&html, &[a], Environment::default());
    assert!(r.inputs.is_empty(), "{:?}", r.inputs);
    assert!(failed(&r, "contrast/text-insufficient"));
}

#[test]
fn nested_and_quoted_imports_resolve() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let b = Sheet::new("b.css", "@import 'c.css'; p{color:#999}")
        .with_imports(vec![Sheet::new("c.css", "p{background:#fff}")]);
    let a = Sheet::new("a.css", "@import \"b.css\" screen;").with_imports(vec![b]);
    let r = audit(&html, &[a], Environment::default());
    assert!(r.inputs.is_empty(), "{:?}", r.inputs);
    assert!(failed(&r, "contrast/text-insufficient"));
}

#[test]
fn import_in_inline_style_uses_top_level_sheets() {
    let html = doc("<style>@import url(b.css); p{color:#999}</style>", LOW);
    let r = audit(
        &html,
        &[sheet("b.css", "p{background:#fff}")],
        Environment::default(),
    );
    assert!(r.inputs.is_empty(), "{:?}", r.inputs);
    assert!(failed(&r, "contrast/text-insufficient"));
}

#[test]
fn failed_import_keeps_reason_and_untested() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let a = Sheet::new("a.css", "@import url(b.css); p{color:#999}")
        .with_imports(vec![Sheet::failed("b.css", "HTTP 500")]);
    let r = audit(&html, &[a], Environment::default());
    untested_with(&r, InputKind::StylesheetUnresolved, "HTTP 500");
}

#[test]
fn import_cycle_stays_unresolved() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let a = Sheet::new("a.css", "@import url(b.css);").with_imports(vec![
        Sheet::new("b.css", "@import url(b.css);")
            .with_imports(vec![Sheet::new("b.css", "p{background:#fff}")]),
    ]);
    let r = audit(&html, &[a], Environment::default());
    assert!(
        r.inputs
            .iter()
            .any(|n| n.kind == InputKind::StylesheetUnresolved),
        "{:?}",
        r.inputs
    );
    assert!(!contrast(&r, Outcome::Pass) && !contrast(&r, Outcome::Fail));
}

// CSS Cascade 5 §6.4.1: the rules of `@import … layer(x)` sit in layer x, which
// loses to every unlayered rule (§6.4.2).
#[test]
fn layered_import_is_applied_in_its_layer() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let imported = || vec![Sheet::new("b.css", "body p{color:#999}")];
    for import in [
        "@import url(b.css) layer(x);",
        "@import url(b.css) layer;",
        "@import url(b.css) layer(x) supports(display: grid) screen;",
    ] {
        let a = Sheet::new("a.css", format!("{import} p{{color:#000;background:#fff}}"))
            .with_imports(imported());
        let r = audit(&html, &[a], Environment::default());
        assert!(r.inputs.is_empty(), "{import}: {:?}", r.inputs);
        assert!(
            !contrast(&r, Outcome::Fail) && !contrast(&r, Outcome::Untested),
            "{import}: {:?}",
            r.findings
        );
    }
    // Control: without a layer the imported rule applies.
    let a = Sheet::new("a.css", "@import url(b.css); p{background:#fff}")
        .with_imports(vec![Sheet::new("b.css", "body p{color:#999}")]);
    let r = audit(&html, &[a], Environment::default());
    assert!(failed(&r, "contrast/text-insufficient"));
}

#[test]
fn unsupplied_layered_import_stays_unresolved() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let a = Sheet::new(
        "a.css",
        "@import url(b.css) layer(x); p{background:#fff;color:#000}",
    );
    let r = audit(&html, &[a], Environment::default());
    let note = r
        .inputs
        .iter()
        .find(|n| n.kind == InputKind::StylesheetUnresolved)
        .expect("note");
    assert_eq!(note.subject.as_deref(), Some("url(b.css) layer(x)"));
    assert!(!contrast(&r, Outcome::Pass) && !contrast(&r, Outcome::Fail));
}

#[test]
fn import_with_unmet_condition_does_not_apply() {
    // Media Queries 4 / Conditional 3 §7.1: a failing condition drops the sheet.
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    for import in [
        "@import url(b.css) print;",
        "@import url(b.css) supports(not (display: grid));",
    ] {
        let a = Sheet::new("a.css", format!("{import} p{{color:#000;background:#fff}}"))
            .with_imports(vec![Sheet::new("b.css", "body p{color:#999}")]);
        let r = audit(&html, &[a], Environment::default());
        assert!(r.inputs.is_empty(), "{import}: {:?}", r.inputs);
        assert!(
            !contrast(&r, Outcome::Fail) && !contrast(&r, Outcome::Untested),
            "{import}: {:?}",
            r.findings
        );
    }
}

#[test]
fn links_with_same_href_match_by_media() {
    let html = doc(
        "<link rel=stylesheet href=a.css media=screen><link rel=stylesheet href=a.css media=print>",
        LOW,
    );
    let screen = Sheet::new("a.css", "p{background:#fff;color:#999}").with_media("Screen ");
    let print = Sheet::new("a.css", "p{background:#fff;color:#000}").with_media("print");
    let r = audit(&html, &[screen.clone(), print], Environment::default());
    assert!(r.inputs.is_empty(), "{:?}", r.inputs);
    assert!(failed(&r, "contrast/text-insufficient"));

    // only the screen sheet supplied: the print link is unavailable
    let r = audit(&html, &[screen], Environment::default());
    assert_eq!(r.inputs.len(), 1, "{:?}", r.inputs);
    assert_eq!(r.inputs[0].subject.as_deref(), Some("a.css"));
    assert!(!contrast(&r, Outcome::Fail) && !contrast(&r, Outcome::Pass));
}

#[test]
fn exact_media_wins_over_wildcard_sheet() {
    let html = doc("<link rel=stylesheet href=a.css media=screen>", LOW);
    let any = sheet("a.css", "p{background:#fff;color:#000}");
    let exact = Sheet::new("a.css", "p{background:#fff;color:#999}").with_media("screen");
    let r = audit(&html, &[any, exact], Environment::default());
    assert!(failed(&r, "contrast/text-insufficient"));
}

#[test]
fn sheet_with_other_media_does_not_answer_the_link() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let s = Sheet::new("a.css", "p{background:#fff;color:#000}").with_media("print");
    let r = audit(&html, &[s], Environment::default());
    assert_eq!(r.inputs[0].kind, InputKind::StylesheetUnavailable);
}

#[test]
fn empty_href_is_noted() {
    for link in [
        "<link rel=stylesheet href=\"\">",
        "<link rel=stylesheet href=\"  \">",
        "<link rel=stylesheet>",
    ] {
        let r = audit(&doc(link, LOW), &[], Environment::default());
        assert_eq!(r.inputs.len(), 1, "{link}");
        assert_eq!(r.inputs[0].subject, None);
        untested_with(
            &r,
            InputKind::StylesheetUnavailable,
            "<link rel=stylesheet> has an empty or missing href",
        );
    }
    // still not listed for fetching
    let page = Page::parse(&doc("<link rel=stylesheet href=\"\">", ""));
    assert!(page.stylesheet_refs().is_empty());
}

const FONT_IMPORT: &str = "@import url(https://fonts.example/css?family=X);";

#[test]
fn inert_import_keeps_contrast_decided() {
    let html = doc(
        &format!("<style>{FONT_IMPORT} p{{color:#999;background:#fff}}</style>"),
        LOW,
    );
    // Unanswered: the host cannot know what the import sets.
    let r = audit(&html, &[], Environment::default());
    assert!(
        r.inputs
            .iter()
            .any(|i| i.kind == InputKind::StylesheetUnresolved)
    );
    assert!(!failed(&r, "contrast/text-insufficient"));
    // Declared by the host as without effect on styles.
    let sheets = [Sheet::inert("https://fonts.example/css?family=X")];
    let r = audit(&html, &sheets, Environment::default());
    assert!(r.inputs.is_empty(), "{:?}", r.inputs);
    assert!(failed(&r, "contrast/text-insufficient"));
}

#[test]
fn inert_import_inside_a_linked_sheet() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let a = Sheet::new(
        "a.css",
        format!("{FONT_IMPORT} p{{color:#999;background:#fff}}"),
    )
    .with_imports(vec![Sheet::inert("https://fonts.example/css?family=X")]);
    let r = audit(&html, &[a], Environment::default());
    assert!(r.inputs.is_empty(), "{:?}", r.inputs);
    assert!(failed(&r, "contrast/text-insufficient"));
}

fn reviewed(r: &Report, id: &str) -> bool {
    r.findings
        .iter()
        .any(|f| f.rule_id == id && f.outcome == Outcome::Review)
}

fn untested(r: &Report, id: &str) -> bool {
    r.rule_runs
        .iter()
        .any(|run| run.rule_id == id && run.not_run.is_some())
}

/// casoon/barrierlab#359: the duration comes from the cascade, duration times
/// iteration count, the delay not counted; shorter lists repeat as in CSS.
#[test]
fn long_animation_from_the_cascade() {
    let count = |css: &str, extra: &str| {
        let r = audit(
            &doc(
                &format!("<style>p{{{css}}}@keyframes pulse{{to{{opacity:.6}}}}</style>"),
                &format!("<p>Notice</p>{extra}"),
            ),
            &[],
            Environment::default(),
        );
        assert!(!untested(&r, "motion/long-animation"), "{css}");
        r.findings
            .iter()
            .filter(|f| f.rule_id == "motion/long-animation" && f.outcome == Outcome::Review)
            .count()
    };
    assert_eq!(count("animation:pulse 2s ease-in-out 30", ""), 1);
    assert_eq!(count("animation:pulse 6000ms", ""), 1);
    assert_eq!(count("animation:pulse 4s", ""), 0);
    assert_eq!(count("animation:pulse 5s", ""), 0);
    assert_eq!(count("animation:pulse 4s 10s", ""), 0);
    assert_eq!(count("animation:pulse 3s 2 paused", ""), 0);
    assert_eq!(count("animation:none 60s", ""), 0);
    // Two names, one duration and count: both take 3s twice.
    assert_eq!(
        count(
            "animation-name:a,b;animation-duration:3s;animation-iteration-count:1,2",
            ""
        ),
        1
    );
    // A third duration without a name is not used.
    assert_eq!(count("animation-name:a;animation-duration:1s,60s", ""), 0);
    assert_eq!(
        count("animation:pulse 60s", "<button>Pause animation</button>"),
        0
    );
}

/// casoon/barrierlab#363: dimmed text in an `aria-hidden` slide is left to a
/// person, the same text in plain sight fails.
#[test]
fn dimmed_hidden_slide_is_not_a_failure() {
    let css = "<style>.dim{opacity:.36}</style>";
    let slide = |attr: &str| {
        audit(
            &doc(css, &format!("<div class=dim {attr}><p>Drama</p></div>")),
            &[],
            Environment::default(),
        )
    };
    let hidden = slide("aria-hidden=true");
    assert!(!failed(&hidden, "contrast/text-insufficient"));
    assert!(
        hidden
            .findings
            .iter()
            .any(|f| f.rule_id == "contrast/text-undetermined")
    );
    assert!(failed(&slide(""), "contrast/text-insufficient"));
}

const LAYOUT_RULES: [&str; 4] = [
    "motion/long-animation",
    "order/visual-mismatch",
    "keyboard/pointer-only",
    "motion/infinite-animation",
];

/// The test bench of barrierlab.eu (form and media page): reordered fields,
/// a `div` styled as a button whose handler a script attaches, a ticker that
/// never stops. The cascade alone is enough to raise all three for review.
#[test]
fn layout_from_the_cascade() {
    let css = ".row{display:flex}.order-1{order:1}.order-2{order:2}\
               .btn{cursor:pointer}\
               .ticker-run{animation:tb-ticker 16s linear infinite}\
               .fade{animation:fade 2s 4}";
    let body = "<form class=row>\
                <label class=order-2>Name <input></label>\
                <label class=order-1>Mail <input></label></form>\
                <div class=btn>Send</div>\
                <div class=ticker><p class=ticker-run>News</p></div>\
                <div><p class=fade>Sale</p></div>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    for id in LAYOUT_RULES {
        assert!(reviewed(&r, id), "{id}: {:?}", r.findings);
        assert!(!untested(&r, id), "{id}");
    }
}

#[test]
fn layout_quiet_without_the_patterns() {
    let css = ".row{display:flex;flex-flow:row wrap}\
               .ticker-run{animation:tb-ticker 16s linear infinite paused}\
               .gone{display:none;cursor:pointer}";
    let body = "<form class=row><label>Name <input></label><label>Mail <input></label></form>\
                <div class=gone>Send</div><p class=ticker-run>News</p>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    for id in LAYOUT_RULES {
        assert!(!reviewed(&r, id), "{id}: {:?}", r.findings);
        assert!(!untested(&r, id), "{id}");
    }
}

#[test]
fn flex_flow_reverse_is_reordering() {
    let css = ".row{display:flex;flex-flow:row-reverse wrap}";
    let body = "<div class=row><a href=/a>A</a><a href=/b>B</a></div>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    assert!(reviewed(&r, "order/visual-mismatch"), "{:?}", r.findings);
}

#[test]
fn layout_unmeasured_with_missing_sheets() {
    let body = "<div style=\"cursor:pointer\">Send</div>";
    let r = audit(
        &doc("<link rel=stylesheet href=a.css>", body),
        &[],
        Environment::default(),
    );
    assert!(untested(&r, "keyboard/pointer-only"), "{:?}", r.findings);
    assert!(!reviewed(&r, "keyboard/pointer-only"));
}

fn failed_at(r: &Report, id: &str) -> usize {
    r.findings
        .iter()
        .filter(|f| f.rule_id == id && f.outcome == Outcome::Fail)
        .count()
}

/// The form page of the test bench: `:focus-visible` is styled everywhere, and
/// a wrapper takes the outline away again. The sheet-wide rule stays quiet
/// because a `:focus-visible` rule exists; the per-element cascade finds it.
#[test]
fn focus_outline_removed_for_one_element_among_styled_ones() {
    let css = ":focus-visible{outline:2px solid #00f}\
               .no-focus :focus,.no-focus :focus-visible{outline:none}";
    let body = "<div class=no-focus><label>Name <input id=bad></label></div>\
                <label>Mail <input id=ok></label>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    assert_eq!(
        failed_at(&r, "focus/indicator-missing"),
        1,
        "{:?}",
        r.findings
    );
    assert!(!untested(&r, "focus/indicator-missing"));
}

#[test]
fn focus_quiet_with_the_browser_default_or_a_replacement() {
    let css = "a:focus{outline:none;box-shadow:0 0 0 3px #00f}";
    let body = "<a href=/a>A</a><button>B</button>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    assert_eq!(failed_at(&r, "focus/indicator-missing"), 0);
    assert!(!reviewed(&r, "focus/indicator-missing"), "{:?}", r.findings);
}

/// F73 / G183: a link in running text that differs by colour only. The cascade
/// gives the rule everything it needs, so the static host raises it too.
#[test]
fn link_in_running_text_by_colour_only() {
    let css = "body{color:#333;background:#fff}a{color:#1a5fb4;text-decoration:none}";
    let body = "<p>Read the <a href=/terms>terms of use</a> before you book.</p>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule_id == "color/link-indistinct" && f.outcome != Outcome::Pass),
        "{:?}",
        r.findings
    );
}

/// Images from the stylesheet: a `::before` icon on an empty link and a
/// background image on an empty block are a review; the same icon next to a
/// text, or with a text alternative in `content`, is not.
#[test]
fn css_images_are_a_review_where_the_element_has_no_name() {
    let css = ".home::before{content:url(home.svg)}\
               .hero{background-image:url('chart.png')}\
               .ok::before{content:url(ok.svg) / \"OK\"}";
    let body = "<a class=home href=/></a><div class=hero></div>\
                <a class=home href=/b>Home</a><span class=ok></span>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    let hits: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.rule_id == "images/css-image-text-alternative")
        .collect();
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert!(hits.iter().all(|f| f.outcome == Outcome::Review));
}

/// Tailwind v4 footer claim (casoon/barrierlab#302): the lower bound of the
/// `clamp()` is 1.55 × 17 px = 26.35 px at any viewport, large text, so 3:1
/// applies and #617a4a on #f5f0e7 (4.21:1) passes.
#[test]
fn clamp_lower_bound_makes_large_text() {
    let css = ":root{font-size:106.25%}\
               body{background:#f5f0e7}\
               .claim{font-size:clamp(1.55rem, 2.4vw, 2.25rem)}\
               .claim span{color:#617a4a;font-weight:600}";
    let body = "<p class=claim><span>Made by hand in the valley.</span></p>";
    let r = audit(
        &doc(&format!("<style>{css}</style>"), body),
        &[],
        Environment::default(),
    );
    assert!(
        !failed(&r, "contrast/text-insufficient"),
        "{:?}",
        r.findings
    );
    assert!(!contrast(&r, Outcome::Untested), "{:?}", r.findings);

    // Only the lower bound decides: at 1rem (17 px) the text stays normal.
    let small = css.replace("1.55rem", "1rem");
    let r = audit(
        &doc(&format!("<style>{small}</style>"), body),
        &[],
        Environment::default(),
    );
    assert!(failed(&r, "contrast/text-insufficient"), "{:?}", r.findings);
}

/// Tailwind v4 band (casoon/barrierlab#303): the dark gradient is an
/// `absolute inset-0` sibling layer, not the section's background. The
/// cascade cannot place it, so the contrast is undetermined — not a fail
/// against the page's `#fcfaf7`.
const BACKDROP_CSS: &str = ":root{--spacing:.25rem;--color-deep:#3b1d17;--color-paper:#fcfaf7}\
     body,main{background-color:var(--color-paper)}\
     .relative{position:relative}.absolute{position:absolute}\
     .inset-0{inset:calc(var(--spacing) * 0)}\
     .overflow-hidden{overflow:hidden}\
     .bg-gradient-to-br{--tw-gradient-position:to bottom right in oklab;\
       background-image:linear-gradient(var(--tw-gradient-stops))}\
     .from-deep{--tw-gradient-from:var(--color-deep);\
       --tw-gradient-stops:var(--tw-gradient-position), var(--tw-gradient-from) 0%, var(--tw-gradient-to) 100%}\
     .to-\\[\\#26120f\\]{--tw-gradient-to:#26120f}\
     .text-\\[\\#efe7df\\]{color:#efe7df}.text-\\[\\#e9a678\\]{color:#e9a678}\
     .text-\\[\\#d8c8bd\\]{color:#d8c8bd}\
     .text-xs{font-size:.75rem}.font-bold{font-weight:700}.uppercase{text-transform:uppercase}\
     .top-0{top:calc(var(--spacing) * 0)}.right-0{right:calc(var(--spacing) * 0)}\
     .size-8{width:calc(var(--spacing) * 8);height:calc(var(--spacing) * 8)}";

fn backdrop_band(layer: &str) -> Report {
    let body = format!(
        "<main><section class=\"relative overflow-hidden text-[#efe7df]\">{layer}\
         <div class=\"relative\">\
         <div class=\"text-[#e9a678] text-xs font-bold uppercase\">Vor Ort</div>\
         <dl><dd class=\"text-[#d8c8bd]\">Alle Säfte zum Werksverkaufspreis</dd></dl>\
         </div></section></main>"
    );
    audit(
        &doc(&format!("<style>{BACKDROP_CSS}</style>"), &body),
        &[],
        Environment::default(),
    )
}

#[test]
fn positioned_sibling_backdrop_makes_contrast_undetermined() {
    let r = backdrop_band(
        "<div class=\"absolute inset-0 bg-gradient-to-br from-deep to-[#26120f]\" \
         aria-hidden=\"true\"></div>",
    );
    assert!(
        !failed(&r, "contrast/text-insufficient"),
        "{:?}",
        r.findings
    );
    assert!(!contrast(&r, Outcome::Pass), "{:?}", r.findings);
    assert!(contrast(&r, Outcome::Untested), "{:?}", r.findings);
}

/// Counter-checks: without the layer, or with a positioned element that
/// does not cover the text (a corner badge), the text is measured against
/// the page background as before and fails.
#[test]
fn without_a_covering_backdrop_contrast_is_measured_as_before() {
    let r = backdrop_band("");
    assert!(failed(&r, "contrast/text-insufficient"), "{:?}", r.findings);
    assert!(!contrast(&r, Outcome::Untested), "{:?}", r.findings);

    let r = backdrop_band(
        "<div class=\"absolute top-0 right-0 size-8 bg-gradient-to-br from-deep to-[#26120f]\" \
         aria-hidden=\"true\"></div>",
    );
    assert!(failed(&r, "contrast/text-insufficient"), "{:?}", r.findings);
    assert!(!contrast(&r, Outcome::Untested), "{:?}", r.findings);

    // Covering, but without a background of its own (a stretched link).
    let r = backdrop_band("<a class=\"absolute inset-0\" href=\"/vor-ort\">Mehr</a>");
    assert!(failed(&r, "contrast/text-insufficient"), "{:?}", r.findings);
}

fn count(r: &Report, id: &str, outcome: Outcome) -> usize {
    r.findings
        .iter()
        .filter(|f| f.rule_id == id && f.outcome == outcome)
        .count()
}

/// casoon/barrierlab#342: Verlaufstext mit `background-clip: text` wird nicht
/// gegen sich selbst gemessen, sondern Stufe für Stufe gegen den Grund.
#[test]
fn gradient_text_is_measured_against_the_backdrop() {
    let page = |stops: &str| {
        doc(
            &format!(
                "<style>body{{background:#fafafa;color:#0c0d14}}\
                 .g{{color:#028baa;background:linear-gradient(45deg,{stops});\
                 -webkit-background-clip:text;background-clip:text;\
                 -webkit-text-fill-color:transparent}}h2{{font-size:48px}}</style>"
            ),
            "<main><h1>Gradient text</h1><h2>Plain <span class=\"g\">gradient text</span></h2></main>",
        )
    };
    // 9,0:1 und 4,1:1 gegen #fafafa: bestanden für großen Text.
    let r = audit(
        &page("#024e63 0%,#028baa 100%"),
        &[],
        Environment::default(),
    );
    assert_eq!(count(&r, "contrast/text-insufficient", Outcome::Fail), 0);
    assert_eq!(
        count(&r, "contrast/text-undetermined", Outcome::Untested),
        0
    );
    // Reichen die Stufen von bestanden bis durchgefallen, ist es ein Hinweis.
    let r = audit(
        &page("#024e63 0%,#d0d0d0 100%"),
        &[],
        Environment::default(),
    );
    assert_eq!(count(&r, "contrast/text-insufficient", Outcome::Fail), 0);
    assert!(contrast(&r, Outcome::Review));
    // Fällt jede Stufe durch, ist es ein Fehler: die Prüfung läuft wirklich.
    let r = audit(
        &page("#e0e0e0 0%,#d0d0d0 100%"),
        &[],
        Environment::default(),
    );
    assert_eq!(count(&r, "contrast/text-insufficient", Outcome::Fail), 1);
}

/// casoon/barrierlab#349: Zwischen zwei Stufen kann ein Verlauf dunkler sein
/// als an beiden. Schwarz auf `red` → `cyan` erreicht an den Stufen und in
/// der Mitte 5,2:1, dazwischen 4:1: ein Hinweis, kein bestandener Text.
#[test]
fn a_gradient_is_measured_at_its_darkest_point() {
    let page = |gradient: &str| {
        doc(
            &format!("<style>.g{{color:#000;background:linear-gradient({gradient})}}</style>"),
            "<main><h1>Title</h1><p class=\"g\">Text over a gradient</p></main>",
        )
    };
    let r = audit(&page("red, cyan"), &[], Environment::default());
    assert_eq!(count(&r, "contrast/text-insufficient", Outcome::Fail), 0);
    assert!(contrast(&r, Outcome::Review));
    let r = audit(&page("yellow, cyan"), &[], Environment::default());
    assert_eq!(count(&r, "contrast/text-insufficient", Outcome::Fail), 0);
    assert!(!contrast(&r, Outcome::Review));
}

/// casoon/barrierlab#348: Text in einem Nachfahren liegt auf der Füllung des
/// Vorfahren mit `background-clip: text`.
#[test]
fn text_on_an_ancestors_clipped_fill_is_measured() {
    let page = |stops: &str| {
        doc(
            &format!(
                "<style>body{{background:#fafafa}}h2{{font-size:48px;\
                 -webkit-text-fill-color:transparent;\
                 background:linear-gradient(45deg,{stops});\
                 -webkit-background-clip:text}}</style>"
            ),
            "<main><h1>t</h1><h2>Plain <em>gradient</em> text</h2></main>",
        )
    };
    let r = audit(&page("#024e63,#028baa"), &[], Environment::default());
    assert_eq!(count(&r, "contrast/text-insufficient", Outcome::Fail), 0);
    assert_eq!(
        count(&r, "contrast/text-undetermined", Outcome::Untested),
        0
    );
    let r = audit(&page("#e0e0e0,#d0d0d0"), &[], Environment::default());
    assert!(count(&r, "contrast/text-insufficient", Outcome::Fail) >= 1);
}

/// casoon/barrierlab#343: Ein unsichtbar über das Label gelegter Radiobutton
/// wird nicht als selbst gezeichnetes Bedienelement gemessen.
#[test]
fn invisible_radio_over_label_is_not_measured() {
    let html = doc(
        "<style>body{background:#fafafa;color:#0c0d14}\
         fieldset{display:inline-flex;border:1px solid #6b7280;padding:3px;margin:0}\
         label{position:relative}\
         input{appearance:none;position:absolute;inset:0;margin:0;opacity:0}\
         span{display:block;padding:.4rem .95rem}</style>",
        "<main><h1>Switch</h1><fieldset><legend>Payment</legend>\
         <label><input type=\"radio\" name=\"p\" value=\"once\" checked><span>Once</span></label>\
         <label><input type=\"radio\" name=\"p\" value=\"monthly\"><span>Monthly</span></label>\
         </fieldset></main>",
    );
    let r = audit(&html, &[], Environment::default());
    assert_eq!(count(&r, "contrast/control-insufficient", Outcome::Fail), 0);
}

const SR_ONLY: &str = ".sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;\
overflow:hidden;clip-path:inset(50%);white-space:nowrap;border-width:0}";

fn untested_contrast(css: &str, body: &str) -> bool {
    let html = doc(
        &format!("<style>body{{background:#fff;color:#000}}{css}</style>"),
        body,
    );
    contrast(
        &audit(&html, &[], Environment::default()),
        Outcome::Untested,
    )
}

#[test]
fn visually_hidden_text_is_not_contrast_tested() {
    // Text colour from an unresolvable value: undetermined when visible.
    let bad = ".x{color:color-mix(in hsl, red, blue)}";
    let body = "<p class=\"x\">Seen</p>";
    assert!(untested_contrast(bad, body));
    let hidden = "<p><span class=\"sr-only x\">Only for screen readers</span></p>";
    assert!(!untested_contrast(&format!("{SR_ONLY}{bad}"), hidden));
    // Text inside the clipped box is hidden with it.
    let nested = "<p class=\"sr-only\"><b class=\"x\">inner</b></p>";
    assert!(!untested_contrast(&format!("{SR_ONLY}{bad}"), nested));
    // Other known patterns.
    for css in [
        ".h{position:absolute;clip:rect(0 0 0 0)}",
        ".h{width:1px;height:1px;overflow:hidden}",
        ".h{clip-path:inset(100%)}",
    ] {
        let body = "<p class=\"h x\">hidden</p>";
        assert!(!untested_contrast(&format!("{css}{bad}"), body), "{css}");
    }
    // A 1 px box without overflow:hidden still shows its text.
    assert!(untested_contrast(
        &format!(".h{{width:1px;height:1px}}{bad}"),
        "<p class=\"h x\">t</p>"
    ));
}

#[test]
fn color_mix_with_calc_percentage_is_decided() {
    let css = ".l{--l:#000;--d:#fff;color:color-mix(in srgb, var(--d) calc(var(--on-dark,0) * 100%), var(--l))}";
    let body = "<p class=\"l\">Logo</p>";
    assert!(!untested_contrast(css, body));
    let html = doc(
        &format!("<style>body{{background:#fff}}{css}</style>"),
        body,
    );
    // on-dark 0 → black on white: passes. on-dark 1 → white on white: not visible.
    let r = audit(&html, &[], Environment::default());
    assert!(!failed(&r, "contrast/text-insufficient"));
    let low = css.replace("--l:#000", "--l:#bbb");
    let html = doc(
        &format!("<style>body{{background:#fff}}{low}</style>"),
        body,
    );
    assert!(failed(
        &audit(&html, &[], Environment::default()),
        "contrast/text-insufficient"
    ));
}

#[test]
fn svg_text_is_measured_by_fill_not_color() {
    // Dark ground, inherited `color` dark, but the text is painted white.
    let css = "body{background:#0b1020;color:#152019}.l{fill:#fff}";
    let page = |text: &str| {
        doc(
            &format!("<style>{css}</style>"),
            &format!("<svg viewBox=\"0 0 100 20\" role=\"img\" aria-label=\"x\">{text}</svg>"),
        )
    };
    let white = audit(
        &page("<text class=\"l\" x=\"0\" y=\"10\">Label</text>"),
        &[],
        Environment::default(),
    );
    assert!(!failed(&white, "contrast/text-insufficient"));
    // `fill: currentColor` takes `color`: dark on dark fails.
    let current = audit(
        &page("<text style=\"fill:currentColor\" x=\"0\" y=\"10\">Label</text>"),
        &[],
        Environment::default(),
    );
    assert!(failed(&current, "contrast/text-insufficient"));
    // No fill: the initial value is black.
    let black = audit(
        &page("<text x=\"0\" y=\"10\">Label</text>"),
        &[],
        Environment::default(),
    );
    assert!(failed(&black, "contrast/text-insufficient"));
}

#[test]
fn svg_text_fill_attribute_on_a_dark_panel_inside_a_white_figure() {
    // Astro/Svelte write `fill` as a presentation attribute; the dark ground
    // is a class on a wrapper between the figure and the svg.
    let css = "body{background:#fff;color:#111}figure{background:#fff}.bg-space{background-color:var(--c)}\
               .on-dark{--c:#080b12;color:#e8eefc}";
    let page = |svg: &str| {
        doc(
            &format!("<style>{css}</style>"),
            &format!(
                "<figure><div class=\"on-dark bg-space\"><svg viewBox=\"0 0 100 20\" role=\"img\" aria-label=\"x\">{svg}</svg></div></figure>"
            ),
        )
    };
    let light = audit(
        &page(
            "<g fill=\"#e8eefc\"><text x=\"0\" y=\"10\">Earth</text></g><text fill=\"#fff\" x=\"0\" y=\"10\">Mars</text>",
        ),
        &[],
        Environment::default(),
    );
    assert!(
        !contrast(&light, Outcome::Fail) && !contrast(&light, Outcome::Untested),
        "{:?}",
        light.findings
    );
    // The same text without any fill is black on the dark panel.
    let black = audit(
        &page("<text x=\"0\" y=\"10\">Earth</text>"),
        &[],
        Environment::default(),
    );
    assert!(failed(&black, "contrast/text-insufficient"));
    // A CSS `fill` beats the attribute.
    let css_wins = audit(
        &page(
            "<style>.t{fill:#000}</style><text class=\"t\" fill=\"#fff\" x=\"0\" y=\"10\">Earth</text>",
        ),
        &[],
        Environment::default(),
    );
    assert!(failed(&css_wins, "contrast/text-insufficient"));
}

#[test]
fn svg_text_after_a_filled_shape_is_untested_not_guessed() {
    // The label may sit on the bar, which the cascade cannot place: the HTML
    // ground (white) is not its background.
    let css = "body{background:#fff;color:#111}";
    let page = |svg: &str| {
        doc(
            &format!("<style>{css}</style>"),
            &format!("<svg viewBox=\"0 0 100 20\" role=\"img\" aria-label=\"x\">{svg}</svg>"),
        )
    };
    let over = audit(
        &page(
            "<rect width=\"50\" height=\"20\" fill=\"#123\"/><text fill=\"#fff\" x=\"1\" y=\"10\">Bar</text>",
        ),
        &[],
        Environment::default(),
    );
    assert!(!failed(&over, "contrast/text-insufficient"));
    assert!(contrast(&over, Outcome::Untested), "{:?}", over.findings);
    // A rect without fill, or one after the text, does not matter.
    let clear = audit(
        &page(
            "<rect width=\"50\" height=\"20\" fill=\"none\"/><text fill=\"#000\" x=\"1\" y=\"10\">Bar</text><rect width=\"5\" height=\"5\" fill=\"#123\"/>",
        ),
        &[],
        Environment::default(),
    );
    assert!(!contrast(&clear, Outcome::Untested) && !failed(&clear, "contrast/text-insufficient"));
}

#[test]
fn target_size_without_layout_did_not_run() {
    let r = audit(&doc("", "<a href=/a>A</a>"), &[], Environment::default());
    assert!(untested(&r, "targets/size"));
    assert!(untested(&r, "targets/size-enhanced"));
}

/// Ohne Stylesheets ist kein Farbpaar bestimmbar: Der Textkontrast ist nicht
/// gelaufen, die offenen Texte bleiben als Befunde stehen.
#[test]
fn text_contrast_did_not_run_without_any_colour() {
    let html = doc("<link rel=stylesheet href=a.css>", LOW);
    let r = audit(&html, &[], Environment::default());
    assert!(untested(&r, "contrast/text-insufficient"));
    assert!(untested(&r, "contrast/text-enhanced"));
    assert!(!untested(&r, "contrast/text-undetermined"));
    assert!(contrast(&r, Outcome::Untested));
}

#[test]
fn custom_control_with_missing_sheet_is_undetermined() {
    let body = "<input type=checkbox aria-label=x>";
    let head = "<style>input{appearance:none;border:1px solid #ccc}</style>\
                <link rel=stylesheet href=a.css>";
    let r = audit(&doc(head, body), &[], Environment::default());
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule_id == "contrast/control-undetermined" && f.outcome == Outcome::Untested),
        "{:?}",
        r.findings
    );
    // Ob das fehlende Blatt `appearance: none` setzt, ist offen.
    let r = audit(
        &doc("<link rel=stylesheet href=a.css>", body),
        &[],
        Environment::default(),
    );
    assert!(untested(&r, "contrast/control-insufficient"));
}

#[test]
fn focus_rules_follow_what_tab_reaches() {
    let css = "<style>:focus{outline:none}</style>";
    let disabled = doc(css, "<fieldset disabled><button>x</button></fieldset>");
    let r = audit(&disabled, &[], Environment::default());
    assert_eq!(failed_at(&r, "focus/indicator-missing"), 0);
    let editable = doc(css, "<div contenteditable>x</div>");
    let r = audit(&editable, &[], Environment::default());
    assert_eq!(failed_at(&r, "focus/indicator-missing"), 1);
}

#[test]
fn stylesheet_findings_name_sheet_line_and_column() {
    let places = |r: &Report| -> Vec<String> {
        r.findings
            .iter()
            .filter(|f| f.rule_id == "focus/outline-removed")
            .flat_map(|f| &f.evidence)
            .filter(|e| e.field.as_deref() == Some("declared_at"))
            .filter_map(|e| e.value.clone())
            .collect()
    };
    let env = Environment::default;
    let link = doc("<link rel=stylesheet href=css/a.css>", "<a href=#>x</a>");
    let linked = audit(
        &link,
        &[sheet("css/a.css", "\n a:focus { outline: none }")],
        env(),
    );
    assert_eq!(places(&linked), ["css/a.css:2:12"]);
    let imported = sheet("css/a.css", "@import url(b.css);")
        .with_imports(vec![sheet("b.css", "a:focus { outline: none }")]);
    assert_eq!(places(&audit(&link, &[imported], env())), ["b.css:1:11"]);
    let inline = doc(
        "<style>a:focus { outline: none }</style>",
        "<a href=#>x</a>",
    );
    assert_eq!(places(&audit(&inline, &[], env())), ["stylesheet 1:1:11"]);
}

/// Took minutes when every visibility check computed the whole style of every
/// ancestor.
#[test]
fn deep_nesting_is_audited_in_reasonable_time() {
    let body = format!("{}{LOW}{}", "<div>".repeat(250), "</div>".repeat(250));
    let start = std::time::Instant::now();
    audit(&doc("", &body), &[], Environment::default());
    let elapsed = start.elapsed();
    assert!(elapsed.as_secs() < 20, "{elapsed:?}");
}
