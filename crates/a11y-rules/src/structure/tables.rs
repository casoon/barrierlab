//! Tabellen.

use a11y_dom::{Document, Node, elements};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, pick};

use super::at;

/// Die Nachfahren, die zu dieser Tabelle gehören: Eine verschachtelte Tabelle
/// selbst ja, ihr Inhalt nicht.
fn own_descendants<'a, N: Node<'a>>(table: N) -> impl Iterator<Item = N> {
    let mut stack: Vec<N> = table.children().collect();
    stack.reverse();
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        if !n.is_element("table") && !matches!(n.attr("role"), Some("table" | "grid")) {
            let at = stack.len();
            stack.extend(n.children());
            stack[at..].reverse();
        }
        Some(n)
    })
}

/// Ob die Tabelle eine Kopfzelle hat — als `<th>` oder per Rolle.
pub(super) fn has_header_cell<'a, N: Node<'a>>(n: N) -> bool {
    own_descendants(n).any(|d| {
        d.is_element("th") || matches!(d.attr("role"), Some("columnheader") | Some("rowheader"))
    })
}

/// Ob die Zelle nur aus einem `<b>` oder `<strong>` mit Text besteht — eine
/// Kopfzelle, die nur fett gesetzt ist.
pub(super) fn bold_only_cell<'a, N: Node<'a>>(cell: N) -> bool {
    let mut bold = None;
    for c in cell.children() {
        match c.kind() {
            a11y_dom::NodeKind::Text if c.text().trim().is_empty() => {}
            a11y_dom::NodeKind::Element
                if bold.is_none() && (c.is_element("b") || c.is_element("strong")) =>
            {
                bold = Some(c);
            }
            _ => return false,
        }
    }
    bold.is_some_and(|b| {
        a11y_dom::descendants(b)
            .any(|t| t.kind() == a11y_dom::NodeKind::Text && !t.text().trim().is_empty())
    })
}

/// F91: Die erste Zeile einer Tabelle besteht nur aus `<td>`-Zellen mit fettem
/// Text, es gibt weitere Zeilen und nirgends ein `<th>`: Köpfe, die nur so
/// aussehen. Das Markup zeigt es — kein Raten, ob es Köpfe gibt.
pub(super) fn bold_header_row<'a, N: Node<'a>>(table: N) -> bool {
    let mut rows = own_descendants(table).filter(|d| d.is_element("tr"));
    let (Some(first), Some(_)) = (rows.next(), rows.next()) else {
        return false;
    };
    let cells: Vec<N> = first
        .children()
        .filter(|c| c.is_element("td") || c.is_element("th"))
        .collect();
    !cells.is_empty()
        && cells
            .iter()
            .all(|c| c.is_element("td") && bold_only_cell(*c))
}

/// F91 / HTML §4.9.5: Ein ausdrücklicher `<thead>`-Kopfabschnitt enthält
/// `<td>`-Zellen mit Text, während die Tabelle nirgends ein `<th>` hat.
fn thead_td_header_row<'a, N: Node<'a>>(table: N) -> bool {
    table.children().any(|c| {
        c.is_element("thead")
            && own_descendants(c).any(|d| {
                d.is_element("td")
                    && a11y_dom::descendants(d).any(|t| {
                        t.kind() == a11y_dom::NodeKind::Text && !t.text().trim().is_empty()
                    })
            })
    })
}

pub(super) fn table_headers<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc)
        .filter(|n| n.is_element("table") || matches!(n.attr("role"), Some("table") | Some("grid")))
    {
        // Als präsentational ausgezeichnet: keine Datentabelle. Dann dürfen
        // dort aber auch keine Kopfzellen stehen — die Auszeichnung sagt „das
        // ist keine Tabelle", die Kopfzellen sagen das Gegenteil, und die
        // Assistenztechnik bekommt widersprüchliche Angaben.
        if super::presentational(n) {
            if has_header_cell(n) {
                out.push(
                    Finding::fail(
                        "tables/presentational-with-headers",
                        pick!(locale, "The table is marked presentational but contains header cells.", "Die Tabelle ist als präsentational ausgezeichnet, enthält aber Kopfzellen."),
                    )
                    .with_severity(Severity::Medium)
                    .with_wcag(["1.3.1"])
                    .at(at(n.id())),
                );
            }
            continue;
        }

        if a11y_dom::ancestors(n).any(|a| {
            (a.is_element("table") || matches!(a.attr("role"), Some("table") | Some("grid")))
                && !super::presentational(a)
        }) {
            let in_header = a11y_dom::ancestors(n).any(|a| {
                a.is_element("th") || matches!(a.attr("role"), Some("columnheader" | "rowheader"))
            });
            let data_in_data = has_header_cell(n)
                && a11y_dom::ancestors(n).any(|a| {
                    (a.is_element("table") || matches!(a.attr("role"), Some("table" | "grid")))
                        && !super::presentational(a)
                        && has_header_cell(a)
                });
            crate::emit(
                out,
                in_header || data_in_data,
                "tables/nested",
                pick!(
                    locale,
                    "Table nested inside another table complicates screen reader navigation.",
                    "Verschachtelte Tabelle erschwert die Navigation per Screenreader.",
                ),
                Severity::Medium,
                &["1.3.1"],
                n.id(),
            );
        }

        // Ein Name macht aus einer Tabelle erst eine auffindbare Tabelle: Wer
        // sich eine Tabellenliste ausgeben lässt, sieht sonst nur „Tabelle".
        // Heuristisch, weil eine Tabelle ohne Namen nicht zwingend falsch ist
        // — deshalb Review, nicht Fail.
        // Namensquellen nach HTML-AAM („table Element Accessible Name
        // Computation"): aria-labelledby, aria-label, caption, title.
        let is_named = n.children().any(|c| c.is_element("caption"))
            || ["aria-label", "aria-labelledby", "title"]
                .iter()
                .any(|a| n.attr(a).is_some_and(|v| !v.trim().is_empty()));
        if !is_named {
            out.push(
                Finding::review(
                    "tables/name-missing",
                    pick!(
                        locale,
                        "The table has neither a <caption> nor an aria-label.",
                        "Die Tabelle hat weder <caption> noch aria-label.",
                    ),
                )
                .with_severity(Severity::Low)
                .with_wcag(["1.3.1"])
                .at(at(n.id())),
            );
        }
        // Ohne `<th>` fehlt die Kopfzeile nur einer Datentabelle mit
        // sichtbaren Köpfen (F91); eine Layouttabelle oder eine Tabelle ohne
        // Köpfe ist zulässig. Was davon vorliegt, zeigt das Markup nicht —
        // `REVIEW` (auditmysite#779).
        if !has_header_cell(n) && bold_header_row(n) {
            out.push(
                Finding::fail(
                    "tables/header-missing",
                    pick!(
                        locale,
                        "The first row only looks like a header: its cells are <td> elements with \
                         bold text, and the table has no <th> header cells.",
                        "Die erste Zeile sieht nur wie eine Kopfzeile aus: ihre Zellen sind \
                         <td> mit fettem Text, und die Tabelle hat keine <th>-Kopfzellen.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["1.3.1"])
                .at(at(n.id())),
            );
        } else if !has_header_cell(n) && thead_td_header_row(n) {
            out.push(
                Finding::fail(
                    "tables/header-missing",
                    pick!(
                        locale,
                        "The table has a <thead> section with <td> cells instead of <th> header cells.",
                        "Die Tabelle hat einen <thead>-Abschnitt mit <td>- statt <th>-Kopfzellen.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["1.3.1"])
                .at(at(n.id())),
            );
        } else if !has_header_cell(n) {
            out.push(
                Finding::review(
                    "tables/header-missing",
                    pick!(
                        locale,
                        "The table has no <th> header cells.",
                        "Die Tabelle hat keine <th>-Kopfzellen.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["1.3.1"])
                .at(at(n.id())),
            );
        }
    }
}
