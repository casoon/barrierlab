//! Namensregeln (casoon/barrierlab#15).
//!
//! Die Fälle stammen aus auditmysite: dem Detection-Korpus
//! (`tests/fixtures/detection_corpus/`), den übrigen Fixtures
//! (`tests/fixtures/`) und den Tests der portierten Regeln; der Name jedes
//! Tests nennt die Quelle. Jeder Fall läuft gegen zwei Hosts: Rolle und Name
//! aus `accname` und einen, der sich wie Chrome verhält.

use a11y_dom::{Arena, ArenaBuilder, ArenaNode, Document, NameSource, Node, Semantics, elements};
use a11y_report::{Outcome, Report};
use a11y_rules::run_with_semantics;
use accname::IdIndex;
use html5_parser::NodeKind as H;

// --- Hilfen ---------------------------------------------------------------

/// Ein HTML-Fragment als Arena, über den echten Parser.
fn html(src: &str) -> Arena {
    let doc = html5_parser::parse(&format!(
        "<!DOCTYPE html><html lang=\"en\"><head><title>T</title></head><body><main>{src}</main></body></html>"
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
            // Der Inhalt eines `template` ist inert, wie im `html5`-Adapter von
            // `a11y-dom`, außer bei einer deklarativen Shadow Root.
            let inert = name == "template"
                && !attributes.iter().any(|a| {
                    a.name == "shadowrootmode"
                        && (a.value.eq_ignore_ascii_case("open")
                            || a.value.eq_ignore_ascii_case("closed"))
                });
            if !inert {
                for k in doc.children(id) {
                    b = adopt(doc, k, b);
                }
            }
            b.close()
        }
        H::Text { content } => b.text(content),
        H::DocumentFragment => doc.children(id).fold(b, |b, k| adopt(doc, k, b)),
        _ => b,
    }
}

/// Tier-2-Host: die Arena mit Rolle und Name aus `accname`.
struct WithSemantics<'a> {
    doc: &'a Arena,
    ids: IdIndex<'a, ArenaNode<'a>>,
    /// Verhält sich wie Chrome: `<summary>` ist `DisclosureTriangle`, ein
    /// geschlossenes `<dialog>` fehlt im Baum, und der Host kennt die Quelle
    /// des Namens.
    chrome: bool,
}

impl Document for WithSemantics<'_> {
    type N<'n>
        = ArenaNode<'n>
    where
        Self: 'n;

    fn root(&self) -> Self::N<'_> {
        self.doc.root()
    }
}

impl Semantics for WithSemantics<'_> {
    fn role<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        if self.chrome && node.is_element("summary") {
            return Some("DisclosureTriangle".into());
        }
        // Chrome stellt Bilder unter `image` aus und kennt `role="image"`
        // (WAI-ARIA 1.3, Synonym von `img`); `accname` folgt ARIA 1.2.
        if self.chrome
            && (accname::role(node) == Some("img")
                || node
                    .attr("role")
                    .is_some_and(|r| r.split_whitespace().next() == Some("image")))
        {
            return Some("image".into());
        }
        accname::role(node).map(str::to_string)
    }

    fn accessible_name<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::name(node, &self.ids)
    }

    fn accessible_description<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::description(node, &self.ids)
    }

    fn name_source<'n>(&'n self, node: Self::N<'n>) -> Option<NameSource> {
        if !self.chrome {
            return None;
        }
        if node
            .attr("aria-labelledby")
            .is_some_and(|v| !v.trim().is_empty())
        {
            Some(NameSource::AriaLabelledBy)
        } else if node
            .attr("aria-label")
            .is_some_and(|v| !v.trim().is_empty())
        {
            Some(NameSource::AriaLabel)
        } else {
            Some(NameSource::Contents)
        }
    }

    fn is_ignored<'n>(&'n self, node: Self::N<'n>) -> bool {
        node.attr("aria-hidden") == Some("true")
            || (self.chrome && node.is_element("dialog") && !node.has_attr("open"))
    }
}

/// Beide Hosts über dasselbe Fragment.
fn both(src: &str) -> [Report; 2] {
    let a = html(src);
    [false, true].map(|chrome| {
        run_with_semantics(&WithSemantics {
            doc: &a,
            ids: IdIndex::build(a.root()),
            chrome,
        })
    })
}

fn count(r: &Report, id: &str) -> usize {
    r.findings.iter().filter(|f| f.rule_id == id).count()
}

fn outcomes(r: &Report, id: &str) -> Vec<Outcome> {
    r.findings
        .iter()
        .filter(|f| f.rule_id == id)
        .map(|f| f.outcome)
        .collect()
}

/// Die Befunde einer Kennung, verortet an der `id` des Elements.
fn findings_at(src: &str, r: &Report, rule: &str) -> Vec<String> {
    let a = html(src);
    let mut v: Vec<String> = r
        .findings
        .iter()
        .filter(|f| f.rule_id == rule)
        .filter_map(|f| {
            let node = f.location.node.as_deref()?;
            elements(&a)
                .find(|n| n.id().to_string() == node)
                .map(|n| n.attr("id").unwrap_or(n.local_name()).to_string())
        })
        .collect();
    v.sort();
    v
}

// --- names/required-missing -------------------------------------------------

/// Korpus `aria_naming_roles`: je eine unbenannte Rolle aus
/// `aria-command-name`, `-input-field-name`, `-meter-name`,
/// `-progressbar-name`, `-toggle-field-name`, `-treeitem-name`.
const ARIA_NAMING_ROLES: &str = r#"
    <div role="menuitem" tabindex="0" id="menuitem"></div>
    <div role="slider" tabindex="0" aria-valuenow="5" aria-valuemin="0" aria-valuemax="10" id="slider"></div>
    <div role="meter" aria-valuenow="5" aria-valuemin="0" aria-valuemax="10" id="meter"></div>
    <div role="progressbar" aria-valuenow="50" aria-valuemin="0" aria-valuemax="100" id="progressbar"></div>
    <div role="switch" tabindex="0" aria-checked="false" id="switch"></div>
    <div role="tree" id="tree"><div role="treeitem" tabindex="0" id="treeitem"></div></div>
    <div role="dialog" id="dialog"></div>"#;

#[test]
fn unnamed_roles_corpus_aria_naming_roles() {
    for r in both(ARIA_NAMING_ROLES) {
        assert_eq!(
            findings_at(ARIA_NAMING_ROLES, &r, "names/required-missing"),
            [
                "menuitem", "slider", "switch",
                // WAI-ARIA 1.2: tree verlangt einen Namen (auditmysite#783).
                "tree", "treeitem"
            ]
        );
        assert_eq!(
            findings_at(ARIA_NAMING_ROLES, &r, "dialog/name-missing"),
            ["dialog"]
        );
        // meter und progressbar melden ihre eigene Kennung unter 1.1.1;
        // names/required-missing trägt nur noch 4.1.2.
        assert_eq!(
            findings_at(ARIA_NAMING_ROLES, &r, "names/indicator-name-missing"),
            ["meter", "progressbar"]
        );
        assert!(
            r.findings
                .iter()
                .filter(|f| f.rule_id == "names/required-missing")
                .all(|f| f.wcag == ["4.1.2"]),
            "{:?}",
            r.findings
        );
    }
}

#[test]
fn named_roles_stay_silent_auditmysite_all_named_elements_pass() {
    let src = r#"
        <div role="menuitem" tabindex="0">Öffnen</div>
        <div role="slider" aria-label="Lautstärke" tabindex="0" aria-valuenow="5"></div>
        <span id="l">Speicher</span><div role="meter" aria-labelledby="l" aria-valuenow="5"></div>
        <div role="progressbar" title="Laden" aria-valuenow="5"></div>
        <div role="radiogroup" aria-label="Optionen"><div role="radio" aria-checked="false">A</div></div>
        <div role="dialog" aria-label="Einstellungen" aria-modal="true"></div>"#;
    for r in both(src) {
        assert_eq!(count(&r, "names/required-missing"), 0, "{:?}", r.findings);
        assert_eq!(count(&r, "names/indicator-name-missing"), 0);
        assert_eq!(count(&r, "dialog/name-missing"), 0);
    }
}

#[test]
fn own_families_do_not_report_twice_corpus_aria_and_widgets() {
    // `<button aria-label="">` meldet `buttons/name-missing`, ein leerer Link
    // `links/name-missing` — nicht zusätzlich `names/required-missing`.
    let src = r#"<button aria-label=""><svg aria-hidden="true" width="10" height="10"></svg></button>
                 <a href="/x"></a>"#;
    for r in both(src) {
        assert_eq!(count(&r, "buttons/name-missing"), 1);
        assert_eq!(count(&r, "links/name-missing"), 1);
        assert_eq!(count(&r, "names/required-missing"), 0, "{:?}", r.findings);
    }
}

#[test]
fn native_field_without_label_reports_forms_corpus_missing_label() {
    // Ohne jede Beschriftung: `forms/label-missing`. Mit einem leeren Label:
    // nur die Namensregel sieht, dass es leer ausgeht.
    let src = r#"<form><input type="text" name="email" id="ohne">
                 <label for="leer"></label><input type="text" id="leer">
                 <label for="gut">E-Mail</label><input type="text" id="gut"></form>"#;
    for r in both(src) {
        assert_eq!(findings_at(src, &r, "forms/label-missing"), ["ohne"]);
        assert_eq!(findings_at(src, &r, "names/required-missing"), ["leer"]);
    }
}

#[test]
fn native_options_and_hidden_roles_stay_silent() {
    let src = r#"<label>Land <select><option value=""></option><option>DE</option></select></label>
                 <div hidden><div role="slider" tabindex="0"></div></div>
                 <div role="menuitem" aria-hidden="true"></div>
                 <div role="tab">ohne Pflicht</div><div role="menu"></div>"#;
    for r in both(src) {
        assert_eq!(count(&r, "names/required-missing"), 0, "{:?}", r.findings);
    }
}

// --- names/indicator-name-missing -------------------------------------------

/// `meter` und `progressbar`, nativ und per ARIA: ohne Namen ein Verstoß gegen
/// 1.1.1 unter eigener Kennung, nie zusätzlich `names/required-missing`.
#[test]
fn indicators_without_name_report_own_id_under_1_1_1() {
    let src = r#"<meter id="nativ-meter" value="0.5"></meter>
                 <progress id="nativ-progress" value="5" max="10"></progress>
                 <div role="meter" aria-valuenow="5" id="aria-meter"></div>
                 <div role="progressbar" aria-valuenow="5" id="aria-progress"></div>
                 <label>Speicher <meter id="label" value="0.5"></meter></label>
                 <div role="progressbar" aria-label="Upload" aria-valuenow="5" id="benannt"></div>
                 <div hidden><progress id="versteckt" value="1"></progress></div>"#;
    for r in both(src) {
        assert_eq!(
            findings_at(src, &r, "names/indicator-name-missing"),
            [
                "aria-meter",
                "aria-progress",
                "nativ-meter",
                "nativ-progress"
            ]
        );
        assert_eq!(count(&r, "names/required-missing"), 0, "{:?}", r.findings);
        for f in r
            .findings
            .iter()
            .filter(|f| f.rule_id == "names/indicator-name-missing")
        {
            assert_eq!(f.outcome, Outcome::Fail);
            assert_eq!(f.wcag, ["1.1.1"]);
            assert_eq!(f.severity, a11y_report::Severity::High);
        }
    }
}

// --- images/role-img-name-missing -------------------------------------------

/// ACT 23a2a8: ein Element, das erst durch `role="img"` zum Bild wird, meldet
/// ohne Namen eine eigene Kennung unter 1.1.1 — nicht `names/required-missing`
/// (4.1.2), und kein Element beide.
#[test]
fn role_img_without_name_reports_own_id_under_1_1_1() {
    let src = r#"<div role="img" id="div"></div>
                 <canvas role="img" id="canvas"></canvas>
                 <span role="img" aria-label="Sonne" id="benannt"></span>
                 <img src="a.png" role="img" id="bild"><svg role="img" id="svg"></svg>"#;
    for r in both(src) {
        assert_eq!(
            findings_at(src, &r, "images/role-img-name-missing"),
            ["canvas", "div"]
        );
        assert_eq!(count(&r, "names/required-missing"), 0, "{:?}", r.findings);
        for f in r
            .findings
            .iter()
            .filter(|f| f.rule_id == "images/role-img-name-missing")
        {
            assert_eq!(f.outcome, Outcome::Fail);
            assert_eq!(f.wcag, ["1.1.1"]);
            assert_eq!(f.severity, a11y_report::Severity::High);
        }
    }
}

/// Chrome meldet die Rolle `image`, auch für `role="image"` (WAI-ARIA 1.3).
#[test]
fn role_image_from_chrome_reports_own_id() {
    let src = r#"<div role="image" id="synonym"></div><div role="img" id="img"></div>"#;
    let [_, chrome] = both(src);
    assert_eq!(
        findings_at(src, &chrome, "images/role-img-name-missing"),
        ["img", "synonym"]
    );
    assert_eq!(count(&chrome, "names/required-missing"), 0);
}

// --- names/symbol-only ------------------------------------------------------

#[test]
fn symbol_as_name_auditmysite_test_icon_only_name_flagged() {
    let src = r#"<button aria-label="×" id="x"><svg aria-hidden="true"></svg></button>
                 <button id="inhalt">×</button>
                 <button aria-label="Ä">Ä</button>
                 <button aria-label="Schließen">×</button>"#;
    for r in both(src) {
        assert_eq!(findings_at(src, &r, "names/symbol-only"), ["x"]);
        assert_eq!(outcomes(&r, "names/symbol-only"), [Outcome::Review]);
    }
}

// --- names/description-duplicates-name ---------------------------------------

#[test]
fn description_duplicates_name_auditmysite_corpus_aria_names_missing() {
    let src = r#"<button id="dup" aria-label="Save" aria-describedby="d1">x</button>
                 <a id="link" href="/a" aria-describedby="d1">save.</a>
                 <button id="more" aria-label="Save" aria-describedby="d2">x</button>
                 <span id="d1">Save</span><span id="d2">Saves the draft</span>"#;
    for r in both(src) {
        assert_eq!(
            findings_at(src, &r, "names/description-duplicates-name"),
            ["dup", "link"]
        );
        assert_eq!(
            outcomes(&r, "names/description-duplicates-name"),
            [Outcome::Review, Outcome::Review]
        );
    }
}

#[test]
fn description_duplicates_name_auditmysite_corpus_aria_na_plain_article() {
    let src = r#"<article id="a" title="Story" aria-label="Story"><p>Text</p></article>"#;
    for r in both(src) {
        assert_eq!(count(&r, "names/description-duplicates-name"), 0);
    }
}

// --- dialog/* ----------------------------------------------------------------

#[test]
fn dialog_without_name_corpus_iframe_widget_rules() {
    // `consent-dialog` ist sichtbar und namenlos; `hidden-dialog` steckt in
    // einem versteckten Rahmen und wird nicht gemeldet.
    let src = r#"<div role="dialog" id="consent-dialog"><p>Cookies?</p><button>OK</button></div>
                 <div hidden><div role="dialog" id="hidden-dialog"></div></div>
                 <div role="alertdialog" id="alarm"></div>
                 <dialog id="zu"></dialog>
                 <dialog open id="offen"></dialog>
                 <dialog open aria-labelledby="h"><h2 id="h">Titel</h2></dialog>"#;
    for r in both(src) {
        assert_eq!(
            findings_at(src, &r, "dialog/name-missing"),
            ["alarm", "consent-dialog", "offen"]
        );
        assert_eq!(count(&r, "names/required-missing"), 0);
    }
}

#[test]
fn dialog_without_aria_modal_is_review_auditmysite_dialog_rules() {
    let src = r#"<div role="dialog" aria-label="A" id="ohne"></div>
                 <div role="dialog" aria-label="B" aria-modal="true"></div>
                 <div role="alertdialog" aria-label="C"></div>
                 <dialog open aria-label="D"></dialog>"#;
    for r in both(src) {
        assert_eq!(findings_at(src, &r, "dialog/modal-unmarked"), ["ohne"]);
        assert_eq!(outcomes(&r, "dialog/modal-unmarked"), [Outcome::Review]);
    }
}

// --- summary/name-missing ---------------------------------------------------

#[test]
fn empty_summary_corpus_summary_empty() {
    let src =
        r#"<details id="d"><summary id="s"></summary><p>Hidden details content.</p></details>"#;
    for r in both(src) {
        assert_eq!(findings_at(src, &r, "summary/name-missing"), ["s"]);
        // `accname` gibt der summary die Rolle `button`: kein zweiter Befund.
        assert_eq!(count(&r, "buttons/name-missing"), 0, "{:?}", r.findings);
    }
}

#[test]
fn summary_with_text_and_second_summary_stay_silent() {
    let src = r#"<details><summary>Mehr</summary><summary></summary></details>
                 <details open><summary aria-label="Optionen"></summary></details>"#;
    for r in both(src) {
        assert_eq!(count(&r, "summary/name-missing"), 0, "{:?}", r.findings);
    }
}

// --- status/live-overridden -------------------------------------------------

#[test]
fn alert_with_polite_corpus_aria_and_widgets() {
    let src = r#"<div role="alert" aria-live="polite">A critical error occurred</div>"#;
    for r in both(src) {
        assert_eq!(outcomes(&r, "status/live-overridden"), [Outcome::Review]);
    }
}

#[test]
fn live_off_is_a_violation_auditmysite_status_messages() {
    let src = r#"<div role="alert" aria-live="off" id="alert"></div>
                 <div role="status" aria-live="assertive" id="status"></div>
                 <div role="log" aria-live="off" id="log"></div>
                 <output aria-live="OFF" id="output"></output>
                 <div role="log" aria-live="assertive"></div>
                 <div role="status" aria-live="polite"></div>
                 <div role="alert" aria-live="assertive"></div>
                 <div role="timer" aria-live="off"></div>"#;
    for r in both(src) {
        assert_eq!(
            findings_at(src, &r, "status/live-overridden"),
            ["alert", "log", "output", "status"]
        );
        let fails = outcomes(&r, "status/live-overridden")
            .into_iter()
            .filter(|o| *o == Outcome::Fail)
            .count();
        assert_eq!(fails, 3);
    }
}

#[test]
fn empty_status_region_is_no_finding_gov_uk() {
    // auditmysite `dialog_rules`: zwei leere `role="status"` auf www.gov.uk
    // waren kein Mangel — ARIA verlangt für Live-Regionen keinen Namen.
    let src = r#"<div role="status"></div><div role="status" aria-live="polite"></div>"#;
    for r in both(src) {
        assert_eq!(count(&r, "status/live-overridden"), 0);
        assert_eq!(count(&r, "names/required-missing"), 0);
    }
}

// --- label-in-name/mismatch -------------------------------------------------

/// auditmysite `tests/fixtures/label_in_name.html` (#513).
const LABEL_IN_NAME: &str = r#"
    <button type="button" aria-label="Loads slowly. Google penalizes slow pages." id="bloecke">
        <h3>Loads slowly.</h3><p>Google penalizes slow pages.</p>
    </button>
    <button type="button" aria-label="Site is slow. Tap for the fix." id="karte">
        <h3>Site is slow.</h3>
        <p>Loading takes too long and visitors leave.</p>
        <h3>The fix</h3>
        <p>Move to edge hosting and ship a static build for sub-second loads.</p>
    </button>
    <button type="button" aria-label="Submit order" id="falsch">Cancel</button>"#;

#[test]
fn label_in_name_fixture_513() {
    for r in both(LABEL_IN_NAME) {
        assert_eq!(
            findings_at(LABEL_IN_NAME, &r, "label-in-name/mismatch"),
            ["falsch", "karte"]
        );
        let f = |id: &str| {
            let a = html(LABEL_IN_NAME);
            let k = elements(&a)
                .find(|n| n.attr("id") == Some(id))
                .unwrap()
                .id()
                .to_string();
            r.findings
                .iter()
                .find(|f| {
                    f.rule_id == "label-in-name/mismatch" && f.location.node.as_deref() == Some(&k)
                })
                .unwrap()
                .outcome
        };
        assert_eq!(f("falsch"), Outcome::Fail);
        assert_eq!(f("karte"), Outcome::Review);
    }
}

#[test]
fn label_in_name_corpus_forms_and_misc() {
    let src = r#"<form><button aria-label="Submit the entire form now">Send</button></form>"#;
    for r in both(src) {
        assert_eq!(outcomes(&r, "label-in-name/mismatch"), [Outcome::Fail]);
    }
}

/// Ist der Name nur ein Teil des Sichtbaren, fehlt dem Namen ein Teil der
/// Beschriftung (2.5.3). Bei sehr viel mehr sichtbarem Text bleibt es ein
/// Hinweis (casoon/auditmysite#783).
#[test]
fn label_in_name_name_as_part_of_the_visible() {
    let src = r#"<a href="/q" aria-label="Pricing">Read more about pricing</a>"#;
    for r in both(src) {
        assert_eq!(outcomes(&r, "label-in-name/mismatch"), [Outcome::Review]);
    }
}

#[test]
fn label_in_name_without_finding() {
    let src = r#"<button aria-label="Close dialog"><span aria-hidden="true">×</span></button>
                 <button aria-label="Close"><span aria-hidden="true">✕</span> Close</button>
                 <a href="/p" aria-label="Read more about pricing">Read more</a>
                 <button aria-label="schließen">Schließen</button>
                 <button>Senden</button>
                 <div aria-hidden="true"><button aria-label="Weg">Anders</button></div>"#;
    for r in both(src) {
        assert_eq!(count(&r, "label-in-name/mismatch"), 0, "{:?}", r.findings);
    }
}

#[test]
fn label_in_name_also_applies_to_links_and_labelledby() {
    let src = r#"<span id="n">Startseite</span>
                 <a href="/" aria-labelledby="n" id="link">Home</a>
                 <div role="tab" aria-label="Erster" id="tab">Zweiter</div>"#;
    for r in both(src) {
        assert_eq!(
            findings_at(src, &r, "label-in-name/mismatch"),
            ["link", "tab"]
        );
    }
}

/// Ein leerer Tab ist ein Bedienelement ohne Namen (WCAG 4.1.2), auch wenn
/// ARIA 1.2 für `tab` kein „Name Required" führt. Beleg: auditmysites
/// abgelöste `aria-label`-Regel.
#[test]
fn empty_tab_has_no_name() {
    let doc = a11y_dom::Arena::builder()
        .open("html")
        .attr("lang", "de")
        .open("body")
        .open("div")
        .attr("role", "tablist")
        .attr("aria-label", "Bereiche")
        .open("div")
        .attr("role", "tab")
        .attr("tabindex", "0")
        .close()
        .open("div")
        .attr("role", "tab")
        .attr("tabindex", "-1")
        .text("Zwei")
        .close()
        .close()
        .close()
        .close()
        .build();
    let ids = accname::IdIndex::build(doc.root());
    struct H<'a>(
        &'a a11y_dom::Arena,
        accname::IdIndex<'a, a11y_dom::ArenaNode<'a>>,
    );
    impl a11y_dom::Document for H<'_> {
        type N<'n>
            = a11y_dom::ArenaNode<'n>
        where
            Self: 'n;
        fn root(&self) -> Self::N<'_> {
            self.0.root()
        }
    }
    impl a11y_dom::Semantics for H<'_> {
        fn role<'n>(&'n self, n: Self::N<'n>) -> Option<String> {
            accname::role(n).map(str::to_string)
        }
        fn accessible_name<'n>(&'n self, n: Self::N<'n>) -> Option<String> {
            accname::name(n, &self.1)
        }
    }
    let r = a11y_rules::run_with_semantics(&H(&doc, ids));
    let n = r
        .findings
        .iter()
        .filter(|f| f.rule_id == "names/required-missing")
        .count();
    assert_eq!(n, 1, "{:?}", r.findings);
}

/// dm.de: Ein Symbol-Label (`¹⁾`) ist von 2.5.3 ausgenommen; gleiche Wörter
/// in anderer Reihenfolge sind ein Hinweis, kein Verstoß.
#[test]
fn label_in_name_symbol_and_rearrangement() {
    let doc = a11y_dom::Arena::builder()
        .open("html")
        .attr("lang", "de")
        .open("body")
        .open("a")
        .attr("href", "#fn1")
        .attr("aria-label", "Zur Fußnote 1")
        .text("¹⁾")
        .close()
        .open("a")
        .attr("href", "/winter")
        .attr("aria-label", "Winterprodukte, Entdecke die Auswahl")
        .text("Entdecke die Auswahl Winterprodukte")
        .close()
        .open("a")
        .attr("href", "/top")
        .attr("aria-label", "Nach oben springen")
        .text("Zurück zum Anfang")
        .close()
        .close()
        .close()
        .build();
    let ids = accname::IdIndex::build(doc.root());
    struct H<'a>(
        &'a a11y_dom::Arena,
        accname::IdIndex<'a, a11y_dom::ArenaNode<'a>>,
    );
    impl a11y_dom::Document for H<'_> {
        type N<'n>
            = a11y_dom::ArenaNode<'n>
        where
            Self: 'n;
        fn root(&self) -> Self::N<'_> {
            self.0.root()
        }
    }
    impl a11y_dom::Semantics for H<'_> {
        fn role<'n>(&'n self, n: Self::N<'n>) -> Option<String> {
            accname::role(n).map(str::to_string)
        }
        fn accessible_name<'n>(&'n self, n: Self::N<'n>) -> Option<String> {
            accname::name(n, &self.1)
        }
    }
    let r = a11y_rules::run_with_semantics(&H(&doc, ids));
    let f: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.rule_id == "label-in-name/mismatch")
        .collect();
    assert_eq!(f.len(), 2, "{f:?}");
    assert_eq!(
        f.iter()
            .filter(|f| f.outcome == a11y_report::Outcome::Review)
            .count(),
        1
    );
    assert_eq!(
        f.iter()
            .filter(|f| f.outcome == a11y_report::Outcome::Fail)
            .count(),
        1
    );
}
