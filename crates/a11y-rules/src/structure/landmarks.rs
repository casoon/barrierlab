//! Landmarks und Sprunglink.

use std::collections::HashMap;

use a11y_dom::{Document, Node, ScopedId, elements, scoped_id, subtree_text};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, pick, tr};

use super::at;

/// Ob dieser Knoten eine Landmark der gesuchten Art ist.
///
/// Die Rolle zählt vor dem Tag: `<div role="main">` ist eine Main-Landmark,
/// `<main role="presentation">` ist keine.
pub(super) fn is_landmark<'a, N: Node<'a>>(n: N, tag: &str, role: &str) -> bool {
    match n.attr("role").map(str::trim) {
        Some(r) => r.split_whitespace().any(|x| x.eq_ignore_ascii_case(role)),
        None => n.is_element(tag),
    }
}

/// `<header>` und `<footer>` sind nur dann banner bzw. contentinfo, wenn sie
/// nicht in einem Sectioning-Element stecken — ein `<footer>` in einem
/// `<article>` gehört zu diesem Artikel, nicht zum Dokument. Ein `<div>`
/// dazwischen disqualifiziert dagegen nicht.
pub(super) const SECTIONING: &[&str] = &["article", "aside", "main", "nav", "section"];

/// Dieselbe Grenze über die Rolle (HTML-AAM, `header`/`footer`): Ein
/// `<div role="main">` schließt ein `<header>` genauso ein wie ein `<main>`.
/// Beleg: auditmysite#639.
pub(super) const SECTIONING_ROLES: &[&str] =
    &["article", "complementary", "main", "navigation", "region"];

pub(crate) fn is_document_wide<'a, N: Node<'a>>(n: N) -> bool {
    a11y_dom::ancestors(n).all(|a| {
        !SECTIONING.contains(&a.local_name())
            && !a.attr("role").is_some_and(|r| {
                r.split_whitespace()
                    .next()
                    .is_some_and(|x| SECTIONING_ROLES.iter().any(|s| x.eq_ignore_ascii_case(s)))
            })
    })
}

/// Ob ein Dialog offen ist: ein dargestelltes `role="dialog"`/`"alertdialog"`
/// oder ein `<dialog open>`. Solange er offen ist, blenden Seiten den Rest oft
/// aus (`aria-hidden` oder `inert`) — die Landmarks fehlen dann für den
/// Moment, nicht für die Seite. `aria-modal` ist keine Voraussetzung: Der
/// Consent-Dialog von administracion.gob.es trägt es nicht und blendet
/// `<main>` trotzdem aus (auditmysite#709). Die Sicht der Regel enthält nur
/// Dargestelltes; ein per Stil geschlossener Dialog zählt bei Hosts mit
/// Stilen also nicht.
pub(super) fn modal_open<D: Document>(doc: &D) -> bool {
    elements(doc).any(|n| {
        let dialog_role = n.attr("role").is_some_and(|r| {
            r.split_whitespace().next().is_some_and(|x| {
                x.eq_ignore_ascii_case("dialog") || x.eq_ignore_ascii_case("alertdialog")
            })
        });
        dialog_role || (n.is_element("dialog") && n.has_attr("open"))
    })
}

/// Ob im `<body>` etwas steht, das in eine Landmark gehören könnte: Text
/// oder ein ersetztes bzw. Bedienelement. Die Sicht der Regel enthält nur,
/// was im Accessibility-Tree steht; Verstecktes zählt also nicht.
pub(super) fn page_has_content<D: Document>(doc: &D) -> bool {
    elements(doc)
        .filter(|n| n.is_element("body") || a11y_dom::ancestors(*n).any(|a| a.is_element("body")))
        .filter(|n| !matches!(n.local_name(), "script" | "style" | "template" | "noscript"))
        .any(|n| {
            n.children()
                .any(|k| k.kind() == a11y_dom::NodeKind::Text && !k.text().trim().is_empty())
                || matches!(
                    n.local_name(),
                    "img"
                        | "svg"
                        | "canvas"
                        | "video"
                        | "audio"
                        | "iframe"
                        | "object"
                        | "embed"
                        | "input"
                        | "button"
                        | "select"
                        | "textarea"
                )
        })
}

pub(super) fn landmarks<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    // Landmarks fassen Inhalt (WAI-ARIA 1.2, „landmark“). Eine Seite ohne
    // jeden Inhalt — leer oder alles versteckt — erwartet keine; die fünf
    // Befunde hier wären über nichts.
    if !page_has_content(doc) {
        return;
    }
    let root = doc.root().id();
    let mains: Vec<_> = elements(doc)
        .filter(|n| is_landmark(*n, "main", "main"))
        .collect();

    // Fehlende und doppelte main-Landmark sind Best Practice ohne Kriterium
    // (axe `landmark-one-main`, `landmark-no-duplicate-main`): 1.3.1
    // verlangt keine Landmarks, und für 2.4.1 genügen Überschriften oder ein
    // Sprunglink genauso — fehlt alles zugleich, meldet das
    // `headings/none` (auditmysite#779). Mehrere `<main>` verbietet HTML,
    // nicht WCAG, seit 2.2 4.1.1 entfallen ist.
    match mains.len() {
        // Hinter einem offenen Modal ist die fehlende main-Landmark kein
        // Befund über die Seite, sondern über den Moment der Messung — ein
        // Hinweis, kein Verstoß. Beleg: fünf von 21 EU-Portalen mit offenem
        // Consent-Dialog (auditmysite#709).
        0 if modal_open(doc) => out.push(
            Finding::best_practice(
                "landmarks/main-missing",
                pick!(
                    locale,
                    "No main landmark reachable while a modal dialog is open; check the page with the dialog closed.",
                    "Keine main-Landmark erreichbar, solange ein modaler Dialog offen ist; die Seite mit geschlossenem Dialog prüfen.",
                ),
            )
            .with_severity(Severity::Low)
            .at(at(root)),
        ),
        0 => out.push(
            Finding::best_practice(
                "landmarks/main-missing",
                pick!(
                    locale,
                    "The document has no main landmark.",
                    "Das Dokument hat keine main-Landmark.",
                ),
            )
            .with_severity(Severity::High)
            .at(at(root)),
        ),
        1 => {}
        n => out.push(
            Finding::best_practice(
                "landmarks/main-duplicate",
                tr!(
                    locale,
                    "The document has {n} main landmarks; exactly one is allowed.",
                    "Das Dokument hat {n} main-Landmarks; genau eine ist zulässig."
                ),
            )
            .with_severity(Severity::High)
            // Die zweite ist die überzählige — dorthin zeigt der Befund.
            .at(at(mains[1].id())),
        ),
    }

    // Navigation, banner und contentinfo sind Erwartungen, keine beweisbaren
    // Verstöße: Eine Seite darf ohne Navigation auskommen. Deshalb REVIEW und
    // nicht FAIL -- eine dritte Achse „Gewissheit" gibt es bewusst nicht.
    for (tag, role, id, text) in [
        (
            "nav",
            "navigation",
            "landmarks/navigation-missing",
            pick!(
                locale,
                "The document has no navigation landmark.",
                "Das Dokument hat keine navigation-Landmark.",
            ),
        ),
        (
            "header",
            "banner",
            "landmarks/banner-missing",
            pick!(
                locale,
                "The document has no banner landmark.",
                "Das Dokument hat keine banner-Landmark.",
            ),
        ),
        (
            "footer",
            "contentinfo",
            "landmarks/contentinfo-missing",
            pick!(
                locale,
                "The document has no contentinfo landmark.",
                "Das Dokument hat keine contentinfo-Landmark.",
            ),
        ),
    ] {
        let present = elements(doc).any(|n| {
            is_landmark(n, tag, role) && (n.attr("role").is_some() || is_document_wide(n))
        });
        if !present {
            out.push(
                Finding::review(id, text)
                    .with_severity(Severity::Low)
                    .with_wcag(["1.3.1", "2.4.1"])
                    .at(at(root)),
            );
        }
    }
}

/// Ob dieser Link nach Textlage ein Sprunglink ist.
///
/// Das ist eine Heuristik über Linktext, `class` und `id` — es gibt kein
/// Merkmal, an dem ein Sprunglink sicher zu erkennen wäre. Der Befund ist
/// deshalb `REVIEW`, nicht `FAIL`.
pub(super) fn looks_like_skip_link<'a, N: Node<'a>>(n: N) -> bool {
    const MARKER: &[&str] = &[
        "skip",
        "sprung",
        "zum inhalt",
        "zum hauptinhalt",
        "direkt zum inhalt",
    ];
    let text = crate::names::lower(&subtree_text(n));
    let marker = crate::names::lower(&format!(
        "{} {}",
        n.attr("class").unwrap_or(""),
        n.attr("id").unwrap_or("")
    ));
    MARKER
        .iter()
        .any(|m| text.contains(m) || marker.contains(m))
}

pub(super) fn is_fragment_link(href: &str) -> bool {
    href.starts_with('#') && href.len() > 1
}

/// Ob `target` der Anfang des Hauptinhalts ist: die main-Landmark selbst oder
/// ein Element, das an ihrem Anfang steht (jeder Vorfahre bis zur Landmark
/// ist das erste Element-Kind). `<main><h1 id="inhalt">` gehört dazu, ein
/// Abschnitt mitten im Inhalt nicht — ein Inhaltsverzeichnis ist kein
/// Sprunglink.
pub(super) fn starts_main_content<'a, N: Node<'a>>(target: N) -> bool {
    let mut n = target;
    loop {
        if is_landmark(n, "main", "main") {
            return true;
        }
        let Some(parent) = n.parent() else {
            return false;
        };
        let first = parent
            .children()
            .find(|k| k.kind() == a11y_dom::NodeKind::Element);
        if first != Some(n) {
            return false;
        }
        n = parent;
    }
}

/// Ob die Seite einen Sprunglink hat — am Ziel, an der Lage vor dem ersten
/// Link, der die Seite verlässt, oder an Text und Klasse erkannt.
pub(super) fn skip_link_present<D: Document>(doc: &D) -> bool {
    let links: Vec<_> = elements(doc)
        .filter(|n| n.is_element("a") && n.has_attr("href"))
        .collect();
    // Ein Fragmentlink auf den Anfang des Hauptinhalts ist ein Sprunglink,
    // wo immer er steht (G1, ARIA11) — auch hinter den Links eines
    // Cookie-Banners. Beleg: bund.de, „Inhalt" → `#main` (barrierlab#26).
    let ids: HashMap<ScopedId, _> = elements(doc)
        .filter_map(|n| n.attr("id").map(|id| (scoped_id(n, id), n)))
        .collect();
    let to_the_main_content = links.iter().any(|n| {
        n.attr("href")
            .filter(|h| is_fragment_link(h))
            .and_then(|h| ids.get(&scoped_id(*n, &h[1..])))
            .is_some_and(|target| starts_main_content(*target))
    });
    // Am Ziel erkannt, wie axe `isSkipLink`: Links vor dem ersten, der die
    // Seite verlässt, springen innerhalb der Seite — in jeder Sprache. Nur
    // wenn danach überhaupt etwas zu überspringen kommt; eine Seite aus
    // lauter Ankern hat keinen Block, den ein Sprunglink umgeht.
    // Beleg: auditmysite#642, „Aller au contenu" auf jeder /fr/-Seite.
    // `href=""` verlässt die Seite nicht; es zählt weder als Sprunglink noch
    // beendet es die Folge davor.
    let ahead = links
        .iter()
        .filter(|n| n.attr("href").is_some_and(|h| !h.trim().is_empty()))
        .take_while(|n| n.attr("href").is_some_and(is_fragment_link))
        .count();
    let real = links
        .iter()
        .filter(|n| n.attr("href").is_some_and(|h| !h.trim().is_empty()))
        .count();
    to_the_main_content
        || (ahead > 0 && ahead < real)
        || links
            .iter()
            .any(|n| n.attr("href").is_some_and(is_fragment_link) && looks_like_skip_link(*n))
}

pub(super) fn skip_link<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    // 2.4.1 betrifft Blöcke, die sich über Seiten wiederholen — Understanding
    // nennt Navigationslinks und Kopfbereiche. Eine Seite ohne Link und ohne
    // Navigations- oder Kopf-Landmark hat nichts, das ein Sprunglink umgehen
    // könnte; dort ist die Regel nicht anwendbar.
    let to_skip = elements(doc).any(|n| {
        (n.is_element("a") && n.attr("href").is_some_and(|h| !h.trim().is_empty()))
            || is_landmark(n, "nav", "navigation")
            || (is_landmark(n, "header", "banner")
                && (n.attr("role").is_some() || is_document_wide(n)))
    });
    if to_skip && !skip_link_present(doc) {
        out.push(
            Finding::review(
                "keyboard/skip-link-missing",
                pick!(
                    locale,
                    "No skip link found that bypasses repeated blocks.",
                    "Kein Sprunglink gefunden, der wiederkehrende Bereiche überspringt.",
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["2.4.1"])
            .at(at(doc.root().id())),
        );
    }
}
