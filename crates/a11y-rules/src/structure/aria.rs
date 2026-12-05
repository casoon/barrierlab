//! ARIA: Rollen, Verweise, erforderliche Attribute und doppelte IDs.

use std::collections::{HashMap, HashSet};

use a11y_dom::{Document, Node, ScopedId, elements, scoped_id};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, tr};

use super::at;

/// Rollen aus den ARIA-Modulen: WAI-ARIA Graphics Module 1.0 und DPUB-ARIA 1.1.
/// Gültige Rollen, aber ohne Einträge in den Attribut-Tabellen von WAI-ARIA
/// 1.2 — `aria/role-invalid` erkennt sie an, die Attributregeln urteilen über
/// sie nicht. Beleg: `<svg role="graphics-document">` im auditmysite-Korpus
/// (`svg_graphics_role_no_name`).
pub(crate) const MODULE_ROLES: &[&str] = &[
    "graphics-document",
    "graphics-object",
    "graphics-symbol",
    "doc-abstract",
    "doc-acknowledgments",
    "doc-afterword",
    "doc-appendix",
    "doc-backlink",
    "doc-biblioentry",
    "doc-bibliography",
    "doc-biblioref",
    "doc-chapter",
    "doc-colophon",
    "doc-conclusion",
    "doc-cover",
    "doc-credit",
    "doc-credits",
    "doc-dedication",
    "doc-endnote",
    "doc-endnotes",
    "doc-epigraph",
    "doc-epilogue",
    "doc-errata",
    "doc-example",
    "doc-footnote",
    "doc-foreword",
    "doc-glossary",
    "doc-glossref",
    "doc-index",
    "doc-introduction",
    "doc-noteref",
    "doc-notice",
    "doc-pagebreak",
    "doc-pagefooter",
    "doc-pageheader",
    "doc-pagelist",
    "doc-part",
    "doc-preface",
    "doc-prologue",
    "doc-pullquote",
    "doc-qna",
    "doc-subtitle",
    "doc-tip",
    "doc-toc",
];

/// Alle gültigen ARIA-Rollen aus WAI-ARIA 1.2, ohne die abstrakten.
pub(crate) const VALID_ROLES: &[&str] = &[
    "alert",
    "alertdialog",
    "application",
    "article",
    "banner",
    "blockquote",
    "button",
    "caption",
    "cell",
    "checkbox",
    "code",
    "columnheader",
    "combobox",
    "complementary",
    "contentinfo",
    "definition",
    "deletion",
    "dialog",
    "directory",
    "document",
    "emphasis",
    "feed",
    "figure",
    "form",
    "generic",
    "grid",
    "gridcell",
    "group",
    "heading",
    "img",
    "insertion",
    "link",
    "list",
    "listbox",
    "listitem",
    "log",
    "main",
    "mark",
    "marquee",
    "math",
    "menu",
    "menubar",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "meter",
    "navigation",
    "none",
    "note",
    "option",
    "paragraph",
    "presentation",
    "progressbar",
    "radio",
    "radiogroup",
    "region",
    "row",
    "rowgroup",
    "rowheader",
    "scrollbar",
    "search",
    "searchbox",
    "separator",
    "slider",
    "spinbutton",
    "status",
    "strong",
    "subscript",
    "superscript",
    "switch",
    "tab",
    "table",
    "tablist",
    "tabpanel",
    "term",
    "textbox",
    "time",
    "timer",
    "toolbar",
    "tooltip",
    "tree",
    "treegrid",
    "treeitem",
];

/// Abstrakte Rollen. Sie beschreiben die Taxonomie und dürfen nie im Markup stehen.
pub(super) const ABSTRACT_ROLES: &[&str] = &[
    "command",
    "composite",
    "input",
    "landmark",
    "range",
    "roletype",
    "section",
    "sectionhead",
    "select",
    "structure",
    "widget",
    "window",
];

/// Welche Attribute eine Rolle zwingend braucht, damit ihr Zustand überhaupt
/// übermittelt wird. Eine Checkbox ohne `aria-checked` wird als Checkbox
/// angesagt, deren Zustand niemand erfährt.
pub(super) const REQUIRED: &[(&str, &[&str])] = &[
    ("checkbox", &["aria-checked"]),
    ("switch", &["aria-checked"]),
    ("radio", &["aria-checked"]),
    ("combobox", &["aria-expanded"]),
    // ARIA 1.2: `aria-valuemin`/`aria-valuemax` haben Vorgaben (0 und 100)
    // und sind nicht mehr erforderlich, `aria-selected` an `option` ebenso.
    ("slider", &["aria-valuenow"]),
    ("spinbutton", &["aria-valuenow"]),
    ("scrollbar", &["aria-controls", "aria-valuenow"]),
    ("meter", &["aria-valuenow"]),
    // Nur der fokussierbare Trenner ist ein Widget mit Wert; der statische
    // braucht keinen.
    ("separator", &["aria-valuenow"]),
];

/// Ob das Element seinen Zustand nativ übermittelt, sodass die Rolle ihn
/// nicht per ARIA braucht: `<input type="range" role="slider">` hat seinen
/// Wert, `<input type="checkbox" role="switch">` seinen Haken (ARIA in HTML
/// verbietet dort sogar `aria-checked`). Beleg: auditmysite#656.
pub(super) fn state_native<'a, N: Node<'a>>(n: N) -> bool {
    if n.is_element("meter") || n.is_element("progress") {
        return true;
    }
    n.is_element("input")
        && n.attr("type").is_some_and(|t| {
            ["checkbox", "radio", "range", "number"]
                .iter()
                .any(|x| t.trim().eq_ignore_ascii_case(x))
        })
}

pub(super) fn aria_required_attributes<D: Document>(
    doc: &D,
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    for n in elements(doc) {
        let Some(role) = n.attr("role").map(str::trim) else {
            continue;
        };
        // Bei mehreren Rollen gilt die erste, die der Browser kennt.
        let Some(first) = role.split_whitespace().next() else {
            continue;
        };
        let Some((_, needed)) = REQUIRED.iter().find(|(r, _)| r.eq_ignore_ascii_case(first)) else {
            continue;
        };
        if state_native(n) {
            continue;
        }
        if first.eq_ignore_ascii_case("separator") && !n.has_attr("tabindex") {
            continue;
        }

        let missing: Vec<&str> = needed.iter().copied().filter(|a| !n.has_attr(a)).collect();
        if missing.is_empty() {
            continue;
        }
        out.push(
            Finding::fail(
                "aria/required-attribute-missing",
                tr!(
                    locale,
                    "role=\"{first}\" requires {}, but {} is missing.",
                    "role=\"{first}\" braucht {}, aber {} fehlt.",
                    needed.join(", "),
                    missing.join(", ")
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["4.1.2"])
            .at(at(n.id())),
        );
    }
}

pub(super) fn aria_roles<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        let Some(role) = n.attr("role") else { continue };
        // Weitere Token sind Rückfallrollen (WAI-ARIA 1.2, „Handling Author
        // Errors"): Der Browser nimmt das erste, das er kennt. Ungültig ist
        // die Angabe erst, wenn kein Token eine gültige Rolle ist (ACT 674b10).
        let has_valid = role
            .split_whitespace()
            .any(|r| VALID_ROLES.contains(&r) || MODULE_ROLES.contains(&r));
        for r in role.split_whitespace() {
            if ABSTRACT_ROLES.contains(&r) {
                out.push(
                    Finding::fail(
                        "aria/role-abstract",
                        tr!(
                            locale,
                            "\"{r}\" is an abstract role and must not be used as a value.",
                            "\"{r}\" ist eine abstrakte Rolle und darf nicht ausgezeichnet werden."
                        ),
                    )
                    .with_severity(Severity::High)
                    .with_wcag(["4.1.2"])
                    .at(at(n.id())),
                );
            } else if !has_valid && !VALID_ROLES.contains(&r) && !MODULE_ROLES.contains(&r) {
                out.push(
                    Finding::fail(
                        "aria/role-invalid",
                        tr!(
                            locale,
                            "\"{r}\" is not a valid ARIA role.",
                            "\"{r}\" ist keine gültige ARIA-Rolle."
                        ),
                    )
                    .with_severity(Severity::High)
                    .with_wcag(["4.1.2"])
                    .at(at(n.id())),
                );
            }
        }
    }
}

pub(super) fn aria_references<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let ids: HashSet<ScopedId> = elements(doc)
        .filter_map(|n| n.attr("id").map(|id| scoped_id(n, id)))
        .collect();

    for n in elements(doc) {
        for rel in [
            "aria-labelledby",
            "aria-describedby",
            "aria-controls",
            "aria-owns",
            "aria-activedescendant",
            "aria-details",
            "aria-flowto",
            "aria-errormessage",
        ] {
            let Some(v) = n.attr(rel) else { continue };
            // Die Fehlermeldung darf fehlen, solange nichts ungültig ist —
            // sie entsteht oft erst mit dem Fehler (ARIA 1.2,
            // `aria-errormessage`: nur bei `aria-invalid` maßgeblich).
            if rel == "aria-errormessage"
                && n.attr("aria-invalid")
                    .is_none_or(|i| i.trim().is_empty() || i.trim().eq_ignore_ascii_case("false"))
            {
                continue;
            }
            // Ein leerer Verweis auf Steuerung, Besitz oder aktiven Nachfahren
            // behauptet eine Beziehung, die es nicht gibt. Leeres
            // `aria-labelledby` dagegen fällt auf die übrigen Namensquellen
            // zurück und schadet nicht.
            if v.trim().is_empty() {
                if matches!(rel, "aria-controls" | "aria-owns" | "aria-activedescendant") {
                    out.push(
                        Finding::fail(
                            "aria/reference-missing",
                            tr!(
                                locale,
                                "{rel} is present but empty.",
                                "{rel} ist vorhanden, aber leer.",
                            ),
                        )
                        .with_severity(Severity::High)
                        .with_wcag(["1.3.1", "4.1.2"])
                        .at(at(n.id())),
                    );
                }
                continue;
            }
            // Ein eingeklapptes Bedienelement darf auf ein Ziel zeigen, das
            // erst beim Öffnen entsteht — Menüs aus Web-Komponenten tun das
            // regelmäßig (bund.de, sachsen-anhalt.de). axe-core nimmt diesen
            // Fall bei `aria-controls` genauso aus.
            if rel == "aria-controls" && n.attr("aria-expanded") == Some("false") {
                continue;
            }
            // Ein erforderlicher Verweis ins Leere ist ein ungültiger Wert und
            // wird dort gemeldet (`aria/attribute-value-invalid`, ACT 6a7281).
            if rel == "aria-controls" && crate::aria::required_reference_missing(doc, n) {
                continue;
            }
            let missing: Vec<&str> = v
                .split_whitespace()
                .filter(|id| !ids.contains(&scoped_id(n, id)))
                .collect();
            if !missing.is_empty() {
                out.push(
                    Finding::fail(
                        "aria/reference-missing",
                        tr!(
                            locale,
                            "{rel} references IDs that do not exist: {}",
                            "{rel} verweist auf nicht vorhandene IDs: {}",
                            missing.join(", ")
                        ),
                    )
                    .with_severity(Severity::High)
                    .with_wcag(["1.3.1", "4.1.2"])
                    .at(at(n.id())),
                );
            }
        }
    }
}

/// Attribute, die per IDREF auf ein anderes Element zeigen.
pub(super) const IDREF_ATTRS: &[&str] = &[
    "for",
    "form",
    "list",
    "headers",
    "aria-labelledby",
    "aria-describedby",
    "aria-controls",
    "aria-owns",
    "aria-activedescendant",
    "aria-details",
    "aria-errormessage",
    "aria-flowto",
];

/// Doppelte IDs, auf die ein IDREF zeigt.
///
/// WCAG 2.2 hat 4.1.1 (Parsing) gestrichen: Eine doppelte ID ist für sich
/// genommen kein Verstoß mehr. Einer bleibt sie dort, wo ein IDREF auf sie
/// zeigt — dann ist nicht bestimmbar, welches Element gemeint ist, und Name,
/// Rolle oder Wert der Beziehung bricht. Gemeldet als 4.1.2, dieselbe Zuordnung,
/// die axe-core für `duplicate-id-aria` führt.
pub(super) fn duplicate_ids<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let mut referenced: HashSet<ScopedId> = HashSet::new();
    for n in elements(doc) {
        for attr in IDREF_ATTRS {
            if let Some(value) = n.attr(attr) {
                referenced.extend(value.split_whitespace().map(|id| scoped_id(n, id)));
            }
        }
    }
    if referenced.is_empty() {
        return;
    }

    let mut seen: HashMap<ScopedId, usize> = HashMap::new();
    for n in elements(doc) {
        let Some(id) = n.attr("id") else { continue };
        if id.is_empty() || !referenced.contains(&scoped_id(n, id)) {
            continue;
        }
        let count = seen.entry(scoped_id(n, id)).or_insert(0);
        *count += 1;
        // `REVIEW`: Der Browser löst den Verweis auf das erste Element auf.
        // Ob das das gemeinte ist, zeigt das Markup nicht (auditmysite#779).
        if *count == 2 {
            out.push(
                Finding::review(
                    "ids/duplicate",
                    tr!(
                        locale,
                        "The ID \"{id}\" occurs more than once and is referenced, so the reference is ambiguous.",
                        "Die ID \"{id}\" kommt mehrfach vor und wird referenziert — der Verweis ist nicht eindeutig.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["4.1.2"])
                .at(at(n.id())),
            );
        }
    }
}
