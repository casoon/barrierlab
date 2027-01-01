//! The internal host: structure from `html5_parser::Document` (via
//! `a11y-dom`), semantics from `accname`, rendering from `style-cascade`.

use std::cell::RefCell;
use std::collections::HashMap;

use a11y_dom::{
    ColorPairs, ComputedStyle, Document, GeneratedImage, Layout, Node, NodeId, NodeKind, Rect,
    Rendering, Semantics, ancestors,
};
use a11y_rules::per_tab_reachable;
use accname::IdIndex;
use html5_parser::Document as Html5Document;
use style_cascade::{Cascade, Environment, FocusIndicator, Specified};
use stylesheet_parse::Stylesheet;

type Html5Node<'a> = a11y_dom::Html5Node<'a>;

pub(crate) struct Host<'a> {
    doc: &'a Html5Document,
    ids: IdIndex<'a, Html5Node<'a>>,
    cascade: Cascade,
    /// Styles are known to be incomplete: no colour is claimed.
    incomplete: bool,
    duplicate_attrs: &'a [(u32, u32, usize)],
    display_none_chain: RefCell<HashMap<NodeId, bool>>,
    rendered_cache: RefCell<HashMap<NodeId, bool>>,
    style_cache: RefCell<HashMap<NodeId, ComputedStyle>>,
    name_cache: RefCell<HashMap<NodeId, Option<String>>>,
}

impl<'a> Host<'a> {
    pub(crate) fn new(
        doc: &'a Html5Document,
        sheets: &[Stylesheet],
        env: Environment,
        missing_sheets: bool,
        duplicate_attrs: &'a [(u32, u32, usize)],
    ) -> Self {
        let root = <Html5Document as Document>::root(doc);
        let cascade = Cascade::new(sheets, env);
        Host {
            doc,
            ids: IdIndex::build(root),
            incomplete: missing_sheets || !cascade.unresolved_imports().is_empty(),
            duplicate_attrs,
            cascade,
            display_none_chain: RefCell::default(),
            rendered_cache: RefCell::default(),
            style_cache: RefCell::default(),
            name_cache: RefCell::default(),
        }
    }

    fn has_display_none_chain(&self, node: Html5Node<'_>) -> bool {
        let start = if node.kind() == NodeKind::Element {
            Some(node)
        } else {
            node.parent().filter(|p| p.kind() == NodeKind::Element)
        };
        let Some(start) = start else {
            return false;
        };
        let mut uncached = Vec::new();
        let mut cur = Some(start);
        let mut hidden = false;
        while let Some(el) = cur {
            if let Some(&cached) = self.display_none_chain.borrow().get(&el.id()) {
                hidden = cached;
                break;
            }
            uncached.push(el);
            cur = el.parent().filter(|p| p.kind() == NodeKind::Element);
        }
        for el in uncached.into_iter().rev() {
            hidden = hidden
                || matches!(
                    self.cascade.specified(el, "display"),
                    Specified::Set(v) if v.trim().eq_ignore_ascii_case("none")
                );
            self.display_none_chain.borrow_mut().insert(el.id(), hidden);
        }
        hidden
    }

    pub(crate) fn unresolved_imports(&self) -> &[String] {
        self.cascade.unresolved_imports()
    }

    /// Der angegebene Wert, klein geschrieben: `Some(None)` für den
    /// Anfangswert, `None`, wenn er sich nicht bestimmen lässt.
    fn value(&self, node: Html5Node<'_>, prop: &str) -> Option<Option<String>> {
        match self.cascade.specified(node, prop) {
            Specified::Set(v) => Some(Some(v.trim().to_ascii_lowercase())),
            Specified::Unset => Some(None),
            Specified::Unknown => None,
        }
    }

    /// Die laufenden Animationen des Elements als (Wiederholungen, Dauer):
    /// Name nicht `none`, nicht `paused`. Die Liste der Namen bestimmt, wie
    /// viele es sind; die übrigen `animation-*`-Listen gehören paarweise dazu,
    /// eine kürzere wiederholt sich, eine längere wird abgeschnitten (CSS
    /// Animations Level 1, §3).
    fn running_animations(&self, node: Html5Node<'_>) -> Option<Vec<(String, String)>> {
        let list = |p: &str, initial: &str| -> Option<Vec<String>> {
            let v = self.value(node, p)?.unwrap_or_else(|| initial.to_string());
            Some(v.split(',').map(|s| s.trim().to_string()).collect())
        };
        let names = list("animation-name", "none")?;
        let durations = list("animation-duration", "0s")?;
        let counts = list("animation-iteration-count", "1")?;
        let states = list("animation-play-state", "running")?;
        let at = |l: &[String], i: usize| l[i % l.len()].clone();
        Some(
            names
                .iter()
                .enumerate()
                .filter(|(i, name)| *name != "none" && at(&states, *i) != "paused")
                .map(|(i, _)| (at(&counts, i), at(&durations, i)))
                .collect(),
        )
    }

    /// Ob auf dem Element eine Animation endlos läuft: `infinite` und Dauer
    /// über 0.
    fn infinite_animation(&self, node: Html5Node<'_>) -> Option<bool> {
        Some(
            self.running_animations(node)?
                .iter()
                .any(|(count, duration)| {
                    count == "infinite" && seconds(duration).is_some_and(|d| d > 0.0)
                }),
        )
    }

    /// Dauer mal Wiederholungen der längsten endlichen Animation, 0 ohne eine.
    /// `None`, wenn sich eine davon nicht lesen lässt, etwa `calc()`.
    fn longest_finite_animation(&self, node: Html5Node<'_>) -> Option<f64> {
        self.running_animations(node)?
            .iter()
            .filter(|(count, _)| count != "infinite")
            .try_fold(0.0_f64, |longest, (count, duration)| {
                let iters = count
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 0.0)?;
                let active = seconds(duration)? * iters;
                Some(longest.max(active))
            })
    }
}

fn seconds(value: &str) -> Option<f64> {
    let val = match value.strip_suffix("ms") {
        Some(ms) => ms.parse::<f64>().ok().map(|ms| ms / 1000.0),
        None => value.strip_suffix('s')?.parse().ok(),
    }?;
    (val.is_finite() && val >= 0.0).then_some(val)
}

impl Document for Host<'_> {
    type N<'n>
        = Html5Node<'n>
    where
        Self: 'n;

    fn root(&self) -> Self::N<'_> {
        <Html5Document as Document>::root(self.doc)
    }

    fn duplicate_attributes(&self) -> Option<Vec<(u32, u32, usize)>> {
        Some(self.duplicate_attrs.to_vec())
    }
}

impl Semantics for Host<'_> {
    fn role<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::role(node).map(str::to_string)
    }

    fn accessible_name<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        if let Some(cached) = self.name_cache.borrow().get(&node.id()) {
            return cached.clone();
        }
        let computed = accname::name_rendered(self, node, &self.ids);
        self.name_cache
            .borrow_mut()
            .insert(node.id(), computed.clone());
        computed
    }

    fn accessible_description<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::description_rendered(self, node, &self.ids)
    }

    /// `aria-hidden="true"` or `inert` on the node or an ancestor. The
    /// `hidden` attribute is a rendering matter (UA `display: none` in the
    /// cascade) and reaches the rules through [`Rendering::is_rendered`].
    fn is_ignored<'n>(&'n self, node: Self::N<'n>) -> bool {
        std::iter::once(node)
            .chain(ancestors(node))
            .any(|n| n.attr("aria-hidden") == Some("true") || n.has_attr("inert"))
    }
}

impl Rendering for Host<'_> {
    fn computed_style<'n>(&'n self, node: Self::N<'n>) -> Option<ComputedStyle> {
        if node.kind() != NodeKind::Element {
            return None;
        }
        if let Some(cached) = self.style_cache.borrow().get(&node.id()) {
            return Some(cached.clone());
        }
        let mut style = self.cascade.computed_style(node);
        if self.incomplete {
            // A missing sheet may set any colour: claim none, so the
            // contrast rules come out undetermined instead of passed.
            // `display` and `visibility` stay: hiding still works.
            style.color = None;
            style.background_color = None;
            style.own_background_color = None;
            style.border_top_color = None;
            // It may also set `appearance: none`: only a value the known
            // sheets give is claimed, so without one the control rules
            // did not run instead of passing.
            style.appearance = style.appearance.filter(|a| a == "none");
        }
        self.style_cache
            .borrow_mut()
            .insert(node.id(), style.clone());
        Some(style)
    }

    /// The lower bound of a viewport-dependent font size, such as the `MIN`
    /// of `clamp()` (casoon/barrierlab#302).
    fn font_size_min_px<'n>(&'n self, node: Self::N<'n>) -> Option<f32> {
        (node.kind() == NodeKind::Element)
            .then(|| self.cascade.font_size_min_px(node))
            .flatten()
    }

    /// Without layout there are no boxes.
    fn bounds<'n>(&'n self, _node: Self::N<'n>) -> Option<Rect> {
        None
    }

    /// Gradients, `opacity` and `text-shadow`: the exact colour pairs, not
    /// a pixel sample (the text lies over one part of a gradient, which part
    /// a static host does not know).
    fn color_pairs<'n>(&'n self, node: Self::N<'n>) -> Option<ColorPairs> {
        if self.incomplete {
            return None;
        }
        self.cascade.color_pairs(node)
    }

    /// Images the stylesheets insert: `content: url(…)` on `::before` and
    /// `::after`, `background-image: url(…)`. `None` without complete
    /// stylesheets or with an unresolved `@import`.
    fn generated_images<'n>(&'n self, node: Self::N<'n>) -> Option<Vec<GeneratedImage>> {
        if self.incomplete {
            return None;
        }
        self.cascade.generated_images(node)
    }

    fn frame_has_focusable<'n>(&'n self, node: Self::N<'n>) -> Option<bool> {
        if !node.is_element("iframe") {
            return None;
        }
        let srcdoc = node.attr("srcdoc")?;
        let parsed = html5_parser::parse(srcdoc).document;
        let has = a11y_dom::elements(&parsed).any(|n| {
            !std::iter::once(n)
                .chain(ancestors(n))
                .any(|a| a.has_attr("hidden") || a.has_attr("inert"))
                && per_tab_reachable(n)
        });
        Some(has)
    }

    /// Neither the node nor an ancestor has `display: none` (which includes
    /// the `hidden` attribute through the UA rules), and the node is not
    /// `visibility: hidden|collapse`.
    fn is_rendered<'n>(&'n self, node: Self::N<'n>) -> bool {
        // Only the two values: `computed_style` also walks the ancestors for the
        // colours, which made this cubic in the nesting depth.
        if let Some(&cached) = self.rendered_cache.borrow().get(&node.id()) {
            return cached;
        }
        let rendered = if self.has_display_none_chain(node) {
            false
        } else {
            let el = if node.kind() == NodeKind::Element {
                Some(node)
            } else {
                node.parent().filter(|p| p.kind() == NodeKind::Element)
            };
            !el.is_some_and(|e| {
                self.value(e, "visibility")
                    .flatten()
                    .is_some_and(|v| matches!(v.as_str(), "hidden" | "collapse"))
            })
        };
        self.rendered_cache.borrow_mut().insert(node.id(), rendered);
        rendered
    }

    /// The common "screen reader only" patterns, on the node or an ancestor
    /// (a clip hides the descendants too): `clip-path: inset(50%)` (or more),
    /// `clip: rect(0 0 0 0)` on a positioned box, a box of at most 1 px in
    /// both directions with `overflow: hidden`. Missing stylesheets: not
    /// measured.
    fn visually_hidden<'n>(&'n self, node: Self::N<'n>) -> Option<bool> {
        if self.incomplete || node.kind() != NodeKind::Element {
            return None;
        }
        Some(self.cascade.visually_hidden(node))
    }

    /// Nur an dargestellten Elementen und mit vollständigen Stylesheets, wie
    /// [`Rendering::layout`].
    fn finite_animation_s<'n>(&'n self, node: Self::N<'n>) -> Option<f64> {
        if self.incomplete || node.kind() != NodeKind::Element || !self.is_rendered(node) {
            return None;
        }
        self.longest_finite_animation(node)
    }

    /// Was die Kaskade über die Anordnung sagt: `order`, umgekehrte
    /// Flex-Richtung, `cursor: pointer` und endlose Animationen — nur an
    /// dargestellten Elementen, wie ein Browser sie nur an Elementen mit
    /// Layout-Objekt misst. Ein Wert, den die Kaskade nicht bestimmen kann,
    /// bleibt `None`; fehlen Stylesheets, ist nichts gemessen. Was ein Layout
    /// braucht (`min-width` in Pixeln, Überdeckung, Fokus), misst er nicht.
    fn layout<'n>(&'n self, node: Self::N<'n>) -> Option<Layout> {
        if self.incomplete || node.kind() != NodeKind::Element || !self.is_rendered(node) {
            return None;
        }
        let flex = matches!(
            self.value(node, "display"),
            Some(Some(d)) if d == "flex" || d == "inline-flex"
        );
        let flex_reversed = if flex {
            self.value(node, "flex-direction")
                .map(|d| d.is_some_and(|d| d.ends_with("-reverse")))
        } else {
            Some(false)
        };
        let order = self
            .value(node, "order")
            .and_then(|o| o.map_or(Some(0), |o| o.parse().ok()));
        let cursor_pointer = self
            .value(node, "cursor")
            .map(|c| c.as_deref() == Some("pointer"));
        // Nur wo die Tabtaste hinkommt: die Kaskade wird dafür je Element ein
        // zweites Mal gerechnet.
        let (focus_visible, focus_outline_removed) = if per_tab_reachable(node) {
            match self.cascade.focus_indicator(node) {
                FocusIndicator::Shown => (Some(true), Some(false)),
                FocusIndicator::Removed => (Some(false), Some(true)),
                FocusIndicator::Unknown => (None, None),
            }
        } else {
            (None, None)
        };
        Some(Layout {
            flex_reversed,
            order,
            cursor_pointer,
            infinite_animation: self.infinite_animation(node),
            focus_visible,
            focus_outline_removed,
            ..Layout::default()
        })
    }
}
