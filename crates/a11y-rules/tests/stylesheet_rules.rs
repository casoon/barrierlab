//! Regeln über Stylesheets (casoon/barrierlab#21).
//!
//! Die Fälle stammen aus auditmysites Detection-Korpus
//! (`media_and_motion`, `reduced_motion_transform`,
//! `reduced_motion_override`, `text_and_layout`) und aus den Stylesheets
//! echter Seiten (Abruf 2026-10-03), nachgebaut auf die Regel, die den Fall
//! trägt; der Name jedes Tests nennt die Quelle.

use a11y_dom::{Arena, ArenaBuilder};
use a11y_report::{NotRun, Outcome, Report, Severity};
use a11y_rules::{run, run_stylesheets};
use html5_parser::NodeKind as H;

// --- Hilfen ---------------------------------------------------------------

fn page(body: &str) -> Arena {
    let doc = html5_parser::parse(&format!(
        "<!DOCTYPE html><html lang=\"en\"><head><title>T</title></head><body>{body}</body></html>"
    ))
    .document;
    let root = doc
        .children(doc.root())
        .find(|&c| matches!(doc.node(c).kind, H::Element { .. }))
        .unwrap();
    adopt(&doc, root, Arena::builder()).build()
}

fn adopt(doc: &html5_parser::Document, id: html5_parser::NodeId, b: ArenaBuilder) -> ArenaBuilder {
    match &doc.node(id).kind {
        H::Element {
            name, attributes, ..
        } => {
            let mut b = b.open(name);
            for a in attributes {
                b = b.attr(&a.name, &a.value);
            }
            for k in doc.children(id) {
                b = adopt(doc, k, b);
            }
            b.close()
        }
        H::Text { content } => b.text(content),
        _ => b,
    }
}

fn check(body: &str, css: &str) -> Report {
    let doc = page(body);
    run_stylesheets(run(&doc), &doc, &[stylesheet_parse::parse_stylesheet(css)])
}

fn verdicts(r: &Report, rule: &str) -> Vec<(Outcome, Severity)> {
    r.findings
        .iter()
        .filter(|f| f.rule_id == rule)
        .map(|f| (f.outcome, f.severity))
        .collect()
}

// --- Vermerke -------------------------------------------------------------

#[test]
fn without_stylesheets_not_run_with_stylesheets_run() {
    let doc = page("<p>Text</p>");
    let without = run(&doc);
    for id in [
        "focus/outline-removed",
        "motion/reduced-motion-ignored",
        "orientation/content-hidden",
        "text/justified",
        "text/line-height-tight",
    ] {
        let r = without.rule_runs.iter().find(|r| r.rule_id == id).unwrap();
        assert!(!r.did_run(), "{id}");
        assert_eq!(r.not_run, Some(NotRun::CapabilityMissing), "{id}");
    }
    let with = run_stylesheets(without, &doc, &[]);
    for id in ["focus/outline-removed", "text/justified"] {
        let runs: Vec<_> = with.rule_runs.iter().filter(|r| r.rule_id == id).collect();
        assert_eq!(runs.len(), 1, "{id}");
        assert!(runs[0].did_run(), "{id}");
    }
    assert!(
        with.findings
            .iter()
            .all(|f| !f.rule_id.starts_with("motion/"))
    );
}

// --- focus/outline-removed --------------------------------------------------

const MEDIA_AND_MOTION_CSS: &str = "
    @media (orientation: landscape) { .landscape-only-hide { display: none; } }
    .spinner { animation: spin 2s linear infinite; }
    @keyframes spin { to { transform: rotate(360deg); } }
    *:focus { outline: none; }
";

const MEDIA_AND_MOTION_BODY: &str = r#"<main><h1>Motion</h1>
    <div class="landscape-only-hide">Only shown in portrait orientation</div>
    <div class="spinner">Loading…</div>
    <button>Focusable button with no visible focus indicator</button></main>"#;

#[test]
fn corpus_media_and_motion() {
    let r = check(MEDIA_AND_MOTION_BODY, MEDIA_AND_MOTION_CSS);
    assert_eq!(
        verdicts(&r, "focus/outline-removed"),
        [(Outcome::Fail, Severity::High)]
    );
    assert_eq!(
        verdicts(&r, "motion/reduced-motion-ignored"),
        [(Outcome::Review, Severity::Medium)]
    );
    assert_eq!(
        verdicts(&r, "orientation/content-hidden"),
        [(Outcome::Review, Severity::Medium)]
    );
}

#[test]
fn focus_restored_for_keyboard_sueddeutsche_de() {
    let css = "[data-whatinput] *:focus{outline:none;}
               [data-whatintent='keyboard'] *:focus{outline:2px solid #009990;}";
    assert!(verdicts(&check("<button>x</button>", css), "focus/outline-removed").is_empty());
}

#[test]
fn replacement_or_focus_visible_withdraw_the_finding() {
    for css in [
        "a:focus { outline: none } button:focus { box-shadow: 0 0 0 3px #005fcc }",
        "a:focus { outline: 0 } a:focus-visible { outline: 2px solid }",
        ".btn:focus:not(:focus-visible) { outline: none }",
        "a:focus-within { outline: none }",
    ] {
        assert!(
            verdicts(&check("<a href=\"/\">x</a>", css), "focus/outline-removed").is_empty(),
            "{css}"
        );
    }
    let without = check(
        "<a href=\"/\">x</a>",
        "a:focus { outline-style: none } a:focus { outline: initial }",
    );
    assert_eq!(verdicts(&without, "focus/outline-removed").len(), 1);
}

/// casoon/auditmysite#1404: Die Karte zeichnet den Ring für ihren Link.
#[test]
fn a_ring_on_the_container_replaces_the_outline() {
    let found = |container: &str| {
        let css = format!(
            ".card a:focus-visible {{ outline: none }} .card:focus-within {{ {container} }}"
        );
        verdicts(
            &check(r#"<div class="card"><a href="/">x</a></div>"#, &css),
            "focus/outline-removed",
        )
        .len()
    };
    for ring in [
        "outline: 3px solid #b85c00",
        "box-shadow: 0 0 0 3px #b85c00",
        "border-color: #b85c00",
    ] {
        assert_eq!(found(ring), 0, "{ring}");
    }
    for other in [
        "--ring: #b85c00",
        "outline: none",
        "box-shadow: none",
        "background: #ffffff",
    ] {
        assert_eq!(found(other), 1, "{other}");
    }
}

// --- motion/reduced-motion-ignored ------------------------------------------

const CARD: &str = "
    .card { transition: transform 0.3s ease; }
    .card:hover { transform: translateY(-4px); }
    .slide-in { animation: slide-in 1s ease-out; }
    @keyframes slide-in { from { transform: translateX(-100%); } to { transform: none; } }
";
const CARD_BODY: &str =
    r#"<main><div class="card">Card</div><div class="slide-in">Panel</div></main>"#;

#[test]
fn corpus_reduced_motion_transform() {
    let r = check(CARD_BODY, CARD);
    assert_eq!(verdicts(&r, "motion/reduced-motion-ignored").len(), 1);
    assert!(
        r.findings[0..]
            .iter()
            .any(|f| f.message.contains("2 style rules"))
    );
}

#[test]
fn corpus_reduced_motion_override() {
    let css = format!(
        "{CARD} @media (prefers-reduced-motion: reduce) {{
            *, *::before, *::after {{ transition-duration: 0.01ms !important; }}
            .slide-in {{ animation: none; }}
        }}"
    );
    assert!(verdicts(&check(CARD_BODY, &css), "motion/reduced-motion-ignored").is_empty());
}

/// Ein Wächter mit `*` schaltet ab, was er trifft — nicht die ganze Seite.
#[test]
fn star_in_a_guard_covers_only_what_it_matches() {
    let body = r#"<main class="page"><div class="card">Card</div></main>
                  <footer class="footer"><p>Text</p></footer>"#;
    let count = |moving: &str, guard: &str| {
        let css = format!(
            "{moving} {{ animation: drift 1s infinite }}
             @keyframes drift {{ to {{ transform: translateX(9px) }} }}
             @media (prefers-reduced-motion: reduce) {{ {guard} {{ animation: none }} }}"
        );
        verdicts(&check(body, &css), "motion/reduced-motion-ignored").len()
    };
    for (moving, guard) in [
        (".card", ".footer *"),
        (".card", r#"[class*="foot"]"#),
        (".card", "*::before"),
        (".card::after", ".page *::before"),
    ] {
        assert_eq!(count(moving, guard), 1, "{moving} / {guard}");
    }
    for (moving, guard) in [
        (".card", "*"),
        (".card", ".page *"),
        (".card", "body *"),
        (".card", "*:not(.keep)"),
        (".card", r#"[class*="car"]"#),
        (".card:hover", ".page *"),
        (".card::after", "*"),
        (".card::after", "*::after"),
        (".card::after", ".page *::after"),
        (".card:after", ".page *::after"),
    ] {
        assert_eq!(count(moving, guard), 0, "{moving} / {guard}");
    }
}

#[test]
fn display_none_under_reduced_motion_switches_the_animation_off() {
    let css = format!(
        "{CARD} @media (prefers-reduced-motion: reduce) {{
            .card {{ transition: none; }}
            .slide-in {{ display: none; }}
        }}"
    );
    assert!(verdicts(&check(CARD_BODY, &css), "motion/reduced-motion-ignored").is_empty());
}

#[test]
fn only_motion_that_can_run_on_the_page_auditmysite_712() {
    // bundesregierung.de: Keyframes eines Lade-Kreisels, den die Seite nie
    // einbindet.
    let css = ".player-spinner { animation: spin 1s infinite } @keyframes spin { to { transform: rotate(1turn) } }";
    assert!(verdicts(&check("<p>Text</p>", css), "motion/reduced-motion-ignored").is_empty());
}

#[test]
fn color_opacity_and_duration_alone_move_nothing() {
    let css = "a { transition: color .2s, background-color .2s }
               .fade { transition: opacity 1s }
               .duration-200 { transition-duration: 200ms }
               .pulse { animation: pulse 2s infinite } @keyframes pulse { 50% { opacity: .5 } }";
    let body = r#"<a href="/">a</a><div class="fade duration-200 pulse">x</div>"#;
    assert!(verdicts(&check(body, css), "motion/reduced-motion-ignored").is_empty());
}

#[test]
fn transition_all_only_with_moving_state() {
    let body = r#"<a class="nav" href="/">x</a>"#;
    assert!(
        verdicts(
            &check(
                body,
                ".nav { transition: all .3s } .nav:hover { color: red }"
            ),
            "motion/reduced-motion-ignored"
        )
        .is_empty()
    );
    assert_eq!(
        verdicts(
            &check(
                body,
                ".nav { transition: .3s } .nav:hover { transform: scale(1.1) }"
            ),
            "motion/reduced-motion-ignored"
        )
        .len(),
        1
    );
}

#[test]
fn shielded_under_no_preference_casoon_de() {
    let css = "@media (hover:hover) and (prefers-reduced-motion:no-preference) {
        .row { transition: opacity .6s, transform .6s; transform: translateY(24px) } }";
    assert!(
        verdicts(
            &check(r#"<div class="row">x</div>"#, css),
            "motion/reduced-motion-ignored"
        )
        .is_empty()
    );
}

// --- orientation/content-hidden ---------------------------------------------

#[test]
fn breakpoint_marker_bundesregierung_de() {
    let css =
        "@media only screen and (min-width:0) and (max-width:479px) and (orientation:landscape) {
        body:before { display: none } }";
    assert!(verdicts(&check("<p>x</p>", css), "orientation/content-hidden").is_empty());
}

#[test]
fn dialog_asks_to_rotate_welt_de() {
    let css = "@media only screen and (max-width: 767px) and (orientation: landscape) and (max-height: 375px) {
        .has-orientation-notification .c-modal__content-body { display: none } }";
    let open = r#"<div class="c-modal has-orientation-notification"><div class="c-modal__content-body">Artikel</div></div>"#;
    assert_eq!(
        verdicts(&check(open, css), "orientation/content-hidden").len(),
        1
    );
    // Ohne den Dialog im Dokument trifft die Regel nichts.
    assert!(verdicts(&check("<p>x</p>", css), "orientation/content-hidden").is_empty());
}

#[test]
fn whole_content_is_hard() {
    let css = "@media (orientation: portrait) { body { display: none } }";
    assert_eq!(
        verdicts(&check("<p>x</p>", css), "orientation/content-hidden"),
        [(Outcome::Review, Severity::High)]
    );
}

#[test]
fn rotated_root_locks_the_orientation() {
    let css = "@media (orientation: portrait) { body { transform: rotate(90deg) } }";
    assert_eq!(
        verdicts(&check("<p>x</p>", css), "orientation/locked"),
        [(Outcome::Fail, Severity::High)]
    );
    assert!(verdicts(&check("<p>x</p>", css), "orientation/content-hidden").is_empty());
}

// --- text/justified, text/line-height-tight ---------------------------------

#[test]
fn corpus_text_and_layout() {
    let css = ".justified { text-align: justify; } .tight-box { line-height: 1.1; }";
    let body = r#"<main><p class="justified">This paragraph uses justified text alignment.</p>
        <div class="tight-box">Clipped box</div><p>Die Bundesrepublik</p></main>"#;
    let r = check(body, css);
    assert_eq!(
        verdicts(&r, "text/justified"),
        [(Outcome::Review, Severity::Low)]
    );
    // Die enge Zeilenhöhe trifft ein div, keinen Absatz.
    assert!(verdicts(&r, "text/line-height-tight").is_empty());
}

#[test]
fn normalize_is_overridden_by_the_paragraphs() {
    let css = "html { line-height: 1.15 } .prose { line-height: 1.75 }";
    let body = r#"<article class="prose"><p>Absatz</p></article>"#;
    assert!(verdicts(&check(body, css), "text/line-height-tight").is_empty());
}

#[test]
fn govuk_running_text_below_one_and_a_half() {
    // gov.uk: .govuk-body { line-height: 1.3157894737 } (25px auf 19px).
    let css = "html { line-height: 1.15 } .govuk-body { line-height: 1.3157894737 }";
    let r = check(r#"<p class="govuk-body">Text</p>"#, css);
    assert_eq!(
        verdicts(&r, "text/line-height-tight"),
        [(Outcome::Review, Severity::Low)]
    );
    assert!(
        r.findings
            .iter()
            .any(|f| f.message.contains("1.3157894737"))
    );
}

#[test]
fn line_height_in_pixels_stays_unjudged() {
    let r = check("<p>Text</p>", "p { line-height: 18px }");
    assert!(verdicts(&r, "text/line-height-tight").is_empty());
}

/// auditmysite#743: Chrome schreibt die Kurzschreibweise in `cssText` voll aus,
/// mit `none` als Füllmodus vor dem Namen. Korpusfall `media_and_motion`, wie
/// ihn auditmysite aus `document.styleSheets` liest.
#[test]
fn spelled_out_shorthand_from_chrome() {
    let css = ".spinner { animation: 2s linear 0s infinite normal none running spin; }
               @keyframes spin { 100% { transform: rotate(360deg); } }";
    let r = check(r#"<div class="spinner">Loading…</div>"#, css);
    assert_eq!(verdicts(&r, "motion/reduced-motion-ignored").len(), 1);
    // Ein Name, der wie ein Schlüsselwort aussieht, bleibt Name, sobald die
    // Eigenschaft schon vergeben ist.
    let double = ".x { animation: 1s forwards both } @keyframes both { to { left: 10px } }";
    assert_eq!(
        verdicts(
            &check(r#"<div class="x">x</div>"#, double),
            "motion/reduced-motion-ignored"
        )
        .len(),
        1
    );
    // `animation: none` ist keine Animation.
    let no = ".x { animation: none } @keyframes none { to { left: 10px } }";
    assert!(
        verdicts(
            &check(r#"<div class="x">x</div>"#, no),
            "motion/reduced-motion-ignored"
        )
        .is_empty()
    );
}

/// casoon/astro-post-audit#164: Eine Regel auf ein Pseudo-Element (Tailwind-
/// Preflight) macht den Absatz nicht eng.
#[test]
fn pseudo_element_line_height_does_not_tighten_paragraphs() {
    for css in [
        "body { line-height: 1.6 } ::-webkit-calendar-picker-indicator { line-height: 1 }",
        "body { line-height: 1.6 } ::placeholder { line-height: 1 }",
    ] {
        assert!(verdicts(&check("<p>Text</p>", css), "text/line-height-tight").is_empty());
    }
}

/// casoon/astro-post-audit#151: Der Wächter trifft das Element über eine andere
/// seiner Klassen.
#[test]
fn guard_through_another_class_of_the_element_astro_post_audit_151() {
    let body = r#"<div class="waves"><div class="wave wave-1"></div></div>"#;
    let keyframes = "@keyframes drift { from { transform: translateX(0) } to { transform: translateX(-100px) } }";
    let guarded = format!(
        ".wave-1 {{ animation: drift 10s linear infinite }} {keyframes} \
         @media (prefers-reduced-motion: reduce) {{ .wave {{ animation: none }} }}"
    );
    assert!(verdicts(&check(body, &guarded), "motion/reduced-motion-ignored").is_empty());
    // Ein Wächter, der das Element nicht trifft, bleibt wirkungslos.
    let missed = format!(
        ".wave-1 {{ animation: drift 10s linear infinite }} {keyframes} \
         @media (prefers-reduced-motion: reduce) {{ .other {{ animation: none }} }}"
    );
    assert_eq!(
        verdicts(&check(body, &missed), "motion/reduced-motion-ignored").len(),
        1
    );
    // Ein bewegtes Pseudo-Element zählt weiter.
    let pseudo = format!(".wave::after {{ animation: drift 10s linear infinite }} {keyframes}");
    assert_eq!(
        verdicts(&check(body, &pseudo), "motion/reduced-motion-ignored").len(),
        1
    );
}

// --- Stelle im Stylesheet ---------------------------------------------------

/// Die Belege `declared_at` der Befunde einer Regel.
fn places(r: &Report, rule: &str) -> Vec<String> {
    r.findings
        .iter()
        .filter(|f| f.rule_id == rule)
        .flat_map(|f| &f.evidence)
        .map(|e| {
            assert_eq!(e.source, "css_property");
            assert_eq!(e.field.as_deref(), Some("declared_at"));
            e.value.clone().unwrap()
        })
        .collect()
}

const PLACED_BODY: &str = r##"<a href="#">x</a><div class="m">m</div><div class="n">n</div><p>Text</p><span class="r">r</span>"##;

const PLACED_CSS: &str = "a:focus { color: red; outline: none }
.m { transition: transform 1s }
@media (orientation: portrait) { .n { display: none } }
@media (orientation: landscape) { .r { transform: rotate(90deg) } }
p { text-align: justify; line-height: 1.2 }";

#[test]
fn findings_name_the_declaration_that_caused_them() {
    let r = check(PLACED_BODY, PLACED_CSS);
    for (rule, expected) in [
        ("focus/outline-removed", "stylesheet 1:1:23"),
        ("motion/reduced-motion-ignored", "stylesheet 1:2:6"),
        ("orientation/content-hidden", "stylesheet 1:3:39"),
        ("orientation/locked", "stylesheet 1:4:40"),
        ("text/justified", "stylesheet 1:5:5"),
        ("text/line-height-tight", "stylesheet 1:5:26"),
    ] {
        assert_eq!(places(&r, rule), [expected], "{rule}");
    }
}

/// Die Stelle steht nur im Beleg: Meldung, Kennung und `Location` sind die
/// ohne Stelle, auch wenn sich Zeilen verschieben oder das Blatt benannt ist.
#[test]
fn places_change_neither_message_nor_id() {
    const EXPECTED: &[(&str, &str, &str)] = &[
        (
            "focus/outline-removed",
            "F-13d367a9",
            "A stylesheet removes the focus outline (a:focus) and no rule replaces it; keyboard \
             users cannot see where focus is.",
        ),
        (
            "motion/reduced-motion-ignored",
            "F-89b73fa1",
            "1 style rules move content and are not switched off under prefers-reduced-motion: \
             reduce (.m: transition transform).",
        ),
        (
            "orientation/content-hidden",
            "F-ac691213",
            "1 style rules hide content depending on the orientation (.n @media (orientation: \
             portrait)). Check that the content is available in portrait and landscape.",
        ),
        (
            "orientation/locked",
            "F-a9db4902",
            "This element is turned by a quarter turn in one orientation relative to the other, \
             so it stays in place when the device is rotated (1.3.4).",
        ),
        (
            "text/justified",
            "F-50574dd4",
            "1 paragraphs are set justified; uneven word spacing makes them harder to read.",
        ),
        (
            "text/line-height-tight",
            "F-20ea694e",
            "1 paragraphs have a line height below 1.5 (for example 1.2).",
        ),
    ];
    let mut named = stylesheet_parse::parse_stylesheet(&format!("\n\n{PLACED_CSS}"));
    named.source = Some("a.css".into());
    let doc = page(PLACED_BODY);
    let moved = run_stylesheets(run(&doc), &doc, &[named]);
    assert_eq!(places(&moved, "focus/outline-removed"), ["a.css:3:23"]);
    for r in [check(PLACED_BODY, PLACED_CSS), moved] {
        for (rule, id, message) in EXPECTED {
            let f = r.findings.iter().find(|f| f.rule_id == *rule).unwrap();
            assert_eq!(f.id().to_string(), *id, "{rule}");
            assert_eq!(f.message, *message, "{rule}");
            assert_eq!(f.location.position, None, "{rule}");
            assert_eq!(f.location.file, None, "{rule}");
        }
    }
}

#[test]
fn several_rules_name_each_place_up_to_the_listed_examples() {
    let doc = page("<a>x</a><b>x</b>");
    let first = stylesheet_parse::parse_stylesheet("a:focus, b:focus { outline: 0 }");
    let mut second = stylesheet_parse::parse_stylesheet(
        "\n  i:focus { outline-width: 0 }\n  u:focus { outline-style: none }",
    );
    second.source = Some("b.css".into());
    let r = run_stylesheets(run(&doc), &doc, &[first, second]);
    // Drei Beispiele (a, b, i), zwei davon aus derselben Deklaration.
    assert_eq!(
        places(&r, "focus/outline-removed"),
        ["stylesheet 1:1:20", "b.css:2:13"]
    );
}

#[test]
fn the_source_of_a_rule_wins_over_the_sheet_name() {
    let mut sheet = stylesheet_parse::parse_stylesheet("a:focus { outline: none }");
    sheet.source = Some("main.css".into());
    let stylesheet_parse::Rule::Style(rule) = &mut sheet.rules[0] else {
        unreachable!();
    };
    rule.source = Some("imported.css".into());
    let doc = page("<a>x</a>");
    let r = run_stylesheets(run(&doc), &doc, &[sheet]);
    assert_eq!(places(&r, "focus/outline-removed"), ["imported.css:1:11"]);
}

/// Eine Angabe im `style`-Attribut hat keine Stelle in einem Stylesheet.
#[test]
fn style_attribute_has_no_stylesheet_place() {
    let r = check(
        r#"<p style="line-height: 1.1">Text</p>"#,
        "p { color: red }",
    );
    assert!(!verdicts(&r, "text/line-height-tight").is_empty());
    assert_eq!(places(&r, "text/line-height-tight"), Vec::<String>::new());
}

/// Regression #423 (R1): multibyte UTF-8 characters in inline style values
/// must never panic when stripping `!important`.
#[test]
fn multibyte_inline_style_values_do_not_panic() {
    let html = r#"
        <div style="display:“none”">x</div>
        <p style="line-height:“1.2”">a</p>
        <p style="text-align:“justify”">b</p>
        <p style="letter-spacing:“0.1em”">c</p>
        <p style="word-spacing:€€€€€">d</p>
        <p style="line-height:“1.2” !important">e</p>
        <p style="letter-spacing:0.1em !important; display:“none” !important">f</p>
    "#;
    let r = check(html, "p { color: black }");
    // `display:“none”` is not `display: none`, so the letter-spacing violation
    // on the last paragraph is still checked without panicking.
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule_id == "text-spacing/letter-important")
    );
}

/// Regression #423: non-finite floats (`inf`, `-inf`, `nan`) and negative
/// `line-height` are invalid CSS and must not produce bogus findings.
#[test]
fn non_finite_floats_and_negative_line_height_do_not_trigger_findings() {
    for css in [
        "@media (orientation: portrait) { body { transform: rotate(infdeg) } }",
        "@media (orientation: portrait) { body { transform: rotate(-infdeg) } }",
        "@media (orientation: portrait) { body { transform: rotate(nandeg) } }",
        "@media (orientation: portrait) { body { rotate: infdeg } }",
        "@media (orientation: portrait) { body { transform: matrix(inf, 1, -1, 0, 0, 0) } }",
    ] {
        let r = check("<p>x</p>", css);
        assert!(
            verdicts(&r, "orientation/locked").is_empty(),
            "unexpected orientation/locked for {css}: {:?}",
            r.findings
        );
    }

    let spacing_html = r#"
        <p style="letter-spacing: -infem !important">A</p>
        <p style="letter-spacing: infpx !important">B</p>
        <p style="word-spacing: nanrem !important">C</p>
        <p style="line-height: -5 !important">D</p>
        <p style="line-height: -120% !important">E</p>
        <p style="line-height: -1em !important">F</p>
        <p style="line-height: -16px !important">G</p>
        <p style="line-height: inf !important">H</p>
    "#;
    let r = check(spacing_html, "");
    for id in [
        "text-spacing/letter-important",
        "text-spacing/word-important",
        "text-spacing/line-height-important",
    ] {
        assert!(
            verdicts(&r, id).is_empty(),
            "unexpected {id}: {:?}",
            r.findings
        );
    }

    // Valid negative letter-spacing is still flagged under WCAG 1.4.12.
    let neg_letter = check(r#"<p style="letter-spacing: -0.05em !important">A</p>"#, "");
    assert_eq!(
        verdicts(&neg_letter, "text-spacing/letter-important"),
        [(Outcome::Fail, Severity::Medium)]
    );
}
