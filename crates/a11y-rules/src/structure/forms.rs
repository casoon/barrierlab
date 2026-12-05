//! Formulare: Label-Zuordnung.

use std::collections::HashSet;

use a11y_dom::{Document, Node, ScopedId, closest, elements, scoped_id};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, pick};

use super::at;

/// Die Label-Zuordnung ist vollständig strukturell entscheidbar: `label[for]`,
/// verschachteltes `<label>`, `aria-label`, `aria-labelledby`, `title`. Dafür
/// braucht es keine Accessible-Name-Berechnung.
pub(super) fn form_labels<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let label_targets: HashSet<ScopedId> = elements(doc)
        .filter(|n| n.is_element("label"))
        .filter_map(|n| n.attr("for").map(|f| scoped_id(n, f)))
        .collect();

    for n in elements(doc) {
        let tag = n.local_name();
        if !matches!(tag, "input" | "select" | "textarea") {
            continue;
        }
        let ty = n.attr("type").unwrap_or("text").to_ascii_lowercase();
        if matches!(
            ty.as_str(),
            "hidden" | "submit" | "button" | "reset" | "image"
        ) {
            continue;
        }
        // Ein deaktiviertes Feld mit `role="none"` ist kein Formularfeld: Es
        // ist nicht fokussierbar, die Rolle greift (WAI-ARIA 1.2,
        // „Presentational Roles Conflict Resolution"; ACT e086e5).
        if crate::aria::presentation_applies(n) {
            continue;
        }

        let aria_named = n.attr("aria-label").is_some_and(|v| !v.trim().is_empty())
            || n.has_attr("aria-labelledby");
        let for_labelled = n
            .attr("id")
            .is_some_and(|id| label_targets.contains(&scoped_id(n, id)));
        let wrapped = closest(n, "label").is_some();
        let titled = n.attr("title").is_some_and(|v| !v.trim().is_empty());
        // Ein Platzhalter stiftet nach HTML-AAM den Namen (ACT e086e5 besteht
        // damit); ein Feld mit ihm ist nicht unbeschriftet, sondern ein Fall
        // für `forms/placeholder-as-label` (auditmysite#779).
        let placeholder = n.attr("placeholder").is_some_and(|v| !v.trim().is_empty());

        if !(aria_named || for_labelled || wrapped || titled || placeholder) {
            out.push(
                Finding::fail(
                    "forms/label-missing",
                    pick!(
                        locale,
                        "The input has no label.",
                        "Das Eingabefeld hat kein Label."
                    ),
                )
                .with_severity(Severity::Critical)
                .with_wcag(["1.3.1", "3.3.2", "4.1.2"])
                .at(at(n.id())),
            );
        } else if placeholder && !n.has_attr("aria-labelledby") && !for_labelled && !wrapped {
            // `aria-label` ist nicht sichtbar: Neben ihm bleibt der Platzhalter
            // die einzige sichtbare Beschriftung (3.3.2).
            // Der Platzhalter ist sichtbar, solange das Feld leer ist, und
            // stiftet den Namen; 3.3.2 ist damit nicht sicher verletzt. Ob er
            // als Beschriftung genügt, ist eine Frage an den Prüfer
            // (auditmysite#779).
            out.push(
                Finding::review(
                    "forms/placeholder-as-label",
                    pick!(
                        locale,
                        "The field uses the placeholder instead of a label.",
                        "Das Feld nutzt den Platzhalter anstelle eines Labels.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["3.3.2"])
                .at(at(n.id())),
            );
        }
    }
}
