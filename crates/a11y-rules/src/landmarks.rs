//! Landmarks, Tastaturerreichbarkeit und Dialogfokus nach WAI-ARIA 1.2
//! (Landmark-Rollen), HTML-AAM (`header`, `footer`, `aside`, `section`,
//! `form`) und WCAG 2.2 (1.3.1, 2.1.1, 2.4.3, 4.1.2).
//!
//! Portiert aus auditmysite (`region`, `landmark_granular`, `keyboard`, aus
//! `patterns` `accordion-no-controls` und `dialog-no-focusable`;
//! casoon/barrierlab#17). auditmysite ist der Vergleichspunkt, nicht die
//! Norm — Abweichungen stehen an der jeweiligen Stelle und im CHANGELOG.
//!
//! Alle Regeln hier sind Tier 2: Ob ein `<form>` oder `<section>` eine
//! Landmark ist, hängt an seinem Accessible Name (HTML-AAM, auditmysite#727),
//! und ob ein Element interaktiv ist, an seiner Rolle. Die Landmark-Rolle
//! selbst bestimmt [`landmark`] aus dem Markup und nicht aus der Rolle des
//! Hosts: `accname` gibt einem `<header>` in `<main>` noch `banner`, ältere
//! Chrome-Fassungen ebenso (auditmysite#639).

use std::collections::{HashMap, HashSet};

use a11y_dom::{Node, NodeId, NodeKind, Semantics, ancestors, descendants, elements};
use a11y_report::{Finding, Location, Severity};

use crate::locale::{Locale, pick, tr};
use crate::semantics::named;
use crate::structure::{explicit_role, is_document_wide};

fn at(id: NodeId) -> Location {
    Location::node(id.to_string())
}

// --- Landmark-Rolle ----------------------------------------------------------

/// Die Landmark-Rollen aus WAI-ARIA 1.2.
const LANDMARK_ROLES: &[&str] = &[
    "banner",
    "complementary",
    "contentinfo",
    "form",
    "main",
    "navigation",
    "region",
    "search",
];

/// Ob ein `<aside>` in Sectioning Content steht, das nicht `main` ist. Dann
/// ist es nach HTML-AAM nur mit Namen `complementary` (Korpus
/// `landmark_aside_scoping`).
fn in_section<'a, N: Node<'a>>(n: N) -> bool {
    ancestors(n).any(|a| {
        matches!(a.local_name(), "article" | "aside" | "nav" | "section")
            || matches!(
                explicit_role(a),
                Some("article" | "complementary" | "navigation" | "region")
            )
    })
}

/// Die Landmark-Rolle eines Elements, oder `None`, wenn es keine Landmark ist.
///
/// Die explizite Rolle zählt vor dem Tag. `form` und `region` sind nur mit
/// Accessible Name Landmarks (WAI-ARIA 1.2, HTML-AAM) — Chrome meldet ein
/// unbenanntes `<form>` trotzdem mit der Rolle `form` (auditmysite#727).
/// `<header>`/`<footer>` sind nur dokumentweit `banner`/`contentinfo`,
/// `<aside>` in einem Abschnitt nur mit Namen `complementary`.
fn landmark<'n, D: Semantics>(doc: &'n D, n: D::N<'n>) -> Option<&'static str> {
    let role: &'static str = match explicit_role(n) {
        Some(r) => LANDMARK_ROLES.iter().copied().find(|l| *l == r)?,
        None => match n.local_name() {
            "main" => "main",
            "nav" => "navigation",
            "search" => "search",
            "header" if is_document_wide(n) => "banner",
            "footer" if is_document_wide(n) => "contentinfo",
            "aside" if !in_section(n) || named(doc, n) => "complementary",
            "section" => "region",
            "form" => "form",
            _ => return None,
        },
    };
    if matches!(role, "form" | "region") && !named(doc, n) {
        return None;
    }
    Some(role)
}

/// Alle Landmarks in Dokumentreihenfolge.
fn landmarks_of<'n, D: Semantics>(doc: &'n D) -> Vec<(D::N<'n>, &'static str)> {
    elements(doc)
        .filter(|n| !doc.is_ignored(*n))
        .filter_map(|n| landmark(doc, n).map(|r| (n, r)))
        .collect()
}

// --- landmarks/not-unique ------------------------------------------------------

/// Landmarks derselben Rolle mit demselben Namen (auch beide ohne Namen) sind
/// nicht zu unterscheiden. Gemeldet wird jedes beteiligte Element.
///
/// `REVIEW` statt auditmysites Verstoß: WAI-ARIA 1.2 und die APG verlangen
/// unterscheidbare Namen nur als SHOULD, und WCAG 1.3.1 setzt keine Namen an
/// Landmarks voraus (axe: best practice). Schwere wie in auditmysite.
pub(crate) fn not_unique<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let all: Vec<_> = landmarks_of(doc)
        .into_iter()
        .map(|(n, role)| {
            let name = crate::names::lower(doc.accessible_name(n).unwrap_or_default().trim());
            (n, role, name)
        })
        .collect();
    let mut count: HashMap<(&str, &str), usize> = HashMap::new();
    for (_, role, name) in &all {
        *count.entry((role, name.as_str())).or_default() += 1;
    }
    for (n, role, name) in &all {
        if count[&(*role, name.as_str())] < 2 {
            continue;
        }
        let text = if name.is_empty() {
            tr!(
                locale,
                "Several \"{role}\" landmarks have no name and cannot be told apart.",
                "Mehrere \"{role}\"-Landmarks haben keinen Namen und sind nicht zu unterscheiden.",
            )
        } else {
            tr!(
                locale,
                "Several \"{role}\" landmarks share the name \"{name}\" and cannot be told apart.",
                "Mehrere \"{role}\"-Landmarks heißen \"{name}\" und sind nicht zu unterscheiden.",
            )
        };
        out.push(
            Finding::review("landmarks/not-unique", text)
                .with_severity(Severity::Medium)
                .with_wcag(["1.3.1"])
                .at(at(n.id())),
        );
    }
}

// --- landmarks/not-top-level, *-duplicate ------------------------------------

/// `banner`, `contentinfo` und `main` gehören auf die oberste Ebene (WAI-ARIA
/// 1.2 bei den drei Rollen); `banner` und `contentinfo` je höchstens einmal.
/// Best Practice ohne Kriterium wie axe `landmark-*-is-top-level` und
/// `landmark-no-duplicate-*`: 1.3.1 verlangt keine Landmarks
/// (auditmysite#779). Ein unbenanntes `<form>` oder
/// `<section>` ist keine Landmark und macht nichts darin verschachtelt
/// (auditmysite#727). Der Duplikatbefund zeigt wie `landmarks/main-duplicate`
/// auf die zweite Landmark, nicht wie auditmysite auf die erste.
pub(crate) fn structure<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let all = landmarks_of(doc);
    for (n, role) in &all {
        if !matches!(*role, "banner" | "contentinfo" | "main") {
            continue;
        }
        let Some(outside) = ancestors(*n).find_map(|a| landmark(doc, a)) else {
            continue;
        };
        out.push(
            Finding::best_practice(
                "landmarks/not-top-level",
                tr!(
                    locale,
                    "The \"{role}\" landmark is nested inside a \"{outside}\" landmark.",
                    "Die \"{role}\"-Landmark steckt in einer \"{outside}\"-Landmark.",
                ),
            )
            .with_severity(Severity::Medium)
            .at(at(n.id())),
        );
    }
    for (role, id) in [
        ("banner", "landmarks/banner-duplicate"),
        ("contentinfo", "landmarks/contentinfo-duplicate"),
    ] {
        let same: Vec<_> = all.iter().filter(|(_, r)| *r == role).collect();
        if same.len() < 2 {
            continue;
        }
        let number = same.len();
        out.push(
            Finding::best_practice(
                id,
                tr!(
                    locale,
                    "The document has {number} \"{role}\" landmarks; at most one is allowed.",
                    "Das Dokument hat {number} \"{role}\"-Landmarks; höchstens eine ist vorgesehen.",
                ),
            )
            .with_severity(Severity::Medium)
            .at(at(same[1].0.id())),
        );
    }
}

// --- landmarks/content-outside -----------------------------------------------

/// Rollen, die mit Namen als Inhalt zählen — dieselbe Liste wie auditmysite
/// `region`.
const CONTENT_ROLES: &[&str] = &[
    "heading",
    "paragraph",
    "link",
    "button",
    "textbox",
    "checkbox",
    "radio",
    "img",
    "image",
    "listitem",
    "list",
    "table",
    "cell",
    "row",
];

/// Elemente, deren Text kein Inhalt der Seite ist.
fn no_content<'a, N: Node<'a>>(n: N) -> bool {
    matches!(
        n.local_name(),
        "script" | "style" | "template" | "noscript" | "svg"
    )
}

/// Die Sprunglinks der Seite, am Verhalten erkannt: Fragmentlinks vor dem
/// ersten Link, der die Seite verlässt (axe `isSkipLink`, auditmysite#642).
/// Sie stehen absichtlich vor jeder Landmark.
fn skip_links<D: Semantics>(doc: &D) -> HashSet<NodeId> {
    elements(doc)
        .filter(|n| n.is_element("a"))
        .filter(|n| n.attr("href").is_some_and(|h| !h.trim().is_empty()))
        .take_while(|n| {
            n.attr("href")
                .is_some_and(|h| h.starts_with('#') && h.len() > 1)
        })
        .map(|n| n.id())
        .collect()
}

/// Ob unter `n` (einschließlich) etwas steht, das als Inhalt zählt: Text oder
/// ein benanntes Element einer [`CONTENT_ROLES`]. Sprunglinks zählen nicht.
fn has_content<'n, D: Semantics>(doc: &'n D, n: D::N<'n>, jump: &HashSet<NodeId>) -> bool {
    let mut stack = vec![n];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            NodeKind::Text => {
                if !cur.text().trim().is_empty() {
                    return true;
                }
            }
            NodeKind::Element => {
                if no_content(cur) || cur.has_attr("inert") || jump.contains(&cur.id()) {
                    continue;
                }
                let is_named = doc
                    .role(cur)
                    .is_some_and(|r| CONTENT_ROLES.contains(&r.as_str()))
                    && named(doc, cur);
                if is_named {
                    return true;
                }
                stack.extend(cur.children());
            }
        }
    }
    false
}

/// Inhalt außerhalb jeder Landmark. Wer per Landmark springt, erreicht ihn
/// nicht.
///
/// Gemeldet wird das äußerste Element ohne Landmark darin, nicht jeder
/// Textknoten und jedes benannte Element einzeln wie in auditmysite — ein
/// Block, ein Befund (wie axe `region`). Steht Text unmittelbar neben einer
/// Landmark, trägt der umgebende Container den Befund. Mittel wie in auditmysite,
/// aber Best Practice ohne Kriterium wie axe `region`: 1.3.1 verlangt keine
/// Landmarks (auditmysite#779).
pub(crate) fn content_outside<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let jump = skip_links(doc);
    let mut with_landmark: HashSet<NodeId> = HashSet::new();
    for (n, _) in landmarks_of(doc) {
        with_landmark.insert(n.id());
        with_landmark.extend(ancestors(n).map(|a| a.id()));
    }
    let Some(body) = elements(doc).find(|n| n.is_element("body")) else {
        return;
    };
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        let mut reported = false;
        for k in n.children() {
            match k.kind() {
                NodeKind::Text if !reported && !k.text().trim().is_empty() => {
                    report(n.id(), locale, out);
                    reported = true;
                }
                // Was der Baum samt Inhalt auslässt (etwa inert hinter einem
                // modalen Dialog), erreicht niemand über Landmarks. Ein
                // Knoten, den der Baum nur selbst auslässt (ein generisches
                // `div` in Chrome), behält erreichbaren Inhalt und zählt
                // weiter; eine ausgelassene Landmark (das inerte `main` um den
                // offenen Dialog) verliert ihre Rolle nicht.
                // `inert`: nicht im Accessibility-Tree, auch wenn der Host das
                // nicht meldet (ein geschlossenes Overlay im statischen HTML,
                // casoon/astro-post-audit#149).
                NodeKind::Element if k.has_attr("inert") => {}
                NodeKind::Element
                    if doc.is_ignored(k) && (!reachable(doc, k) || landmark(doc, k).is_some()) => {}
                NodeKind::Element => {
                    if with_landmark.contains(&k.id()) {
                        // Eine Landmark selbst ist erledigt; ein Container mit
                        // Landmarks darin wird weiter zerlegt.
                        if landmark(doc, k).is_none() {
                            stack.push(k);
                        }
                    } else if has_content(doc, k, &jump) {
                        report(k.id(), locale, out);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Ob unter `n` etwas liegt, das der Baum nicht auslässt: ein Element oder
/// nicht leerer Text.
fn reachable<'a, D: Semantics>(doc: &'a D, n: D::N<'a>) -> bool {
    descendants(n).any(|d| {
        !doc.is_ignored(d)
            && match d.kind() {
                NodeKind::Element => true,
                NodeKind::Text => !d.text().trim().is_empty(),
            }
    })
}

fn report(id: NodeId, locale: Locale, out: &mut Vec<Finding>) {
    out.push(
        Finding::best_practice(
            "landmarks/content-outside",
            pick!(
                locale,
                "Content is not contained in any landmark.",
                "Inhalt steht außerhalb jeder Landmark.",
            ),
        )
        .with_severity(Severity::Medium)
        .at(at(id)),
    );
}

// --- keyboard/focusable-no-role, keyboard/interactive-not-focusable ----------

/// Ob das Element ohne `tabindex` fokussierbar ist (HTML, „focusable area").
fn native_focusable<'a, N: Node<'a>>(n: N) -> bool {
    if n.has_attr("contenteditable")
        && !n
            .attr("contenteditable")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
    {
        return true;
    }
    match n.local_name() {
        "a" | "area" => n.has_attr("href"),
        "input" => !n
            .attr("type")
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("hidden")),
        "audio" | "video" => n.has_attr("controls"),
        "button" | "select" | "textarea" | "summary" | "iframe" => true,
        _ => false,
    }
}

pub(crate) fn tabindex<'a, N: Node<'a>>(n: N) -> Option<i32> {
    n.attr("tabindex")
        .and_then(|t| t.trim().parse::<i32>().ok())
}

/// Ob das Element fokussiert werden kann, auch nur per Skript
/// (`tabindex="-1"`) — das, was Chrome als `focusable` meldet.
pub(crate) fn focusable<'a, N: Node<'a>>(n: N) -> bool {
    tabindex(n).is_some() || native_focusable(n)
}

fn disabled<'a, N: Node<'a>>(n: N) -> bool {
    n.has_attr("disabled")
        && matches!(
            n.local_name(),
            "button" | "input" | "select" | "textarea" | "fieldset" | "optgroup" | "option"
        )
}

fn inert<'a, N: Node<'a>>(n: N) -> bool {
    n.has_attr("inert") || ancestors(n).any(|a| a.has_attr("inert"))
}

/// Nicht interaktive Rollen aus auditmysite `keyboard`, ohne `region`: Ein
/// benannter, fokussierbarer Bereich ist das empfohlene Muster für scrollbare
/// Bereiche (axe `scrollable-region-focusable`, auditmysite-Korpus
/// `scrollable_region_focusable`).
const NOT_INTERACTIVE: &[&str] = &[
    "generic",
    "group",
    "article",
    "section",
    "paragraph",
    "none",
    "presentation",
];

/// Interaktive Rollen, die fokussierbar sein müssen (auditmysite `keyboard`).
const INTERACTIVE: &[&str] = &[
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

/// Ob ein Vorfahre den Fokus per `aria-activedescendant` verwaltet. Dann sind
/// seine Optionen, Einträge und Menüpunkte zu Recht nicht selbst fokussierbar
/// (WAI-ARIA 1.2, `aria-activedescendant`).
fn focus_managed<'a, N: Node<'a>>(n: N) -> bool {
    ancestors(n).any(|a| {
        a.attr("aria-activedescendant")
            .is_some_and(|v| !v.trim().is_empty())
    })
}

/// WCAG 2.1.1, aus dem Markup erschlossen, beides `REVIEW` wie in
/// auditmysite (#569): Ob ein Element per Tastatur bedienbar ist, hängt an
/// Skripten, die keine Datenschicht zeigt.
///
/// - `keyboard/focusable-no-role` (niedrig): per Tab erreichbar
///   (`tabindex` ≥ 0), aber ohne interaktive Rolle. Abweichend von auditmysite
///   zählt nur die Tabfolge: Ein `tabindex="-1"` (Ziel eines Sprunglinks)
///   erreicht niemand mit der Tabtaste.
/// - `keyboard/interactive-not-focusable` (hoch): interaktive Rolle, aber
///   nicht fokussierbar. Ausgenommen sind deaktivierte Felder, native
///   `<option>` (Chrome führt sie nicht als `option`) und Elemente unter
///   `aria-activedescendant`.
pub(crate) fn keyboard<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) || inert(n) {
            continue;
        }
        // Ein `a` ohne `href` ist nach HTML-AAM `generic`, kein Link — auch
        // wenn ein Host es anders meldet.
        let role = if n.is_element("a") && !n.has_attr("href") && n.attr("role").is_none() {
            None
        } else {
            doc.role(n)
        };
        let role = role.as_deref();
        if tabindex(n).is_some_and(|t| t >= 0)
            && !native_focusable(n)
            && role.is_none_or(|r| NOT_INTERACTIVE.contains(&r))
        {
            out.push(
                Finding::review(
                    "keyboard/focusable-no-role",
                    pick!(
                        locale,
                        "The element is in the tab order but has no interactive role; check that it is operable by keyboard.",
                        "Das Element liegt in der Tabfolge, hat aber keine interaktive Rolle; prüfen, ob es per Tastatur bedienbar ist.",
                    ),
                )
                .with_severity(Severity::Low)
                .with_wcag(["2.1.1"])
                .at(at(n.id())),
            );
        }
        let Some(r) = role.filter(|r| INTERACTIVE.contains(r)) else {
            continue;
        };
        if focusable(n) || disabled(n) || n.is_element("option") || focus_managed(n) {
            continue;
        }
        out.push(
            Finding::review(
                "keyboard/interactive-not-focusable",
                tr!(
                    locale,
                    "The element has role \"{r}\" but cannot receive keyboard focus; check for tabindex or script handling.",
                    "Das Element hat die Rolle \"{r}\", ist aber nicht per Tastatur fokussierbar; tabindex oder Skriptbehandlung prüfen.",
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["2.1.1"])
            .at(at(n.id())),
        );
    }
}

// --- dialog/focusable-missing -------------------------------------------------

/// Ein offener Dialog ohne ein einziges fokussierbares Element darin: Wer mit
/// der Tastatur arbeitet, kann ihn weder bedienen noch schließen. Mittel,
/// 2.4.3 wie auditmysite `dialog-no-focusable`, aber `REVIEW`: Der Dialog
/// selbst kann den Fokus tragen (`tabindex="-1"`), und Escape schließt ihn
/// (auditmysite#779). Abweichend zählt jeder
/// Nachfahre, nicht nur die direkten Kinder.
pub(crate) fn dialog_focusable<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) || (n.is_element("dialog") && !n.has_attr("open")) {
            continue;
        }
        if !matches!(doc.role(n).as_deref(), Some("dialog" | "alertdialog")) {
            continue;
        }
        if descendants(n).any(|d| d.kind() == NodeKind::Element && focusable(d) && !disabled(d)) {
            continue;
        }
        out.push(
            Finding::review(
                "dialog/focusable-missing",
                pick!(
                    locale,
                    "The dialog contains no focusable element.",
                    "Der Dialog enthält kein fokussierbares Element.",
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["2.4.3"])
            .at(at(n.id())),
        );
    }
}

// --- patterns/accordion-controls-missing -----------------------------------------

/// Ein aufgeklappter Button (`aria-expanded="true"`) ohne `aria-controls`:
/// Welcher Bereich aufgeklappt ist, erfährt niemand (APG, Accordion).
///
/// Nur aufgeklappt, wie auditmysite `accordion-no-controls`; ausgenommen sind
/// `<summary>` (der Bereich ist das umgebende `<details>`) und Buttons in
/// `navigation`/`banner` (Aufklappmenüs). `REVIEW` statt auditmysites Verstoß:
/// WAI-ARIA 1.2 verlangt `aria-controls` am Button nicht, das
/// Disclosure-Muster der APG nennt es optional. Schwere wie in auditmysite.
pub(crate) fn accordion_controls<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) || n.is_element("summary") {
            continue;
        }
        if !n
            .attr("aria-expanded")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
            || n.attr("aria-controls")
                .is_some_and(|v| !v.trim().is_empty())
        {
            continue;
        }
        if doc.role(n).as_deref() != Some("button") {
            continue;
        }
        if ancestors(n).any(|a| matches!(landmark(doc, a), Some("navigation" | "banner"))) {
            continue;
        }
        out.push(
            Finding::review(
                "patterns/accordion-controls-missing",
                pick!(
                    locale,
                    "The expanded button does not reference the region it controls with aria-controls.",
                    "Der aufgeklappte Button verweist nicht per aria-controls auf den Bereich, den er steuert.",
                ),
            )
            .with_severity(Severity::Low)
            .with_wcag(["4.1.2"])
            .at(at(n.id())),
        );
    }
}
