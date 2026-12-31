//! [`Document`] für den Parsebaum von `html5-parser`, ohne Kopie in eine
//! [`crate::Arena`]. Nur mit dem Feature `html5-parser`.
//!
//! Abbildung auf das Trait:
//!
//! - **Wurzel** ist das erste Element unter dem Dokumentknoten (`<html>`), wie
//!   bei der [`crate::Arena`].
//! - **Elemente und Text** erscheinen, wie der Parser sie ablegt: Tagnamen so
//!   gespeichert (HTML kleingeschrieben, SVG mit der Schreibweise der
//!   Spezifikation, etwa `foreignObject`), Attribute mit ihrem gespeicherten
//!   Namen. Kommentare, Processing Instructions und Doctype fehlen, wie
//!   [`NodeKind`] es vorsieht.
//! - **`<template>`**: Der Inhalt liegt in einem inerten `DocumentFragment`
//!   außerhalb des Dokumentbaums (WHATWG HTML 4.12.3) und erscheint nicht:
//!   `<template>` hat keine Kinder. Ausnahme ist `shadowrootmode="open"` oder
//!   `"closed"` (deklarative Shadow Root): Dann wird das Fragment übersprungen
//!   und der Inhalt erscheint als Kinder des `<template>`-Elements in einem
//!   eigenen [`TreeScope`].
//! - **[`Node::id`]** ist der Arena-Index des Parsers. Er folgt der
//!   Anlegereihenfolge, nicht der Dokumentreihenfolge; [`Node::document_order`]
//!   ist deshalb überschrieben und läuft über den Baum.

use std::cmp::Ordering;

use html5_parser::{Document as Html5Document, NodeId as Html5Id, NodeKind as H};

use crate::tree::{Document, Node, NodeId, NodeKind, TreeScope};

/// Ein Handle auf einen Knoten eines `html5_parser::Document`.
#[derive(Debug, Clone, Copy)]
pub struct Html5Node<'a> {
    doc: &'a Html5Document,
    id: Html5Id,
}

impl PartialEq for Html5Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.doc, other.doc) && self.id == other.id
    }
}

impl Eq for Html5Node<'_> {}

fn is_visible(doc: &Html5Document, id: Html5Id) -> bool {
    matches!(doc.node(id).kind, H::Element { .. } | H::Text { .. })
}

/// Ob `id` eine deklarative Shadow Root ist (`<template shadowrootmode>`).
fn is_shadow_root_template(doc: &Html5Document, id: Html5Id) -> bool {
    matches!(&doc.node(id).kind, H::Element { attributes, .. } if attributes.iter().any(|a| {
        a.name == "shadowrootmode"
            && (a.value.eq_ignore_ascii_case("open") || a.value.eq_ignore_ascii_case("closed"))
    }))
}

/// Die sichtbaren Kinder von `id`: nur Elemente und Text, das Fragment einer
/// deklarativen Shadow Root aufgelöst, jedes andere ausgelassen.
fn visible_children<'a>(doc: &'a Html5Document, id: Html5Id) -> impl Iterator<Item = Html5Id> + 'a {
    doc.children(id)
        .flat_map(move |c| {
            let fragment = matches!(doc.node(c).kind, H::DocumentFragment);
            let single = (!fragment).then_some(c);
            let shadow = fragment && is_shadow_root_template(doc, id);
            single
                .into_iter()
                .chain(shadow.then(|| doc.children(c)).into_iter().flatten())
        })
        .filter(move |&c| is_visible(doc, c))
}

impl<'a> Html5Node<'a> {
    /// Der Weg von der Wurzel bis zum Knoten, den Knoten eingeschlossen.
    fn path(self) -> Vec<Html5Node<'a>> {
        let mut path = vec![self];
        let mut cur = self;
        while let Some(p) = cur.parent() {
            path.push(p);
            cur = p;
        }
        path.reverse();
        path
    }
}

impl<'a> Node<'a> for Html5Node<'a> {
    fn id(self) -> NodeId {
        NodeId(self.id.as_u32())
    }

    fn kind(self) -> NodeKind {
        match self.doc.node(self.id).kind {
            H::Text { .. } => NodeKind::Text,
            _ => NodeKind::Element,
        }
    }

    fn parent(self) -> Option<Self> {
        let mut parent = self.doc.parent(self.id)?;
        if matches!(self.doc.node(parent).kind, H::DocumentFragment) {
            parent = self.doc.parent(parent)?;
        }
        is_visible(self.doc, parent).then_some(Html5Node {
            doc: self.doc,
            id: parent,
        })
    }

    fn children(self) -> impl Iterator<Item = Self> + 'a {
        let doc = self.doc;
        visible_children(doc, self.id).map(move |id| Html5Node { doc, id })
    }

    fn local_name(self) -> &'a str {
        match &self.doc.node(self.id).kind {
            H::Element { name, .. } => name,
            _ => "",
        }
    }

    fn attributes(self) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        let attributes: &'a [html5_parser::Attribute] = match &self.doc.node(self.id).kind {
            H::Element { attributes, .. } => attributes,
            _ => &[],
        };
        attributes
            .iter()
            .map(|a| (a.name.as_str(), a.value.as_str()))
    }

    fn text(self) -> &'a str {
        match &self.doc.node(self.id).kind {
            H::Text { content } => content,
            _ => "",
        }
    }

    fn tree_scope(self) -> TreeScope {
        let mut cur = self.id;
        while let Some(parent) = self.doc.parent(cur) {
            if matches!(self.doc.node(parent).kind, H::DocumentFragment)
                && let Some(tpl) = self.doc.parent(parent)
                && is_shadow_root_template(self.doc, tpl)
            {
                return TreeScope(tpl.as_u32());
            }
            cur = parent;
        }
        TreeScope::default()
    }

    fn document_identity(self) -> Option<u64> {
        // Ungerade: die geraden vergibt die [`crate::Arena`].
        Some(self.doc.identity() * 2 + 1)
    }

    fn document_order(self, other: Self) -> Ordering {
        let (a, b) = (self.path(), other.path());
        let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        match (a.get(common), b.get(common)) {
            (Some(&x), Some(&y)) if common > 0 => {
                let first = a[common - 1].children().find(|&s| s == x || s == y);
                if first == Some(x) {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            _ => Ordering::Equal,
        }
    }
}

impl Document for Html5Document {
    type N<'a>
        = Html5Node<'a>
    where
        Self: 'a;

    /// Das erste Element unter dem Dokumentknoten. Ein vollständig geparstes
    /// Dokument hat immer eines: der Parser ergänzt `<html>`.
    fn root(&self) -> Self::N<'_> {
        let id = visible_children(self, html5_parser::Document::root(self))
            .find(|&c| matches!(self.node(c).kind, H::Element { .. }))
            .expect("geparstes Dokument ohne Wurzelelement");
        Html5Node { doc: self, id }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, ArenaBuilder, ancestors, elements, subtree_text};

    const SRC: &str = "<!DOCTYPE html><html lang=\"de\"><head><title>Seite</title></head>\
        <body><!-- Kommentar --><main><h1>Titel</h1>\
        <p>Ein <a href=\"/x\" class=\"l\">Link</a>.</p>\
        <template shadowrootmode=\"open\"><b>Schatten</b></template></main></body></html>";

    /// `Document::root`; auf dem Parser-Typ verdeckt `html5_parser::Document::root`
    /// (Dokumentknoten) die Trait-Methode.
    fn trait_root(doc: &Html5Document) -> Html5Node<'_> {
        <Html5Document as Document>::root(doc)
    }

    fn names<D: Document>(doc: &D) -> Vec<&str> {
        elements(doc).map(|n| n.local_name()).collect()
    }

    #[test]
    fn elemente_in_dokumentreihenfolge() {
        let doc = html5_parser::parse(SRC).document;
        assert_eq!(
            names(&doc),
            vec![
                "html", "head", "title", "body", "main", "h1", "p", "a", "template", "b"
            ]
        );
        assert_eq!(trait_root(&doc).local_name(), "html");
        assert!(trait_root(&doc).parent().is_none());
    }

    #[test]
    fn attribute_text_und_vorfahren() {
        let doc = html5_parser::parse(SRC).document;
        let a = elements(&doc).find(|n| n.local_name() == "a").unwrap();
        assert_eq!(a.attr("href"), Some("/x"));
        assert!(a.has_attr("class"));
        assert!(a.attr("alt").is_none());
        assert_eq!(trait_root(&doc).attr("lang"), Some("de"));
        assert_eq!(subtree_text(a), "Link");
        let p = a.parent().unwrap();
        assert_eq!(subtree_text(p), "Ein Link.");
        let up: Vec<&str> = ancestors(a).map(|n| n.local_name()).collect();
        assert_eq!(up, vec!["p", "main", "body", "html"]);
    }

    #[test]
    fn kommentare_und_doctype_fehlen_shadow_inhalt_ist_kind() {
        let doc = html5_parser::parse(SRC).document;
        let body = elements(&doc).find(|n| n.local_name() == "body").unwrap();
        assert!(body.children().all(|c| c.kind() == NodeKind::Element));
        let template = elements(&doc)
            .find(|n| n.local_name() == "template")
            .unwrap();
        let kids: Vec<&str> = template.children().map(|n| n.local_name()).collect();
        assert_eq!(kids, vec!["b"]);
        assert_eq!(kids.len(), 1);
        let b = template.children().next().unwrap();
        assert_eq!(b.parent(), Some(template));
        assert_eq!(subtree_text(b), "Schatten");
    }

    /// Die Kopie, wie ein Host sie bisher schreibt (Korpus-Host): Elemente,
    /// Attribute und Text in eine Arena, das Fragment der Shadow Root aufgelöst.
    fn kopieren(doc: &Html5Document, id: Html5Id, b: ArenaBuilder) -> ArenaBuilder {
        match &doc.node(id).kind {
            H::Element {
                name, attributes, ..
            } => {
                let mut b = b.open(name);
                for a in attributes {
                    b = b.attr(&a.name, &a.value);
                }
                for k in doc.children(id) {
                    b = kopieren(doc, k, b);
                }
                b.close()
            }
            H::DocumentFragment => {
                let mut b = b;
                for k in doc.children(id) {
                    b = kopieren(doc, k, b);
                }
                b
            }
            H::Text { content } => b.text(content),
            _ => b,
        }
    }

    type Zeichen = (String, Vec<(String, String)>, String);

    fn zeichen<D: Document>(doc: &D) -> Vec<Zeichen> {
        crate::self_and_descendants(doc.root())
            .map(|n| {
                (
                    // Die Arena nennt Textknoten „#text", das Trait verlangt leer.
                    if n.kind() == NodeKind::Element {
                        n.local_name().to_string()
                    } else {
                        String::new()
                    },
                    n.attributes()
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .collect(),
                    n.text().to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn gleich_der_kopie_in_eine_arena() {
        let doc = html5_parser::parse(SRC).document;
        let wurzel = doc
            .children(doc.root())
            .find(|&c| matches!(doc.node(c).kind, H::Element { .. }))
            .unwrap();
        let arena: Arena = kopieren(&doc, wurzel, Arena::builder()).build();
        assert_eq!(zeichen(&doc), zeichen(&arena));
    }

    #[test]
    fn every_parsed_document_has_its_own_identity() {
        let a = html5_parser::parse(SRC).document;
        let b = html5_parser::parse(SRC).document;
        let arena = Arena::builder().leaf("p").build();
        let id = |doc| trait_root(doc).document_identity().unwrap();
        assert_eq!(id(&a), id(&a));
        assert_ne!(id(&a), id(&b));
        let arena_id = arena.root().document_identity().unwrap();
        assert!(arena_id != id(&a) && arena_id != id(&b));
    }

    #[test]
    fn inert_template_content_is_not_part_of_the_tree() {
        let doc = html5_parser::parse(
            "<div><template><span id=\"x\">inert</span></template><span id=\"x\">live</span></div>",
        )
        .document;
        let template = elements(&doc)
            .find(|n| n.local_name() == "template")
            .unwrap();
        assert_eq!(template.children().count(), 0);
        assert_eq!(subtree_text(trait_root(&doc)), "live");
        assert_eq!(
            elements(&doc).filter(|n| n.attr("id") == Some("x")).count(),
            1
        );
    }

    #[test]
    fn declarative_shadow_root_content_stays_visible() {
        for mode in ["open", "closed", "OPEN"] {
            let src =
                format!("<div><template shadowrootmode=\"{mode}\"><b>in</b></template></div>");
            let doc = html5_parser::parse(&src).document;
            let b = elements(&doc).find(|n| n.local_name() == "b").unwrap();
            assert_eq!(b.parent().unwrap().local_name(), "template", "{mode}");
            assert_eq!(b.document_order(b.parent().unwrap()), Ordering::Greater);
            assert_ne!(b.tree_scope(), TreeScope(0), "{mode}");
            assert_eq!(b.parent().unwrap().tree_scope(), TreeScope(0), "{mode}");
        }
        let doc =
            html5_parser::parse("<div><template shadowrootmode=\"x\"><b></b></template></div>")
                .document;
        assert!(elements(&doc).all(|n| n.local_name() != "b"));
    }

    #[test]
    fn dokumentreihenfolge_trotz_umgehaengter_knoten() {
        // „foo" wird vor die Tabelle umgehängt (Foster Parenting), ist aber
        // nach ihr angelegt worden: Arena-Index und Dokumentreihenfolge
        // weichen ab.
        let doc = html5_parser::parse("<table><tr><td>a</td></tr>foo</table>").document;
        let table = elements(&doc).find(|n| n.local_name() == "table").unwrap();
        let foo = crate::self_and_descendants(trait_root(&doc))
            .find(|n| n.kind() == NodeKind::Text && n.text() == "foo")
            .unwrap();
        assert!(foo.id() > table.id());
        assert_eq!(foo.document_order(table), Ordering::Less);
        assert_eq!(table.document_order(foo), Ordering::Greater);
        assert_eq!(table.document_order(table), Ordering::Equal);
        let td = elements(&doc).find(|n| n.local_name() == "td").unwrap();
        assert_eq!(table.document_order(td), Ordering::Less);
        assert_eq!(td.document_order(table), Ordering::Greater);
    }
}
