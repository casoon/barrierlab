//! The name computation per
//! [Accessible Name and Description Computation 1.2](https://w3c.github.io/accname/),
//! section 4.3.2.
//!
//! The step numbers in the code (2A to 2I) allow every branch to be checked
//! against the normative text. They follow the lettering of accname 1.1; 1.2
//! letters three of these steps differently: aria-label is 2C here and 2D in 1.2,
//! the host language label 2D here and 2E in 1.2, the embedded control 2E here
//! and 2C in 1.2.

use std::collections::HashSet;

use a11y_dom::{ComputedStyle, Node, NodeId, NodeKind, Rendering, ancestors, descendants};

use crate::index::IdIndex;
use crate::role::{allows_name_from_content, name_is_prohibited, role};

/// What is being computed. The difference is small, but it affects step 2B: for
/// a description every reference target is computed as for a name, but
/// `aria-labelledby` is not followed, because it is already part of an ongoing
/// reference traversal (accname 1.2, 2B). `aria-label` applies to both.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ziel {
    Name,
    Beschreibung,
}

/// Computed style per element, as far as the host knows it (tier 3). `None` if
/// the host has no rendering data; then the behaviour without layout applies:
/// every child is set apart, and only what is hidden by attribute counts as
/// hidden.
type Stil<'s, N> = Option<&'s dyn Fn(N) -> Option<ComputedStyle>>;

struct Ctx<'i, 'a, N: Node<'a>> {
    ids: &'i IdIndex<'a, N>,
    stil: Stil<'i, N>,
    /// Nodes already visited in this computation. Prevents endless loops through
    /// `aria-labelledby` cycles.
    besucht: HashSet<NodeId>,
    ziel: Ziel,
    /// The root pulled in by IDREF was hidden: step 2A then does not apply to its
    /// whole subtree (accname 1.2, 2A).
    verweis_versteckt: bool,
    /// The node whose name or description is being computed.
    wurzel: NodeId,
    /// `title` has contributed to the name of the root.
    title_als_name: bool,
}

/// Computes the accessible name.
///
/// Returns `None` if no name results, which differs from an empty name.
pub fn name<'a, N: Node<'a>>(node: N, ids: &IdIndex<'a, N>) -> Option<String> {
    name_mit_stil(node, ids, None)
}

/// Computes the accessible name using the host's computed styles.
///
/// Two places of the specification depend on layout, and only here are they
/// decided rather than approximated:
///
/// - **Separators in the content walk (2F):** a child with `display: inline`
///   (or `contents`) attaches directly, every other one is set apart by spaces,
///   as in WPT `accname/name/comp_name_from_content.html`. Replaced elements
///   (`img`, `svg`, `br`, …) stay set apart.
/// - **Hidden (2A):** `display: none` on the node or an ancestor, and
///   `visibility: hidden`/`collapse` on the node.
///
/// Where the host provides no style for an element, the behaviour of [`name`]
/// applies to that element.
pub fn name_rendered<'n, D: Rendering>(
    doc: &'n D,
    node: D::N<'n>,
    ids: &IdIndex<'n, D::N<'n>>,
) -> Option<String> {
    let stil = |n: D::N<'n>| doc.computed_style(n);
    name_mit_stil(node, ids, Some(&stil))
}

fn name_mit_stil<'a, N: Node<'a>>(
    node: N,
    ids: &IdIndex<'a, N>,
    stil: Stil<'_, N>,
) -> Option<String> {
    let mut ctx = Ctx {
        ids,
        stil,
        besucht: HashSet::new(),
        ziel: Ziel::Name,
        verweis_versteckt: false,
        wurzel: node.id(),
        title_als_name: false,
    };
    let s = flatten(&berechne(&mut ctx, node, false, false));
    (!s.is_empty()).then_some(s)
}

/// Computes the accessible description.
pub fn description<'a, N: Node<'a>>(node: N, ids: &IdIndex<'a, N>) -> Option<String> {
    description_mit_stil(node, ids, None)
}

/// Computes the accessible description using the host's computed styles.
pub fn description_rendered<'n, D: Rendering>(
    doc: &'n D,
    node: D::N<'n>,
    ids: &IdIndex<'n, D::N<'n>>,
) -> Option<String> {
    let stil = |n: D::N<'n>| doc.computed_style(n);
    description_mit_stil(node, ids, Some(&stil))
}

fn description_mit_stil<'a, N: Node<'a>>(
    node: N,
    ids: &IdIndex<'a, N>,
    stil: Stil<'_, N>,
) -> Option<String> {
    // The description follows the same procedure, only with aria-describedby
    // as the entry point and title as the last fallback.
    if let Some(v) = node.attr("aria-describedby") {
        let mut ctx = Ctx {
            ids,
            stil,
            besucht: HashSet::new(),
            ziel: Ziel::Beschreibung,
            verweis_versteckt: false,
            wurzel: node.id(),
            title_als_name: false,
        };
        let mut teile = Vec::new();
        for id in v.split_whitespace() {
            if let Some(ziel) = ids.get(node, id) {
                teile.push(berechne(&mut ctx, ziel, true, true));
            }
        }
        let s = flatten(&teile.join(" "));
        if !s.is_empty() {
            return Some(s);
        }
    }
    // title serves as description only if it has not already provided the
    // name.
    let title = node.attr("title")?;
    let flat = flatten(title);
    if flat.is_empty() || name_stammt_aus_title(node, ids, stil) {
        return None;
    }
    Some(flat)
}

/// Whether `title` provides the name: in step 2I or as the native alternative
/// of an `iframe`.
fn name_stammt_aus_title<'a, N: Node<'a>>(
    node: N,
    ids: &IdIndex<'a, N>,
    stil: Stil<'_, N>,
) -> bool {
    let mut ctx = Ctx {
        ids,
        stil,
        besucht: HashSet::new(),
        ziel: Ziel::Name,
        // A hidden element keeps the source of its name too.
        verweis_versteckt: ist_versteckt(node) || per_stil_versteckt(stil, node, true),
        wurzel: node.id(),
        title_als_name: false,
    };
    berechne(&mut ctx, node, false, false);
    ctx.title_als_name
}

/// The core of the computation.
///
/// `rekursion` = the call comes from step 2F (content walk),
/// `via_verweis` = the node was reached through
/// `aria-labelledby`/`aria-describedby`. Both flags change the behaviour of
/// the specification in several places.
fn berechne<'a, N: Node<'a>>(
    ctx: &mut Ctx<'_, 'a, N>,
    node: N,
    rekursion: bool,
    via_verweis: bool,
) -> String {
    let vorher = ctx.verweis_versteckt;
    if via_verweis && !vorher && (ist_versteckt(node) || per_stil_versteckt(ctx.stil, node, true)) {
        ctx.verweis_versteckt = true;
    }
    let s = berechne_knoten(ctx, node, rekursion, via_verweis);
    ctx.verweis_versteckt = vorher;
    s
}

fn berechne_knoten<'a, N: Node<'a>>(
    ctx: &mut Ctx<'_, 'a, N>,
    node: N,
    rekursion: bool,
    via_verweis: bool,
) -> String {
    // Step 1: cycle guard. Not a step of its own in the specification, but it
    // requires in several places that already visited nodes are skipped.
    if !ctx.besucht.insert(node.id()) {
        return String::new();
    }

    if node.kind() == NodeKind::Text {
        // Step 2G
        return node.text().to_string();
    }

    let rolle = role(node);

    // Step 2A: hidden nodes do not count, unless they are explicitly pulled
    // in by IDREF.
    if !via_verweis
        && !ctx.verweis_versteckt
        && (ist_versteckt(node) || per_stil_versteckt(ctx.stil, node, !rekursion))
    {
        return String::new();
    }

    // Roles that prohibit naming: at the root of the computation no name
    // results at all (accname 1.2, 4.3.2, "Initialization"), not through
    // aria-labelledby or title either. As part of another name, 2C and 2D are
    // left out, but their content still counts.
    let verboten = rolle.is_some_and(name_is_prohibited);
    if verboten && !rekursion && !via_verweis {
        return String::new();
    }

    // Step 2B: aria-labelledby. Applies only at the root of the computation,
    // not within a reference resolution already in progress.
    if ctx.ziel == Ziel::Name && !via_verweis {
        if let Some(v) = node.attr("aria-labelledby") {
            let mut teile = Vec::new();
            let mut selbst_besucht = false;
            for id in v.split_whitespace() {
                if let Some(ziel) = ctx.ids.get(node, id) {
                    // A self-reference computes the node a second time, without 2B:
                    // the cycle guard must not swallow it on its first appearance.
                    if ziel == node && !selbst_besucht {
                        selbst_besucht = true;
                        ctx.besucht.remove(&node.id());
                    }
                    teile.push(berechne(ctx, ziel, true, true));
                }
            }
            let s = teile.join(" ");
            if !s.trim().is_empty() {
                return s;
            }
        }
    }

    // Step 2C: aria-label.
    if !verboten {
        if let Some(label) = node.attr("aria-label") {
            // Only ASCII white space is dropped; U+00A0 is part of the name,
            // but on its own it is not one.
            let leer = label.trim().is_empty();
            let label = label.trim_ascii();
            // For an embedded control within a recursion its value wins, not
            // its label.
            if !leer && !(rekursion && ist_eingebettetes_steuerelement(rolle)) {
                return label.to_string();
            }
        }
    }

    // A control embedded in a label yields its value, even if it is labelled
    // itself.
    let wert = if rekursion {
        eingebetteter_wert(node, rolle)
    } else {
        None
    };

    // Step 2D: the text alternative from HTML itself.
    if !verboten && (via_verweis || wert.is_none()) {
        if let Some(s) = natives_label(ctx, node) {
            if !s.trim().is_empty() {
                ctx.title_als_name |= node.id() == ctx.wurzel && node.is_element("iframe");
                return s;
            }
        }
    }

    // Step 2E: embedded control within a recursion; here the value counts, not
    // the label.
    if let Some(wert) = wert {
        return wert;
    }

    // Step 2F: name from content. Allowed if the role provides for it, if the
    // node was reached through a reference, or if we are already in the content
    // walk anyway.
    let aus_inhalt = rolle.is_some_and(allows_name_from_content) || via_verweis || rekursion;
    if aus_inhalt {
        let mut s = String::new();
        for kind in node.children() {
            let teil = berechne(ctx, kind, true, false);
            anhaengen(&mut s, &teil, abgesetzt(ctx.stil, kind));
            // A line break separates, although it contributes nothing itself.
            if kind.is_element("br") {
                s.push(' ');
            }
        }
        if !s.trim().is_empty() {
            return s;
        }
    }

    // Step 2I: title as the last fallback.
    if let Some(t) = node.attr("title") {
        if !t.trim().is_empty() {
            ctx.title_als_name |= node.id() == ctx.wurzel;
            return t.to_string();
        }
    }

    String::new()
}

/// Whether a child is set apart by spaces in the content walk. Without style
/// every child is, text included: inline elements cannot be recognised without
/// layout, and a decision by tag got real pages wrong (0.11.1).
fn abgesetzt<'a, N: Node<'a>>(stil: Stil<'_, N>, kind: N) -> bool {
    let Some(stil) = stil else {
        return true;
    };
    if kind.kind() == NodeKind::Text {
        return false;
    }
    if ist_ersetztes_element(kind.local_name()) {
        return true;
    }
    match stil(kind).and_then(|s| s.display) {
        Some(display) => !matches!(display.as_str(), "inline" | "contents"),
        None => true,
    }
}

/// Replaced elements are often `inline` in the style, but are named like a
/// block of their own.
fn ist_ersetztes_element(tag: &str) -> bool {
    matches!(
        tag,
        "img" | "svg" | "canvas" | "video" | "audio" | "iframe" | "object" | "embed"
    )
}

fn anhaengen(ziel: &mut String, teil: &str, abgesetzt: bool) {
    if teil.is_empty() {
        return;
    }
    if abgesetzt {
        ziel.push(' ');
        ziel.push_str(teil);
        ziel.push(' ');
    } else {
        ziel.push_str(teil);
    }
}

/// Hidden by computed style. `display: none` is not inherited as a value, only
/// in effect, so the ancestors count, but only at the root of the computation
/// (`mit_vorfahren`): in the content walk a hidden ancestor would already have
/// dropped out itself.
fn per_stil_versteckt<'a, N: Node<'a>>(stil: Stil<'_, N>, node: N, mit_vorfahren: bool) -> bool {
    let Some(stil) = stil else {
        return false;
    };
    let eigen = stil(node);
    let unsichtbar = eigen
        .as_ref()
        .and_then(|s| s.visibility.as_deref())
        .is_some_and(|v| matches!(v, "hidden" | "collapse"));
    let ohne_anzeige =
        |s: Option<ComputedStyle>| s.and_then(|s| s.display).as_deref() == Some("none");
    unsichtbar
        || ohne_anzeige(eigen)
        || (mit_vorfahren && ancestors(node).any(|a| ohne_anzeige(stil(a))))
}

/// Without rendering data only explicit hiding can be detected:
/// `aria-hidden="true"` and the `hidden` attribute. `display: none` and
/// `visibility: hidden` need tier 3 and stay undetected here.
fn ist_versteckt<'a, N: Node<'a>>(node: N) -> bool {
    if node.attr("aria-hidden") == Some("true") || node.has_attr("hidden") {
        return true;
    }
    ancestors(node).any(|a| a.attr("aria-hidden") == Some("true") || a.has_attr("hidden"))
}

fn ist_eingebettetes_steuerelement(rolle: Option<&str>) -> bool {
    matches!(
        rolle,
        Some(
            "textbox"
                | "searchbox"
                | "combobox"
                | "listbox"
                | "slider"
                | "spinbutton"
                | "progressbar"
                | "scrollbar"
                | "checkbox"
                | "radio"
                | "switch"
        )
    )
}

/// Step 2E: the value of an embedded control.
fn eingebetteter_wert<'a, N: Node<'a>>(node: N, rolle: Option<&str>) -> Option<String> {
    match rolle? {
        "textbox" | "searchbox" => node
            .attr("value")
            .map(str::to_string)
            .or_else(|| Some(subtree_plain(node))),
        "combobox" | "listbox" => {
            // The selected option; without a selection the first one.
            let gewaehlt = descendants(node)
                .filter(|d| d.is_element("option"))
                .find(|d| d.has_attr("selected"))
                .or_else(|| descendants(node).find(|d| d.is_element("option")))?;
            Some(subtree_plain(gewaehlt))
        }
        "slider" | "spinbutton" | "progressbar" | "scrollbar" => node
            .attr("aria-valuetext")
            .or_else(|| node.attr("aria-valuenow"))
            .or_else(|| node.attr("value"))
            .map(str::to_string),
        _ => None,
    }
}

/// Step 2D: the text alternative provided by HTML itself, per
/// [HTML-AAM](https://www.w3.org/TR/html-aam-1.0/).
fn natives_label<'a, N: Node<'a>>(ctx: &mut Ctx<'_, 'a, N>, node: N) -> Option<String> {
    let stil = ctx.stil;
    // Labelling elements: with style, the same separation rules as in 2F.
    let beschriftung = |n: N| match stil {
        Some(_) => teilbaum_text(stil, n),
        None => subtree_plain(n),
    };
    let tag = node.local_name();
    match tag {
        "img" | "area" => node.attr("alt").map(str::to_string),
        "input" => {
            let ty = node
                .attr("type")
                .map(|t| t.trim().to_ascii_lowercase())
                .unwrap_or_else(|| "text".into());
            match ty.as_str() {
                "button" => node.attr("value").map(str::to_string),
                "submit" => Some(node.attr("value").unwrap_or("Submit").to_string()),
                "reset" => Some(node.attr("value").unwrap_or("Reset").to_string()),
                "image" => node
                    .attr("alt")
                    .map(str::to_string)
                    .or_else(|| label_elemente(ctx, node))
                    .or_else(|| Some("Submit Query".to_string())),
                _ => label_elemente(ctx, node).or_else(|| placeholder(node)),
            }
        }
        "textarea" => label_elemente(ctx, node).or_else(|| placeholder(node)),
        "select" | "meter" | "progress" | "output" => label_elemente(ctx, node),
        "fieldset" => erstes_kind_mit_tag(node, "legend").map(beschriftung),
        "figure" => descendants(node)
            .find(|d| d.is_element("figcaption"))
            .map(beschriftung),
        "table" => erstes_kind_mit_tag(node, "caption").map(beschriftung),
        "svg" => erstes_kind_mit_tag(node, "title").map(subtree_plain),
        "iframe" => node.attr("title").map(str::to_string),
        _ => None,
    }
}

/// In HTML-AAM `placeholder` comes after `title`: with a `title` nothing is
/// left here, and step 2I takes it.
fn placeholder<'a, N: Node<'a>>(node: N) -> Option<String> {
    if node.attr("title").is_some_and(|t| !t.trim().is_empty()) {
        return None;
    }
    node.attr("placeholder").map(str::to_string)
}

fn erstes_kind_mit_tag<'a, N: Node<'a>>(node: N, tag: &str) -> Option<N> {
    node.children().find(|c| c.is_element(tag))
}

/// The `<label>` elements of a form control: wrapping or via `for`.
///
/// The content of a label is computed recursively like any name (accname 1.2,
/// 2F): image alternatives, embedded values and hidden content count by the same
/// rules. The control itself is already visited and does not flow back into its
/// own label.
///
/// A label that is not rendered contributes nothing; that is how browsers
/// compute it (measured in Chrome via CDP: name `""`). Unlike
/// `aria-labelledby`, HTML-AAM does not pull in hidden labels. Without style
/// this cannot be detected, and the label counts.
fn label_elemente<'a, N: Node<'a>>(ctx: &mut Ctx<'_, 'a, N>, node: N) -> Option<String> {
    let mut teile: Vec<String> = Vec::new();

    let ids = ctx.ids;
    for &l in ids.labels_for(node) {
        if per_stil_versteckt(ctx.stil, l, true) {
            continue;
        }
        let t = label_text(ctx, l);
        if !t.trim().is_empty() {
            teile.push(t);
        }
    }
    if teile.is_empty() {
        if let Some(l) = a11y_dom::closest(node, "label") {
            let t = label_text(ctx, l);
            if !t.trim().is_empty() {
                teile.push(t);
            }
        }
    }

    (!teile.is_empty()).then(|| teile.join(" "))
}

fn label_text<'a, N: Node<'a>>(ctx: &mut Ctx<'_, 'a, N>, label: N) -> String {
    // A label hidden by attribute is explicitly pulled in: step 2A then does
    // not apply to its subtree.
    let outer = ctx.verweis_versteckt;
    ctx.verweis_versteckt = outer || ist_versteckt(label);
    let text = berechne(ctx, label, true, false);
    ctx.verweis_versteckt = outer;
    flatten(&text)
}

/// Text of `legend`, `figcaption` and `caption`. Separators per [`abgesetzt`];
/// with style, subtrees hidden by style drop out.
fn teilbaum_text<'a, N: Node<'a>>(stil: Stil<'_, N>, wurzel: N) -> String {
    fn sammle<'a, N: Node<'a>>(stil: Stil<'_, N>, node: N, out: &mut String) {
        for kind in node.children() {
            let teil = match kind.kind() {
                NodeKind::Text => kind.text().to_string(),
                _ if per_stil_versteckt(stil, kind, false) => continue,
                _ => {
                    let mut innen = String::new();
                    sammle(stil, kind, &mut innen);
                    innen
                }
            };
            anhaengen(out, &teil, abgesetzt(stil, kind));
            if kind.is_element("br") {
                out.push(' ');
            }
        }
    }
    let mut out = String::new();
    sammle(stil, wurzel, &mut out);
    flatten(&out)
}

fn subtree_plain<'a, N: Node<'a>>(node: N) -> String {
    flatten(&a11y_dom::subtree_text(node))
}

/// The specification requires a "flat string": line breaks and runs of spaces
/// become a single space, leading and trailing ones are dropped. ASCII white
/// space is meant: a no-break space stays.
pub(crate) fn flatten(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s.split_ascii_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}
