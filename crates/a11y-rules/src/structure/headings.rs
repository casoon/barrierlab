//! Überschriften und der strukturelle Namensbezug über `aria-labelledby`.

use std::collections::HashMap;

use a11y_dom::{
    Document, Node, NodeId, ScopedId, ancestors, elements, has_text, scoped_id,
    self_and_descendants,
};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, pick, tr};

use super::landmarks::{is_document_wide, is_landmark, modal_open, skip_link_present};
use super::{at, explicit_role, presentational};

pub(super) fn heading_level(tag: &str) -> Option<u8> {
    let b = tag.as_bytes();
    (b.len() == 2 && b[0] == b'h' && b[1].is_ascii_digit() && (b'1'..=b'6').contains(&b[1]))
        .then(|| b[1] - b'0')
}

/// Ob eine Überschrift leer ist — entschieden allein aus der Struktur.
///
/// „Leer" hieß bis 0.10.0: kein Text im Teilbaum und kein `aria-label`. Das
/// übersah zwei Wege, auf denen eine Überschrift sehr wohl einen Namen trägt —
/// `aria-labelledby` und ein Bild mit Alternativtext. Eine Überschrift, die aus
/// einem beschrifteten Logo besteht, ist keine leere Überschrift, und der
/// Befund dagegen war schlicht falsch.
///
/// Der Accessible Name wäre die genauere Auskunft, aber er ist Tier 2. Diese
/// Regel gilt Tier 1 und nähert ihn deshalb strukturell an: Sie fragt nicht,
/// *wie* der Name lautet, sondern ob überhaupt einer gestiftet wird.
///
/// Seit ACT ffd0e9 genauer: `aria-labelledby` zählt nur, wenn ein Ziel Text
/// trägt (accname 1.2, 2B: ein leeres Ergebnis fällt auf den Inhalt zurück),
/// das `alt` eines Bildes mit wirksamer `role="presentation"` nicht (2D).
/// Versteckter Inhalt fehlt in der Sicht der Regel ohnehin (2A).
pub(super) fn heading_naming<'a, N: Node<'a>>(n: N, ids: &HashMap<ScopedId<'a>, N>) -> Naming {
    // Ein leeres `aria-label` stiftet keinen Namen (accname 1.2, 2D).
    if n.attr("aria-label").is_some_and(|v| !v.trim().is_empty()) || content_names(n, ids) {
        return Naming::Named;
    }
    labelledby(n, ids)
}

/// Was `aria-labelledby` zum Namen beiträgt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Naming {
    /// Ein Ziel trägt Text.
    Named,
    /// Kein Attribut, oder alle Ziele sind da und leer (accname 1.2, 2B).
    Empty,
    /// Ein Ziel fehlt in der Sicht der Regel: Es ist versteckt — dann zählt
    /// sein Text nach accname trotzdem — oder es gibt die ID nicht
    /// (`aria/reference-missing`). Eine Regel auf Tier 1 sieht nur die
    /// Sicht ohne Verstecktes und kann beides nicht unterscheiden.
    Unknown,
}

/// Ob die Verweise in `aria-labelledby` auf ein Element mit Text zeigen —
/// Text, ein `aria-label` oder ein Bild mit `alt` darin.
pub(crate) fn labelledby<'a, N: Node<'a>>(n: N, ids: &HashMap<ScopedId<'a>, N>) -> Naming {
    let filled = |d: N, a: &str| d.attr(a).is_some_and(|v| !v.trim().is_empty());
    let mut state = Naming::Empty;
    for t in n.attr("aria-labelledby").unwrap_or("").split_whitespace() {
        match ids.get(&scoped_id(n, t)) {
            Some(r)
                if has_text(*r)
                    || self_and_descendants(*r).any(|d| {
                        filled(d, "aria-label") || (d.is_element("img") && filled(d, "alt"))
                    }) =>
            {
                return Naming::Named;
            }
            Some(_) => {}
            None => state = Naming::Unknown,
        }
    }
    state
}

/// Ob der Inhalt unterhalb von `n` einen Namen stiftet (accname 1.2, 2F):
/// Text, ein benanntes Kind oder ein Bild mit `alt`. Ein Kind mit einem
/// Verweis, der nicht aufzulösen ist, zählt als benannt.
pub(super) fn content_names<'a, N: Node<'a>>(n: N, ids: &HashMap<ScopedId<'a>, N>) -> bool {
    let mut stack: Vec<N> = n.children().collect();
    while let Some(c) = stack.pop() {
        match c.kind() {
            a11y_dom::NodeKind::Text => {
                if !c.text().trim().is_empty() {
                    return true;
                }
            }
            a11y_dom::NodeKind::Element => {
                if c.attr("aria-label").is_some_and(|v| !v.trim().is_empty())
                    || labelledby(c, ids) != Naming::Empty
                    || (c.attr("alt").is_some_and(|v| !v.trim().is_empty()) && !presentational(c))
                {
                    return true;
                }
                stack.extend(c.children());
            }
        }
    }
    false
}

/// Die Überschriftenebene: `h1`–`h6` nach HTML-AAM, `role="heading"` mit
/// `aria-level` (WAI-ARIA 1.2: ohne Angabe Ebene 2). Eine andere explizite
/// Rolle nimmt einem `hN` die Überschrift (`<h2 role="tab">`).
pub(super) fn heading_level_of<'a, N: Node<'a>>(n: N) -> Option<u8> {
    // Eine verworfene `role="none"` lässt die implizite Rolle stehen
    // ([`presentational`]).
    let role =
        explicit_role(n).filter(|r| !matches!(*r, "none" | "presentation") || presentational(n));
    match role {
        Some("heading") => Some(
            n.attr("aria-level")
                .and_then(|v| v.trim().parse::<u8>().ok())
                .filter(|l| *l >= 1)
                .or_else(|| heading_level(n.local_name()))
                .unwrap_or(2),
        ),
        Some(_) => None,
        None => heading_level(n.local_name()),
    }
}

pub(super) fn headings<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let mut last = 0u8;
    let mut any = false;
    let mut h1s: Vec<NodeId> = Vec::new();
    let ids = crate::forms::id_index(doc);

    for n in elements(doc) {
        let Some(level) = heading_level_of(n) else {
            continue;
        };
        any = true;
        if level == 1 {
            h1s.push(n.id());
        }
        let empty = match heading_naming(n, &ids) {
            Naming::Named => None,
            Naming::Empty => Some(Finding::fail(
                "headings/empty",
                pick!(
                    locale,
                    "The heading has no text.",
                    "Die Überschrift hat keinen Text.",
                ),
            )),
            Naming::Unknown => Some(Finding::review(
                "headings/empty",
                pick!(
                    locale,
                    "The heading has no text of its own; its aria-labelledby points to an \
                     element that is hidden or does not exist.",
                    "Die Überschrift hat keinen eigenen Text; ihr aria-labelledby zeigt auf ein \
                     verstecktes oder nicht vorhandenes Element.",
                ),
            )),
        };
        if let Some(f) = empty {
            out.push(
                f.with_severity(Severity::Medium)
                    .with_wcag(["1.3.1", "2.4.6"])
                    .at(at(n.id())),
            );
        }
        // Eine übersprungene Ebene ist kein Verstoß: 1.3.1 verlangt, dass die
        // Überschriften als solche bestimmbar sind, nicht, dass ihre Ebenen
        // lückenlos aufeinander folgen (G141 ist Empfehlung, axe
        // `heading-order` Best Practice). Deshalb ohne Kriterium.
        if last > 0 && level > last + 1 {
            out.push(
                Finding::best_practice(
                    "headings/skip-level",
                    tr!(
                        locale,
                        "The outline skips from h{last} to h{level}.",
                        "Die Gliederung springt von h{last} auf h{level}."
                    ),
                )
                .with_severity(Severity::Medium)
                .at(at(n.id())),
            );
        }
        last = level;
    }

    // Gar keine Überschrift ist für sich kein Verstoß gegen 2.4.1: Eine
    // main-Landmark (ARIA11) und ein Sprunglink (G1) überspringen
    // wiederholte Blöcke genauso, jede Technik reicht allein. Gemeldet wird
    // deshalb nur, wenn keiner der drei Mechanismen da ist — als Verstoß,
    // wenn Navigation oder Kopfbereich als Landmark ausgezeichnet sind (die
    // Blöcke, die Understanding 2.4.1 als wiederholt nennt), sonst als
    // Hinweis: Ob sich Blöcke über mehrere Seiten wiederholen, zeigt ein
    // einzelnes Dokument nicht (auditmysite#779). Gezählt wird auch
    // `role="heading"`. Hinter einem offenen Dialog fehlen die Mechanismen
    // für den Moment der Messung, nicht für die Seite (auditmysite#709).
    let heading = any || elements(doc).any(|n| explicit_role(n) == Some("heading"));
    let main = elements(doc).any(|n| is_landmark(n, "main", "main"));
    if !heading && !main && !skip_link_present(doc) {
        let repeated = elements(doc).any(|n| {
            is_landmark(n, "nav", "navigation")
                || (is_landmark(n, "header", "banner")
                    && (n.attr("role").is_some() || is_document_wide(n)))
        }) || {
            let mut saw_aside = false;
            elements(doc).any(|n| {
                if is_landmark(n, "aside", "complementary") {
                    saw_aside = true;
                    false
                } else {
                    saw_aside
                        && n.is_element("p")
                        && has_text(n)
                        && !ancestors(n).any(|a| is_landmark(a, "aside", "complementary"))
                }
            })
        };
        // Ein Bedienelement, dessen Wirkung erst ein Skript festlegt, kann den
        // Block ausblenden oder überspringen (ACT cf77f2, Passed Examples mit
        // `onclick`); ob es das tut, zeigt das Markup nicht.
        let scripted = elements(doc).any(|n| {
            n.has_attr("onclick")
                || (n.is_element("button") && !ancestors(n).any(|a| a.is_element("form")))
        });
        let f = if modal_open(doc) {
            Finding::review(
                "headings/none",
                pick!(
                    locale,
                    "No headings reachable while a dialog is open; check the page with the dialog closed.",
                    "Keine Überschriften erreichbar, solange ein Dialog offen ist; die Seite mit geschlossenem Dialog prüfen.",
                ),
            )
            .with_severity(Severity::Low)
        } else if repeated && !scripted {
            Finding::fail(
                "headings/none",
                pick!(
                    locale,
                    "Navigation or header blocks have no way to be bypassed: no headings, no main landmark, no skip link.",
                    "Navigation oder Kopfbereich lassen sich nicht überspringen: keine Überschriften, keine main-Landmark, kein Sprunglink.",
                ),
            )
            .with_severity(Severity::Medium)
        } else {
            Finding::review(
                "headings/none",
                pick!(
                    locale,
                    "No headings, no main landmark and no skip link; if blocks repeat across pages, nothing bypasses them.",
                    "Keine Überschriften, keine main-Landmark und kein Sprunglink; wiederholen sich Blöcke über mehrere Seiten, überspringt sie nichts.",
                ),
            )
            .with_severity(Severity::Low)
        };
        out.push(f.with_wcag(["2.4.1"]).at(at(doc.root().id())));
    }

    // Eine fehlende h1 belegt keinen Verstoß: Eine korrekt ausgezeichnete h2
    // ist als Überschrift bestimmbar (1.3.1), und WCAG verlangt keine
    // bestimmte Ebene. Best Practice ohne Kriterium, wie axe
    // `page-has-heading-one` (auditmysite#779).
    if any && h1s.is_empty() {
        out.push(
            Finding::best_practice(
                "headings/h1-missing",
                pick!(
                    locale,
                    "The document has no h1 heading.",
                    "Das Dokument hat keine h1-Überschrift.",
                ),
            )
            .with_severity(Severity::Medium),
        );
    }

    // Mehrere h1 sind in HTML zulässig und je nach Gliederung sogar richtig.
    // Meist sind sie es nicht — das ist eine Erwartung, kein Verstoß, also
    // REVIEW. Der Befund zeigt auf die zweite, die überzählige.
    if h1s.len() > 1 {
        crate::emit(
            out,
            false,
            "headings/h1-multiple",
            &tr!(
                locale,
                "The document has {} h1 headings.",
                "Das Dokument hat {} h1-Überschriften.",
                h1s.len()
            ),
            Severity::Low,
            &["1.3.1"],
            h1s[1],
        );
    }
}
