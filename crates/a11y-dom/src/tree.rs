//! Der Basisbaum. Das, was alle drei Oberflächen liefern können.

use std::cmp::Ordering;

/// Stabile Kennung eines Knotens innerhalb eines Dokuments. Der Host bestimmt,
/// was sie bedeutet — Arena-Index, AXTree-Backend-ID, laufende Nummer beim
/// Parsen. Für die Regeln ist sie nur ein Rückbezug für den Befund.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Ein Baumbereich: das Dokument oder eine Shadow Root. IDs gelten je
/// Bereich — zwei Shadow Roots dürfen dieselbe ID tragen, und ein Verweis
/// trifft nur Ziele im eigenen Bereich (DOM, „tree scope").
///
/// `TreeScope(0)` ist das Dokument. Welche Zahl eine Shadow Root bekommt,
/// bestimmt der Host; sie muss nur je Dokument eindeutig sein.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TreeScope(pub u32);

/// Eine ID samt dem Bereich, in dem sie gilt — der Schlüssel jeder
/// ID-Tabelle. Beim Eintragen der Bereich des Elements mit der ID, beim
/// Nachschlagen der Bereich des verweisenden Elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScopedId<'a> {
    pub scope: TreeScope,
    pub id: &'a str,
}

/// Die ID `id`, gesehen aus dem Bereich von `node`.
pub fn scoped_id<'a, N: Node<'a>>(node: N, id: &'a str) -> ScopedId<'a> {
    ScopedId {
        scope: node.tree_scope(),
        id,
    }
}

/// Welche Art von Knoten. Kommentare, Processing Instructions und Doctype
/// kommen nicht vor — für Accessibility-Regeln sind sie ohne Bedeutung, und
/// sie wegzulassen spart bei großen Dokumenten spürbar Arbeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    Element,
    Text,
}

/// Ein Knoten im Baum des Hosts.
///
/// `Copy`, weil die Traversierungs-Iteratoren viele kurzlebige Handles
/// erzeugen — modelliert nach `roxmltree::Node`, nicht nach einem
/// Arena-Index-Schema. Die Methoden nehmen `self` per Wert, damit die
/// zurückgegebenen Iteratoren nur `'a` einfangen und keine zusätzliche
/// Ausleihe eines lokal gehaltenen Handles.
///
/// Das Trait ist bewusst **DOM-förmig**, nicht Accessibility-Tree-förmig: Die
/// Mehrzahl der Regeln braucht Tags und Attribute (`tabindex`, `id`, `role`,
/// `alt`), und der native Accessibility-Tree gibt die gar nicht her. Rolle und
/// Accessible Name kommen stattdessen als eigene Fähigkeit obendrauf — siehe
/// [`crate::Semantics`].
pub trait Node<'a>: Copy + Eq + 'a {
    fn id(self) -> NodeId;
    fn kind(self) -> NodeKind;
    fn parent(self) -> Option<Self>;
    fn children(self) -> impl Iterator<Item = Self> + 'a;

    /// Kleingeschriebener Tagname ohne Namensraum-Präfix. Leer für Textknoten.
    fn local_name(self) -> &'a str;

    fn attributes(self) -> impl Iterator<Item = (&'a str, &'a str)> + 'a;

    /// Der eigene Text dieses Knotens. Leer für Elemente — deren Text steckt in
    /// ihren Textkindern, siehe [`subtree_text`].
    fn text(self) -> &'a str;

    /// Wert eines Attributs. Der Vorgabepfad geht linear über
    /// [`Node::attributes`]; Hosts mit einer Hashmap überschreiben ihn.
    fn attr(self, name: &str) -> Option<&'a str> {
        self.attributes().find(|(k, _)| *k == name).map(|(_, v)| v)
    }

    fn has_attr(self, name: &str) -> bool {
        self.attr(name).is_some()
    }

    fn is_element(self, local_name: &str) -> bool {
        self.kind() == NodeKind::Element && self.local_name() == local_name
    }

    /// Der Baumbereich, zu dem der Knoten gehört. Vorgabe: das Dokument —
    /// ein Host ohne Shadow DOM muss nichts tun.
    ///
    /// Maßgeblich ist der DOM-Baum, nicht der flache Baum: Ein per `<slot>`
    /// eingesetzter Knoten gehört zum äußeren Bereich, auch wenn er im
    /// flachen Baum unter dem Slot in der Shadow Root hängt.
    fn tree_scope(self) -> TreeScope {
        TreeScope::default()
    }

    /// Welchem Dokument der Knoten angehört, als prozessweit eindeutige Zahl,
    /// die nie ein zweites Mal vergeben wird (die Adresse eines freigegebenen
    /// Dokuments kann wiederkehren). Wer Werte je [`NodeId`] zwischenspeichert,
    /// erkennt daran ein anderes Dokument. Alle Knoten eines Dokuments nennen
    /// dieselbe Zahl; solange die Zahl gilt, ändern sich Inhalt und Kennungen
    /// nicht.
    ///
    /// Vorgabe `None`: der Host macht keine Angabe. Ein Host mit eigener
    /// Baumdarstellung nimmt Zahlen ab `1 << 63` aus einem eigenen Zähler; die
    /// darunter vergeben [`crate::Arena`] und der Adapter für `html5-parser`.
    fn document_identity(self) -> Option<u64> {
        None
    }

    /// Dokumentreihenfolge. Wird für Regeln gebraucht, die auf Abfolge prüfen —
    /// etwa übersprungene Überschriftenebenen.
    fn document_order(self, other: Self) -> Ordering {
        self.id().cmp(&other.id())
    }
}

/// Ein Dokument: gibt Zugriff auf die Wurzel.
pub trait Document {
    type N<'a>: Node<'a>
    where
        Self: 'a;

    fn root(&self) -> Self::N<'_>;

    /// Anzahl der Knoten, wenn der Host sie billig kennt. Nur für Berichte und
    /// Vorabdimensionierung, nie für Korrektheit.
    fn node_count(&self) -> Option<usize> {
        None
    }

    /// Quellstellen `(line, column, byte_offset)` doppelter Attribute an
    /// demselben Start-Tag, die der Parser verworfen hat (ACT e6952f).
    /// `None`, wenn der Host keinen Quelltext geparst hat.
    fn duplicate_attributes(&self) -> Option<Vec<(u32, u32, usize)>> {
        None
    }
}

/// Alle Nachfahren in Dokumentreihenfolge, ohne den Knoten selbst.
pub fn descendants<'a, N: Node<'a>>(node: N) -> impl Iterator<Item = N> + 'a {
    let mut stack: Vec<N> = node.children().collect();
    stack.reverse();
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        let mut kids: Vec<N> = n.children().collect();
        kids.reverse();
        stack.extend(kids);
        Some(n)
    })
}

/// Der Knoten selbst und alle Nachfahren, in Dokumentreihenfolge.
pub fn self_and_descendants<'a, N: Node<'a>>(node: N) -> impl Iterator<Item = N> + 'a {
    std::iter::once(node).chain(descendants(node))
}

/// Alle Vorfahren, vom Elternknoten aufwärts.
pub fn ancestors<'a, N: Node<'a>>(node: N) -> impl Iterator<Item = N> + 'a {
    let mut cur = node.parent();
    std::iter::from_fn(move || {
        let n = cur?;
        cur = n.parent();
        Some(n)
    })
}

/// Ob das Element SVG-Inhalt ist: ein `<svg>` oder ein Nachfahre davon, nicht
/// über ein `<foreignObject>` hinweg (dahinter beginnt wieder HTML).
pub fn in_svg<'a, N: Node<'a>>(n: N) -> bool {
    std::iter::once(n)
        .chain(ancestors(n))
        .find(|a| a.is_element("svg") || a.local_name().eq_ignore_ascii_case("foreignobject"))
        .is_some_and(|a| a.is_element("svg"))
}

/// Der nächste Vorfahre mit diesem Tagnamen, den Knoten selbst eingeschlossen.
pub fn closest<'a, N: Node<'a>>(node: N, local_name: &str) -> Option<N> {
    std::iter::once(node)
        .chain(ancestors(node))
        .find(|n| n.is_element(local_name))
}

/// Der zusammengesetzte Text des gesamten Teilbaums.
///
/// Grundlage für den Accessible-Name-Ersatz, solange ein Host keine
/// [`crate::Semantics`] liefert.
pub fn subtree_text<'a, N: Node<'a>>(node: N) -> String {
    let mut out = String::new();
    for n in self_and_descendants(node) {
        if n.kind() == NodeKind::Text {
            out.push_str(n.text());
        }
    }
    out
}

/// Ob der Teilbaum sichtbaren Text enthält — billiger als [`subtree_text`],
/// weil beim ersten Treffer abgebrochen wird.
pub fn has_text<'a, N: Node<'a>>(node: N) -> bool {
    self_and_descendants(node).any(|n| n.kind() == NodeKind::Text && !n.text().trim().is_empty())
}

/// Alle Elemente des Dokuments in Dokumentreihenfolge.
pub fn elements<'a, D: Document>(doc: &'a D) -> impl Iterator<Item = D::N<'a>> + 'a {
    self_and_descendants(doc.root()).filter(|n| n.kind() == NodeKind::Element)
}
