//! Eine schlichte Arena, die [`Document`] und [`Node`] erfüllt.
//!
//! Zwei Zwecke: Sie beweist, dass die Traits implementierbar sind, und sie ist
//! die Form, die ein WASM-Host tatsächlich braucht — dort kann nicht pro
//! Trait-Methode nach JavaScript zurückgerufen werden, also wird der Baum
//! einmal in den Linearspeicher materialisiert.
//!
//! Für Hosts mit eigener Baumdarstellung (`scraper::Html`, ein AXTree) ist sie
//! nicht gedacht — die implementieren die Traits direkt über ihre eigenen Typen.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::tree::{Document, Node, NodeId, NodeKind, TreeScope};

/// Zählt die gebauten Arenen. Ihre Kennungen sind gerade, die der
/// `html5-parser`-Dokumente ungerade.
static NEXT_IDENTITY: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
struct Entry {
    kind: NodeKind,
    name: String,
    text: String,
    parent: Option<u32>,
    children: Vec<u32>,
    attrs: Vec<(String, String)>,
    scope: u32,
}

/// Ein Dokument als flache Knotenliste.
///
/// Der zuerst angelegte Knoten ist die Wurzel ([`Document::root`]); eine leere
/// Arena hat keine. Weitere Knoten ohne offenes Elternelement werden zwar von
/// [`Arena::len`] und `node_count` gezählt und sind über [`Arena::get`]
/// erreichbar, aber nicht von der Wurzel aus: Regeln sehen sie nicht.
#[derive(Default)]
pub struct Arena {
    nodes: Vec<Entry>,
    /// Gesetzt von [`ArenaBuilder::build`]; danach ändert sich nichts mehr.
    identity: Option<u64>,
}

impl std::fmt::Debug for Arena {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Arena").field("nodes", &self.nodes).finish()
    }
}

impl Arena {
    pub fn builder() -> ArenaBuilder {
        ArenaBuilder {
            arena: Arena::default(),
            open: Vec::new(),
            scopes: vec![0],
            next_scope: 1,
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Knoten über seine Kennung, etwa um einen Befund zurück aufzulösen.
    pub fn get(&self, id: NodeId) -> Option<ArenaNode<'_>> {
        ((id.0 as usize) < self.nodes.len()).then_some(ArenaNode {
            arena: self,
            idx: id.0,
        })
    }
}

/// Ein Handle auf einen Arena-Knoten. `Copy`, wie das Trait es verlangt.
#[derive(Debug, Clone, Copy)]
pub struct ArenaNode<'a> {
    arena: &'a Arena,
    idx: u32,
}

impl PartialEq for ArenaNode<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.arena, other.arena) && self.idx == other.idx
    }
}

impl Eq for ArenaNode<'_> {}

impl<'a> ArenaNode<'a> {
    fn entry(&self) -> &'a Entry {
        &self.arena.nodes[self.idx as usize]
    }
}

impl<'a> Node<'a> for ArenaNode<'a> {
    fn id(self) -> NodeId {
        NodeId(self.idx)
    }

    fn kind(self) -> NodeKind {
        self.entry().kind
    }

    fn parent(self) -> Option<Self> {
        self.entry().parent.map(|p| ArenaNode {
            arena: self.arena,
            idx: p,
        })
    }

    fn children(self) -> impl Iterator<Item = Self> + 'a {
        let arena = self.arena;
        self.entry()
            .children
            .iter()
            .map(move |&idx| ArenaNode { arena, idx })
    }

    fn local_name(self) -> &'a str {
        &self.entry().name
    }

    fn attributes(self) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.entry()
            .attrs
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }

    fn text(self) -> &'a str {
        &self.entry().text
    }

    fn tree_scope(self) -> TreeScope {
        TreeScope(self.entry().scope)
    }

    fn document_identity(self) -> Option<u64> {
        self.arena.identity
    }
}

impl Document for Arena {
    type N<'a>
        = ArenaNode<'a>
    where
        Self: 'a;

    /// Der zuerst angelegte Knoten.
    ///
    /// # Panics
    ///
    /// Wenn die Arena leer ist.
    fn root(&self) -> Self::N<'_> {
        assert!(
            !self.nodes.is_empty(),
            "empty Arena has no root: add an element before calling root()"
        );
        ArenaNode {
            arena: self,
            idx: 0,
        }
    }

    fn node_count(&self) -> Option<usize> {
        Some(self.nodes.len())
    }
}

/// Baut eine [`Arena`] auf. Elemente werden geöffnet und geschlossen, Text wird
/// in das gerade offene Element gelegt.
///
/// Genau ein Element gehört auf die oberste Ebene: Es ist die Wurzel. Was
/// danach ohne offenes Elternelement angelegt wird, ist von ihr aus nicht
/// erreichbar, und ohne jeden Knoten panickt [`Document::root`].
///
/// ```
/// use a11y_dom::{Arena, Document, Node};
///
/// let doc = Arena::builder()
///     .open("html").attr("lang", "de")
///         .open("body")
///             .open("h1").text("Überschrift").close()
///             .open("img").attr("src", "a.png").close()
///         .close()
///     .close()
///     .build();
///
/// assert_eq!(doc.root().local_name(), "html");
/// assert_eq!(doc.root().attr("lang"), Some("de"));
/// ```
pub struct ArenaBuilder {
    arena: Arena,
    open: Vec<u32>,
    /// Die Bereiche, in die neue Knoten fallen; oben der aktuelle.
    scopes: Vec<u32>,
    next_scope: u32,
}

impl ArenaBuilder {
    fn push(&mut self, kind: NodeKind, name: &str, text: &str) -> u32 {
        let idx = self.arena.nodes.len() as u32;
        let parent = self.open.last().copied();
        self.arena.nodes.push(Entry {
            kind,
            name: name.to_string(),
            text: text.to_string(),
            parent,
            children: Vec::new(),
            attrs: Vec::new(),
            scope: *self.scopes.last().expect("Dokumentbereich bleibt liegen"),
        });
        if let Some(p) = parent {
            self.arena.nodes[p as usize].children.push(idx);
        }
        idx
    }

    /// Öffnet ein Element. Folgende `attr`, `text` und `open` landen darin, bis
    /// [`ArenaBuilder::close`] es schließt.
    pub fn open(mut self, local_name: &str) -> Self {
        let idx = self.push(NodeKind::Element, local_name, "");
        self.open.push(idx);
        self
    }

    /// Setzt ein Attribut am gerade offenen Element.
    pub fn attr(mut self, name: &str, value: &str) -> Self {
        if let Some(&idx) = self.open.last() {
            self.arena.nodes[idx as usize]
                .attrs
                .push((name.to_string(), value.to_string()));
        }
        self
    }

    /// Fügt einen Textknoten in das gerade offene Element ein.
    pub fn text(mut self, text: &str) -> Self {
        self.push(NodeKind::Text, "#text", text);
        self
    }

    /// Schließt das gerade offene Element.
    pub fn close(mut self) -> Self {
        self.open.pop();
        self
    }

    /// Beginnt eine Shadow Root: Was danach geöffnet wird, gehört zu einem
    /// neuen Baumbereich, bis [`ArenaBuilder::end_scope`] ihn schließt. Die
    /// Knoten hängen im flachen Baum unter dem gerade offenen Host.
    pub fn shadow_root(mut self) -> Self {
        self.scopes.push(self.next_scope);
        self.next_scope += 1;
        self
    }

    /// Beginnt per `<slot>` eingesetzten Inhalt: Er gehört zum Bereich außen
    /// um die aktuelle Shadow Root, nicht zu ihr. Schließen mit
    /// [`ArenaBuilder::end_scope`].
    pub fn slotted(mut self) -> Self {
        let n = self.scopes.len();
        let aussen = if n >= 2 { self.scopes[n - 2] } else { 0 };
        self.scopes.push(aussen);
        self
    }

    /// Schließt den mit [`ArenaBuilder::shadow_root`] oder
    /// [`ArenaBuilder::slotted`] begonnenen Bereich.
    pub fn end_scope(mut self) -> Self {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
        self
    }

    /// Kurzform für ein Element ohne Kinder.
    pub fn leaf(self, local_name: &str) -> Self {
        self.open(local_name).close()
    }

    pub fn build(mut self) -> Arena {
        self.arena.identity = Some(NEXT_IDENTITY.fetch_add(1, Ordering::Relaxed) * 2);
        self.arena
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_arena_has_its_own_document_identity() {
        let build = || Arena::builder().leaf("p").build();
        let (a, b) = (build(), build());
        assert!(a.root().document_identity().is_some());
        assert_eq!(a.root().document_identity(), a.root().document_identity());
        assert_ne!(a.root().document_identity(), b.root().document_identity());
    }

    #[test]
    #[should_panic(expected = "empty Arena")]
    fn root_of_an_empty_arena_says_why_it_panics() {
        let _ = Arena::builder().build().root();
    }
}
