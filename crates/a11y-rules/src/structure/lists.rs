//! Listen.

use a11y_dom::{Document, Node, elements};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, pick, tr};

use super::{at, explicit_role, is_phrasing};

/// Ob dieser Knoten eine Liste ist -- als Tag oder per `role`-Attribut.
///
/// Das `role`-Attribut gehoert zu Tier 1: Es steht im Markup und braucht keine
/// berechnete Semantik. Ohne diese Zeile waere `<div role="list">` fuer die
/// Regel unsichtbar, obwohl es fuer die Assistenztechnik eine Liste ist.
pub(super) fn is_list<'a, N: Node<'a>>(n: N) -> bool {
    // `<menu>` ist nach HTML eine Liste aus `<li>` und nach HTML-AAM `list`.
    matches!(n.local_name(), "ul" | "ol" | "menu") || n.attr("role") == Some("list")
}

/// Ob dieser Knoten als Listeneintrag zaehlt.
pub(super) fn is_list_item<'a, N: Node<'a>>(n: N) -> bool {
    n.local_name() == "li" || n.attr("role") == Some("listitem")
}

/// Die Element-Kinder einer Liste im flachen Baum.
///
/// Ein `<slot>` ist `display: contents` und für die Assistenztechnik
/// durchlässig: Was ihm zugewiesen ist (oder sein Ersatzinhalt), steht unter
/// ihm und gilt als Kind der Liste. So baut eine Web-Komponente ihre Liste im
/// Shadow Root (`<ul><slot></slot></ul>`) und bekommt die Einträge aus dem
/// Light DOM.
pub(super) fn list_children<'a, N: Node<'a>>(n: N, out: &mut Vec<N>) {
    for c in n.children() {
        if c.kind() != a11y_dom::NodeKind::Element {
            continue;
        }
        if c.local_name() == "slot" {
            list_children(c, out);
        } else {
            out.push(c);
        }
    }
}

pub(super) fn list_structure<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if !is_list(n) {
            continue;
        }
        // Eine andere Rolle macht aus `<ul>`/`<ol>` etwas anderes als eine
        // Liste -- `presentation`/`none` ebenso wie `listbox` oder `menu`.
        if explicit_role(n).is_some_and(|r| r != "list") {
            continue;
        }
        let tag = n.local_name();
        let mut children = Vec::new();
        list_children(n, &mut children);

        // Ein `<li>` mit einer anderen expliziten Rolle (`role="group"` bei
        // Slidern, `tab`, `menuitem`) ist kein Listeneintrag mehr — die Liste
        // hat dann Kinder, die die Assistenztechnik nicht als Einträge sieht
        // (axe `list`). Beleg: berlin.de, `ul.swiper-wrapper > li[role=group]`.
        let foreign = children.iter().any(|c| {
            let entry = is_list_item(*c) && explicit_role(*c).is_none_or(|r| r == "listitem");
            !entry && !matches!(c.local_name(), "script" | "template")
        });
        if foreign {
            out.push(
                Finding::fail(
                    "lists/invalid-structure",
                    tr!(
                        locale,
                        "<{tag}> has direct children that are not list items.",
                        "<{tag}> enthält direkte Kinder, die keine Listeneinträge sind."
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.3.1"])
                .at(at(n.id())),
            );
        }

        // Eine Liste ohne Eintraege kuendigt der Assistenztechnik eine
        // Struktur an, die es nicht gibt. Verloren geht dabei keine
        // Information, also kein Verstoss gegen 1.3.1: Best Practice
        // (auditmysite#779).
        // Kinder, die keine Einträge sind, meldet schon `lists/invalid-structure`;
        // „leer" wäre eine zweite, falsche Aussage über denselben Mangel.
        if !foreign && !children.iter().any(|c| is_list_item(*c)) {
            out.push(
                Finding::best_practice(
                    "lists/empty",
                    tr!(
                        locale,
                        "<{tag}> has no list items.",
                        "<{tag}> enthält keine Listeneinträge."
                    ),
                )
                .with_severity(Severity::Low)
                .at(at(n.id())),
            );
        }
    }

    description_lists(doc, locale, out);
    orphaned_entries(doc, locale, out);
}

/// Ein Listeneintrag ohne Liste.
///
/// Die Prüfung oben läuft über Listen und sieht deshalb nur, was *in* einer
/// steht. Ein `<li>`, das gar keine Liste über sich hat, wird dabei nie
/// besucht — für die Assistenztechnik kündigt es aber eine Aufzählung an, die
/// es nicht gibt.
pub(super) fn orphaned_entries<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if n.is_element("li") {
            // Ein `<li>` mit eigener Rolle (`none` im Menü-Muster, `tab`) ist kein
            // Listeneintrag; über seinen Kontext urteilen die ARIA-Regeln. Ebenso
            // über ein anderes Element mit `role="listitem"`
            // (`aria/required-parent-missing`, ACT ff89c9).
            if explicit_role(n).is_some_and(|r| r != "listitem") {
                continue;
            }
            // Die nächste Liste darüber. Ist sie per `role` etwas anderes
            // geworden (`ul[role=tablist]`), steht der Eintrag trotzdem außerhalb
            // einer Liste; ist sie `none`/`presentation`, erbt er das und ist
            // keiner (auditmysite#715, magyarorszag.hu).
            let in_list = match a11y_dom::ancestors(n).find(|a| is_list(*a)) {
                None => false,
                Some(l) => match explicit_role(l) {
                    None | Some("list" | "directory") => true,
                    Some("none" | "presentation") => continue,
                    Some(_) => false,
                },
            };
            if !in_list {
                out.push(
                    Finding::fail(
                        "lists/item-outside-list",
                        pick!(
                            locale,
                            "The list item is outside a list.",
                            "Der Listeneintrag steht außerhalb einer Liste.",
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .with_wcag(["1.3.1"])
                    .at(at(n.id())),
                );
            }
        } else if matches!(n.local_name(), "dt" | "dd") {
            let own_role = explicit_role(n);
            let allowed = if n.is_element("dt") {
                "term"
            } else {
                "definition"
            };
            if own_role.is_some_and(|r| r != allowed) {
                continue;
            }
            let in_dl = match a11y_dom::ancestors(n).find(|a| a.is_element("dl")) {
                None => false,
                Some(dl) => match explicit_role(dl) {
                    None => true,
                    Some("none" | "presentation") => continue,
                    Some(_) => false,
                },
            };
            if !in_dl {
                out.push(
                    Finding::fail(
                        "lists/item-outside-list",
                        pick!(
                            locale,
                            "The definition term or description is outside a <dl> list.",
                            "Begriff oder Beschreibung steht außerhalb einer <dl>-Liste.",
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .with_wcag(["1.3.1"])
                    .at(at(n.id())),
                );
            }
        }
    }
}

/// Ob dieser Knoten ein Definitionsbegriff ist — als `<dt>` oder per `role`.
pub(super) fn is_term<'a, N: Node<'a>>(n: N) -> bool {
    n.local_name() == "dt" || n.attr("role") == Some("term")
}

/// Ob dieser Knoten eine Definition ist.
pub(super) fn is_definition<'a, N: Node<'a>>(n: N) -> bool {
    n.local_name() == "dd" || n.attr("role") == Some("definition")
}

/// Ein Begriff ohne Definition.
///
/// In einer Beschreibungsliste gehört zu jedem `<dt>` mindestens ein `<dd>`.
/// Fehlt es, kündigt die Auszeichnung eine Zuordnung an, die es nicht gibt —
/// die Assistenztechnik liest einen Begriff vor, zu dem nichts folgt.
///
/// Geprüft wird unter demselben Elternknoten, weil HTML seit einiger Zeit auch
/// `<div>`-Gruppen innerhalb einer `<dl>` erlaubt. Ein `<dt>` in einer solchen
/// Gruppe braucht sein `<dd>` dort, nicht irgendwo in der Liste — und nach dem
/// Inhaltsmodell von `<dl>` *danach*: Auf eine Folge von `<dt>` folgt
/// mindestens ein `<dd>`. Ein `<dd>` vor dem Begriff gehört zu einer anderen
/// Gruppe.
pub(super) fn description_lists<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if !is_term(n) {
            continue;
        }
        let Some(parent) = n.parent() else { continue };
        let has_definition = parent
            .children()
            .filter(|c| c.kind() == a11y_dom::NodeKind::Element)
            .skip_while(|c| *c != n)
            .filter(|c| !matches!(c.local_name(), "script" | "template"))
            .find(|c| !is_term(*c))
            .is_some_and(is_definition);

        if !has_definition {
            out.push(
                Finding::fail(
                    "lists/term-without-definition",
                    pick!(
                        locale,
                        "This term has no definition.",
                        "Zu diesem Begriff gibt es keine Definition.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.3.1"])
                .at(at(n.id())),
            );
        }
    }
}

/// Zeichen, die am Zeilenanfang einen Aufzählungspunkt nachbilden.
const BULLETS: &[char] = &['*', '•', '·', '‣', '◦', '▪', '●', '-', '–', '—'];

/// So viele Zeilen in Folge sind eine Aufzählung. Zwei kommen auch als
/// Fußnoten oder Wechselrede vor.
const LINES: usize = 3;

/// Das Aufzählungszeichen am Anfang eines Textes. Danach muss Leerraum stehen
/// oder nichts mehr (`<b>*</b> Text`): `-5` und `**` sind keine Punkte.
fn bullet(text: &str) -> Option<char> {
    let mut chars = text.trim_start().chars();
    let first = chars.next().filter(|c| BULLETS.contains(c))?;
    chars
        .next()
        .is_none_or(char::is_whitespace)
        .then_some(first)
}

/// 1.3.1, F2: Eine Liste, die nur aus Zeichen und Zeilenumbrüchen besteht. Die
/// Punkte stehen da, die Struktur fehlt. `REVIEW`: Ob die Zeilen eine Liste
/// bilden, zeigt das Markup nicht. Nummern und Folgen von Absätzen werden nicht
/// erkannt.
pub(super) fn visual_lists<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        let mut marker = None;
        let mut lines = 0;
        let mut at_start = true;
        for c in n.children() {
            if c.is_element("br") {
                at_start = true;
                continue;
            }
            if c.kind() == a11y_dom::NodeKind::Element && !is_phrasing(c) {
                (marker, lines, at_start) = (None, 0, true);
                continue;
            }
            if !at_start {
                continue;
            }
            let Some(text) = a11y_dom::self_and_descendants(c)
                .find(|t| t.kind() == a11y_dom::NodeKind::Text && !t.text().trim().is_empty())
            else {
                continue;
            };
            at_start = false;
            let found = bullet(text.text());
            lines = match found {
                Some(_) if found == marker => lines + 1,
                Some(_) => 1,
                None => 0,
            };
            marker = found;
            if lines == LINES {
                out.push(
                    Finding::review(
                        "lists/visual-only",
                        pick!(
                            locale,
                            "Lines that start with a bullet character and end with <br> look like \
                             a list but are not marked up as one.",
                            "Zeilen mit Aufzählungszeichen und <br> sehen wie eine Liste aus, \
                             sind aber nicht als Liste ausgezeichnet.",
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .with_wcag(["1.3.1"])
                    .at(at(n.id())),
                );
                break;
            }
        }
    }
}
