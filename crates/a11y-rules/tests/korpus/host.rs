//! Ein Host für den Korpus, der alle Tiers aus dem HTML eines Falls bedient.
//!
//! - **Struktur:** `html5-parser` → `Arena`. Ein `<template shadowrootmode>`
//!   wird zur Shadow Root seines Elternelements; die Kinder eines
//!   `<x-slotted>` darin gelten als per `<slot>` eingesetzter Inhalt des
//!   äußeren Bereichs.
//! - **Semantik:** Rolle und Name über `accname` (mit Stilen), `is_ignored`
//!   bei `aria-hidden="true"` oder `inert` am Knoten oder einem Vorfahren.
//! - **Darstellung:** aus dem `style`-Attribut, vererbt wie in CSS, darunter
//!   die UA-Vorgaben für `display` (`hidden` → `none`). Was CSS nicht als
//!   Eigenschaft kennt, kommt über eigene Eigenschaften:
//!   `--x`/`--y`/`--w`/`--h` (Kasten, Vorgabe 0/0/100/30),
//!   `--obscured`, `--hides-focus`, `--focus-visible`, `--animating`,
//!   `--infinite-animation`, `--flex-reversed`, `--visually-hidden` (je `1`/`0`),
//!   `--animation-seconds` (längste endliche Animation, Vorgabe 0),
//!   `--scroll-overflow` (px), `--backdrop` (Leuchtdichten, kommagetrennt),
//!   `--bg-unknown: 1` (effektiver Hintergrund nicht auflösbar), `--pairs`
//!   (genau bekannte Farbpaare `Text/Grund`, kommagetrennt; ohne lesbares Paar
//!   leer) und `--halo` (Schattenfarben, kommagetrennt).
//!   `--unmeasured` am `<html>` nennt Felder, die der Host an keinem Element
//!   misst: `layout`, `focus-visible`, `obscured`, `order`, `min-width`,
//!   `cursor`, `animation`, `pointer-events`, `hides-focus`, `scroll`,
//!   `visually-hidden`, `style`, `bounds`, `unrendered` (kein Stil für nicht
//!   Dargestelltes, wie ein Host aus einem Layout-Schnappschuss),
//!   `unrendered-fields` (dafür nur `display: none`, sonst nichts).
//!   Messungen an der laufenden Seite (casoon/barrierlab#130), je an dem Element,
//!   das sie betrifft: `--frame-reachable` (`1`/`0`, Vorgabe `1`; das Wort
//!   `frames` in `--unmeasured` schaltet die Messung ab); `transform` und
//!   `rotate` am Element selbst (Vorgabe `none`, so wie der Browser sie berechnet
//!   serialisiert: `matrix(…)`, Winkel; das Wort `transform` in `--unmeasured`
//!   schaltet die Messung ab); `--paste-cancelled` und `--paste-inserted`
//!   (`1`/`0`, Vorgabe `0` und `1`; `--paste-probe: unmeasured` am Feld oder das
//!   Wort `paste` in `--unmeasured` lässt die Probe aus); `--focus-points`,
//!   `--focus-covered` und `--focus-blocker` (das `id`-Attribut des
//!   überdeckenden Elements) am Bedienelement — ohne eine der beiden Zahlen
//!   gibt es keine Fokusmessung für das Element; `--clip-before` und
//!   `--clip-after` (`1`/`0`) am Element — ohne eine der beiden gibt es kein
//!   Textabstands-Paar für das Element.
//! - **Stylesheets:** der Text aller `<style>`-Elemente, in Dokumentreihenfolge.

use a11y_dom::{
    Arena, ArenaBuilder, ArenaNode, Backdrop, BoxTransform, Color, ColorPairs, ComputedStyle,
    Document, FocusCover, Layout, MediaPlayback, Node, NodeKind, PasteProbe, Rect, Rendering,
    Semantics, SpacingClip, ancestors, elements,
};
use accname::IdIndex;
use html5_parser::NodeKind as H;

/// Ein Fall als Dokument. Ein Fragment kommt in ein vollständiges Gerüst
/// (Sprache, Titel, Viewport), ein ganzes Dokument (`<!DOCTYPE` oder
/// `<html`) bleibt, wie es ist.
pub fn document(src: &str) -> Arena {
    let s = src.trim_start();
    // Ein Fremddokument (`<?xml …?>` vorweg, etwa ein SVG-Dokument): Wurzel ist
    // sein erstes Element, nicht ein `<html>` — für Regeln, die nur auf
    // HTML-Dokumente anwendbar sind.
    if let Some(rest) = s.strip_prefix("<?xml") {
        let rest = rest.split_once("?>").map_or(rest, |(_, r)| r);
        let doc = html5_parser::parse(rest).document;
        fn first(
            d: &html5_parser::Document,
            id: html5_parser::NodeId,
        ) -> Option<html5_parser::NodeId> {
            d.children(id).find_map(|c| match &d.node(c).kind {
                H::Element { name, .. } if !matches!(name.as_str(), "html" | "head" | "body") => {
                    Some(c)
                }
                _ => first(d, c),
            })
        }
        let root = first(&doc, doc.root()).expect("Fremddokument ohne Element");
        return adopt(&doc, root, Arena::builder()).build();
    }
    let source =
        if s.starts_with("<!DOCTYPE") || s.starts_with("<!doctype") || s.starts_with("<html") {
            src.to_string()
        } else {
            format!(
                "<!DOCTYPE html><html lang=\"en\"><head><title>Test</title>\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"></head>\
             <body>{src}</body></html>"
            )
        };
    let doc = html5_parser::parse(&source).document;
    let root = doc
        .children(doc.root())
        .find(|&c| matches!(doc.node(c).kind, H::Element { .. }))
        .expect("Dokument ohne Wurzelelement");
    adopt(&doc, root, Arena::builder()).build()
}

fn adopt(doc: &html5_parser::Document, id: html5_parser::NodeId, b: ArenaBuilder) -> ArenaBuilder {
    match &doc.node(id).kind {
        H::Element {
            name, attributes, ..
        } if name == "template"
            && attributes.iter().any(|a| {
                a.name == "shadowrootmode"
                    && (a.value.eq_ignore_ascii_case("open")
                        || a.value.eq_ignore_ascii_case("closed"))
            }) =>
        {
            let mut b = b.shadow_root();
            for k in doc.children(id) {
                // Der Inhalt eines `template` hängt unter einem Fragment.
                for kk in doc.children(k) {
                    b = adopt(doc, kk, b);
                }
            }
            b.end_scope()
        }
        H::Element { name, .. } if name == "x-slotted" => {
            let mut b = b.slotted();
            for k in doc.children(id) {
                b = adopt(doc, k, b);
            }
            b.end_scope()
        }
        H::Element {
            name, attributes, ..
        } => {
            let mut b = b.open(name);
            for a in attributes {
                b = b.attr(&a.name, &a.value);
            }
            // Der Inhalt eines `template` ist inert, wie im `html5`-Adapter von
            // `a11y-dom`, außer bei einer deklarativen Shadow Root.
            let inert = name == "template"
                && !attributes.iter().any(|a| {
                    a.name == "shadowrootmode"
                        && (a.value.eq_ignore_ascii_case("open")
                            || a.value.eq_ignore_ascii_case("closed"))
                });
            if !inert {
                for k in doc.children(id) {
                    b = adopt(doc, k, b);
                }
            }
            b.close()
        }
        H::DocumentFragment => {
            let mut b = b;
            for k in doc.children(id) {
                b = adopt(doc, k, b);
            }
            b
        }
        H::Text { content } => b.text(content),
        _ => b,
    }
}

/// Wie [`document`], liefert zusätzlich doppelte Attribute aus dem Parser.
pub fn document_with_duplicates(src: &str) -> (Arena, Vec<(u32, u32, usize)>) {
    let s = src.trim_start();
    if let Some(rest) = s.strip_prefix("<?xml") {
        let rest = rest.split_once("?>").map_or(rest, |(_, r)| r);
        let parsed = html5_parser::parse(rest);
        fn first(
            d: &html5_parser::Document,
            id: html5_parser::NodeId,
        ) -> Option<html5_parser::NodeId> {
            d.children(id).find_map(|c| match &d.node(c).kind {
                H::Element { name, .. } if !matches!(name.as_str(), "html" | "head" | "body") => {
                    Some(c)
                }
                _ => first(d, c),
            })
        }
        let root =
            first(&parsed.document, parsed.document.root()).expect("Fremddokument ohne Element");
        let dups = parsed
            .errors
            .into_iter()
            .filter(|e| e.kind == html5_parser::ParseErrorKind::DuplicateAttribute)
            .map(|e| (e.position.line, e.position.column, e.position.byte_offset))
            .collect();
        return (
            adopt(&parsed.document, root, Arena::builder()).build(),
            dups,
        );
    }
    let source =
        if s.starts_with("<!DOCTYPE") || s.starts_with("<!doctype") || s.starts_with("<html") {
            src.to_string()
        } else {
            format!(
                "<!DOCTYPE html><html lang=\"en\"><head><title>Test</title>\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"></head>\
             <body>{src}</body></html>"
            )
        };
    let parsed = html5_parser::parse(&source);
    let root = parsed
        .document
        .children(parsed.document.root())
        .find(|&c| matches!(parsed.document.node(c).kind, H::Element { .. }))
        .expect("Dokument ohne Wurzelelement");
    let dups = parsed
        .errors
        .into_iter()
        .filter(|e| e.kind == html5_parser::ParseErrorKind::DuplicateAttribute)
        .map(|e| (e.position.line, e.position.column, e.position.byte_offset))
        .collect();
    (
        adopt(&parsed.document, root, Arena::builder()).build(),
        dups,
    )
}

pub struct Host<'a> {
    doc: &'a Arena,
    ids: IdIndex<'a, ArenaNode<'a>>,
    unmeasured: Vec<String>,
    duplicate_attrs: Vec<(u32, u32, usize)>,
}

impl<'a> Host<'a> {
    pub fn with_duplicates(doc: &'a Arena, duplicate_attrs: Vec<(u32, u32, usize)>) -> Self {
        let unmeasured = declarations(doc.root())
            .into_iter()
            .find(|(k, _)| k == "--unmeasured")
            .map(|(_, v)| v.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default();
        Host {
            ids: IdIndex::build(doc.root()),
            doc,
            unmeasured,
            duplicate_attrs,
        }
    }

    fn measures(&self, field: &str) -> bool {
        !self.unmeasured.iter().any(|u| u == field)
    }

    /// Die Stylesheets der Seite: der Text jedes `<style>`.
    pub fn stylesheets(&self) -> Vec<stylesheet_parse::Stylesheet> {
        elements(self.doc)
            .filter(|n| n.is_element("style"))
            .map(|n| {
                let text: String = n
                    .children()
                    .filter(|k| k.kind() == NodeKind::Text)
                    .map(|k| k.text())
                    .collect();
                stylesheet_parse::parse_stylesheet(&text)
            })
            .collect()
    }
}

impl Document for Host<'_> {
    type N<'n>
        = ArenaNode<'n>
    where
        Self: 'n;

    fn root(&self) -> Self::N<'_> {
        self.doc.root()
    }

    fn duplicate_attributes(&self) -> Option<Vec<(u32, u32, usize)>> {
        self.measures("duplicates")
            .then(|| self.duplicate_attrs.clone())
    }
}

impl Semantics for Host<'_> {
    fn role<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::role(node).map(str::to_string)
    }

    fn accessible_name<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::name_rendered(self, node, &self.ids)
    }

    fn accessible_description<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::description(node, &self.ids)
    }

    fn is_ignored<'n>(&'n self, node: Self::N<'n>) -> bool {
        std::iter::once(node)
            .chain(ancestors(node))
            // HTML „inert": inerte Knoten stellt der Browser der
            // Assistenztechnik nicht aus.
            .any(|n| n.attr("aria-hidden") == Some("true") || n.has_attr("inert"))
    }
}

// --- CSS aus dem style-Attribut ---------------------------------------------

/// Die Deklarationen des `style`-Attributs, Namen klein geschrieben.
fn declarations<'a>(n: ArenaNode<'a>) -> Vec<(String, String)> {
    n.attr("style")
        .unwrap_or("")
        .split(';')
        .filter_map(|d| {
            let (k, v) = d.split_once(':')?;
            Some((k.trim().to_ascii_lowercase(), v.trim().to_string()))
        })
        .collect()
}

/// Der Wert einer Eigenschaft am Element selbst.
fn own(n: ArenaNode<'_>, prop: &str) -> Option<String> {
    declarations(n)
        .into_iter()
        .rev()
        .find(|(k, _)| k == prop)
        .map(|(_, v)| v)
}

/// Der Wert einer vererbten Eigenschaft: am Element oder am nächsten Vorfahren.
fn inherited(n: ArenaNode<'_>, prop: &str) -> Option<String> {
    std::iter::once(n)
        .chain(ancestors(n))
        .find_map(|a| own(a, prop))
}

fn switch(n: ArenaNode<'_>, prop: &str) -> bool {
    own(n, prop).is_some_and(|v| v == "1" || v == "true")
}

fn number(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(p) = v.strip_suffix("px") {
        return p.trim().parse().ok();
    }
    if let Some(p) = v.strip_suffix("pt") {
        return p.trim().parse::<f32>().ok().map(|x| x * 4.0 / 3.0);
    }
    v.parse().ok()
}

pub fn make_color(v: &str) -> Option<Color> {
    let v = v.trim().to_ascii_lowercase();
    let c = |r, g, b, a| Some(Color { r, g, b, a });
    match v.as_str() {
        "transparent" => return c(0, 0, 0, 0),
        "black" => return c(0, 0, 0, 255),
        "white" => return c(255, 255, 255, 255),
        "red" => return c(255, 0, 0, 255),
        "blue" => return c(0, 0, 255, 255),
        "gray" | "grey" => return c(128, 128, 128, 255),
        _ => {}
    }
    if let Some(hex) = v.strip_prefix('#') {
        let k = |s: &str| u8::from_str_radix(s, 16).ok();
        return match hex.len() {
            3 => {
                let d = |i: usize| k(&hex[i..=i].repeat(2));
                c(d(0)?, d(1)?, d(2)?, 255)
            }
            6 => c(k(&hex[0..2])?, k(&hex[2..4])?, k(&hex[4..6])?, 255),
            8 => c(
                k(&hex[0..2])?,
                k(&hex[2..4])?,
                k(&hex[4..6])?,
                k(&hex[6..8])?,
            ),
            _ => None,
        };
    }
    let inside = v
        .strip_prefix("rgba(")
        .or_else(|| v.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inside
        .split([',', ' ', '/'])
        .filter(|s| !s.is_empty())
        .collect();
    let channel = |s: &str| s.trim().parse::<u8>().ok();
    let alpha = match parts.get(3) {
        Some(a) => (a.trim().parse::<f32>().ok()? * 255.0).round() as u8,
        None => 255,
    };
    c(
        channel(parts[0])?,
        channel(parts[1])?,
        channel(parts[2])?,
        alpha,
    )
}

fn over(front: Color, back: Color) -> Color {
    let a = f32::from(front.a) / 255.0;
    let m = |v: u8, h: u8| (f32::from(v) * a + f32::from(h) * (1.0 - a)).round() as u8;
    Color {
        r: m(front.r, back.r),
        g: m(front.g, back.g),
        b: m(front.b, back.b),
        a: 255,
    }
}

/// `display` nach dem UA-Stylesheet (HTML, „Rendering"), soweit die Fälle es
/// brauchen.
fn ua_display(n: ArenaNode<'_>) -> &'static str {
    if n.has_attr("hidden") {
        return "none";
    }
    match n.local_name() {
        "head" | "title" | "style" | "script" | "meta" | "link" | "template" | "noscript"
        | "datalist" | "area" | "param" | "source" | "track" => "none",
        "audio" if !n.has_attr("controls") => "none",
        "dialog" if !n.has_attr("open") => "none",
        "a" | "span" | "strong" | "em" | "b" | "i" | "u" | "s" | "code" | "abbr" | "small"
        | "sub" | "sup" | "mark" | "q" | "cite" | "label" | "time" | "kbd" | "var" | "bdi"
        | "bdo" | "dfn" | "data" | "img" | "svg" | "br" | "wbr" | "input" | "button" | "select"
        | "textarea" | "output" | "iframe" | "embed" | "object" | "video" | "canvas" | "audio"
        | "picture" | "meter" | "progress" => "inline",
        "li" => "list-item",
        "table" => "table",
        "tr" => "table-row",
        "td" | "th" => "table-cell",
        "thead" => "table-header-group",
        "tbody" => "table-row-group",
        "tfoot" => "table-footer-group",
        "caption" => "table-caption",
        _ => "block",
    }
}

impl Host<'_> {
    /// Der effektive Hintergrund: Farben vom Element nach oben übereinander
    /// gelegt bis zur ersten deckenden, darunter Weiß. `None`, wenn ein
    /// Hintergrundbild oder `--bg-unknown` im Weg ist.
    fn background(&self, n: ArenaNode<'_>) -> Option<Color> {
        let mut layers = Vec::new();
        for a in std::iter::once(n).chain(ancestors(n)) {
            if switch(a, "--bg-unknown") || own(a, "background-image").is_some() {
                return None;
            }
            if let Some(c) = own(a, "background-color")
                .or_else(|| own(a, "background"))
                .and_then(|v| make_color(&v))
            {
                layers.push(c);
                if c.a == 255 {
                    break;
                }
            }
        }
        let mut c = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        for s in layers.into_iter().rev() {
            c = over(s, c);
        }
        Some(c)
    }
}

impl Rendering for Host<'_> {
    fn computed_style<'n>(&'n self, node: Self::N<'n>) -> Option<ComputedStyle> {
        if !self.measures("style") {
            return None;
        }
        // Ein Host aus einem Layout-Schnappschuss kennt für nicht Dargestelltes
        // keinen Stil.
        let not_rendered =
            own(node, "display").unwrap_or_else(|| ua_display(node).into()) == "none";
        if !self.measures("unrendered") && not_rendered {
            return None;
        }
        // Wie auditmysite: für nicht Dargestelltes nur `display: none`, alle
        // übrigen Felder ungemessen.
        if !self.measures("unrendered-fields") && not_rendered {
            return Some(ComputedStyle {
                display: Some("none".into()),
                ..Default::default()
            });
        }
        let decor = own(node, "text-decoration-line")
            .or_else(|| own(node, "text-decoration"))
            .unwrap_or_else(|| {
                if node.is_element("a") && node.has_attr("href") {
                    "underline".into()
                } else {
                    "none".into()
                }
            });
        let weight = inherited(node, "font-weight").map(|w| match w.as_str() {
            "bold" => 700,
            "normal" => 400,
            w => w.parse().unwrap_or(400),
        });
        let bold_by_ua = matches!(
            node.local_name(),
            "b" | "strong" | "th" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
        );
        Some(ComputedStyle {
            color: Some(
                inherited(node, "color")
                    .and_then(|v| make_color(&v))
                    .unwrap_or(Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 255,
                    }),
            ),
            background_color: self.background(node),
            font_size_px: Some(
                inherited(node, "font-size")
                    .and_then(|v| number(&v))
                    .unwrap_or(16.0),
            ),
            font_weight: Some(weight.unwrap_or(if bold_by_ua { 700 } else { 400 })),
            display: Some(own(node, "display").unwrap_or_else(|| ua_display(node).into())),
            visibility: Some(inherited(node, "visibility").unwrap_or_else(|| "visible".into())),
            list_style_type: Some(inherited(node, "list-style-type").unwrap_or_else(|| {
                if ancestors(node).any(|a| a.is_element("ol")) || node.is_element("ol") {
                    "decimal".into()
                } else {
                    "disc".into()
                }
            })),
            text_decoration_line: Some(decor),
            font_style: Some(inherited(node, "font-style").unwrap_or_else(|| "normal".into())),
            font_family: Some(inherited(node, "font-family").unwrap_or_else(|| "serif".into())),
            border_bottom_style: Some(
                own(node, "border-bottom-style").unwrap_or_else(|| "none".into()),
            ),
            appearance: Some(own(node, "appearance").unwrap_or_else(|| "auto".into())),
            border_top_style: Some(own(node, "border-top-style").unwrap_or_else(|| "none".into())),
            border_top_width_px: Some(
                own(node, "border-top-width")
                    .and_then(|v| number(&v))
                    .unwrap_or(0.0),
            ),
            border_top_color: own(node, "border-top-color")
                .and_then(|v| make_color(&v))
                .or(Some(Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                })),
            own_background_color: Some(
                own(node, "background-color")
                    .and_then(|v| make_color(&v))
                    .unwrap_or(Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 0,
                    }),
            ),
        })
    }

    fn bounds<'n>(&'n self, node: Self::N<'n>) -> Option<Rect> {
        if !self.measures("bounds") {
            return None;
        }
        let w = |p: &str, d: f32| own(node, p).and_then(|v| number(&v)).unwrap_or(d);
        Some(Rect {
            x: w("--x", 0.0),
            y: w("--y", 0.0),
            width: w("--w", 100.0),
            height: w("--h", 30.0),
        })
    }

    fn layout<'n>(&'n self, node: Self::N<'n>) -> Option<Layout> {
        if !self.measures("layout") {
            return None;
        }
        let field = |name: &str, value: bool| self.measures(name).then_some(value);
        let focus_visible = match own(node, "--focus-visible").as_deref() {
            Some("unmeasured") => None,
            Some("removed") => Some(false),
            Some(v) => Some(v == "1" || v == "true"),
            None => Some(true),
        };
        Some(Layout {
            flex_reversed: field(
                "flex-reversed",
                switch(node, "--flex-reversed")
                    || own(node, "flex-direction").is_some_and(|v| v.ends_with("-reverse")),
            ),
            order: self
                .measures("order")
                .then(|| own(node, "order").and_then(|v| v.parse().ok()).unwrap_or(0)),
            min_width_px: self.measures("min-width").then(|| {
                own(node, "min-width")
                    .and_then(|v| number(&v))
                    .unwrap_or(0.0)
            }),
            cursor_pointer: field(
                "cursor",
                inherited(node, "cursor").is_some_and(|v| v == "pointer"),
            ),
            infinite_animation: field(
                "animation",
                switch(node, "--infinite-animation")
                    || own(node, "animation-iteration-count").is_some_and(|v| v == "infinite"),
            ),
            obscured: field("obscured", switch(node, "--obscured")),
            hides_focus: field("hides-focus", switch(node, "--hides-focus")),
            focus_visible: if self.measures("focus-visible") {
                focus_visible
            } else {
                None
            },
            // Der Host rechnet die Kaskade für den fokussierten Zustand: ein
            // entfernter Rahmen ist `--focus-visible: removed`.
            focus_outline_removed: self
                .measures("focus-visible")
                .then(|| own(node, "--focus-visible").as_deref() == Some("removed")),
            pointer_events_none: field(
                "pointer-events",
                inherited(node, "pointer-events").is_some_and(|v| v == "none"),
            ),
            animating: field("animation", switch(node, "--animating")),
        })
    }

    fn finite_animation_s<'n>(&'n self, node: Self::N<'n>) -> Option<f64> {
        (self.measures("layout") && self.measures("animation")).then(|| {
            own(node, "--animation-seconds")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0)
        })
    }

    fn scroll_overflow_px<'n>(&'n self, node: Self::N<'n>) -> Option<f32> {
        // Was nicht dargestellt wird (`head`, `display: none`), hat keinen
        // Kasten und damit keinen gemessenen Überhang — wie in Chrome.
        let display = own(node, "display").unwrap_or_else(|| ua_display(node).into());
        if display == "none" {
            return None;
        }
        self.measures("scroll").then(|| {
            own(node, "--scroll-overflow")
                .and_then(|v| number(&v))
                .unwrap_or(0.0)
        })
    }

    /// `--css-images: before a.svg, after b.png, background c.jpg` stands for
    /// the images the stylesheet inserts at the element.
    fn generated_images<'n>(&'n self, node: Self::N<'n>) -> Option<Vec<a11y_dom::GeneratedImage>> {
        use a11y_dom::{GeneratedImage, GeneratedImageSource as S};
        self.measures("css-images").then(|| {
            own(node, "--css-images")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (wo, url) = e.trim().split_once(' ')?;
                            let source = match wo {
                                "before" => S::Before,
                                "after" => S::After,
                                "background" => S::Background,
                                _ => return None,
                            };
                            Some(GeneratedImage {
                                source,
                                url: url.trim().to_string(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    fn visually_hidden<'n>(&'n self, node: Self::N<'n>) -> Option<bool> {
        self.measures("visually-hidden")
            .then(|| switch(node, "--visually-hidden"))
    }

    fn frame_reachable<'n>(&'n self, node: Self::N<'n>) -> Option<bool> {
        self.measures("frames")
            .then(|| own(node, "--frame-reachable").is_none_or(|v| v == "1" || v == "true"))
    }

    fn box_transform<'n>(&'n self, node: Self::N<'n>) -> Option<BoxTransform> {
        self.measures("transform").then(|| BoxTransform {
            transform: Some(own(node, "transform").unwrap_or_else(|| "none".into())),
            rotate: Some(own(node, "rotate").unwrap_or_else(|| "none".into())),
        })
    }

    /// Wiedergabe aus `--media-paused`, `--media-muted`, `--media-duration`
    /// (Sekunden, `inf` für einen Strom) und `--media-audio` am Element;
    /// ohne eine davon ungemessen.
    fn media_playback<'n>(&'n self, node: Self::N<'n>) -> Option<MediaPlayback> {
        let props = [
            "--media-paused",
            "--media-muted",
            "--media-duration",
            "--media-audio",
        ];
        if !self.measures("media") || props.iter().all(|p| own(node, p).is_none()) {
            return None;
        }
        let flag = |p: &str| own(node, p).map(|v| v == "1" || v == "true");
        Some(MediaPlayback {
            paused: flag("--media-paused"),
            muted: flag("--media-muted"),
            duration_s: own(node, "--media-duration").and_then(|v| {
                if v == "inf" {
                    Some(f64::INFINITY)
                } else {
                    v.parse().ok()
                }
            }),
            has_audio: flag("--media-audio"),
        })
    }

    fn paste_probe<'n>(&'n self, node: Self::N<'n>) -> Option<PasteProbe> {
        if !self.measures("paste") || own(node, "--paste-probe").as_deref() == Some("unmeasured") {
            return None;
        }
        Some(PasteProbe {
            cancelled: switch(node, "--paste-cancelled"),
            inserted: own(node, "--paste-inserted").is_none_or(|v| v == "1" || v == "true"),
        })
    }

    fn focus_cover<'n>(&'n self, node: Self::N<'n>) -> Option<FocusCover> {
        let count = |p: &str| own(node, p).and_then(|v| v.parse::<u32>().ok());
        let (points, covered) = (count("--focus-points"), count("--focus-covered"));
        if points.is_none() && covered.is_none() {
            return None;
        }
        let blocker = own(node, "--focus-blocker").and_then(|id| {
            elements(self.doc)
                .find(|e| e.attr("id") == Some(id.as_str()))
                .map(|e| e.id())
        });
        Some(FocusCover {
            points: points.unwrap_or(9),
            covered: covered.unwrap_or(0),
            blocker,
        })
    }

    fn text_spacing_clip<'n>(&'n self, node: Self::N<'n>) -> Option<SpacingClip> {
        if own(node, "--clip-before").is_none() && own(node, "--clip-after").is_none() {
            return None;
        }
        Some(SpacingClip {
            before: switch(node, "--clip-before"),
            after: switch(node, "--clip-after"),
        })
    }

    fn sampled_backdrop<'n>(&'n self, node: Self::N<'n>) -> Option<Backdrop> {
        own(node, "--backdrop").map(|v| Backdrop {
            luminance: v.split(',').filter_map(|s| s.trim().parse().ok()).collect(),
        })
    }

    fn color_pairs<'n>(&'n self, node: Self::N<'n>) -> Option<ColorPairs> {
        let colors = |v: Option<String>| -> Vec<Color> {
            v.map(|v| v.split(',').filter_map(make_color).collect())
                .unwrap_or_default()
        };
        own(node, "--pairs").map(|v| ColorPairs {
            pairs: v
                .split(',')
                .filter_map(|p| {
                    let (t, b) = p.split_once('/')?;
                    Some((make_color(t)?, make_color(b)?))
                })
                .collect(),
            halo: colors(own(node, "--halo")),
            opacity: own(node, "--opacity").and_then(|v| v.trim().parse().ok()),
        })
    }

    fn frame_has_focusable<'n>(&'n self, node: Self::N<'n>) -> Option<bool> {
        if !self.measures("frames") || !node.is_element("iframe") {
            return None;
        }
        let srcdoc = node.attr("srcdoc")?;
        let parsed = document(srcdoc);
        let has = elements(&parsed).any(|n| {
            !std::iter::once(n)
                .chain(ancestors(n))
                .any(|a| a.has_attr("hidden") || a.has_attr("inert"))
                && a11y_rules::per_tab_reachable(n)
        });
        Some(has)
    }
}
