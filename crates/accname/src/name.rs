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

use a11y_dom::{
    ComputedStyle, GeneratedText, Node, NodeId, NodeKind, PseudoElement, Rendering, TextTransform,
    ancestors, descendants,
};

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

/// What the computation reads from a host's [`Rendering`], independent of the
/// host type.
trait Darstellung<N> {
    fn stil(&self, node: N) -> Option<ComputedStyle>;
    fn umwandlung(&self, node: N) -> Option<TextTransform>;
    fn pseudo(&self, node: N, pseudo: PseudoElement) -> Option<GeneratedText>;
}

struct Gerendert<'n, D>(&'n D);

impl<'n, D: Rendering> Darstellung<D::N<'n>> for Gerendert<'n, D> {
    fn stil(&self, node: D::N<'n>) -> Option<ComputedStyle> {
        self.0.computed_style(node)
    }

    fn umwandlung(&self, node: D::N<'n>) -> Option<TextTransform> {
        self.0.text_transform(node)
    }

    fn pseudo(&self, node: D::N<'n>, pseudo: PseudoElement) -> Option<GeneratedText> {
        self.0.generated_text(node, pseudo)
    }
}

/// Computed style per element, as far as the host knows it (tier 3). `None` if
/// the host has no rendering data; then the behaviour without layout applies:
/// every child is set apart, and only what is hidden by attribute counts as
/// hidden.
type Stil<'s, N> = Option<&'s dyn Darstellung<N>>;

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
/// Some places of the specification depend on rendering, and only here are they
/// decided rather than approximated:
///
/// - **Separators in the content walk (2F):** a child with `display: inline`
///   (or `contents`) attaches directly, every other one is set apart by spaces,
///   as in WPT `accname/name/comp_name_from_content.html`. Replaced elements
///   (`img`, `svg`, `br`, …) stay set apart.
/// - **Hidden (2A):** `display: none` on the node or an ancestor, and
///   `visibility: hidden`/`collapse` on the node.
/// - **Generated content (2F):** the text of `::before` and `::after` from
///   [`Rendering::generated_text`], without an added space unless the
///   pseudo-element is not inline.
/// - **`text-transform`:** `uppercase` and `lowercase` from
///   [`Rendering::text_transform`], as browsers do. Other values and languages
///   with casing rules of their own leave the text as it is in the source.
///
/// Where the host provides no style for an element, the behaviour of [`name`]
/// applies to that element; generated text it cannot determine is left out.
pub fn name_rendered<'n, D: Rendering>(
    doc: &'n D,
    node: D::N<'n>,
    ids: &IdIndex<'n, D::N<'n>>,
) -> Option<String> {
    name_mit_stil(node, ids, Some(&Gerendert(doc)))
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
    description_mit_stil(node, ids, Some(&Gerendert(doc)))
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
        verweis_versteckt: ist_versteckt(node, true) || per_stil_versteckt(stil, node, true),
        wurzel: node.id(),
        title_als_name: false,
    };
    berechne(&mut ctx, node, false, false);
    ctx.title_als_name
}

enum Action<N> {
    Enter {
        node: N,
        rekursion: bool,
        via_verweis: bool,
    },
    Return(String),
}

enum Frame<N> {
    RestoreHidden {
        prev_verweis_versteckt: bool,
    },
    LabelledBy {
        node: N,
        rekursion: bool,
        via_verweis: bool,
        rolle: Option<&'static str>,
        verboten: bool,
        remaining: Vec<N>,
        teile: Vec<String>,
        selbst_besucht: bool,
    },
    Labels {
        node: N,
        rekursion: bool,
        via_verweis: bool,
        rolle: Option<&'static str>,
        wert: Option<String>,
        remaining: Vec<N>,
        try_wrapping: bool,
        in_label_prev_hidden: bool,
        teile: Vec<String>,
    },
    Content {
        node: N,
        remaining: Vec<N>,
        out: String,
        pending_abgesetzt: bool,
        pending_is_br: bool,
    },
}

/// The core of the computation (iterative to avoid stack overflow on deeply
/// nested trees).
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
    let mut frames: Vec<Frame<N>> = Vec::new();
    let mut action = Action::Enter {
        node,
        rekursion,
        via_verweis,
    };

    loop {
        match action {
            Action::Enter {
                node,
                rekursion,
                via_verweis,
            } => {
                let vorher = ctx.verweis_versteckt;
                if via_verweis
                    && !vorher
                    && (ist_versteckt(node, true) || per_stil_versteckt(ctx.stil, node, true))
                {
                    ctx.verweis_versteckt = true;
                    frames.push(Frame::RestoreHidden {
                        prev_verweis_versteckt: vorher,
                    });
                }

                // Step 1: cycle guard. Not a step of its own in the specification,
                // but it requires in several places that already visited nodes are
                // skipped.
                if !ctx.besucht.insert(node.id()) {
                    action = Action::Return(String::new());
                    continue;
                }

                if node.kind() == NodeKind::Text {
                    // Step 2G
                    action = Action::Return(textknoten(ctx.stil, node));
                    continue;
                }

                let rolle = role(node);

                // Step 2A: hidden nodes do not count, unless they are explicitly
                // pulled in by IDREF.
                if !via_verweis
                    && !ctx.verweis_versteckt
                    && (ist_versteckt(node, !rekursion)
                        || per_stil_versteckt(ctx.stil, node, !rekursion))
                {
                    action = Action::Return(String::new());
                    continue;
                }

                // Roles that prohibit naming: at the root of the computation no
                // name results at all (accname 1.2, 4.3.2, "Initialization"), not
                // through aria-labelledby or title either. As part of another
                // name, 2C and 2D are left out, but their content still counts.
                let verboten = rolle.is_some_and(name_is_prohibited);
                if verboten && !rekursion && !via_verweis {
                    action = Action::Return(String::new());
                    continue;
                }

                // Step 2B: aria-labelledby. Applies only at the root of the
                // computation, not within a reference resolution already in
                // progress.
                if ctx.ziel == Ziel::Name
                    && !via_verweis
                    && let Some(v) = node.attr("aria-labelledby")
                {
                    let mut targets: Vec<N> = v
                        .split_whitespace()
                        .filter_map(|id| ctx.ids.get(node, id))
                        .collect();
                    if !targets.is_empty() {
                        targets.reverse();
                        let ziel = targets.pop().unwrap();
                        let mut selbst_besucht = false;
                        // A self-reference computes the node a second time,
                        // without 2B: the cycle guard must not swallow it on
                        // its first appearance.
                        if ziel == node {
                            selbst_besucht = true;
                            ctx.besucht.remove(&node.id());
                        }
                        frames.push(Frame::LabelledBy {
                            node,
                            rekursion,
                            via_verweis,
                            rolle,
                            verboten,
                            remaining: targets,
                            teile: Vec::new(),
                            selbst_besucht,
                        });
                        action = Action::Enter {
                            node: ziel,
                            rekursion: true,
                            via_verweis: true,
                        };
                        continue;
                    }
                }

                action = step_2c_to_2i(
                    ctx,
                    &mut frames,
                    node,
                    rekursion,
                    via_verweis,
                    rolle,
                    verboten,
                );
            }
            Action::Return(val) => match frames.pop() {
                None => return val,
                Some(Frame::RestoreHidden {
                    prev_verweis_versteckt,
                }) => {
                    ctx.verweis_versteckt = prev_verweis_versteckt;
                    action = Action::Return(val);
                }
                Some(Frame::LabelledBy {
                    node,
                    rekursion,
                    via_verweis,
                    rolle,
                    verboten,
                    mut remaining,
                    mut teile,
                    mut selbst_besucht,
                }) => {
                    teile.push(val);
                    if let Some(ziel) = remaining.pop() {
                        if ziel == node && !selbst_besucht {
                            selbst_besucht = true;
                            ctx.besucht.remove(&node.id());
                        }
                        frames.push(Frame::LabelledBy {
                            node,
                            rekursion,
                            via_verweis,
                            rolle,
                            verboten,
                            remaining,
                            teile,
                            selbst_besucht,
                        });
                        action = Action::Enter {
                            node: ziel,
                            rekursion: true,
                            via_verweis: true,
                        };
                    } else {
                        let s = teile.join(" ");
                        if !s.trim().is_empty() {
                            action = Action::Return(s);
                        } else {
                            action = step_2c_to_2i(
                                ctx,
                                &mut frames,
                                node,
                                rekursion,
                                via_verweis,
                                rolle,
                                verboten,
                            );
                        }
                    }
                }
                Some(Frame::Labels {
                    node,
                    rekursion,
                    via_verweis,
                    rolle,
                    wert,
                    mut remaining,
                    try_wrapping,
                    in_label_prev_hidden,
                    mut teile,
                }) => {
                    ctx.verweis_versteckt = in_label_prev_hidden;
                    let t = flatten(&val);
                    if !t.trim().is_empty() {
                        teile.push(t);
                    }
                    if let Some(next) = remaining.pop() {
                        let prev_hidden = ctx.verweis_versteckt;
                        ctx.verweis_versteckt = prev_hidden || ist_versteckt(next, true);
                        frames.push(Frame::Labels {
                            node,
                            rekursion,
                            via_verweis,
                            rolle,
                            wert,
                            remaining,
                            try_wrapping,
                            in_label_prev_hidden: prev_hidden,
                            teile,
                        });
                        action = Action::Enter {
                            node: next,
                            rekursion: true,
                            via_verweis: false,
                        };
                    } else if teile.is_empty() && try_wrapping {
                        if let Some(wrap) = a11y_dom::closest(node, "label") {
                            let prev_hidden = ctx.verweis_versteckt;
                            ctx.verweis_versteckt = prev_hidden || ist_versteckt(wrap, true);
                            frames.push(Frame::Labels {
                                node,
                                rekursion,
                                via_verweis,
                                rolle,
                                wert,
                                remaining: Vec::new(),
                                try_wrapping: false,
                                in_label_prev_hidden: prev_hidden,
                                teile,
                            });
                            action = Action::Enter {
                                node: wrap,
                                rekursion: true,
                                via_verweis: false,
                            };
                        } else if let Some(s) =
                            natives_label_fallback(node).filter(|s| !s.trim().is_empty())
                        {
                            action = Action::Return(s);
                        } else {
                            action = step_2e_to_2i(
                                ctx,
                                &mut frames,
                                node,
                                rekursion,
                                via_verweis,
                                rolle,
                                wert,
                            );
                        }
                    } else if !teile.is_empty() {
                        action = Action::Return(teile.join(" "));
                    } else if let Some(s) =
                        natives_label_fallback(node).filter(|s| !s.trim().is_empty())
                    {
                        action = Action::Return(s);
                    } else {
                        action = step_2e_to_2i(
                            ctx,
                            &mut frames,
                            node,
                            rekursion,
                            via_verweis,
                            rolle,
                            wert,
                        );
                    }
                }
                Some(Frame::Content {
                    node,
                    mut remaining,
                    mut out,
                    pending_abgesetzt,
                    pending_is_br,
                }) => {
                    anhaengen(&mut out, &val, pending_abgesetzt);
                    // A line break separates, although it contributes nothing itself.
                    if pending_is_br {
                        out.push(' ');
                    }
                    if let Some(kind) = remaining.pop() {
                        let sep = abgesetzt(ctx.stil, kind);
                        let is_br = kind.is_element("br");
                        frames.push(Frame::Content {
                            node,
                            remaining,
                            out,
                            pending_abgesetzt: sep,
                            pending_is_br: is_br,
                        });
                        action = Action::Enter {
                            node: kind,
                            rekursion: true,
                            via_verweis: false,
                        };
                    } else {
                        action = inhalt_fertig(ctx, node, out);
                    }
                }
            },
        }
    }
}

fn step_2c_to_2i<'a, N: Node<'a>>(
    ctx: &mut Ctx<'_, 'a, N>,
    frames: &mut Vec<Frame<N>>,
    node: N,
    rekursion: bool,
    via_verweis: bool,
    rolle: Option<&'static str>,
    verboten: bool,
) -> Action<N> {
    // Step 2C: aria-label.
    if !verboten && let Some(label) = node.attr("aria-label") {
        // Only ASCII white space is dropped; U+00A0 is part of the name,
        // but on its own it is not one.
        let leer = label.trim().is_empty();
        let label = label.trim_ascii();
        // For an embedded control within a recursion its value wins, not
        // its label.
        if !leer && !(rekursion && ist_eingebettetes_steuerelement(rolle)) {
            return Action::Return(label.to_string());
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
        match natives_label_kind(ctx.stil, node) {
            NativeLabel::Ready(Some(s)) if !s.trim().is_empty() => {
                ctx.title_als_name |= node.id() == ctx.wurzel && node.is_element("iframe");
                return Action::Return(s);
            }
            NativeLabel::Ready(_) => {}
            NativeLabel::FromLabels => {
                let mut labels: Vec<N> = ctx
                    .ids
                    .labels_for(node)
                    .iter()
                    .copied()
                    .filter(|&l| !per_stil_versteckt(ctx.stil, l, true))
                    .collect();
                if !labels.is_empty() {
                    labels.reverse();
                    let first = labels.pop().unwrap();
                    let prev_hidden = ctx.verweis_versteckt;
                    ctx.verweis_versteckt = prev_hidden || ist_versteckt(first, true);
                    frames.push(Frame::Labels {
                        node,
                        rekursion,
                        via_verweis,
                        rolle,
                        wert,
                        remaining: labels,
                        try_wrapping: true,
                        in_label_prev_hidden: prev_hidden,
                        teile: Vec::new(),
                    });
                    return Action::Enter {
                        node: first,
                        rekursion: true,
                        via_verweis: false,
                    };
                }
                if let Some(wrap) = a11y_dom::closest(node, "label") {
                    let prev_hidden = ctx.verweis_versteckt;
                    ctx.verweis_versteckt = prev_hidden || ist_versteckt(wrap, true);
                    frames.push(Frame::Labels {
                        node,
                        rekursion,
                        via_verweis,
                        rolle,
                        wert,
                        remaining: Vec::new(),
                        try_wrapping: false,
                        in_label_prev_hidden: prev_hidden,
                        teile: Vec::new(),
                    });
                    return Action::Enter {
                        node: wrap,
                        rekursion: true,
                        via_verweis: false,
                    };
                }
                if let Some(s) = natives_label_fallback(node).filter(|s| !s.trim().is_empty()) {
                    return Action::Return(s);
                }
            }
        }
    }

    step_2e_to_2i(ctx, frames, node, rekursion, via_verweis, rolle, wert)
}

fn step_2e_to_2i<'a, N: Node<'a>>(
    ctx: &mut Ctx<'_, 'a, N>,
    frames: &mut Vec<Frame<N>>,
    node: N,
    rekursion: bool,
    via_verweis: bool,
    rolle: Option<&'static str>,
    wert: Option<String>,
) -> Action<N> {
    // Step 2E: embedded control within a recursion; here the value counts, not
    // the label.
    if let Some(wert) = wert {
        return Action::Return(wert);
    }

    // Step 2F: name from content. Allowed if the role provides for it, if the
    // node was reached through a reference, or if we are already in the content
    // walk anyway.
    let aus_inhalt = rolle.is_some_and(allows_name_from_content) || via_verweis || rekursion;
    if aus_inhalt {
        let mut out = String::new();
        pseudo_anhaengen(ctx.stil, &mut out, node, PseudoElement::Before);
        let mut kids: Vec<N> = node.children().collect();
        kids.reverse();
        if let Some(first) = kids.pop() {
            let sep = abgesetzt(ctx.stil, first);
            let is_br = first.is_element("br");
            frames.push(Frame::Content {
                node,
                remaining: kids,
                out,
                pending_abgesetzt: sep,
                pending_is_br: is_br,
            });
            return Action::Enter {
                node: first,
                rekursion: true,
                via_verweis: false,
            };
        }
        return inhalt_fertig(ctx, node, out);
    }

    step_2i(ctx, node)
}

/// The end of step 2F: `::after` follows the last child; without any text the
/// computation goes on with step 2I.
fn inhalt_fertig<'a, N: Node<'a>>(ctx: &mut Ctx<'_, 'a, N>, node: N, mut out: String) -> Action<N> {
    pseudo_anhaengen(ctx.stil, &mut out, node, PseudoElement::After);
    if !out.trim().is_empty() {
        Action::Return(out)
    } else {
        step_2i(ctx, node)
    }
}

/// Generated content (accname 1.2, "Name From Generated Content"). What the
/// host did not measure or cannot determine contributes nothing.
fn pseudo_anhaengen<'a, N: Node<'a>>(
    stil: Stil<'_, N>,
    out: &mut String,
    node: N,
    pseudo: PseudoElement,
) {
    if let Some(GeneratedText::Text {
        text,
        transform,
        set_apart,
    }) = stil.and_then(|s| s.pseudo(node, pseudo))
    {
        anhaengen(out, &umgewandelt(node, &text, transform), set_apart);
    }
}

/// The text of a text node, with the `text-transform` of its parent.
fn textknoten<'a, N: Node<'a>>(stil: Stil<'_, N>, node: N) -> String {
    let transform = stil
        .zip(node.parent())
        .and_then(|(s, p)| Some((p, s.umwandlung(p)?)));
    match transform {
        Some((eltern, t)) => umgewandelt(eltern, node.text(), t),
        None => node.text().to_string(),
    }
}

/// Languages whose upper or lower case differs from the Unicode default
/// mapping, or may do so depending on the browser.
const EIGENE_SCHREIBUNG: &[&str] = &["az", "ba", "crh", "el", "ga", "hy", "lt", "tr", "tt"];

/// `text-transform` where the result is certain, otherwise the text unchanged:
/// not for other values than `uppercase` and `lowercase`, not in
/// [`EIGENE_SCHREIBUNG`], and not for a Σ in lower case, whose form depends on
/// its position in the word. Without `lang` the default mapping applies.
fn umgewandelt<'a, N: Node<'a>>(element: N, text: &str, transform: TextTransform) -> String {
    let gross = match transform {
        TextTransform::Uppercase => true,
        TextTransform::Lowercase if !text.contains('Σ') => false,
        _ => return text.to_string(),
    };
    let sprache = std::iter::once(element)
        .chain(ancestors(element))
        .find_map(|n| n.attr("lang").or_else(|| n.attr("xml:lang")))
        .and_then(|l| l.trim().split('-').next())
        .unwrap_or_default();
    if EIGENE_SCHREIBUNG
        .iter()
        .any(|s| s.eq_ignore_ascii_case(sprache))
    {
        return text.to_string();
    }
    if gross {
        text.chars().flat_map(char::to_uppercase).collect()
    } else {
        text.chars().flat_map(char::to_lowercase).collect()
    }
}

fn step_2i<'a, N: Node<'a>>(ctx: &mut Ctx<'_, 'a, N>, node: N) -> Action<N> {
    // Step 2I: title as the last fallback.
    if let Some(t) = node.attr("title")
        && !t.trim().is_empty()
    {
        ctx.title_als_name |= node.id() == ctx.wurzel;
        return Action::Return(t.to_string());
    }
    Action::Return(String::new())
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
    match stil.stil(kind).and_then(|s| s.display) {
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
    let eigen = stil.stil(node);
    let unsichtbar = eigen
        .as_ref()
        .and_then(|s| s.visibility.as_deref())
        .is_some_and(|v| matches!(v, "hidden" | "collapse"));
    let ohne_anzeige =
        |s: Option<ComputedStyle>| s.and_then(|s| s.display).as_deref() == Some("none");
    unsichtbar
        || ohne_anzeige(eigen)
        || (mit_vorfahren && ancestors(node).any(|a| ohne_anzeige(stil.stil(a))))
}

/// Without rendering data only explicit hiding can be detected:
/// `aria-hidden="true"` and the `hidden` attribute. `display: none` and
/// `visibility: hidden` need tier 3 and stay undetected here.
fn ist_versteckt<'a, N: Node<'a>>(node: N, mit_vorfahren: bool) -> bool {
    if node.attr("aria-hidden") == Some("true") || node.has_attr("hidden") {
        return true;
    }
    mit_vorfahren
        && ancestors(node).any(|a| a.attr("aria-hidden") == Some("true") || a.has_attr("hidden"))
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

enum NativeLabel {
    Ready(Option<String>),
    FromLabels,
}

/// Step 2D: the text alternative provided by HTML itself, per
/// [HTML-AAM](https://www.w3.org/TR/html-aam-1.0/).
fn natives_label_kind<'a, N: Node<'a>>(stil: Stil<'_, N>, node: N) -> NativeLabel {
    // Labelling elements: with style, the same separation rules as in 2F.
    let beschriftung = |n: N| match stil {
        Some(_) => teilbaum_text(stil, n),
        None => subtree_plain(n),
    };
    let tag = node.local_name();
    match tag {
        "img" | "area" => NativeLabel::Ready(node.attr("alt").map(str::to_string)),
        "input" => {
            let ty = node
                .attr("type")
                .map(|t| t.trim().to_ascii_lowercase())
                .unwrap_or_else(|| "text".into());
            match ty.as_str() {
                "button" => NativeLabel::Ready(node.attr("value").map(str::to_string)),
                "submit" => {
                    NativeLabel::Ready(Some(node.attr("value").unwrap_or("Submit").to_string()))
                }
                "reset" => {
                    NativeLabel::Ready(Some(node.attr("value").unwrap_or("Reset").to_string()))
                }
                "image" => match node.attr("alt") {
                    Some(alt) => NativeLabel::Ready(Some(alt.to_string())),
                    None => NativeLabel::FromLabels,
                },
                _ => NativeLabel::FromLabels,
            }
        }
        "textarea" | "select" | "meter" | "progress" | "output" => NativeLabel::FromLabels,
        "fieldset" => NativeLabel::Ready(erstes_kind_mit_tag(node, "legend").map(beschriftung)),
        "figure" => NativeLabel::Ready(
            descendants(node)
                .find(|d| d.is_element("figcaption"))
                .map(beschriftung),
        ),
        "table" => NativeLabel::Ready(erstes_kind_mit_tag(node, "caption").map(beschriftung)),
        "svg" => NativeLabel::Ready(erstes_kind_mit_tag(node, "title").map(subtree_plain)),
        "iframe" => NativeLabel::Ready(node.attr("title").map(str::to_string)),
        _ => NativeLabel::Ready(None),
    }
}

/// Fallback for controls whose `<label>` elements yielded no name.
fn natives_label_fallback<'a, N: Node<'a>>(node: N) -> Option<String> {
    match node.local_name() {
        "input" => {
            let ty = node
                .attr("type")
                .map(|t| t.trim().to_ascii_lowercase())
                .unwrap_or_else(|| "text".into());
            if ty == "image" {
                Some("Submit Query".to_string())
            } else {
                placeholder(node)
            }
        }
        "textarea" => placeholder(node),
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

/// Text of `legend`, `figcaption` and `caption`. Separators per [`abgesetzt`];
/// with style, subtrees hidden by style drop out. Iterative for stack safety.
fn teilbaum_text<'a, N: Node<'a>>(stil: Stil<'_, N>, wurzel: N) -> String {
    enum Step<N> {
        Enter(N),
        Exit { kind: N, abgesetzt: bool },
    }
    let davor = |n: N| {
        let mut out = String::new();
        pseudo_anhaengen(stil, &mut out, n, PseudoElement::Before);
        out
    };
    let mut stack: Vec<Step<N>> = wurzel
        .children()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(Step::Enter)
        .collect();
    let mut buffers: Vec<String> = vec![davor(wurzel)];
    while let Some(step) = stack.pop() {
        match step {
            Step::Enter(kind) => match kind.kind() {
                NodeKind::Text => {
                    let out = buffers.last_mut().unwrap();
                    anhaengen(out, &textknoten(stil, kind), abgesetzt(stil, kind));
                }
                NodeKind::Element if per_stil_versteckt(stil, kind, false) => {}
                NodeKind::Element => {
                    let sep = abgesetzt(stil, kind);
                    buffers.push(davor(kind));
                    stack.push(Step::Exit {
                        kind,
                        abgesetzt: sep,
                    });
                    let kids: Vec<N> = kind.children().collect();
                    for k in kids.into_iter().rev() {
                        stack.push(Step::Enter(k));
                    }
                }
            },
            Step::Exit { kind, abgesetzt } => {
                let mut innen = buffers.pop().unwrap();
                pseudo_anhaengen(stil, &mut innen, kind, PseudoElement::After);
                let out = buffers.last_mut().unwrap();
                anhaengen(out, &innen, abgesetzt);
                if kind.is_element("br") {
                    out.push(' ');
                }
            }
        }
    }
    let mut out = buffers.pop().unwrap();
    pseudo_anhaengen(stil, &mut out, wurzel, PseudoElement::After);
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
