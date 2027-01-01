//! Heuristische Tier-3-Regeln: Barrieren, die sich aus dem Layout vermuten,
//! aber nicht belegen lassen.
//!
//! Jede dieser Regeln meldet `REVIEW`, nie `FAIL` — eine umgekehrte
//! Flex-Richtung kann gewollt und harmlos sein, eine Endlos-Animation einen
//! Pause-Knopf haben, den keine Heuristik erkennt. Der Befund sagt, wo ein
//! Mensch hinsehen soll.
//!
//! Anlass: LiveAudit meldete am 29.09.2026 auf barrierlab.eu zu absichtlich
//! eingebauten Barrieren dieser Art nichts (liveaudit#6) — Reihenfolge per
//! `flex-direction`, Endlos-Animation, `min-width` über 320 px, anklickbare
//! `div`s ohne Rolle, von fixierten Leisten verdeckter Fokus, zu kleine Ziele.
//!
//! Die Daten liefert der Host über [`Rendering::layout`] und
//! [`Rendering::bounds`]. Ohne sie melden diese Regeln keinen Befund, sondern
//! stehen in `rule_runs` mit `NotRun::CapabilityMissing` und Grund. Das gilt
//! auch für die Fokus-Sichtbarkeit, die nur ein eigener Durchgang misst.
//!
//! [`Rendering::layout`]: a11y_dom::Rendering::layout
//! [`Rendering::bounds`]: a11y_dom::Rendering::bounds

use std::collections::{HashMap, HashSet};

use a11y_dom::{
    Layout, Node, NodeId, NodeKind, Rect, Rendering, ScopedId, Tier, ancestors, closest,
    descendants, elements, scoped_id, subtree_text,
};
use a11y_report::{Finding, Location, Severity};

use crate::locale::{Locale, de_text, pick, tr};
use crate::not_run;
use crate::registry::Meta;
use crate::structure::{is_phrasing, per_tab_reachable};
use crate::visibility::Scope;

fn at(id: NodeId) -> Location {
    crate::node_loc(id)
}

/// Ab dieser Breite erzwingt `min-width` waagerechtes Scrollen bei 320 CSS-px
/// — der Breite, auf die WCAG 1.4.10 eine Seite umbrechen lässt.
const REFLOW_PX: f32 = 320.0;

/// Mindestgröße eines Ziels nach WCAG 2.5.8.
const TARGET_PX: f32 = 24.0;

/// Elemente, die von sich aus bedienbar sind oder deren Klick der Browser
/// weiterreicht. Ein `cursor: pointer` darin ist kein Hinweis auf einen Fake.
fn is_control<'a, N: Node<'a>>(n: N) -> bool {
    matches!(
        n.local_name(),
        "a" | "button"
            | "input"
            | "select"
            | "textarea"
            | "summary"
            | "label"
            | "option"
            | "details"
            | "area"
            | "video"
            | "audio"
    ) || n.has_attr("role")
        || n.has_attr("tabindex")
        || n.has_attr("contenteditable")
}

/// Elemente, die nach WCAG 1.4.10 zweidimensional scrollen dürfen.
fn may_be_wide<'a, N: Node<'a>>(n: N) -> bool {
    matches!(
        n.local_name(),
        "table" | "pre" | "code" | "video" | "canvas" | "iframe" | "img" | "svg" | "math"
    )
}

fn has_tab_target<'a, N: Node<'a>>(n: N) -> bool {
    std::iter::once(n)
        .chain(descendants(n))
        .any(|d| d.kind() == NodeKind::Element && per_tab_reachable(d))
}

/// Ob ein Kind etwas trägt, dessen Reihenfolge zählt: ein Bedienelement oder
/// Text. 1.3.2 betrifft die Lesereihenfolge, nicht nur die Tabreihenfolge
/// (auditmysite-Korpus `text_and_layout`, `div.flex-reorder`).
fn has_content<'a, N: Node<'a>>(n: N) -> bool {
    has_tab_target(n) || !subtree_text(n).trim().is_empty()
}

/// Alle Bedienelemente darin führen zum selben Ziel — die Teaserkarte mit
/// Bild- und Titellink (spiegel.de: 20 Karten mit `flex-row-reverse`). Die
/// Reihenfolge ändert dann nicht, wohin man kommt.
fn a_target<'a, N: Node<'a>>(n: N) -> bool {
    let mut targets =
        descendants(n).filter(|d| d.kind() == NodeKind::Element && per_tab_reachable(*d));
    let Some(first) = targets.next() else {
        return false;
    };
    let href = |e: N| e.is_element("a").then(|| e.attr("href")).flatten();
    let Some(target) = href(first) else {
        return false;
    };
    let rest: Vec<N> = targets.collect();
    !rest.is_empty() && rest.into_iter().all(|e| href(e) == Some(target))
}

/// Ob irgendein Element dieses Layout-Feld gemessen hat.
fn measured<D: Rendering>(doc: &D, field: impl Fn(&Layout) -> bool) -> bool {
    elements(doc).any(|n| doc.layout(n).is_some_and(|l| field(&l)))
}

/// Nicht gemessen ist nicht bestanden: ein Vermerk `NotRun::CapabilityMissing`
/// (kein Befund), wenn kein Element das Feld trägt, das die Heuristik braucht.
fn unmeasured(id: &str, field: &str, locale: Locale, out: &mut Vec<Finding>) {
    out.push(not_run::note(
        id,
        tr!(
            locale,
            "The host does not measure {field}; this heuristic did not run.",
            "Der Host misst {field} nicht; diese Heuristik lief nicht."
        ),
    ));
}

/// 1.3.2 / 2.4.3: umgekehrte Flex-Richtung oder `order` über bedienbarem
/// Inhalt — Tabreihenfolge und sichtbare Reihenfolge laufen auseinander.
fn order<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    if !measured(doc, |l| l.flex_reversed.is_some() || l.order.is_some()) {
        let field = "flex-direction / order";
        return unmeasured("order/visual-mismatch", field, locale, out);
    }
    for n in elements(doc) {
        let Some(layout) = doc.layout(n) else {
            continue;
        };
        let reversed = layout.flex_reversed == Some(true)
            && n.children()
                .filter(|k| k.kind() == NodeKind::Element && has_content(*k))
                .nth(1)
                .is_some()
            && !a_target(n);
        let reordered = n.children().any(|k| {
            k.kind() == NodeKind::Element
                && doc.layout(k).and_then(|l| l.order).is_some_and(|o| o != 0)
                && has_content(k)
        }) && !a_target(n);
        if reversed || reordered {
            out.push(
                Finding::review(
                    "order/visual-mismatch",
                    pick!(
                        locale,
                        "CSS reorders focusable content (flex-direction: *-reverse or order). \
                         Check that the tab order still follows the visual order.",
                        "CSS ordnet bedienbaren Inhalt um (flex-direction: *-reverse oder \
                         order). Prüfen, ob die Tabreihenfolge der sichtbaren noch folgt.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.3.2", "2.4.3"])
                .at(at(n.id())),
            );
        }
    }
}

/// Das äußerste Element mit dieser Eigenschaft: Nachfahren eines gemeldeten
/// Elements werden nicht noch einmal gemeldet.
fn outermost<'a, N: Node<'a>>(
    candidates: impl Iterator<Item = N>,
    mut hits: impl FnMut(N) -> bool,
) -> Vec<N> {
    let mut reported: HashSet<NodeId> = HashSet::new();
    let mut out = Vec::new();
    for n in candidates {
        if !hits(n) || ancestors(n).any(|a| reported.contains(&a.id())) {
            continue;
        }
        reported.insert(n.id());
        out.push(n);
    }
    out
}

/// Wörter, an denen sich ein Bedienelement zum Anhalten von Bewegung erkennen
/// lässt. Bewusst nur an Bedienelementen gesucht, nicht an Links.
const PAUSE: &[&str] = &[
    // Stämme: „paus" trifft pause, pausar, pausieren, mettre en pause.
    "paus",
    "stop",
    "anhalten",
    "arrêt",
    "deten",
    "motion",
    "animation",
    "bewegung",
    "movimiento",
    "mouvement",
];

/// Der sichtbare oder beschriftende Text eines Bedienelements — eine Näherung
/// ohne Namensberechnung (Tier 3 hat keine Semantik), aber mit den Wegen, auf
/// denen eine Checkbox „Pause motion" üblicherweise beschriftet ist.
fn label<'a, N: Node<'a>>(n: N, labels: &HashMap<ScopedId, Vec<N>>) -> String {
    let mut s = String::new();
    for a in ["aria-label", "title", "value"] {
        if let Some(v) = n.attr(a) {
            s.push_str(v);
            s.push(' ');
        }
    }
    s.push_str(&subtree_text(n));
    if let Some(l) = closest(n, "label") {
        s.push_str(&subtree_text(l));
    }
    if let Some(id) = n.attr("id") {
        for l in labels.get(&scoped_id(n, id)).into_iter().flatten() {
            s.push_str(&subtree_text(*l));
        }
    }
    crate::names::lower(&s)
}

fn is_switch<'a, N: Node<'a>>(n: N) -> bool {
    matches!(n.local_name(), "button" | "input" | "select")
        || matches!(n.attr("role"), Some("button" | "switch" | "checkbox"))
}

/// Die `<label for>` des Dokuments, nach Ziel-ID.
fn labels_by_target<'a, D: Rendering>(doc: &'a D) -> HashMap<ScopedId<'a>, Vec<D::N<'a>>> {
    let mut m: HashMap<ScopedId<'a>, Vec<D::N<'a>>> = HashMap::new();
    for l in elements(doc).filter(|n| n.is_element("label")) {
        if let Some(target) = l.attr("for") {
            m.entry(scoped_id(l, target)).or_default().push(l);
        }
    }
    m
}

/// Ab dieser Dauer verlangt 2.2.2 eine Möglichkeit zum Anhalten („more than
/// five seconds").
const PAUSE_REQUIRED_S: f64 = 5.0;

/// 2.2.2: eine Animation, die nie endet, oder eine endliche, die länger als
/// fünf Sekunden läuft.
///
/// Gemeldet wird je Gruppe, nicht je Element: Ein animiertes SVG aus zwanzig
/// Kreisen ist eine Bewegung. Und gar nicht, wenn die Seite ein Bedienelement
/// zum Anhalten hat — ob es wirkt, sagt diese Heuristik nicht. Auch ein
/// Pulsieren der Deckkraft zählt: WCAG versteht unter Blinken den Wechsel
/// zwischen zwei Darstellungen, der Aufmerksamkeit erregen soll; ob es das
/// tut oder wesentlich ist, entscheidet ein Mensch.
fn moving_content<'d, D: Rendering>(doc: &'d D, locale: Locale, out: &mut Vec<Finding>) {
    // `<marquee>` läuft endlos, ohne eigene Pause und unabhängig von
    // `prefers-reduced-motion` — dafür braucht es kein Layout
    // (auditmysite `pause_stop_hide`, Korpus `no_focus_targets`).
    let with_layout = measured(doc, |l| l.infinite_animation.is_some());
    if !with_layout {
        let field = "animation-iteration-count";
        unmeasured("motion/infinite-animation", field, locale, out);
    }
    if !elements(doc).any(|n| doc.finite_animation_s(n).is_some()) {
        unmeasured("motion/long-animation", "animation-duration", locale, out);
    }
    let endless = |n: D::N<'d>| {
        n.is_element("marquee")
            || (with_layout && doc.layout(n).and_then(|l| l.infinite_animation) == Some(true))
    };
    let long = |n: D::N<'d>| {
        !endless(n)
            && doc
                .finite_animation_s(n)
                .is_some_and(|s| s > PAUSE_REQUIRED_S)
    };
    let endless_hits = outermost(elements(doc), endless);
    let long_hits = outermost(elements(doc), long);
    if (endless_hits.is_empty() && long_hits.is_empty()) || has_pause_control(doc) {
        return;
    }
    let reported = motion_groups(endless_hits, endless);
    for n in &reported {
        let is_marquee = n.is_element("marquee") || n.children().any(|c| c.is_element("marquee"));
        if is_marquee {
            crate::emit(
                out,
                true,
                "motion/infinite-animation",
                pick!(
                    locale,
                    "<marquee> scrolls content endlessly without a user pause mechanism (F16).",
                    "<marquee> bewegt Inhalt endlos ohne Anhalte-Mechanismus für Nutzende (F16).",
                ),
                Severity::High,
                &["2.2.2"],
                n.id(),
            );
        } else {
            out.push(motion_finding(
                "motion/infinite-animation",
                pick!(
                    locale,
                    "An animation repeats endlessly. Check that it can be paused, stopped or \
                     hidden, or that it ends within five seconds.",
                    "Eine Animation wiederholt sich endlos. Prüfen, ob sie sich anhalten, \
                     beenden oder ausblenden lässt oder nach fünf Sekunden endet.",
                ),
                n.id(),
            ));
        }
    }
    let reported: HashSet<NodeId> = reported.iter().map(|n| n.id()).collect();
    for n in motion_groups(long_hits, long) {
        if reported.contains(&n.id()) {
            continue;
        }
        out.push(motion_finding(
            "motion/long-animation",
            pick!(
                locale,
                "An animation runs for more than five seconds. Check that it can be paused, \
                 stopped or hidden, unless it is essential.",
                "Eine Animation läuft länger als fünf Sekunden. Prüfen, ob sie sich anhalten, \
                 beenden oder ausblenden lässt, sofern sie nicht wesentlich ist.",
            ),
            n.id(),
        ));
    }
}

fn has_pause_control<D: Rendering>(doc: &D) -> bool {
    let labels = labels_by_target(doc);
    elements(doc).any(|n| {
        is_switch(n) && {
            let text = label(n, &labels);
            PAUSE.iter().any(|w| text.contains(w))
        }
    })
}

/// Die zu meldenden Elemente: je Elternelement eines, und das Elternelement
/// selbst, wenn sich mehrere seiner Kinder bewegen.
fn motion_groups<'a, N: Node<'a>>(hits: Vec<N>, moving: impl Fn(N) -> bool) -> Vec<N> {
    let mut groups: HashSet<NodeId> = HashSet::new();
    let mut out = Vec::new();
    for n in hits {
        let group = n.parent().unwrap_or(n);
        if !groups.insert(group.id()) {
            continue;
        }
        let several = n
            .parent()
            .is_some_and(|p| p.children().filter(|k| moving(*k)).nth(1).is_some());
        out.push(if several { group } else { n });
    }
    out
}

fn motion_finding(id: &str, message: &str, node: NodeId) -> Finding {
    Finding::review(id, message)
        .with_severity(Severity::Medium)
        .with_wcag(["2.2.2"])
        .at(at(node))
}

/// 1.4.10: ein `min-width`, das bei 320 CSS-px waagerechtes Scrollen erzwingt.
fn reflow<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    if !measured(doc, |l| l.min_width_px.is_some()) {
        return unmeasured("reflow/min-width", "min-width", locale, out);
    }
    let hit = outermost(elements(doc), |n| {
        !may_be_wide(n)
            && !ancestors(n).any(may_be_wide)
            && doc
                .layout(n)
                .and_then(|l| l.min_width_px)
                .is_some_and(|px| px > REFLOW_PX)
    });
    for n in hit {
        // Ausgegeben als `f64`, wie überall in den Regeln: `f32` zöge das
        // Formatieren ein zweites Mal in `a11y-wasm`.
        let px = f64::from(doc.layout(n).and_then(|l| l.min_width_px).unwrap_or(0.0));
        out.push(
            Finding::review(
                "reflow/min-width",
                tr!(
                    locale,
                    "min-width is {px:.0}px — wider than 320px. Check at 400% zoom that the \
                     content reflows without horizontal scrolling.",
                    "min-width ist {px:.0}px — breiter als 320px. Bei 400 % Zoom prüfen, ob \
                     der Inhalt ohne waagerechtes Scrollen umbricht."
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["1.4.10"])
            .at(at(n.id())),
        );
    }
}

/// 2.1.1 / 4.1.2: sieht anklickbar aus, ist aber weder Bedienelement noch per
/// Tastatur erreichbar — das „Suchen" aus einem `<div>`.
///
/// Ein Inline-`onclick`, das schon `keyboard/click-handler-not-focusable`
/// meldet, zählt hier nicht ein zweites Mal.
fn only_pointer<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    // Ohne gemessenes `cursor` läuft nur der `onclick`-Teil.
    if !measured(doc, |l| l.cursor_pointer.is_some()) {
        unmeasured("keyboard/pointer-only", "cursor", locale, out);
    }
    for n in elements(doc) {
        // Kartenmuster: `cursor: pointer` auf einem Kasten, der einen Link oder
        // Knopf enthält — der Klick landet dort (bundesregierung.de: 27
        // Teaserkarten `div.bpa-teaser`).
        if is_control(n)
            || ancestors(n).any(is_control)
            || descendants(n).any(|d| d.kind() == NodeKind::Element && is_control(d))
            || crate::links::click_without_keyboard(n)
        {
            continue;
        }
        let pointer = |k| doc.layout(k).and_then(|l| l.cursor_pointer) == Some(true);
        let clickable = n.has_attr("onclick") || pointer(n);
        // `cursor` vererbt sich: gemeldet wird nur, wo er beginnt.
        let inherited = n
            .parent()
            .is_some_and(|p| pointer(p) && !p.has_attr("onclick"));
        let with_content = n.has_attr("onclick")
            || descendants(n).any(|d| d.kind() == NodeKind::Text && !d.text().trim().is_empty());
        if clickable && !inherited && with_content {
            let onclick_only = n.has_attr("onclick")
                && !n.has_attr("onkeydown")
                && !n.has_attr("onkeyup")
                && !n.has_attr("onkeypress");
            crate::emit(
                out,
                onclick_only,
                "keyboard/pointer-only",
                pick!(
                    locale,
                    "The element looks clickable (cursor: pointer or onclick) but has no role \
                     and no tabindex. If it does something, keyboard users cannot reach it.",
                    "Das Element sieht anklickbar aus (cursor: pointer oder onclick), hat aber \
                     weder Rolle noch tabindex. Wenn es etwas auslöst, erreicht die Tastatur \
                     es nicht.",
                ),
                Severity::High,
                &["2.1.1", "4.1.2"],
                n.id(),
            );
        }
    }
}

/// 2.4.11: ein Bedienelement, das eine fixierte Leiste überdeckt — oder eine
/// Leiste, unter der ein fokussiertes Element verschwinden kann, weil
/// `scroll-padding-top` sie nicht freihält.
///
/// Hat der Host nach dem Fokussieren gemessen (`Rendering::focus_cover`),
/// entscheidet die Messung über das Element: ganz überdeckt heißt `REVIEW`,
/// und das Bit `obscured` (statische Geometrie) zählt für dieses Element
/// nicht mehr. Ohne Fokuslauf bleibt es bei den Bits.
fn covered<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let probed = elements(doc).any(|n| doc.focus_cover(n).is_some());
    if !probed && !measured(doc, |l| l.obscured.is_some() || l.hides_focus.is_some()) {
        let field = "overlap with fixed or sticky elements";
        return unmeasured("focus/obscured", field, locale, out);
    }
    for n in elements(doc) {
        let cover = doc.focus_cover(n);
        if let Some(c) = cover.filter(|c| c.points > 0 && c.covered >= c.points) {
            out.push(
                Finding::review(
                    "focus/obscured",
                    pick!(
                        locale,
                        "After receiving focus, every sample point of this control lies under a \
                         fixed or sticky element. Check that the control is not entirely hidden \
                         when it is focused.",
                        "Nach dem Fokussieren liegt jeder Abtastpunkt dieses Bedienelements unter \
                         einem fixierten oder klebenden Element. Prüfen, ob das Bedienelement \
                         beim Fokussieren nicht ganz verdeckt ist.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["2.4.11"])
                .with_evidence(crate::probes::cover_evidence(c))
                .at(at(n.id())),
            );
            continue;
        }
        let Some(layout) = doc.layout(n) else {
            continue;
        };
        let message = if layout.hides_focus == Some(true) {
            pick!(
                locale,
                "This fixed or sticky bar reaches lower than scroll-padding-top. A control \
                 reached by tabbing backwards can end up entirely hidden under it.",
                "Diese fixierte oder klebende Leiste reicht tiefer als scroll-padding-top. \
                 Ein Bedienelement, das rückwärts per Tab erreicht wird, kann ganz darunter \
                 verschwinden.",
            )
        } else if layout.obscured == Some(true)
            && cover.is_none()
            && per_tab_reachable(n)
            && doc.visually_hidden(n) != Some(true)
        {
            pick!(
                locale,
                "A fixed or sticky element covers this control. Check that it stays \
                 visible when it receives focus.",
                "Ein fixiertes oder klebendes Element überdeckt dieses Bedienelement. \
                 Prüfen, ob es beim Fokussieren sichtbar bleibt.",
            )
        } else {
            continue;
        };
        out.push(
            Finding::review("focus/obscured", message)
                .with_severity(Severity::Medium)
                .with_wcag(["2.4.11"])
                .at(at(n.id())),
        );
    }
}

/// Ein Link mitten im Fließtext: für ihn gilt die Ausnahme „inline" aus 2.5.8.
fn in_running_text<'a, N: Node<'a>>(n: N) -> bool {
    n.is_element("a")
        && n.parent().is_some_and(|p| {
            p.children()
                .any(|k| k.kind() == NodeKind::Text && !k.text().trim().is_empty())
        })
}

/// Eine Checkbox oder ein Radio mit Label: Das Label ist Teil des Ziels, ein
/// Klick darauf trifft das Feld.
fn target_by_label<'a, N: Node<'a>>(n: N, labels: &HashMap<ScopedId, Vec<N>>) -> bool {
    n.is_element("input")
        && n.attr("type")
            .is_some_and(|t| matches!(t.trim().to_ascii_lowercase().as_str(), "checkbox" | "radio"))
        && (closest(n, "label").is_some()
            || n.attr("id")
                .is_some_and(|id| labels.contains_key(&scoped_id(n, id))))
}

fn centre(r: &Rect) -> (f32, f32) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

/// Quadrierter Abstand eines Punkts zu einem Rechteck, 0 innerhalb.
fn gap_sq(p: (f32, f32), r: &Rect) -> f32 {
    let dx = (r.x - p.0).max(p.0 - (r.x + r.width)).max(0.0);
    let dy = (r.y - p.1).max(p.1 - (r.y + r.height)).max(0.0);
    dx * dx + dy * dy
}

/// Mindestgröße eines Ziels nach WCAG 2.5.5 (AAA).
const TARGET_ENHANCED_PX: f32 = 44.0;

fn inert<'a, N: Node<'a>>(n: N) -> bool {
    std::iter::once(n)
        .chain(ancestors(n))
        .any(|a| a.has_attr("inert"))
}

fn aria_hidden<'a, N: Node<'a>>(n: N) -> bool {
    std::iter::once(n)
        .chain(ancestors(n))
        .any(|a| a.attr("aria-hidden").is_some_and(|v| v.trim() == "true"))
}

/// Ein Kasten ganz links oder über dem Dokument — das übliche Verschieben
/// aus dem Bild (`left: -9999px`).
fn outside_of(r: &Rect) -> bool {
    r.x + r.width <= 0.0 || r.y + r.height <= 0.0
}

/// Ein Zeigerziel im Sinne von 2.5.8: ein Bedienelement, unabhängig vom
/// `tabindex`. Mit „roving tabindex" (Karussellpunkte, Tabs, Menüs) hat nur
/// ein Element der Gruppe `tabindex="0"`, die übrigen `-1` — angeklickt
/// werden sie trotzdem (bundesregierung.de, `#slick-slide-control00`,
/// 10 × 10 px).
fn is_pointer_target<'a, N: Node<'a>>(n: N) -> bool {
    // Ein eingebettetes Dokument ist ein Behälter, kein Ziel: Zeigeraktionen
    // nehmen die Ziele darin an, und die beurteilt der Durchgang durch den
    // Rahmen (Understanding 2.5.8, „target").
    if matches!(n.local_name(), "iframe" | "frame" | "object" | "embed") {
        return false;
    }
    let native = match n.local_name() {
        "a" | "area" => n.has_attr("href"),
        "button" | "select" | "textarea" | "summary" => !n.has_attr("disabled"),
        "input" => {
            !n.has_attr("disabled")
                && !n
                    .attr("type")
                    .is_some_and(|t| t.trim().eq_ignore_ascii_case("hidden"))
        }
        _ => false,
    };
    native
        || crate::structure::explicit_role(n).is_some_and(|r| {
            matches!(
                r,
                "button"
                    | "link"
                    | "checkbox"
                    | "radio"
                    | "switch"
                    | "tab"
                    | "menuitem"
                    | "menuitemcheckbox"
                    | "menuitemradio"
                    | "option"
                    | "slider"
                    | "spinbutton"
                    | "treeitem"
            )
        })
        || per_tab_reachable(n)
}

/// Der Bereich, der Zeigeraktionen für das Ziel annimmt. Ein Inline-Kasten
/// (`<a>` um ein Bild) umfasst seine ersetzten Kinder nicht; ein Klick auf
/// das Bild aktiviert aber den Link (Understanding 2.5.8, „target: region of
/// the display that will accept a pointer action"). Deshalb die Vereinigung
/// mit den dargestellten ersetzten Nachfahren.
fn target_box<'d, D: Rendering>(doc: &'d D, n: D::N<'d>) -> Option<Rect> {
    let mut r = doc.bounds(n).filter(|r| !r.is_empty())?;
    let inline = doc
        .computed_style(n)
        .is_some_and(|s| s.display.as_deref() == Some("inline"));
    if !inline {
        return Some(r);
    }
    for d in a11y_dom::descendants(n).filter(|d| {
        matches!(
            d.local_name(),
            "img" | "svg" | "video" | "canvas" | "picture" | "object" | "embed"
        )
    }) {
        let visible = doc
            .computed_style(d)
            .is_none_or(|s| s.display.as_deref() != Some("none"));
        if let Some(k) = doc.bounds(d).filter(|k| !k.is_empty() && visible) {
            let (x0, y0) = (r.x.min(k.x), r.y.min(k.y));
            let x1 = (r.x + r.width).max(k.x + k.width);
            let y1 = (r.y + r.height).max(k.y + k.height);
            r = Rect {
                x: x0,
                y: y0,
                width: x1 - x0,
                height: y1 - y0,
            };
        }
    }
    Some(r)
}

/// Ob ein Element ein Ziel ist, das man sehen und anklicken kann: nicht
/// `inert`, kein `pointer-events: none`, nicht optisch verborgen, nicht aus
/// dem Bild geschoben.
fn clickable<'d, D: Rendering>(doc: &'d D, n: D::N<'d>, r: &Rect) -> bool {
    !inert(n)
        && doc.layout(n).and_then(|l| l.pointer_events_none) != Some(true)
        && doc.visually_hidden(n) != Some(true)
        && !outside_of(r)
}

/// Das Ziel eines Links ohne Fragment — `None` für Verweise innerhalb der
/// Seite, bei denen das Fragment die ganze Funktion ist (`#setup`, `#`).
fn document_target<'a, N: Node<'a>>(n: N) -> Option<&'a str> {
    if !n.is_element("a") {
        return None;
    }
    let href = n.attr("href")?.trim();
    let document = href.split('#').next().unwrap_or("");
    (!document.is_empty()).then_some(document)
}

fn build_equivalent_index<'d, D: Rendering>(
    targets: &[(D::N<'d>, Rect)],
) -> Vec<(&'d str, NodeId, f32)> {
    let mut list: Vec<(&'d str, NodeId, f32)> = Vec::new();
    for (k, kr) in targets {
        let min_side = kr.width.min(kr.height);
        if min_side >= TARGET_PX
            && !aria_hidden(*k)
            && let Some(target) = document_target(*k)
        {
            list.push((target, k.id(), min_side));
        }
    }
    list
}

fn has_equivalent<'a, N: Node<'a>>(n: N, equiv: &[(&str, NodeId, f32)], minimum: f32) -> bool {
    let Some(target) = document_target(n) else {
        return false;
    };
    equiv
        .iter()
        .any(|(t, id, min_side)| *t == target && *id != n.id() && *min_side >= minimum)
}

/// Berechnet alle unter 2.5.8 fallenden Ziele (`(node, rect, animating)`), in
/// Dokumentreihenfolge aus `targets`.
fn collect_small_258<'d, D: Rendering>(
    doc: &'d D,
    targets: &[(D::N<'d>, Rect)],
    labels: &HashMap<ScopedId<'d>, Vec<D::N<'d>>>,
    equiv: &[(&'d str, NodeId, f32)],
) -> Vec<(D::N<'d>, Rect, bool)> {
    let too_small = |r: &Rect| r.width < TARGET_PX || r.height < TARGET_PX;
    let radius = TARGET_PX / 2.0;
    let radius_sq = radius * radius;
    let diam = 2.0 * radius;
    let diam_sq = diam * diam;

    let mut hits = Vec::new();
    for (idx, (n, r)) in targets.iter().enumerate() {
        if !too_small(r) || in_running_text(*n) || target_by_label(*n, labels) {
            continue;
        }
        let m = centre(r);
        let max_neighbor_x = m.0 + diam;
        let min_neighbor_right = m.0 - diam;
        let mut crowds = false;
        for (j, (_, kr)) in targets.iter().enumerate() {
            if j == idx || kr.x >= max_neighbor_x || kr.x + kr.width <= min_neighbor_right {
                continue;
            }
            if kr.y >= m.1 + diam || kr.y + kr.height <= m.1 - diam {
                continue;
            }
            let close = if too_small(kr) {
                let km = centre(kr);
                let (dx, dy) = (m.0 - km.0, m.1 - km.1);
                dx * dx + dy * dy < diam_sq
            } else {
                gap_sq(m, kr) < radius_sq
            };
            if close {
                crowds = true;
                break;
            }
        }
        if !crowds || has_equivalent(*n, equiv, TARGET_PX) {
            continue;
        }
        hits.push((*n, *r, growing(doc, *n)));
    }
    hits
}

/// Ob die Größe des Ziels noch nicht die endgültige ist.
fn growing<'d, D: Rendering>(doc: &'d D, n: D::N<'d>) -> bool {
    doc.layout(n).and_then(|l| l.animating) == Some(true)
}

fn unmeasured_target(locale: Locale, id: &str, wcag: &str, n: NodeId) -> Finding {
    Finding::untested(
        id,
        pick!(
            locale,
            "The target was still animating when measured; its size was not judged.",
            "Das Ziel war beim Messen noch in Bewegung; seine Größe wurde nicht beurteilt.",
        ),
    )
    .with_severity(Severity::Medium)
    .with_wcag([wcag])
    .at(at(n))
}

/// Ob es Zeigerziele gibt, der Host aber an keinem Element eine Box misst.
fn targets_unmeasured<D: Rendering>(doc: &D) -> bool {
    elements(doc).any(is_pointer_target) && !elements(doc).any(|n| doc.bounds(n).is_some())
}

/// 2.5.8: ein Ziel unter 24 × 24 CSS-px, das auch die Abstandsausnahme nicht
/// erfüllt — nach dem Normtext: Ein Kreis von 24 px Durchmesser um die Mitte
/// des Ziels schneidet ein anderes Ziel oder den Kreis eines anderen zu kleinen
/// Ziels. Dazu die Ausnahmen „inline" und „Equivalent".
///
/// Gemessen werden nur Ziele, die man sehen und anklicken kann; Nachbarn unter
/// `inert` oder mit `pointer-events: none` engen nicht ein (auditmysite#705).
/// Ein Ziel, das beim Messen noch wächst, bleibt ungemessen (#706).
fn target_size<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    if targets_unmeasured(doc) {
        return unmeasured("targets/size", "bounds", locale, out);
    }
    let labels = labels_by_target(doc);
    let targets: Vec<(D::N<'_>, Rect)> = elements(doc)
        .filter(|n| is_pointer_target(*n))
        .filter_map(|n| target_box(doc, n).map(|r| (n, r)))
        .filter(|(n, r)| clickable(doc, *n, r))
        .collect();

    let equiv = build_equivalent_index::<D>(&targets);
    for (n, r, is_growing) in collect_small_258(doc, &targets, &labels, &equiv) {
        if is_growing {
            out.push(unmeasured_target(locale, "targets/size", "2.5.8", n.id()));
            continue;
        }
        out.push(
            Finding::review(
                "targets/size",
                tr!(
                    locale,
                    "The target is {:.0} × {:.0}px, under 24 × 24px, and too close to another \
                     target for the spacing exception.",
                    "Das Ziel misst {:.0} × {:.0}px, unter 24 × 24px, und liegt für die \
                     Abstandsausnahme zu nah an einem anderen Ziel.",
                    f64::from(r.width),
                    f64::from(r.height)
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["2.5.8"])
            .at(at(n.id())),
        );
    }
}

/// 2.5.5 (AAA): ein Ziel unter 44 × 44 CSS-px. Ohne Abstandsausnahme — die
/// kennt 2.5.5 nicht —, mit den Ausnahmen „inline" und „Equivalent".
/// Gemeldet wird nur, was 2.5.8 nicht schon meldet.
fn target_size_enhanced<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    if targets_unmeasured(doc) {
        return unmeasured("targets/size-enhanced", "bounds", locale, out);
    }
    let labels = labels_by_target(doc);
    let targets: Vec<(D::N<'_>, Rect)> = elements(doc)
        .filter(|n| is_pointer_target(*n))
        .filter_map(|n| target_box(doc, n).map(|r| (n, r)))
        .filter(|(n, r)| clickable(doc, *n, r))
        .collect();
    let equiv = build_equivalent_index::<D>(&targets);
    let reported: HashSet<NodeId> = collect_small_258(doc, &targets, &labels, &equiv)
        .into_iter()
        .map(|(n, _, _)| n.id())
        .collect();
    for (n, r) in &targets {
        if (r.width >= TARGET_ENHANCED_PX && r.height >= TARGET_ENHANCED_PX)
            || in_running_text(*n)
            || target_by_label(*n, &labels)
            || reported.contains(&n.id())
            || has_equivalent(*n, &equiv, TARGET_ENHANCED_PX)
        {
            continue;
        }
        if growing(doc, *n) {
            out.push(unmeasured_target(
                locale,
                "targets/size-enhanced",
                "2.5.5",
                n.id(),
            ));
            continue;
        }
        out.push(
            Finding::review(
                "targets/size-enhanced",
                tr!(
                    locale,
                    "The target is {:.0} × {:.0}px; enhanced target size (AAA) asks for \
                     44 × 44px.",
                    "Das Ziel misst {:.0} × {:.0}px; die erhöhte Zielgröße (AAA) verlangt \
                     44 × 44px.",
                    f64::from(r.width),
                    f64::from(r.height)
                ),
            )
            .with_severity(Severity::Low)
            .with_wcag(["2.5.5"])
            .at(at(n.id())),
        );
    }
}

/// 2.4.7: beim Fokussieren ändert sich kein Stil, der als Indikator taugt.
///
/// `REVIEW`, solange der Host nur sagt, dass nichts sichtbar wurde. Hat er die
/// Kaskade für den fokussierten Zustand gerechnet und festgestellt, dass der
/// Autor den Rahmen entfernt hat, ohne Ersatz, ist es ein Verstoß (F78) — es
/// sei denn, ein `onfocus`-Handler kann den Hinweis per Skript setzen.
fn focus_visible<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let mut targets = 0usize;
    let mut measured = 0usize;
    let handlers = elements(doc).any(|n| n.has_attr("onfocus") || n.has_attr("onfocusin"));
    for n in elements(doc) {
        if !per_tab_reachable(n) {
            continue;
        }
        targets += 1;
        let layout = doc.layout(n);
        let Some(visible) = layout.as_ref().and_then(|l| l.focus_visible) else {
            continue;
        };
        measured += 1;
        if !visible && !handlers && layout.is_some_and(|l| l.focus_outline_removed == Some(true)) {
            out.push(
                Finding::fail(
                    "focus/indicator-missing",
                    pick!(
                        locale,
                        "The author removed the focus outline and nothing else changes on \
                         focus: keyboard users cannot see where focus is.",
                        "Der Autor hat den Fokusrahmen entfernt, und beim Fokussieren ändert \
                         sich sonst nichts: wer mit der Tastatur bedient, sieht nicht, wo der \
                         Fokus steht.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["2.4.7"])
                .at(at(n.id())),
            );
        } else if !visible {
            out.push(
                Finding::review(
                    "focus/indicator-missing",
                    pick!(
                        locale,
                        "On focus, neither outline, box-shadow, border, background nor text \
                         changes. Check that keyboard focus is visible.",
                        "Beim Fokussieren ändern sich weder outline, box-shadow, Rahmen, \
                         Hintergrund noch Text. Prüfen, ob der Tastaturfokus sichtbar ist.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["2.4.7"])
                .at(at(n.id())),
            );
        }
    }
    // Nicht gemessen ist nicht bestanden.
    if targets > 0 && measured == 0 {
        out.push(not_run::note(
            "focus/indicator-missing",
            pick!(
                locale,
                "The host does not measure focus visibility — that needs a pass that moves \
                 focus.",
                "Der Host misst die Fokus-Sichtbarkeit nicht — das braucht einen Durchgang, \
                 der den Fokus bewegt.",
            ),
        ));
    }
}

/// Länger ist kein Titel, sondern ein Absatz.
const HEADING_CHARS: usize = 80;

/// Größe und Gewicht, die ein ganzer Text mindestens hat: das Kleinste über
/// alle Elemente, die Text tragen. `None`, wenn der Host eines nicht misst.
fn text_style<'d, D: Rendering>(doc: &'d D, n: D::N<'d>) -> Option<(f32, u16)> {
    let mut least: Option<(f32, u16)> = None;
    for t in descendants(n) {
        if t.kind() != NodeKind::Text || t.text().trim().is_empty() {
            continue;
        }
        let style = doc.computed_style(t.parent()?)?;
        let (px, weight) = (style.font_size_px?, style.font_weight?);
        least = Some(least.map_or((px, weight), |(p, w)| (p.min(px), w.min(weight))));
    }
    least
}

/// Ob ein `<p>` oder `<div>` von Form und Ort her ein Titel sein kann: kurzer
/// Text ohne Satzende, nichts Bedienbares darin, nicht Teil von etwas, das
/// schon benannt ist.
fn may_be_heading<'a, N: Node<'a>>(n: N) -> bool {
    if !(n.is_element("p") || n.is_element("div")) || n.has_attr("role") {
        return false;
    }
    if !descendants(n).all(|d| {
        d.kind() != NodeKind::Element
            || d.is_element("br")
            || (is_phrasing(d) && !matches!(d.local_name(), "a" | "img" | "svg"))
    }) {
        return false;
    }
    let text = subtree_text(n);
    let text = text.trim();
    text.chars().count() <= HEADING_CHARS
        && {
            // Eine Kennzahl („≤ 48 h", „ab 49 €") ist groß, überschreibt aber nichts.
            let letters = text.chars().filter(|c| c.is_alphabetic()).count();
            let shown = text.chars().filter(|c| !c.is_whitespace()).count();
            letters * 2 > shown
        }
        && !text.ends_with(['.', ',', ';', ':', '…'])
        && !ancestors(n).any(|a| {
            a.attr("role") == Some("heading")
                || matches!(
                    a.local_name(),
                    "h1" | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "hgroup"
                        | "a"
                        | "button"
                        | "label"
                        | "summary"
                        | "legend"
                        | "caption"
                        | "th"
                        | "figcaption"
                        | "blockquote"
                )
        })
}

/// 1.3.1, F2: ein Absatz, der nur durch Schriftgröße und Gewicht eine
/// Überschrift ist. Verglichen wird mit dem Absatz direkt danach: mindestens
/// 1,4-mal so groß, oder fetter und 1,15-mal so groß. Allein fett bei gleicher
/// Größe genügt nicht, das ist auch Hervorhebung. Eine Zeile direkt nach einer
/// Überschrift ist deren Untertitel (HTML, „Subheadings, subtitles…").
/// `REVIEW`: Ob der Text einen Abschnitt überschreibt, zeigt der Stil nicht.
fn visual_heading<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let (mut candidates, mut measured) = (0usize, 0usize);
    for parent in elements(doc) {
        let kids: Vec<D::N<'_>> = parent
            .children()
            .filter(|c| c.kind() == NodeKind::Element)
            .collect();
        for (i, pair) in kids.windows(2).enumerate() {
            let (n, next) = (pair[0], pair[1]);
            if !next.is_element("p") || !may_be_heading(n) {
                continue;
            }
            let after_heading = i > 0
                && (matches!(
                    kids[i - 1].local_name(),
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                ) || kids[i - 1].attr("role") == Some("heading"));
            let chars = |n| subtree_text(n).trim().chars().count();
            if after_heading || chars(next) <= chars(n) {
                continue;
            }
            candidates += 1;
            let (Some((px, weight)), Some((body, body_weight))) =
                (text_style(doc, n), text_style(doc, next))
            else {
                continue;
            };
            measured += 1;
            if px >= body * 1.4 || (weight >= body_weight + 200 && px >= body * 1.15) {
                out.push(
                    Finding::review(
                        "headings/visual-only",
                        pick!(
                            locale,
                            "The text looks like a heading but is not marked up as one.",
                            "Der Text sieht wie eine Überschrift aus, ist aber nicht als solche \
                             ausgezeichnet.",
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .with_wcag(["1.3.1"])
                    .at(at(n.id())),
                );
            }
        }
    }
    if candidates > 0 && measured == 0 {
        unmeasured(
            "headings/visual-only",
            "font-size, font-weight",
            locale,
            out,
        );
    }
}

pub(crate) const METAS: [Meta; 9] = [
    Meta {
        ids: &["order/visual-mismatch"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["1.3.2", "2.4.3"],
        primary_wcag: Some("1.3.2"),
        severity: Severity::Medium,
        help: "Visual order and tab order should match; CSS reordering (flex-direction: \
               *-reverse, order) over focusable content is a hint they do not.",
        help_de: de_text!(
            "Sichtbare Reihenfolge und Tabreihenfolge sollen übereinstimmen; CSS-\
                  Umordnung über bedienbarem Inhalt ist ein Hinweis, dass sie es nicht tun."
        ),
    },
    Meta {
        ids: &["motion/infinite-animation", "motion/long-animation"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["2.2.2"],
        primary_wcag: Some("2.2.2"),
        severity: Severity::Medium,
        help: "Movement that lasts longer than five seconds needs a way to pause, stop or \
               hide it. A pulsing opacity counts as blinking; whether motion is essential is \
               for a person to judge.",
        help_de: de_text!(
            "Bewegung, die länger als fünf Sekunden läuft, braucht eine Möglichkeit, sie \
                  anzuhalten, zu beenden oder auszublenden. Pulsierende Deckkraft zählt als \
                  Blinken; ob Bewegung wesentlich ist, entscheidet ein Mensch."
        ),
    },
    Meta {
        ids: &["reflow/min-width"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["1.4.10"],
        primary_wcag: Some("1.4.10"),
        severity: Severity::Medium,
        help: "Content must reflow at 320 CSS pixels wide; a min-width above that forces \
               horizontal scrolling.",
        help_de: de_text!(
            "Inhalt muss bei 320 CSS-Pixeln Breite umbrechen; ein min-width darüber \
                  erzwingt waagerechtes Scrollen."
        ),
    },
    Meta {
        ids: &["keyboard/pointer-only"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["2.1.1", "4.1.2"],
        primary_wcag: Some("2.1.1"),
        severity: Severity::High,
        help: "Whatever reacts to a click must be a control: a <button> or <a>, or a role and \
               tabindex with keyboard handling.",
        help_de: de_text!(
            "Was auf einen Klick reagiert, muss ein Bedienelement sein: <button> oder <a>, \
                  oder Rolle und tabindex mit Tastaturbedienung."
        ),
    },
    Meta {
        ids: &["focus/obscured"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["2.4.11"],
        primary_wcag: Some("2.4.11"),
        severity: Severity::Medium,
        help: "A focused control must not be entirely hidden by fixed or sticky content. \
               Seen: the bits obscured and hides_focus, and, when the host ran a focus pass, \
               Rendering::focus_cover (sample points under fixed or sticky elements after the \
               host focused and scrolled the control); the probe replaces the static bit for \
               that control. Sampling approximates \"entirely\", so the result stays a review. \
               Which scroll a real Tab produces is not settled; the host records how it \
               scrolled.",
        help_de: de_text!(
            "Ein fokussiertes Bedienelement darf nicht ganz von fixiertem oder klebendem \
                  Inhalt verdeckt sein. Gesehen werden die Bits obscured und hides_focus und, \
                  wenn der Host einen Fokuslauf gemacht hat, Rendering::focus_cover \
                  (Abtastpunkte unter fixierten oder klebenden Elementen, nachdem der Host das \
                  Bedienelement fokussiert und gescrollt hat); die Messung ersetzt für dieses \
                  Bedienelement das statische Bit. Die Abtastung nähert \"ganz\" nur an, das \
                  Ergebnis bleibt Review. Welchen Scroll ein echtes Tab erzeugt, ist offen; der \
                  Host hält fest, wie er gescrollt hat."
        ),
    },
    Meta {
        ids: &["targets/size"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["2.5.8"],
        primary_wcag: Some("2.5.8"),
        severity: Severity::Medium,
        help: "Targets need at least 24 × 24 CSS pixels, or enough spacing to their \
               neighbours.",
        help_de: de_text!(
            "Ziele brauchen mindestens 24 × 24 CSS-Pixel oder genug Abstand zu ihren \
                  Nachbarn."
        ),
    },
    Meta {
        ids: &["targets/size-enhanced"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["2.5.5"],
        primary_wcag: Some("2.5.5"),
        severity: Severity::Low,
        help: "Enhanced target size (AAA): targets of at least 44 × 44 CSS pixels.",
        help_de: de_text!("Erhöhte Zielgröße (AAA): Ziele von mindestens 44 × 44 CSS-Pixeln."),
    },
    Meta {
        ids: &["focus/indicator-missing"],
        tier: Tier::Rendering,
        scope: Scope::Rendered,
        wcag: &["2.4.7"],
        primary_wcag: Some("2.4.7"),
        severity: Severity::High,
        help: "Keyboard focus must be visible on every control.",
        help_de: de_text!("Der Tastaturfokus muss an jedem Bedienelement sichtbar sein."),
    },
    Meta {
        ids: &["headings/visual-only"],
        tier: Tier::Rendering,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "Text that works as a heading must be an <h1> to <h6>, not only look like one.",
        help_de: de_text!(
            "Text, der als Überschrift dient, muss <h1> bis <h6> sein, nicht nur so aussehen."
        ),
    },
];

/// Die Auswertungsfunktionen, in derselben Reihenfolge wie [`METAS`].
pub(crate) fn functions<D: Rendering>() -> [fn(&D, Locale, &mut Vec<Finding>); 9] {
    [
        order,
        moving_content,
        reflow,
        only_pointer,
        covered,
        target_size,
        target_size_enhanced,
        focus_visible,
        visual_heading,
    ]
}
