//! ARIA-Attribute und -Beziehungen (casoon/barrierlab#14).
//!
//! Die Fälle stammen aus dem Detection-Korpus von auditmysite
//! (`tests/fixtures/detection_corpus/`) und aus dessen Issues; der Name jedes
//! Tests nennt die Quelle.

use a11y_dom::{Arena, ArenaBuilder, ArenaNode, Document, Node, Semantics, elements};
use a11y_report::{Outcome, Report};
use a11y_rules::{run, run_with_semantics};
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
    /// Verhält sich wie Chrome: `<li>` in einer Liste mit fremder Rolle wird
    /// `generic`, ein schlichtes `<tbody>` ausgeblendet.
    chrome: bool,
}

impl<'a> WithSemantics<'a> {
    fn new(doc: &'a Arena) -> Self {
        WithSemantics {
            ids: IdIndex::build(doc.root()),
            doc,
            chrome: false,
        }
    }

    fn like_chrome(doc: &'a Arena) -> Self {
        WithSemantics {
            chrome: true,
            ..Self::new(doc)
        }
    }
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
        if self.chrome && node.is_element("li") && !node.has_attr("role") {
            let list = node.parent().and_then(|p| p.attr("role"));
            if list.is_some_and(|r| r != "list") {
                return Some("generic".into());
            }
        }
        accname::role(node).map(str::to_string)
    }

    fn accessible_name<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::name(node, &self.ids)
    }

    fn is_ignored<'n>(&'n self, node: Self::N<'n>) -> bool {
        node.attr("aria-hidden") == Some("true")
            || (self.chrome && node.is_element("tbody") && !node.has_attr("role"))
    }
}

fn with_semantics(src: &str) -> Report {
    let a = html(src);
    run_with_semantics(&WithSemantics::new(&a))
}

fn like_chrome(src: &str) -> Report {
    let a = html(src);
    run_with_semantics(&WithSemantics::like_chrome(&a))
}

fn count(r: &Report, id: &str) -> usize {
    r.findings.iter().filter(|f| f.rule_id == id).count()
}

fn outcome(r: &Report, id: &str) -> Outcome {
    r.findings.iter().find(|f| f.rule_id == id).unwrap().outcome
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

// --- aria/attribute-unknown ------------------------------------------------

#[test]
fn unknown_aria_attribute_corpus_aria_attribute_validation() {
    let r = run(&html(
        r#"<div aria-nonexistentattr="true">x</div>
           <div aria-labeledby="a">Tippfehler</div>
           <div aria-description="ARIA 1.3">ok</div>
           <button aria-pressed="true">ok</button>"#,
    ));
    assert_eq!(count(&r, "aria/attribute-unknown"), 2);
}

// --- aria/attribute-value-invalid ------------------------------------------

#[test]
fn invalid_value_corpus_aria_invalid_attr_value() {
    let r = run(&html(
        r#"<button aria-expanded="maybe" aria-controls="panel1">Toggle</button>
           <div id="panel1">Panel</div>"#,
    ));
    assert_eq!(count(&r, "aria/attribute-value-invalid"), 1);
}

#[test]
fn valid_and_empty_values_stay_silent() {
    let r = run(&html(
        r#"<button aria-expanded="TRUE" aria-haspopup="menu">a</button>
           <div role="checkbox" aria-checked="mixed" tabindex="0">b</div>
           <div role="slider" aria-valuenow="1e2" aria-valuemin="-5" aria-valuemax="200.5" tabindex="0">c</div>
           <div aria-live="polite" aria-relevant="additions text">d</div>
           <h2 aria-level="2">e</h2>
           <button aria-pressed="">f</button>
           <a href="/" aria-current="yes">g</a>
           <input aria-invalid="bogus" aria-label="h">"#,
    ));
    assert_eq!(
        count(&r, "aria/attribute-value-invalid"),
        0,
        "{:?}",
        r.findings
    );
}

#[test]
fn wrong_types_are_reported() {
    let r = run(&html(
        r#"<div role="heading" aria-level="2.5">a</div>
           <div role="slider" aria-valuenow="viel" tabindex="0">b</div>
           <div aria-live="loud">c</div>
           <div aria-relevant="additions everything">d</div>
           <div role="checkbox" aria-checked="yes" tabindex="0">e</div>"#,
    ));
    assert_eq!(count(&r, "aria/attribute-value-invalid"), 5);
}

// --- aria/owns-conflict ----------------------------------------------------

#[test]
fn duplicate_ownership_corpus_parsing_duplicate_id_aria() {
    let r = run(&html(
        r#"<div role="combobox" aria-expanded="false" aria-owns="liste">a</div>
           <div role="combobox" aria-expanded="false" aria-owns="liste">b</div>
           <div role="group" aria-owns="x y x">c</div>
           <ul id="liste" role="listbox"><li role="option">o</li></ul>
           <span id="x">x</span><span id="y">y</span>"#,
    ));
    assert_eq!(count(&r, "aria/owns-conflict"), 1);
}

// --- aria/attribute-not-allowed, aria/attribute-prohibited -----------------

#[test]
fn unsupported_and_forbidden_corpus_aria_attribute_validation() {
    let src = r#"<span id="deko" role="presentation" aria-label="Redundant">Deko</span>
                 <div id="icon" role="img" aria-checked="true" aria-label="Icon">Icon</div>
                 <div id="generisch" aria-label="Kein Name erlaubt">x</div>
                 <div id="auf" aria-expanded="false">Akkordeon aus div</div>"#;
    let r = with_semantics(src);
    assert_eq!(
        findings_at(src, &r, "aria/attribute-prohibited"),
        ["deko", "generisch"]
    );
    assert_eq!(
        findings_at(src, &r, "aria/attribute-not-allowed"),
        ["auf", "icon"]
    );
}

#[test]
fn aria_checked_on_native_checkbox_aria_in_html() {
    let src = r#"<input id="c" type="checkbox" aria-checked="true" aria-label="a">
                 <input id="r" type="radio" aria-checked="false" aria-label="b">
                 <input id="n" type="number" min="0" aria-valuemin="0" aria-label="c">
                 <button id="d" disabled aria-disabled="false">d</button>
                 <button id="ok" disabled aria-disabled="true">e</button>"#;
    let r = with_semantics(src);
    assert_eq!(
        findings_at(src, &r, "aria/attribute-not-allowed"),
        ["c", "d", "n", "r"]
    );
}

#[test]
fn treegrid_rows_and_native_inputs_stay_silent_auditmysite_655_656_673() {
    let r = with_semantics(
        r#"<table role="treegrid" aria-label="Orders">
             <thead><tr><th>Country</th><th>Amount</th></tr></thead>
             <tbody>
               <tr aria-level="1" aria-expanded="true" tabindex="0"><td>AT</td><td>300</td></tr>
               <tr aria-level="2"><td>Vienna</td><td>100</td></tr>
             </tbody>
           </table>
           <label for="v">Volume</label><input id="v" type="range" min="0" max="10">
           <input type="date" aria-label="Order date value">
           <div class="track" role="slider" tabindex="0" aria-label="Jahr"
                aria-valuemin="1850" aria-valuemax="2099" aria-valuenow="2025"
                aria-valuetext="2025: +1,43 °C">x</div>
           <table aria-label="Keys"><tbody><tr><th scope="row">Home</th><td>First</td></tr></tbody></table>
           <ul role="tree" aria-label="Files">
             <li role="treeitem" aria-expanded="false" tabindex="0">src</li>
           </ul>"#,
    );
    let aria: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.rule_id.starts_with("aria/"))
        .map(|f| (&f.rule_id, &f.message))
        .collect();
    assert!(aria.is_empty(), "{aria:?}");
}

// --- aria/required-parent-missing, aria/required-children-missing ----------

/// auditmysite#715 (magyarorszag.hu): axe meldet `aria-required-children` an
/// der Tabliste und `aria-required-parent` an den Tabs; die `<li>` dazwischen
/// meldet `lists/item-outside-list`.
const TAB_LIST_OFF_LI: &str = r##"<ul id="tabs" role="tablist"><li id="li1"><a id="t1" role="tab" href="#a">A</a></li><li id="li2"><a id="t2" role="tab" href="#b">B</a></li></ul>"##;

#[test]
fn tab_list_from_list_items_auditmysite_715() {
    let r = with_semantics(TAB_LIST_OFF_LI);
    assert_eq!(
        findings_at(TAB_LIST_OFF_LI, &r, "aria/required-children-missing"),
        ["tabs"]
    );
    assert_eq!(
        findings_at(TAB_LIST_OFF_LI, &r, "aria/required-parent-missing"),
        ["t1", "t2"]
    );
    // Die <li> meldet die Listen-Familie, nicht ein zweites Mal die ARIA-Regel.
    assert_eq!(
        findings_at(TAB_LIST_OFF_LI, &r, "lists/item-outside-list"),
        ["li1", "li2"]
    );
}

/// Ein verwaister `role="listitem"` wiegt wie ein `<li>` außerhalb einer
/// Liste (mittel), ein verwaister Tab bleibt kritisch (auditmysite-
/// Kalibrierung `invalid_aria.html`).
#[test]
fn orphaned_listitem_is_medium_orphaned_tab_critical() {
    let severity = |src: &str| {
        with_semantics(src)
            .findings
            .iter()
            .find(|f| f.rule_id == "aria/required-parent-missing")
            .unwrap()
            .severity
    };
    assert_eq!(
        severity(r#"<div role="listitem">Orphaned list item</div>"#),
        a11y_report::Severity::Medium
    );
    assert_eq!(
        severity(r##"<a role="tab" href="#a">A</a>"##),
        a11y_report::Severity::Critical
    );
}

#[test]
fn tab_list_from_list_items_even_if_host_flattens_the_li_auditmysite_715() {
    let r = like_chrome(TAB_LIST_OFF_LI);
    assert_eq!(
        findings_at(TAB_LIST_OFF_LI, &r, "aria/required-children-missing"),
        ["tabs"]
    );
    assert_eq!(
        findings_at(TAB_LIST_OFF_LI, &r, "aria/required-parent-missing"),
        ["t1", "t2"]
    );
    // Die <li> meldet die Listen-Familie, nicht ein zweites Mal die ARIA-Regel.
    assert_eq!(
        findings_at(TAB_LIST_OFF_LI, &r, "lists/item-outside-list"),
        ["li1", "li2"]
    );
}

#[test]
fn correctly_built_tab_list_and_presentational_lists_stay_silent() {
    let src = r##"<div role="tablist" aria-label="T">
                    <button role="tab" aria-selected="true" aria-controls="p">A</button>
                    <span><button role="tab" aria-selected="false">B</button></span>
                  </div>
                  <div role="tabpanel" id="p">P</div>
                  <ul role="tablist"><li role="presentation"><a role="tab" href="#x" aria-selected="true">X</a></li></ul>
                  <ul role="menu"><li role="none"><a role="menuitem" href="#m">M</a></li></ul>
                  <ul role="none"><li><a href="#n">N</a></li></ul>
                  <ul role="list"><li>L</li></ul>"##;
    for r in [with_semantics(src), like_chrome(src)] {
        assert_eq!(
            count(&r, "aria/required-parent-missing"),
            0,
            "{:?}",
            r.findings
        );
        assert_eq!(
            count(&r, "aria/required-children-missing"),
            0,
            "{:?}",
            r.findings
        );
    }
}

#[test]
fn orphaned_tab_corpus_aria_attribute_validation() {
    let src = r#"<div id="t" role="tab" tabindex="0">Orphan tab</div>"#;
    assert_eq!(
        findings_at(src, &with_semantics(src), "aria/required-parent-missing"),
        ["t"]
    );
}

#[test]
fn native_table_with_tbody_auditmysite_659_674() {
    // Ohne role: HTML gibt die Bestandteile vor. Mit role="grid"/"table":
    // Das tbody ist eine rowgroup (accname) oder ausgeblendet (Chrome) —
    // die Zeilen zählen in beiden Fällen.
    let src = r#"<table id="keys" aria-label="Keyboard shortcuts"><tbody>
                   <tr><th scope="row"><kbd>Home</kbd></th><td>First</td></tr></tbody></table>
                 <table role="grid" aria-label="Orders">
                   <thead><tr><th scope="col">ID</th></tr></thead>
                   <tbody><tr><td role="gridcell" tabindex="-1">1</td></tr></tbody></table>
                 <table role="table" aria-label="Plain"><tbody><tr role="row"><td role="cell">1</td></tr></tbody></table>"#;
    for r in [with_semantics(src), like_chrome(src)] {
        assert_eq!(
            count(&r, "aria/required-children-missing"),
            0,
            "{:?}",
            r.findings
        );
        assert_eq!(
            count(&r, "aria/required-parent-missing"),
            0,
            "{:?}",
            r.findings
        );
    }
}

#[test]
fn table_with_caption_only_corpus_table_required_rows_tbody() {
    // Der Korpusfall ist eine native Tabelle; hier mit expliziter Rolle,
    // weil native Tabellen bewusst nicht geprüft werden (siehe CHANGELOG).
    let src = r#"<div id="leer" role="table" aria-label="Customers"><div role="caption">Customers</div></div>
                 <table id="nativ" aria-label="Customers"><caption>Customers</caption></table>"#;
    assert_eq!(
        findings_at(src, &with_semantics(src), "aria/required-children-missing"),
        ["leer"]
    );
}

#[test]
fn parts_exceptions_empty_busy_collapsed() {
    let src = r#"<div role="tablist" aria-label="leer"></div>
                 <div role="listbox" aria-busy="true" aria-label="lädt"><p>Lädt …</p></div>
                 <div role="menu" aria-expanded="false" aria-label="zu"><p>zu</p></div>
                 <div role="list"><div><div role="listitem">durch generic hindurch</div></div></div>
                 <div role="listbox" aria-label="g"><div role="group"><div role="option">o</div></div></div>"#;
    let r = with_semantics(src);
    assert_eq!(
        count(&r, "aria/required-children-missing"),
        0,
        "{:?}",
        r.findings
    );
    assert_eq!(
        count(&r, "aria/required-parent-missing"),
        0,
        "{:?}",
        r.findings
    );
}

#[test]
fn wrong_parts_are_reported() {
    let src = r#"<div id="liste" role="list"><p>kein Eintrag</p></div>
                 <div id="menue" role="menubar"><ul><li><a id="punkt" role="menuitem" href="/">M</a></li></ul></div>"#;
    let r = with_semantics(src);
    assert_eq!(
        findings_at(src, &r, "aria/required-children-missing"),
        ["liste", "menue"]
    );
    assert_eq!(
        findings_at(src, &r, "aria/required-parent-missing"),
        ["punkt"]
    );
}

#[test]
fn aria_owns_creates_context_and_parts() {
    let src = r#"<div id="lb" role="listbox" aria-label="L" aria-owns="o1"></div>
                 <div><div id="o1" role="option">o</div></div>"#;
    let r = with_semantics(src);
    assert_eq!(
        count(&r, "aria/required-children-missing"),
        0,
        "{:?}",
        r.findings
    );
    assert_eq!(
        count(&r, "aria/required-parent-missing"),
        0,
        "{:?}",
        r.findings
    );
}

// --- Widgets ---------------------------------------------------------------

#[test]
fn tab_without_selection_corpus_aria_and_widgets() {
    let src = r#"<div id="tl" role="tablist">
                   <div role="tab" id="tab1" aria-controls="panel1">First</div>
                   <div role="tab" id="tab2" aria-selected="false" aria-controls="panel1">Second</div>
                 </div>
                 <div role="tabpanel" id="panel1">Panel</div>"#;
    let r = run(&html(src));
    assert_eq!(findings_at(src, &r, "aria/tab-selected-missing"), ["tl"]);
    assert_eq!(outcome(&r, "aria/tab-selected-missing"), Outcome::Review);
    assert_eq!(count(&r, "aria/tabpanel-missing"), 0);
}

#[test]
fn one_selected_tab_suffices() {
    let r = run(&html(
        r#"<div role="tablist"><div role="tab" aria-selected="true">A</div><div role="tab">B</div></div>
           <div role="tabpanel">P</div>"#,
    ));
    assert_eq!(count(&r, "aria/tab-selected-missing"), 0);
}

#[test]
fn widget_patterns_corpus_widget_patterns() {
    let src = r#"<div id="tl" role="tablist" aria-label="Sections"><div role="tab" id="tab1">Tab 1</div></div>
                 <div id="cb" role="combobox" aria-expanded="true" aria-label="Fruit" tabindex="0"></div>
                 <ul id="listbox1" role="listbox"><li role="option">Apple</li></ul>"#;
    let r = run(&html(src));
    assert_eq!(findings_at(src, &r, "aria/tabpanel-missing"), ["tl"]);
    assert_eq!(outcome(&r, "aria/tabpanel-missing"), Outcome::Review);
    assert_eq!(findings_at(src, &r, "aria/tab-selected-missing"), ["tl"]);
    assert_eq!(findings_at(src, &r, "aria/combobox-popup-missing"), ["cb"]);
    assert_eq!(outcome(&r, "aria/combobox-popup-missing"), Outcome::Fail);
}

#[test]
fn combobox_with_popup_or_collapsed_www_gov_uk() {
    let r = run(&html(
        r#"<input role="combobox" aria-expanded="true" aria-controls="lb" aria-label="Suche">
           <ul id="lb" role="listbox"><li role="option">a</li></ul>
           <input role="combobox" aria-expanded="false" aria-label="zu">
           <div role="combobox" aria-expanded="true" aria-label="alt"><div role="listbox"><div role="option">o</div></div></div>"#,
    ));
    assert_eq!(count(&r, "aria/combobox-popup-missing"), 0);
}

// --- popover, inert -------------------------------------------------------

#[test]
fn popover_target_missing_or_not_a_popover_modern_attributes() {
    let src = r#"<button id="fehlt" popovertarget="nirgends">a</button>
                 <button id="falsch" popovertarget="kein-popover">b</button>
                 <button id="gut" popovertarget="pop">c</button>
                 <div id="kein-popover">x</div>
                 <div id="pop" popover>y</div>"#;
    let r = run(&html(src));
    assert_eq!(findings_at(src, &r, "popover/target-missing"), ["fehlt"]);
    assert_eq!(findings_at(src, &r, "popover/target-invalid"), ["falsch"]);
}

#[test]
fn inert_open_dialog_modern_attributes() {
    let src = r#"<div inert><dialog id="offen" open><button>OK</button></dialog></div>
                 <dialog id="zu" inert><button>OK</button></dialog>
                 <div id="aria" role="dialog" aria-label="D" inert><button>OK</button></div>
                 <dialog id="frei" open><button>OK</button></dialog>"#;
    let r = run(&html(src));
    // Nur das offene `<dialog>`; `inert` am geschlossenen Overlay ist sein
    // Ruhezustand (casoon/astro-post-audit#149).
    assert_eq!(findings_at(src, &r, "inert/dialog-inert"), ["offen"]);
    assert!(
        r.findings
            .iter()
            .filter(|f| f.rule_id == "inert/dialog-inert")
            .all(|f| f.outcome == Outcome::Fail)
    );
}

// --- aria/reference-missing (erweitert) ------------------------------------

#[test]
fn details_flowto_and_error_message_as_references() {
    let src = r#"<div id="d" aria-details="weg">a</div>
                 <div id="f" aria-flowto="weg">b</div>
                 <input id="still" aria-errormessage="kommt-noch" aria-label="c">
                 <input id="laut" aria-invalid="true" aria-errormessage="weg" aria-label="d">"#;
    let r = run(&html(src));
    assert_eq!(
        findings_at(src, &r, "aria/reference-missing"),
        ["d", "f", "laut"]
    );
}

// --- Sprache ---------------------------------------------------------------

#[cfg(feature = "de")]
#[test]
fn german_texts() {
    use a11y_rules::{Locale, run_with_semantics_in};
    let a = html(r#"<div role="tab" tabindex="0">T</div>"#);
    let r = run_with_semantics_in(&WithSemantics::new(&a), Locale::De);
    let f = r
        .findings
        .iter()
        .find(|f| f.rule_id == "aria/required-parent-missing")
        .unwrap();
    assert!(f.message.contains("muss in einem Element"), "{}", f.message);
}

/// auditmysite-Korpus `svg_graphics_role_no_name`: Rollen aus WAI-ARIA
/// Graphics und DPUB-ARIA sind gültig, auch wenn sie nicht in WAI-ARIA 1.2
/// stehen.
#[test]
fn module_roles_are_valid() {
    let doc = a11y_dom::Arena::builder()
        .open("html")
        .attr("lang", "de")
        .open("body")
        .open("svg")
        .attr("role", "graphics-document")
        .attr("aria-label", "Diagramm")
        .close()
        .open("section")
        .attr("role", "doc-chapter")
        .close()
        .open("div")
        .attr("role", "doc-nonsense")
        .close()
        .close()
        .close()
        .build();
    let r = a11y_rules::run(&doc);
    let n = r
        .findings
        .iter()
        .filter(|f| f.rule_id == "aria/role-invalid")
        .count();
    assert_eq!(n, 1, "{:?}", r.findings);
}

/// casoon/astro-post-audit#150: Ein Untermenü und loser Text neben dem Menüpunkt
/// machen die Menüleiste nicht leer; eine fremde Rolle neben dem Menüpunkt
/// bleibt ein Befund (ACT bc4a75).
#[test]
fn menubar_with_submenu_and_stray_text_is_fine_astro_post_audit_150() {
    let ok = [
        r#"<ul id="m" role="menubar"><li role="none"><a href="/a/" role="menuitem">A</a></li>
           <li role="none"><button type="button" role="menuitem" aria-haspopup="true">More</button>
           <ul role="menu" aria-label="More"><li role="none"><a href="/b/" role="menuitem">B</a></li></ul></li></ul>"#,
        r#"<ul id="m" role="menubar"><li role="none"><a href="/a/" role="menuitem">A</a><span>x</span></li></ul>"#,
        r#"<div id="m" role="menubar"><a href="/a/" role="menuitem">A</a><span>x</span></div>"#,
    ];
    for src in ok {
        let r = with_semantics(src);
        assert!(
            findings_at(src, &r, "aria/required-children-missing").is_empty(),
            "{src}"
        );
    }
    let bad = r#"<div id="m" role="menubar"><a href="/a/" role="menuitem">A</a><p>x</p></div>"#;
    assert_eq!(
        findings_at(bad, &with_semantics(bad), "aria/required-children-missing"),
        ["m"]
    );
}

/// casoon/astro-post-audit#149: Das geschlossene Overlay mit `aria-hidden`,
/// `inert` und `role="dialog"` zugleich besteht alle drei Regeln.
#[test]
fn closed_overlay_with_inert_passes_all_rules_astro_post_audit_149() {
    let src = r#"<main><h1>T</h1></main>
                 <div id="m" role="dialog" aria-modal="true" aria-label="Navigation" aria-hidden="true" inert><a href="/">Home</a></div>"#;
    let r = run(&html(src));
    for id in [
        "inert/dialog-inert",
        "keyboard/hidden-focusable",
        "aria/attribute-prohibited",
    ] {
        assert!(findings_at(src, &r, id).is_empty(), "{id}");
    }
}
