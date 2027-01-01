//! Tastatur: `tabindex` und versteckt Fokussierbares.

use a11y_dom::{Document, Node, ancestors, elements};
use a11y_report::{Evidence, Finding, Severity};

use crate::locale::{Locale, pick, tr};

use super::at;

pub(super) fn tabindex<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if let Some(value) = n
            .attr("tabindex")
            .and_then(|r| r.trim().parse::<i32>().ok())
            && value > 0
        {
            // Ein positiver tabindex verletzt 2.4.3 erst, wenn die entstehende
            // Reihenfolge Sinn oder Bedienung bricht (F44) — das zeigt das Markup
            // nicht. Deshalb `REVIEW` (auditmysite#779).
            out.push(
                Finding::review(
                    "keyboard/positive-tabindex",
                    tr!(
                        locale,
                        "tabindex=\"{value}\" breaks the natural tab order.",
                        "tabindex=\"{value}\" bricht die natürliche Tabreihenfolge."
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["2.4.3"])
                .at(at(n.id())),
            );
        }
        if n.attr("accesskey").is_some_and(|v| !v.trim().is_empty()) {
            crate::emit(
                out,
                false,
                "keyboard/accesskey-used",
                pick!(
                    locale,
                    "The accesskey attribute can conflict with browser or assistive technology shortcuts.",
                    "Das accesskey-Attribut kann mit Kürzeln von Browser oder Assistenztechnik kollidieren.",
                ),
                Severity::Low,
                &["2.1.4"],
                n.id(),
            );
        }
        if let Some(handler) = n.attr("onblur")
            && per_tab_reachable(n)
            && !std::iter::once(n)
                .chain(ancestors(n))
                .any(|a| a.has_attr("inert"))
        {
            let compact: String = handler.chars().filter(|c| !c.is_whitespace()).collect();
            let has_escape = std::iter::once(n).chain(ancestors(n)).any(|a| {
                a.has_attr("onkeydown") || a.has_attr("onkeyup") || a.has_attr("onkeypress")
            });
            let trap = compact.contains(".focus(") && !has_escape;
            crate::emit(
                out,
                trap,
                "keyboard/blur-trap",
                if trap {
                    pick!(
                        locale,
                        "The onblur handler calls focus() without a keyboard exit, trapping focus.",
                        "Der onblur-Handler ruft focus() ohne Tastatur-Ausstieg auf und fängt den Fokus ein.",
                    )
                } else {
                    pick!(
                        locale,
                        "This focusable element has an onblur handler; check that focus can leave by keyboard.",
                        "Dieses fokussierbare Element hat einen onblur-Handler; prüfen, dass der Fokus per Tastatur verlassen werden kann.",
                    )
                },
                if trap {
                    Severity::Critical
                } else {
                    Severity::High
                },
                &["2.1.2"],
                n.id(),
            );
        }
    }
}

/// Ob die Tabtaste dieses Element erreicht: nativ fokussierbar, editierbar
/// (`contenteditable`) oder mit `tabindex` ≥ 0, und nicht per
/// `tabindex="-1"` oder `disabled` ausgenommen.
/// `inert` und Nicht-Dargestelltes prüft der Aufrufer.
pub fn per_tab_reachable<'a, N: Node<'a>>(n: N) -> bool {
    // Ein inaktives Formularfeld ist nie fokussierbar, auch mit `tabindex`.
    if disabled_control(n) {
        return false;
    }
    let tabindex = n
        .attr("tabindex")
        .and_then(|t| t.trim().parse::<i32>().ok());
    if let Some(t) = tabindex {
        return t >= 0;
    }
    let native = match n.local_name() {
        "a" | "area" => n.has_attr("href"),
        "input" => !n
            .attr("type")
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("hidden")),
        "button" | "select" | "textarea" | "summary" | "iframe" => true,
        "audio" | "video" => n.has_attr("controls"),
        _ => false,
    };
    native
        || n.attr("contenteditable").is_some_and(|v| {
            ["", "true", "plaintext-only"]
                .iter()
                .any(|s| v.eq_ignore_ascii_case(s))
        })
}

/// HTML „actually disabled": `disabled` am Formularelement selbst oder an einem
/// `fieldset` darüber, außer in dessen erster `legend`. An einem Link ist
/// `disabled` wirkungslos, er bleibt per Tab erreichbar.
fn disabled_control<'a, N: Node<'a>>(n: N) -> bool {
    if !matches!(
        n.local_name(),
        "button" | "input" | "select" | "textarea" | "fieldset"
    ) {
        return false;
    }
    if n.has_attr("disabled") {
        return true;
    }
    let mut child = n;
    for a in ancestors(n) {
        if a.is_element("fieldset")
            && a.has_attr("disabled")
            && a.children()
                .find(|c| c.is_element("legend"))
                .is_none_or(|legend| legend.id() != child.id())
        {
            return true;
        }
        child = a;
    }
    false
}

/// Fokussierbar und zugleich vor dem Accessibility-Tree versteckt — Nutzer
/// landen mit der Tabtaste auf etwas, das ihnen nicht angesagt wird.
///
/// `aria-hidden` wirkt auf den ganzen Teilbaum. Geprüft wird deshalb jedes
/// fokussierbare Element darunter, nicht nur das, das das Attribut trägt —
/// der übliche Fall ist ein versteckter Container voller Links. Ausgenommen
/// ist, was `inert` ist oder per `tabindex="-1"` aus der Tabfolge genommen
/// wurde: So wird ein versteckter Bereich richtig gebaut. Nicht Dargestelltes
/// fehlt in der Sicht dieser Regel ohnehin (`Scope::Rendered`).
///
/// Hinter einem offenen Modal (`<dialog open>` oder `aria-modal="true"`) ist
/// `aria-hidden` auf dem Hintergrund richtig, wenn der Fokus im Dialog bleibt
/// (ARIA-Dialogmuster). Ob er bleibt, zeigt nur die laufende Seite; statisch
/// entscheidbar ist es nicht. Fokussierbares *außerhalb* des Modals ist dann
/// ein Befund zum Prüfen mit Verweis auf das Modal, kein Verstoß. Innerhalb des
/// Modals bleibt `aria-hidden` auf Fokussierbarem ein Verstoß. Ein Host mit
/// Browser löst den Befund auf, indem er die Fokusführung misst
/// (casoon/barrierlab#90).
pub(super) fn hidden_focusable<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let modals: Vec<_> = elements(doc)
        .filter(|n| {
            (n.is_element("dialog") && n.has_attr("open"))
                || n.attr("aria-modal")
                    .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        })
        .collect();
    for n in elements(doc) {
        let with_ancestors = || std::iter::once(n).chain(ancestors(n));
        if !with_ancestors().any(|a| a.attr("aria-hidden") == Some("true"))
            || with_ancestors().any(|a| a.has_attr("inert"))
        {
            continue;
        }
        if !per_tab_reachable(n) {
            continue;
        }
        let inside_modal = modals
            .iter()
            .any(|m| with_ancestors().any(|a| a.id() == m.id()));
        let finding = match (inside_modal, modals.first()) {
            (false, Some(modal)) => Finding::review(
                "keyboard/hidden-focusable",
                pick!(
                    locale,
                    "The element is focusable and hidden with aria-hidden behind an open modal dialog; whether focus stays inside the dialog is not decidable without a browser.",
                    "Das Element ist fokussierbar und hinter einem offenen modalen Dialog per aria-hidden versteckt; ob der Fokus im Dialog bleibt, ist ohne Browser nicht entscheidbar.",
                ),
            )
            .add_evidence(
                Evidence::new("dom")
                    .with_field("open_modal")
                    .with_value(modal.id().to_string()),
            ),
            _ => Finding::fail(
                "keyboard/hidden-focusable",
                pick!(
                    locale,
                    "The element is focusable but hidden with aria-hidden, on itself or an ancestor.",
                    "Das Element ist fokussierbar, aber per aria-hidden versteckt, selbst oder über einen Vorfahren.",
                ),
            ),
        };
        out.push(
            finding
                .with_severity(Severity::High)
                .with_wcag(["1.3.1", "4.1.2"])
                .at(at(n.id())),
        );
    }
}
