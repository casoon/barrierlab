//! Links- und Zeigerregeln nach WCAG 2.2 (2.1.1, 2.4.8, 4.1.2), dem
//! HTML-Standard (`<a>` ohne `href`) und WAI-ARIA 1.2 (`aria-current`).
//!
//! Portiert aus auditmysite (`click_handlers`, `fake_navigation_link`,
//! `location`; casoon/barrierlab#18). auditmysite ist der Vergleichspunkt,
//! nicht die Norm — Abweichungen stehen an der jeweiligen Stelle und im
//! CHANGELOG.
//!
//! Sichtbar ist nur das Inline-Attribut `onclick`. Ein per
//! `addEventListener` angehängter Handler steht nicht im Markup; dafür gibt es
//! auf dem Rendering-Tier `keyboard/pointer-only`, das `cursor: pointer`
//! auswertet.

use a11y_dom::{Document, Node, NodeId, ancestors, descendants, elements};
use a11y_report::{Finding, Location, Severity};

use crate::locale::{Locale, pick};
use crate::structure::{explicit_role, per_tab_reachable};

fn at(id: NodeId) -> Location {
    crate::node_loc(id)
}

/// Rollen, die ein Element bedienbar machen. Dieselbe Menge wie in
/// auditmysite.
const INTERACTIVE_ROLES: &[&str] = &[
    "button",
    "link",
    "checkbox",
    "radio",
    "switch",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "tab",
    "option",
    "treeitem",
];

fn in_tab_order<'a, N: Node<'a>>(n: N) -> bool {
    n.attr("tabindex")
        .and_then(|t| t.trim().parse::<i64>().ok())
        .is_some_and(|t| t >= 0)
}

// --- keyboard/click-handler-not-focusable -----------------------------------

/// Ein Inline-`onclick` an einem Element, das weder von sich aus noch über
/// Rolle und `tabindex` bedienbar ist.
///
/// Die Elemente sind die aus auditmysite, dazu `<a>` ohne `href`: Nach dem
/// HTML-Standard ist das kein Link, sondern ein Platzhalter — nicht
/// fokussierbar, ohne Rolle. auditmysite meldet es als
/// `fake_navigation_link`, obwohl es gar nicht als Link angesagt wird.
pub(crate) fn click_without_keyboard<'a, N: Node<'a>>(n: N) -> bool {
    let not_interactive = matches!(
        n.local_name(),
        "div" | "span" | "p" | "li" | "section" | "article"
    ) || (n.is_element("a") && !n.has_attr("href"));
    n.has_attr("onclick")
        && not_interactive
        && !explicit_role(n).is_some_and(|r| INTERACTIVE_ROLES.contains(&r))
        && !in_tab_order(n)
}

/// 2.1.1: Klickbar, aber per Tastatur weder erreichbar noch auslösbar.
///
/// Steckt ein per Tab erreichbares Element darin, fängt der Handler meist
/// nur dessen Klick ab (eine Karte um ihren Link) — dann ist die Funktion per
/// Tastatur da, und der Befund ist `REVIEW` statt Verstoß (auditmysite#779).
pub(crate) fn click_handler<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc).filter(|n| click_without_keyboard(*n)) {
        let text = pick!(
            locale,
            "This element has an onclick handler but is neither a control nor in the tab \
             order; keyboard users cannot trigger it.",
            "Das Element hat einen onclick-Handler, ist aber weder Bedienelement noch in \
             der Tabfolge; per Tastatur lässt es sich nicht auslösen.",
        );
        let f = if descendants(n).any(per_tab_reachable) {
            Finding::review("keyboard/click-handler-not-focusable", text)
        } else {
            Finding::fail("keyboard/click-handler-not-focusable", text)
        };
        out.push(
            f.with_severity(Severity::High)
                .with_wcag(["2.1.1"])
                .at(at(n.id())),
        );
    }
}

// --- links/used-as-button ----------------------------------------------------

/// Ein `href`, das nirgendwohin führt: leer, nur `#` oder eine
/// `javascript:`-Adresse.
fn leads_nowhere(href: &str) -> bool {
    let href = href.trim();
    href.is_empty()
        || href == "#"
        || href
            .get(..11)
            .is_some_and(|s| s.eq_ignore_ascii_case("javascript:"))
}

/// 4.1.2: Ein Link, der eine Aktion auslöst statt zu navigieren. Angesagt
/// wird „Link", die Leertaste löst ihn nicht aus. `REVIEW`: Ob der Handler
/// doch navigiert, zeigt das Markup nicht (auditmysite#779).
///
/// Beleg aus echten Seiten: Der Aufruf der Consent-Einstellungen
/// (`<a href="#" onclick="UC_UI_recall();">`, wetter.com) und
/// `<a href="#" onclick="location.reload(true);">` (craigslist.org).
pub(crate) fn used_as_button<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        let Some(href) = n.attr("href") else {
            continue;
        };
        if n.is_element("a")
            && n.has_attr("onclick")
            && leads_nowhere(href)
            && explicit_role(n) != Some("button")
        {
            out.push(
                Finding::review(
                    "links/used-as-button",
                    pick!(
                        locale,
                        "This link has no real target and triggers an action via onclick. It is \
                         announced as a link and does not respond to the Space key; use a \
                         <button>.",
                        "Der Link hat kein echtes Ziel und löst per onclick eine Aktion aus. \
                         Angesagt wird er als Link, auf die Leertaste reagiert er nicht; ein \
                         <button> gehört hierher.",
                    ),
                )
                .with_severity(Severity::Low)
                .with_wcag(["4.1.2"])
                .at(at(n.id())),
            );
        }
    }
}

// --- navigation/location-missing --------------------------------------------

fn is_navigation<'a, N: Node<'a>>(n: N) -> bool {
    n.is_element("nav") || explicit_role(n) == Some("navigation")
}

/// 2.4.8 (AAA): Die Seite hat eine Navigation, zeigt aber weder einen
/// Brotkrumenpfad noch die aktuelle Seite mit `aria-current="page"` an.
///
/// `REVIEW` statt auditmysites Verstoß: 2.4.8 lässt sich auch mit Titel,
/// Überschriften oder einer Sitemap erfüllen, und auf einer Startseite ist der
/// Ort selbsterklärend. Der Brotkrumenpfad wird wie in auditmysite am Wort
/// für den Pfad im `aria-label` der Navigation erkannt; `aria-current="true"` zählt nicht,
/// weil es auch Karussellpunkte markiert (t-online.de). Beleg: Die Startseiten
/// von spiegel.de, zeit.de und tagesschau.de lösen den Hinweis aus, die
/// Unterseiten von gov.uk und bundesregierung.de mit Brotkrumenpfad nicht.
pub(crate) fn location<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let with_navigation =
        elements(doc).any(|n| n.is_element("a") && ancestors(n).any(is_navigation));
    let place_shown = elements(doc).any(|n| {
        n.attr("aria-current")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("page"))
            || n.attr("aria-label").is_some_and(|label| {
                let name = crate::names::lower(label.trim());
                name.contains("breadcrumb")
                    || (is_navigation(n)
                        && matches!(
                            name.as_str(),
                            "brotkrumen"
                                | "brotkrumennavigation"
                                | "brotkrumen-navigation"
                                | "fil d’ariane"
                                | "fil d'ariane"
                                | "migas de pan"
                        ))
            })
    });
    if with_navigation && !place_shown {
        out.push(
            Finding::review(
                "navigation/location-missing",
                pick!(
                    locale,
                    "The page has navigation but neither a breadcrumb trail nor a link marked \
                     aria-current=\"page\". Check that users can tell where they are in the site.",
                    "Die Seite hat eine Navigation, aber weder einen Brotkrumenpfad noch einen \
                     mit aria-current=\"page\" ausgezeichneten Link. Prüfen, ob erkennbar ist, \
                     wo man sich auf der Website befindet.",
                ),
            )
            .with_severity(Severity::Low)
            .with_wcag(["2.4.8"])
            .at(at(doc.root().id())),
        );
    }
}

fn eq_norm_ws(a: &str, b: &str) -> bool {
    let mut ia = a.split_whitespace();
    let mut ib = b.split_whitespace();
    loop {
        match (ia.next(), ib.next()) {
            (Some(x), Some(y)) if x.eq_ignore_ascii_case(y) => continue,
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// Gebündelte Tier-1-Linkprüfungen im AccessibilityTree-Durchlauf:
/// `links/image-alt-duplicates-text` (H2), `links/adjacent-same-href` (H2),
/// `links/invalid-href` (`#` / `javascript:`), `links/role-button`.
pub(crate) fn link_checks<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if n.is_element("a")
            && let Some(href) = n.attr("href").map(str::trim)
        {
            let link_text = a11y_dom::subtree_text(n);
            if !link_text.trim().is_empty()
                && descendants(n).any(|d| {
                    d.is_element("img")
                        && !crate::structure::presentational(d)
                        && d.attr("alt")
                            .is_some_and(|a| !a.trim().is_empty() && eq_norm_ws(a, &link_text))
                })
            {
                crate::emit(
                    out,
                    true,
                    "links/image-alt-duplicates-text",
                    pick!(
                        locale,
                        "Image alt repeats the link text; set alt=\"\" on the image (H2).",
                        "Das Bild-alt wiederholt den Linktext; alt=\"\" am Bild setzen (H2).",
                    ),
                    Severity::Medium,
                    &["1.1.1", "2.4.4"],
                    n.id(),
                );
            }
            if explicit_role(n) == Some("button") {
                if !n.has_attr("onkeydown") && !n.has_attr("onkeyup") && !n.has_attr("onkeypress") {
                    crate::emit(
                        out,
                        false,
                        "links/role-button",
                        pick!(
                            locale,
                            "Link with role=\"button\" does not activate on Space without script; prefer <button>.",
                            "Link mit role=\"button\" reagiert ohne Skript nicht auf Leertaste; besser <button>.",
                        ),
                        Severity::Medium,
                        &["2.1.1", "4.1.2"],
                        n.id(),
                    );
                }
            } else if !n.has_attr("onclick")
                && (href == "#"
                    || href
                        .get(..11)
                        .is_some_and(|s| s.eq_ignore_ascii_case("javascript:")))
            {
                let is_js = href != "#";
                crate::emit(
                    out,
                    is_js,
                    "links/invalid-href",
                    pick!(
                        locale,
                        "Link uses href=\"#\" or javascript:; use a real URL or <button>.",
                        "Link nutzt href=\"#\" oder javascript:; echte URL oder <button> verwenden.",
                    ),
                    if is_js {
                        Severity::Medium
                    } else {
                        Severity::Low
                    },
                    &["2.1.1", "4.1.2"],
                    n.id(),
                );
            }
        }
        let mut prev_href: Option<&str> = None;
        for child in n.children() {
            match child.kind() {
                a11y_dom::NodeKind::Text if child.text().trim().is_empty() => continue,
                a11y_dom::NodeKind::Element
                    if child.is_element("a")
                        && child
                            .attr("href")
                            .is_some_and(|h| !h.trim().is_empty() && h.trim() != "#") =>
                {
                    let href = child.attr("href").unwrap().trim();
                    if prev_href == Some(href) {
                        crate::emit(
                            out,
                            false,
                            "links/adjacent-same-href",
                            pick!(
                                locale,
                                "Adjacent links share the same destination; combine them (H2).",
                                "Benachbarte Links zeigen auf dasselbe Ziel; zusammenfassen (H2).",
                            ),
                            Severity::Low,
                            &["2.4.4"],
                            child.id(),
                        );
                    }
                    prev_href = Some(href);
                }
                _ => prev_href = None,
            }
        }
    }
}
