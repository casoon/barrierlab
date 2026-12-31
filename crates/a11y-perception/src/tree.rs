//! Accessibility Tree (AXTree) data structures
//!
//! Represents Chrome's Accessibility Tree as extracted via CDP.
//! The AXTree provides semantic information about page elements.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// The complete Accessibility Tree for a page
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AXTree {
    /// All nodes in the tree, indexed by node_id
    pub nodes: HashMap<String, AXNode>,
    /// The root node ID
    pub root_id: Option<String>,
    /// Node ids in document order.
    ///
    /// `nodes` is a `HashMap`, and Rust randomises hash order per process, so
    /// iterating it directly gave a different sequence on every run of the
    /// same page. Detectors that read the tree as a document — heading-skip
    /// detection, "the first N nodes are the top of the page" — therefore
    /// disagreed with themselves: two consecutive audits of the same URL, one
    /// reported a heading skip, the next did not (plan 49).
    ///
    /// CDP's `getFullAXTree` returns the nodes level by level, so the order
    /// they arrive in is not document order: a heading inside an `article`
    /// came after a later one outside of it (casoon/auditmysite#1393). The
    /// order is a depth-first walk along `child_ids`. Nodes no other node
    /// names as its child start a walk of their own, in the order they
    /// arrived; hand-built trees without `child_ids` so keep the order the
    /// test wrote them in.
    #[serde(default)]
    order: Vec<String>,
}

impl AXTree {
    /// Create a new empty AXTree
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            root_id: None,
            order: Vec::new(),
        }
    }

    /// Build tree from a list of nodes
    pub fn from_nodes(nodes: Vec<AXNode>) -> Self {
        let mut tree = Self::new();
        let mut arrival = Vec::with_capacity(nodes.len());

        for node in nodes {
            // First node is typically the root
            if tree.root_id.is_none() {
                tree.root_id = Some(node.node_id.clone());
            }
            let id = node.node_id.clone();
            if tree.nodes.insert(id.clone(), node).is_none() {
                arrival.push(id);
            }
        }

        tree.order = tree
            .document_order(arrival.iter().map(String::as_str))
            .into_iter()
            .map(|node| node.node_id.clone())
            .collect();
        tree
    }

    /// The nodes depth-first along `child_ids`. `arrival` names every node once;
    /// a walk starts at each of them that is nobody's child, then at whatever
    /// is still missing (`child_ids` in a circle).
    fn document_order<'a>(&'a self, arrival: impl Iterator<Item = &'a str>) -> Vec<&'a AXNode> {
        let children: HashSet<&str> = self
            .nodes
            .values()
            .flat_map(|n| n.child_ids.iter().map(String::as_str))
            .collect();
        let (nested, tops): (Vec<&str>, Vec<&str>) = arrival.partition(|id| children.contains(id));

        let mut out = Vec::with_capacity(self.nodes.len());
        let mut seen = HashSet::new();
        for start in tops.into_iter().chain(nested) {
            let mut stack = vec![start];
            while let Some(id) = stack.pop() {
                let Some(node) = self.nodes.get(id) else {
                    continue;
                };
                if !seen.insert(id) {
                    continue;
                }
                out.push(node);
                // Reversed, so the first child is visited first.
                stack.extend(node.child_ids.iter().rev().map(String::as_str));
            }
        }
        out
    }

    /// All nodes in document order, browser-generated artifacts included.
    ///
    /// Normally this is just `order`. It falls back to reconstructing the
    /// order from the tree structure when `order` does not cover `nodes` —
    /// a snapshot cached before this field existed, or a direct write to the
    /// public `nodes` map. The fallback starts its walks at the root and then
    /// at the ids in sorted order, so it is at least deterministic.
    fn ordered_nodes(&self) -> OrderedNodes<'_> {
        if self.order.len() == self.nodes.len() {
            return OrderedNodes::Stored {
                order: self.order.iter(),
                nodes: &self.nodes,
            };
        }
        OrderedNodes::Reconstructed(self.reconstruct_order().into_iter())
    }

    fn reconstruct_order(&self) -> Vec<&AXNode> {
        let mut ids: Vec<&str> = self.nodes.keys().map(String::as_str).collect();
        ids.sort_unstable_by_key(|id| (Some(*id) != self.root_id.as_deref(), *id));
        self.document_order(ids.into_iter())
    }

    /// Get a node by ID
    pub fn get_node(&self, node_id: &str) -> Option<&AXNode> {
        self.nodes.get(node_id)
    }

    /// Den Knoten zu einer Backend-Node-ID finden.
    ///
    /// Die Backend-ID zeigt auf den DOM-Knoten und bleibt über mehrere
    /// `getFullAXTree`-Aufrufe stabil, anders als `node_id`. Sie ist deshalb
    /// der Schlüssel, mit dem der Journey-Layer ein Element wiederfindet, das
    /// er selbst bedient hat.
    pub fn node_by_backend_id(&self, backend_id: i64) -> Option<&AXNode> {
        self.iter_all()
            .find(|n| n.backend_dom_node_id == Some(backend_id))
    }

    /// Ob `backend_id` im Baum unterhalb von `ancestor_backend_id` liegt
    /// (oder dieser Knoten selbst ist).
    ///
    /// Beantwortet „steht der Fokus innerhalb des Dialogs?" am
    /// Accessibility-Tree statt an `element.contains()` im DOM — und damit
    /// auch über Shadow Roots hinweg, die `querySelector` nicht durchdringt.
    pub fn is_within(&self, backend_id: i64, ancestor_backend_id: i64) -> bool {
        let Some(mut node) = self.node_by_backend_id(backend_id) else {
            return false;
        };
        // Die Kette kommt aus einem fremden Prozess; sie wird nicht länger als
        // der Baum, sonst zeigt sie im Kreis.
        for _ in 0..self.nodes.len() {
            if node.backend_dom_node_id == Some(ancestor_backend_id) {
                return true;
            }
            match node.parent_id.as_ref().and_then(|id| self.get_node(id)) {
                Some(parent) => node = parent,
                None => return false,
            }
        }
        false
    }

    /// Get the root node
    pub fn root(&self) -> Option<&AXNode> {
        self.root_id.as_ref().and_then(|id| self.nodes.get(id))
    }

    /// Iterate over all auditable nodes (excludes browser-generated artifacts).
    /// This is the default iterator that all WCAG rules should use.
    ///
    /// Also excluded: everything below a `Video` or `Audio` node. With
    /// `controls`, Chrome exposes the player's own interface there — play,
    /// mute and fullscreen buttons, a timeline `slider` without `valuenow` —
    /// from the browser's shadow DOM. No author wrote it or can fix it, and
    /// ARIA rules reported the timeline as a Critical "missing
    /// aria-valuenow" on every page with a `<video controls>`. Fallback
    /// content inside `<video>` is only rendered where video is unsupported,
    /// so the subtree is never author content. The media node itself stays.
    pub fn iter(&self) -> impl Iterator<Item = &AXNode> {
        let media_ui = self.media_controls();
        self.ordered_nodes()
            .filter(move |n| !n.is_browser_generated() && !media_ui.contains(n.node_id.as_str()))
    }

    /// Ids of all nodes below a `Video` or `Audio` node — the browser's
    /// player interface. See [`iter`](Self::iter).
    fn media_controls(&self) -> std::collections::HashSet<&str> {
        let mut out = std::collections::HashSet::new();
        let mut stack: Vec<&str> = self
            .nodes
            .values()
            .filter(|n| matches!(n.role.as_deref(), Some("Video") | Some("Audio")))
            .flat_map(|n| n.child_ids.iter().map(String::as_str))
            .collect();
        while let Some(id) = stack.pop() {
            if !out.insert(id) {
                continue;
            }
            if let Some(node) = self.nodes.get(id) {
                stack.extend(node.child_ids.iter().map(String::as_str));
            }
        }
        out
    }

    /// Iterate over ALL nodes including browser-generated artifacts.
    /// Only use this for tree traversal, parent/child lookups, or non-WCAG analysis.
    pub fn iter_all(&self) -> impl Iterator<Item = &AXNode> {
        self.ordered_nodes()
    }

    /// The page's visible text, each run counted once. Ignored nodes are left
    /// out.
    ///
    /// Chrome puts a text run's characters on a `StaticText` node and repeats
    /// them on that node's `InlineTextBox` children, one per line box. The
    /// accessible name of a `heading` or a `link` is computed from the same
    /// `StaticText` descendants. So the page's text has to be read from
    /// `StaticText` and nowhere else, or it is counted two or three times.
    ///
    /// Measured on two cached trees (plan 50): of all characters carried in a
    /// `name`, 72-76 % sit on browser-generated roles; `StaticText` and
    /// `InlineTextBox` hold near-identical totals spread over different node
    /// counts; 30 of 44 heading names and 71 of 87 link names repeat a
    /// `StaticText` verbatim. `paragraph` nodes exist but never carry a name
    /// of their own, so a role filter naming `paragraph` matches nothing.
    ///
    /// [`iter`](Self::iter) excludes all of this deliberately — a WCAG rule
    /// must not report a finding against a node the author never wrote.
    /// Anything *measuring* text wants this instead.
    pub fn text_nodes(&self) -> impl Iterator<Item = &AXNode> {
        self.ordered_nodes().filter(|n| !n.ignored && n.is_text())
    }

    /// Total length of the page's visible text. See [`text_nodes`](Self::text_nodes).
    pub fn visible_text_len(&self) -> usize {
        self.text_nodes()
            .filter_map(|n| n.name.as_ref())
            .map(|name| name.len())
            .sum()
    }

    /// Get all nodes with a specific role (excludes browser-generated nodes)
    pub fn nodes_with_role(&self, role: &str) -> Vec<&AXNode> {
        self.iter()
            .filter(|n| n.role.as_deref() == Some(role))
            .collect()
    }

    /// Get all image nodes
    pub fn images(&self) -> Vec<&AXNode> {
        self.iter()
            .filter(|n| matches!(n.role.as_deref(), Some("image") | Some("img")))
            .collect()
    }

    /// Get all heading nodes
    pub fn headings(&self) -> Vec<&AXNode> {
        self.iter()
            .filter(|n| matches!(n.role.as_deref(), Some("heading")))
            .collect()
    }

    /// Get all form control nodes (excluding buttons, which are checked separately)
    pub fn form_controls(&self) -> Vec<&AXNode> {
        self.iter()
            .filter(|n| {
                matches!(
                    n.role.as_deref(),
                    Some("textbox")
                        | Some("checkbox")
                        | Some("radio")
                        | Some("combobox")
                        | Some("listbox")
                        | Some("spinbutton")
                        | Some("slider")
                        | Some("searchbox")
                )
            })
            .collect()
    }

    /// Get all link nodes
    pub fn links(&self) -> Vec<&AXNode> {
        self.nodes_with_role("link")
    }

    /// Count total nodes
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Check if tree is empty
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

impl Default for AXTree {
    fn default() -> Self {
        Self::new()
    }
}

enum OrderedNodes<'a> {
    Stored {
        order: std::slice::Iter<'a, String>,
        nodes: &'a HashMap<String, AXNode>,
    },
    Reconstructed(std::vec::IntoIter<&'a AXNode>),
}

impl<'a> Iterator for OrderedNodes<'a> {
    type Item = &'a AXNode;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            OrderedNodes::Stored { order, nodes } => {
                for id in order.by_ref() {
                    if let Some(node) = nodes.get(id) {
                        return Some(node);
                    }
                }
                None
            }
            OrderedNodes::Reconstructed(iter) => iter.next(),
        }
    }
}

/// A single node in the Accessibility Tree
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AXNode {
    /// Unique identifier for this node
    pub node_id: String,
    /// Whether this node is ignored for accessibility
    #[serde(default)]
    pub ignored: bool,
    /// Reasons why this node is ignored
    #[serde(default)]
    pub ignored_reasons: Vec<AXProperty>,
    /// The accessibility role (e.g., "button", "heading", "image")
    pub role: Option<String>,
    /// The accessible name (what screen readers announce)
    pub name: Option<String>,
    /// Source of the accessible name
    pub name_source: Option<NameSource>,
    /// The accessible description
    pub description: Option<String>,
    /// The accessible value (for form controls)
    pub value: Option<String>,
    /// Additional properties
    #[serde(default)]
    pub properties: Vec<AXProperty>,
    /// Child node IDs
    #[serde(default)]
    pub child_ids: Vec<String>,
    /// Parent node ID
    pub parent_id: Option<String>,
    /// Backend DOM node ID (for correlation with DOM)
    pub backend_dom_node_id: Option<i64>,
}

impl AXNode {
    /// Check if this node has an accessible name
    pub fn has_name(&self) -> bool {
        self.name.as_ref().is_some_and(|n| !n.trim().is_empty())
    }

    /// Check if this node is focusable
    pub fn is_focusable(&self) -> bool {
        self.get_property_bool("focusable").unwrap_or(false)
    }

    /// Check if this node is interactive
    pub fn is_interactive(&self) -> bool {
        matches!(
            self.role.as_deref(),
            Some("button")
                | Some("link")
                | Some("textbox")
                | Some("checkbox")
                | Some("radio")
                | Some("combobox")
                | Some("menuitem")
                | Some("tab")
        ) || self.is_focusable()
    }

    /// Get heading level (1-6) if this is a heading
    pub fn heading_level(&self) -> Option<u8> {
        if self.role.as_deref() != Some("heading") {
            return None;
        }

        self.get_property_int("level").map(|l| l.clamp(1, 6) as u8)
    }

    /// Get a boolean property value
    pub fn get_property_bool(&self, name: &str) -> Option<bool> {
        self.properties
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.value.as_bool())
    }

    /// Get an integer property value
    pub fn get_property_int(&self, name: &str) -> Option<i64> {
        self.properties
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.value.as_int())
    }

    /// Get a string property value
    pub fn get_property_str(&self, name: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.value.as_str())
    }

    /// `aria-haspopup`, so wie CDP die Eigenschaft benennt.
    ///
    /// Die Kennung im Protokoll ist `hasPopup`, mit großem P. Ein
    /// `get_property_str("haspopup")` trifft sie nie — und tat es an zwei
    /// Stellen nicht: `patterns::modal_dialog` und `patterns::disclosure_menu`
    /// fragten so nach dem Auslöser und bekamen immer `None`. Beide Journeys
    /// haben dadurch nie einen Kandidaten gesehen; über 171 gelaufene Seiten
    /// lief keine einzige Modal- oder Menü-Journey.
    ///
    /// Deshalb steht der Name genau einmal im Code, hier.
    pub fn haspopup(&self) -> Option<&str> {
        self.get_property_str("hasPopup")
    }

    /// Der Wert einer Eigenschaft als Text, unabhängig von seinem CDP-Typ.
    ///
    /// Nötig, weil ARIA-Zustände in Chromes Baum uneinheitlich ankommen:
    /// `expanded` als `Bool`, `invalid` als Token-`String` ("false" / "true" /
    /// "grammar" / "spelling"), `level` als `Int`. Wer sie einzeln über
    /// `get_property_bool` liest, übersieht die Token-Fälle stillschweigend —
    /// genau daran hing #566, und im Diff hing `invalid` daran ein zweites Mal.
    ///
    /// Knotenverweise und Listen haben keinen sinnvollen Skalarwert und
    /// liefern `None`; für sie ist [`has_property`](Self::has_property) da.
    pub fn property_value_str(&self, name: &str) -> Option<String> {
        let value = &self.properties.iter().find(|p| p.name == name)?.value;
        match value {
            AXValue::Bool(b) => Some(b.to_string()),
            AXValue::Int(i) => Some(i.to_string()),
            AXValue::Float(f) => Some(f.to_string()),
            AXValue::String(s) => Some(s.clone()),
            AXValue::Node { .. } | AXValue::List(_) => None,
        }
    }

    /// Returns true if a property with this name exists, regardless of value type.
    /// Use this for relationship attributes (controls, owns, …) whose CDP values are
    /// node references rather than plain strings.
    pub fn has_property(&self, name: &str) -> bool {
        self.properties.iter().any(|p| p.name == name)
    }

    /// Get the first idref from a relationship property.
    /// Handles both `AXValue::String` (test fixtures / enriched properties) and
    /// `AXValue::Node` (real CDP idref/idrefList traffic).
    pub fn get_property_idref(&self, name: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| match &p.value {
                AXValue::String(s) => Some(s.as_str()),
                AXValue::Node { related_nodes } => related_nodes.first()?.idref.as_deref(),
                _ => None,
            })
    }

    /// Get all idrefs from a multi-target relationship property (e.g. aria-owns).
    /// Handles both `AXValue::String` (space-separated IDs) and `AXValue::Node`.
    pub fn get_property_idrefs(&self, name: &str) -> Vec<&str> {
        self.properties
            .iter()
            .find(|p| p.name == name)
            .map(|p| match &p.value {
                AXValue::String(s) => s.split_whitespace().collect(),
                AXValue::Node { related_nodes } => related_nodes
                    .iter()
                    .filter_map(|n| n.idref.as_deref())
                    .collect(),
                _ => vec![],
            })
            .unwrap_or_default()
    }

    /// Check if the node has a specific role
    pub fn has_role(&self, role: &str) -> bool {
        self.role.as_deref() == Some(role)
    }

    /// Returns true if this node is a browser-generated artifact that no WCAG
    /// rule should evaluate. These roles are injected by the rendering engine
    /// and do not represent author content — flagging them is always a false
    /// positive.
    /// Whether this node carries a run of the page's visible text.
    ///
    /// The single definition of "text" for anything measuring how much a page
    /// says — see [`AXTree::text_nodes`]
    /// for why it is `StaticText` and nothing else.
    pub fn is_text(&self) -> bool {
        self.role.as_deref() == Some("StaticText")
            && self.name.as_deref().is_some_and(|name| !name.is_empty())
    }

    pub fn is_browser_generated(&self) -> bool {
        matches!(
            self.role.as_deref(),
            Some("StaticText")
                | Some("InlineTextBox")
                | Some("LineBreak")
                | Some("ListMarker")
                | Some("LayoutTable")
                | Some("LayoutTableRow")
                | Some("LayoutTableCell")
        )
    }

    /// Get the required property (for form validation)
    pub fn is_required(&self) -> bool {
        self.get_property_bool("required").unwrap_or(false)
    }

    /// Get the invalid property (for form validation).
    ///
    /// `aria-invalid` is an ARIA *token* attribute ("false" / "true" /
    /// "grammar" / "spelling"), not a boolean one — confirmed live, real CDP
    /// traffic carries it as `AXValue::String`, never `AXValue::Bool`, so
    /// `get_property_bool("invalid")` always returned `None` and this always
    /// reported `false` regardless of the actual attribute (#566). Any value
    /// other than the explicit "false" (or the property being absent, i.e.
    /// aria-invalid never set) counts as invalid.
    pub fn is_invalid(&self) -> bool {
        self.get_property_str("invalid")
            .map(|v| v != "false")
            .unwrap_or(false)
    }
}

/// Source of an accessible name
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NameSource {
    /// Name from attribute (aria-label, alt, title)
    Attribute,
    /// Name from associated label element
    RelatedElement,
    /// Name from content/children
    Contents,
    /// Name from placeholder
    Placeholder,
    /// Name from title attribute
    Title,
}

/// A property of an AXNode
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AXProperty {
    /// Property name
    pub name: String,
    /// Property value
    pub value: AXValue,
}

/// Value of an AXProperty
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AXValue {
    /// Boolean value
    Bool(bool),
    /// Integer value
    Int(i64),
    /// Float value
    Float(f64),
    /// String value
    String(String),
    /// Related node
    Node { related_nodes: Vec<RelatedNode> },
    /// List of values
    List(Vec<AXValue>),
}

impl AXValue {
    /// Get as boolean if applicable
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            AXValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Get as integer if applicable
    pub fn as_int(&self) -> Option<i64> {
        match self {
            AXValue::Int(i) => Some(*i),
            AXValue::Float(f) => Some(*f as i64),
            _ => None,
        }
    }

    /// Get as string if applicable
    pub fn as_str(&self) -> Option<&str> {
        match self {
            AXValue::String(s) => Some(s),
            _ => None,
        }
    }
}

/// A related node reference
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelatedNode {
    /// The related node's backend DOM node ID
    pub backend_dom_node_id: Option<i64>,
    /// The related node's IDREF
    pub idref: Option<String>,
    /// Text content of the related node
    pub text: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_node(id: &str, role: &str, name: Option<&str>) -> AXNode {
        AXNode {
            node_id: id.to_string(),
            ignored: false,
            ignored_reasons: vec![],
            role: Some(role.to_string()),
            name: name.map(String::from),
            name_source: None,
            description: None,
            value: None,
            properties: vec![],
            child_ids: vec![],
            parent_id: None,
            backend_dom_node_id: None,
        }
    }

    /// Plan 49: `nodes` is a `HashMap`, and two maps in one process do not
    /// even agree with each other, so iterating it directly made the tree a
    /// different document on every run. Built twice, iterated twice — the
    /// sequence has to be the same all four times.
    #[test]
    fn iteration_follows_document_order_not_hash_order() {
        let ids: Vec<String> = (0..64).map(|i| format!("n{i}")).collect();
        let build = || {
            AXTree::from_nodes(
                ids.iter()
                    .map(|id| create_test_node(id, "heading", Some("x")))
                    .collect(),
            )
        };

        let first = build();
        let second = build();
        let seq = |t: &AXTree| -> Vec<String> { t.iter_all().map(|n| n.node_id.clone()).collect() };

        assert_eq!(seq(&first), ids, "construction order is document order");
        assert_eq!(seq(&first), seq(&second), "two builds must agree");
        assert_eq!(seq(&first), seq(&first), "one tree must agree with itself");
    }

    /// casoon/auditmysite#1393: Chrome returns the nodes level by level, so
    /// the H2 inside the article arrives after the H3 that follows it.
    #[test]
    fn nodes_returned_level_by_level_come_out_in_document_order() {
        let with_children = |id: &str, role: &str, children: &[&str]| {
            let mut node = create_test_node(id, role, Some("x"));
            node.child_ids = children.iter().map(|c| c.to_string()).collect();
            node
        };
        let tree = AXTree::from_nodes(vec![
            with_children("root", "RootWebArea", &["main"]),
            with_children("main", "main", &["h1", "article", "h3"]),
            with_children("h1", "heading", &[]),
            with_children("article", "article", &["h2"]),
            with_children("h3", "heading", &[]),
            with_children("h2", "heading", &[]),
            // A second tree without a parent keeps its place after the first.
            with_children("frame", "RootWebArea", &["loop"]),
            with_children("loop", "group", &["loop"]),
        ]);
        let headings: Vec<_> = tree.headings().iter().map(|n| n.node_id.as_str()).collect();
        assert_eq!(headings, ["h1", "h2", "h3"]);
        let all: Vec<_> = tree.iter_all().map(|n| n.node_id.as_str()).collect();
        assert_eq!(
            all,
            ["root", "main", "h1", "article", "h2", "h3", "frame", "loop"]
        );
    }

    /// A tree that lost its order — an artifact cached before the field
    /// existed, or a direct write to the public `nodes` map — is rebuilt from
    /// `child_ids` rather than falling back to hash order.
    #[test]
    fn a_tree_without_stored_order_is_rebuilt_from_its_children() {
        let mut root = create_test_node("root", "WebArea", Some("Page"));
        root.child_ids = vec!["a".into(), "b".into(), "c".into()];
        let nodes = vec![
            root,
            create_test_node("a", "heading", Some("A")),
            create_test_node("b", "heading", Some("B")),
            create_test_node("c", "heading", Some("C")),
        ];

        let mut tree = AXTree::from_nodes(nodes);
        // Simulate the lost order.
        tree.order.clear();
        let seq: Vec<String> = tree.iter_all().map(|n| n.node_id.clone()).collect();
        assert_eq!(seq, vec!["root", "a", "b", "c"]);

        // And an unreachable node still lands in a defined place.
        tree.nodes.insert(
            "zz".to_string(),
            create_test_node("zz", "heading", Some("Z")),
        );
        tree.order.clear();
        let seq: Vec<String> = tree.iter_all().map(|n| n.node_id.clone()).collect();
        assert_eq!(seq, vec!["root", "a", "b", "c", "zz"]);
    }

    /// Plan 50: text has to be counted once. Chrome repeats a `StaticText`
    /// run on its `InlineTextBox` children, and a heading's or link's name is
    /// computed from the same `StaticText` descendants, so any wider filter
    /// counts the same words two or three times.
    #[test]
    fn text_is_counted_once_per_run() {
        let mut heading = create_test_node("h", "heading", Some("Ueberschrift"));
        heading.child_ids = vec!["h-text".into()];
        let mut link = create_test_node("l", "link", Some("Mehr erfahren"));
        link.child_ids = vec!["l-text".into()];

        let tree = AXTree::from_nodes(vec![
            create_test_node("root", "RootWebArea", Some("Seite")),
            heading,
            create_test_node("h-text", "StaticText", Some("Ueberschrift")),
            create_test_node("h-box", "InlineTextBox", Some("Ueberschrift")),
            link,
            create_test_node("l-text", "StaticText", Some("Mehr erfahren")),
            create_test_node("p-text", "StaticText", Some("Fliesstext.")),
        ]);

        let texts: Vec<&str> = tree
            .text_nodes()
            .map(|n| n.name.as_deref().unwrap_or(""))
            .collect();
        assert_eq!(texts, vec!["Ueberschrift", "Mehr erfahren", "Fliesstext."]);
        assert_eq!(
            tree.visible_text_len(),
            "Ueberschrift".len() + "Mehr erfahren".len() + "Fliesstext.".len(),
        );
    }

    /// An empty name is not text — an unnamed `StaticText` node contributes
    /// nothing and must not make a page look like it says something.
    #[test]
    fn an_unnamed_static_text_node_is_not_text() {
        let tree = AXTree::from_nodes(vec![
            create_test_node("root", "RootWebArea", Some("Seite")),
            create_test_node("empty", "StaticText", Some("")),
            create_test_node("none", "StaticText", None),
        ]);
        assert_eq!(tree.text_nodes().count(), 0);
        assert_eq!(tree.visible_text_len(), 0);
    }

    #[test]
    fn test_axtree_from_nodes() {
        let nodes = vec![
            create_test_node("1", "WebArea", Some("Page")),
            create_test_node("2", "heading", Some("Title")),
            create_test_node("3", "image", None),
        ];

        let tree = AXTree::from_nodes(nodes);
        assert_eq!(tree.len(), 3);
        assert_eq!(tree.root_id, Some("1".to_string()));
    }

    #[test]
    fn test_axtree_images() {
        let nodes = vec![
            create_test_node("1", "WebArea", Some("Page")),
            create_test_node("2", "image", Some("Logo")),
            create_test_node("3", "image", None),
            create_test_node("4", "heading", Some("Title")),
        ];

        let tree = AXTree::from_nodes(nodes);
        let images = tree.images();
        assert_eq!(images.len(), 2);
    }

    #[test]
    fn test_axtree_headings() {
        let nodes = vec![
            create_test_node("1", "WebArea", Some("Page")),
            create_test_node("2", "heading", Some("Title")),
            create_test_node("3", "heading", Some("Subtitle")),
        ];

        let tree = AXTree::from_nodes(nodes);
        let headings = tree.headings();
        assert_eq!(headings.len(), 2);
    }

    #[test]
    fn test_axnode_has_name() {
        let node_with_name = create_test_node("1", "image", Some("Logo"));
        let node_without_name = create_test_node("2", "image", None);
        let node_empty_name = create_test_node("3", "image", Some("  "));

        assert!(node_with_name.has_name());
        assert!(!node_without_name.has_name());
        assert!(!node_empty_name.has_name());
    }

    #[test]
    fn test_axnode_heading_level() {
        let mut heading = create_test_node("1", "heading", Some("Title"));
        heading.properties.push(AXProperty {
            name: "level".to_string(),
            value: AXValue::Int(2),
        });

        assert_eq!(heading.heading_level(), Some(2));

        let non_heading = create_test_node("2", "paragraph", Some("Text"));
        assert_eq!(non_heading.heading_level(), None);
    }

    fn with_children(mut node: AXNode, children: &[&str]) -> AXNode {
        node.child_ids = children.iter().map(|c| c.to_string()).collect();
        node
    }

    /// The player interface Chrome exposes under `<video controls>` is not
    /// author content: rules iterating the tree must not see it. The media
    /// node itself and everything outside it stay.
    #[test]
    fn media_player_controls_are_not_auditable() {
        let tree = AXTree::from_nodes(vec![
            with_children(create_test_node("1", "RootWebArea", None), &["2", "3", "7"]),
            create_test_node("2", "heading", Some("Clip")),
            with_children(create_test_node("3", "Video", None), &["4"]),
            with_children(create_test_node("4", "generic", None), &["5", "6"]),
            create_test_node("5", "button", Some("Wiedergeben")),
            create_test_node("6", "slider", Some("Video-Zeitachse")),
            create_test_node("7", "slider", Some("Author volume")),
        ]);
        let roles: Vec<(&str, &str)> = tree
            .iter()
            .map(|n| (n.node_id.as_str(), n.role.as_deref().unwrap_or("")))
            .collect();
        assert_eq!(
            roles,
            vec![
                ("1", "RootWebArea"),
                ("2", "heading"),
                ("3", "Video"),
                ("7", "slider")
            ]
        );
        assert_eq!(tree.form_controls().len(), 1, "only the author's slider");
        // Nothing is dropped from the full traversal.
        assert_eq!(tree.iter_all().count(), 7);
    }

    #[test]
    fn audio_player_controls_are_not_auditable() {
        let tree = AXTree::from_nodes(vec![
            with_children(create_test_node("1", "RootWebArea", None), &["2"]),
            with_children(create_test_node("2", "Audio", None), &["3"]),
            create_test_node("3", "button", Some("Stumm")),
        ]);
        assert_eq!(tree.iter().count(), 2);
    }

    // --- Mutationskatalog tests/mutations/tree.toml (Refs #257) ---

    fn with_prop(mut node: AXNode, name: &str, value: AXValue) -> AXNode {
        node.properties.push(AXProperty {
            name: name.to_string(),
            value,
        });
        node
    }

    fn with_backend(mut node: AXNode, backend: i64, parent: Option<&str>) -> AXNode {
        node.backend_dom_node_id = Some(backend);
        node.parent_id = parent.map(String::from);
        node
    }

    #[test]
    fn unreachable_nodes_are_appended_in_ascending_id_order() {
        let mut tree = AXTree::from_nodes(vec![create_test_node("root", "WebArea", None)]);
        for id in ["c", "a", "b"] {
            tree.nodes
                .insert(id.to_string(), create_test_node(id, "heading", Some("x")));
        }
        tree.order.clear();
        let seq: Vec<&str> = tree.iter_all().map(|n| n.node_id.as_str()).collect();
        assert_eq!(seq, vec!["root", "a", "b", "c"]);
    }

    #[test]
    fn a_duplicate_node_id_replaces_the_node_and_keeps_its_place() {
        let tree = AXTree::from_nodes(vec![
            create_test_node("1", "WebArea", None),
            create_test_node("2", "heading", Some("alt")),
            create_test_node("2", "heading", Some("neu")),
        ]);
        let names: Vec<_> = tree.iter_all().map(|n| n.name.clone()).collect();
        assert_eq!(names, vec![None, Some("neu".to_string())]);
        assert_eq!(tree.len(), 2);
    }

    #[test]
    fn is_within_walks_the_whole_parent_chain() {
        let tree = AXTree::from_nodes(vec![
            with_backend(create_test_node("r", "WebArea", None), 1, None),
            with_backend(create_test_node("a", "group", None), 2, Some("r")),
            with_backend(create_test_node("b", "button", None), 3, Some("a")),
        ]);
        assert!(tree.is_within(3, 1), "Vorfahr am Ende der längsten Kette");
        assert!(tree.is_within(3, 2));
        assert!(tree.is_within(3, 3), "ein Knoten liegt in sich selbst");
        assert!(!tree.is_within(1, 3), "nicht umgekehrt");
        assert!(!tree.is_within(99, 1), "unbekannter Knoten");
    }

    #[test]
    fn is_within_is_false_when_the_chain_breaks_or_loops() {
        let broken = AXTree::from_nodes(vec![with_backend(
            create_test_node("b", "button", None),
            3,
            Some("fehlt"),
        )]);
        assert!(!broken.is_within(3, 1));

        let looped = AXTree::from_nodes(vec![
            with_backend(create_test_node("a", "group", None), 2, Some("b")),
            with_backend(create_test_node("b", "group", None), 3, Some("a")),
        ]);
        assert!(!looped.is_within(2, 1), "Kreis endet statt zu hängen");
    }

    #[test]
    fn node_by_backend_id_finds_the_matching_node_even_when_generated_or_ignored() {
        let mut ignored = with_backend(create_test_node("i", "none", None), 7, None);
        ignored.ignored = true;
        let tree = AXTree::from_nodes(vec![
            with_backend(create_test_node("a", "button", None), 5, None),
            with_backend(create_test_node("t", "StaticText", Some("x")), 6, None),
            ignored,
        ]);
        assert_eq!(tree.node_by_backend_id(5).unwrap().node_id, "a");
        assert_eq!(tree.node_by_backend_id(6).unwrap().node_id, "t");
        assert_eq!(tree.node_by_backend_id(7).unwrap().node_id, "i");
        assert!(tree.node_by_backend_id(8).is_none());
    }

    #[test]
    fn iter_drops_every_browser_generated_role_but_iter_all_keeps_them() {
        let generated = [
            "StaticText",
            "InlineTextBox",
            "LineBreak",
            "ListMarker",
            "LayoutTable",
            "LayoutTableRow",
            "LayoutTableCell",
        ];
        for role in generated {
            let tree = AXTree::from_nodes(vec![
                with_children(create_test_node("r", "WebArea", None), &["g"]),
                create_test_node("g", role, Some("x")),
            ]);
            let kept: Vec<&str> = tree.iter().map(|n| n.node_id.as_str()).collect();
            assert_eq!(kept, vec!["r"], "{role} gehört nicht in iter()");
            assert_eq!(tree.iter_all().count(), 2, "{role} bleibt in iter_all()");
        }
    }

    #[test]
    fn media_controls_are_hidden_below_any_depth() {
        let tree = AXTree::from_nodes(vec![
            with_children(create_test_node("r", "WebArea", None), &["v"]),
            with_children(create_test_node("v", "Video", None), &["bar"]),
            with_children(create_test_node("bar", "group", None), &["knopf"]),
            create_test_node("knopf", "button", Some("Abspielen")),
        ]);
        let kept: Vec<&str> = tree.iter().map(|n| n.node_id.as_str()).collect();
        assert_eq!(kept, vec!["r", "v"]);
    }

    #[test]
    fn visible_text_len_counts_bytes_of_every_name() {
        let tree = AXTree::from_nodes(vec![
            create_test_node("a", "StaticText", Some("Grüße")),
            create_test_node("b", "StaticText", Some("Welt")),
        ]);
        assert_eq!(tree.visible_text_len(), "Grüße".len() + "Welt".len());
    }

    #[test]
    fn ignored_text_is_not_visible_text() {
        let mut hidden = create_test_node("b", "StaticText", Some("verborgen"));
        hidden.ignored = true;
        let tree = AXTree::from_nodes(vec![
            create_test_node("a", "StaticText", Some("Welt")),
            hidden,
        ]);
        assert_eq!(tree.text_nodes().count(), 1);
        assert_eq!(tree.visible_text_len(), "Welt".len());
    }

    #[test]
    fn role_queries_return_exactly_their_roles() {
        let tree = AXTree::from_nodes(vec![
            create_test_node("1", "image", Some("a")),
            create_test_node("2", "img", Some("b")),
            create_test_node("3", "button", Some("c")),
            create_test_node("4", "link", Some("d")),
            create_test_node("5", "heading", Some("e")),
        ]);
        let ids =
            |v: Vec<&AXNode>| -> Vec<String> { v.iter().map(|n| n.node_id.clone()).collect() };
        assert_eq!(ids(tree.images()), vec!["1", "2"]);
        assert_eq!(ids(tree.links()), vec!["4"]);
        assert_eq!(ids(tree.headings()), vec!["5"]);
        assert_eq!(ids(tree.nodes_with_role("button")), vec!["3"]);
    }

    #[test]
    fn form_controls_are_the_eight_input_roles() {
        let roles = [
            "textbox",
            "checkbox",
            "radio",
            "combobox",
            "listbox",
            "spinbutton",
            "slider",
            "searchbox",
        ];
        for role in roles {
            let tree = AXTree::from_nodes(vec![create_test_node("1", role, Some("x"))]);
            assert_eq!(tree.form_controls().len(), 1, "{role}");
        }
        let tree = AXTree::from_nodes(vec![create_test_node("1", "button", Some("x"))]);
        assert!(tree.form_controls().is_empty());
    }

    #[test]
    fn has_name_ignores_whitespace_only_names() {
        assert!(create_test_node("1", "button", Some("Los")).has_name());
        assert!(!create_test_node("1", "button", Some("  \t")).has_name());
        assert!(!create_test_node("1", "button", Some("")).has_name());
        assert!(!create_test_node("1", "button", None).has_name());
    }

    #[test]
    fn interactive_is_role_or_focusable() {
        for role in [
            "button", "link", "textbox", "checkbox", "radio", "combobox", "menuitem", "tab",
        ] {
            assert!(create_test_node("1", role, None).is_interactive(), "{role}");
        }
        let plain = create_test_node("1", "generic", None);
        assert!(!plain.is_focusable());
        assert!(!plain.is_interactive());
        let focusable = with_prop(plain, "focusable", AXValue::Bool(true));
        assert!(focusable.is_focusable());
        assert!(focusable.is_interactive());
    }

    #[test]
    fn heading_level_is_clamped_to_one_through_six() {
        let level = |l: i64| {
            with_prop(
                create_test_node("1", "heading", None),
                "level",
                AXValue::Int(l),
            )
            .heading_level()
        };
        assert_eq!(level(0), Some(1));
        assert_eq!(level(-3), Some(1));
        assert_eq!(level(1), Some(1));
        assert_eq!(level(6), Some(6));
        assert_eq!(level(7), Some(6));
        assert_eq!(level(9), Some(6));
        let not_a_heading = with_prop(
            create_test_node("1", "button", None),
            "level",
            AXValue::Int(2),
        );
        assert_eq!(not_a_heading.heading_level(), None);
        assert_eq!(create_test_node("1", "heading", None).heading_level(), None);
    }

    #[test]
    fn numeric_values_convert_as_documented() {
        assert_eq!(AXValue::Float(2.9).as_int(), Some(2));
        assert_eq!(AXValue::Int(4).as_int(), Some(4));
        assert_eq!(AXValue::Bool(true).as_int(), None);

        let node = with_prop(
            with_prop(
                with_prop(create_test_node("1", "slider", None), "i", AXValue::Int(5)),
                "f",
                AXValue::Float(1.5),
            ),
            "b",
            AXValue::Bool(true),
        );
        assert_eq!(node.property_value_str("i").as_deref(), Some("5"));
        assert_eq!(node.property_value_str("f").as_deref(), Some("1.5"));
        assert_eq!(node.property_value_str("b").as_deref(), Some("true"));
        assert_eq!(node.property_value_str("fehlt"), None);
    }

    #[test]
    fn idref_properties_read_strings_and_related_nodes() {
        let related = |ids: &[&str]| AXValue::Node {
            related_nodes: ids
                .iter()
                .map(|id| RelatedNode {
                    backend_dom_node_id: None,
                    idref: Some(id.to_string()),
                    text: None,
                })
                .collect(),
        };
        let node = with_prop(
            with_prop(
                create_test_node("1", "combobox", None),
                "controls",
                related(&["erst", "zweit"]),
            ),
            "owns",
            AXValue::String("a  b\tc".into()),
        );
        assert_eq!(node.get_property_idref("controls"), Some("erst"));
        assert_eq!(node.get_property_idrefs("controls"), vec!["erst", "zweit"]);
        assert_eq!(node.get_property_idrefs("owns"), vec!["a", "b", "c"]);
        assert_eq!(node.get_property_idref("owns"), Some("a  b\tc"));
        assert!(node.get_property_idrefs("fehlt").is_empty());
    }

    #[test]
    fn is_text_needs_the_static_text_role_and_a_name() {
        assert!(create_test_node("1", "StaticText", Some("x")).is_text());
        assert!(!create_test_node("1", "StaticText", Some("")).is_text());
        assert!(!create_test_node("1", "InlineTextBox", Some("x")).is_text());
        assert!(!create_test_node("1", "heading", Some("x")).is_text());
    }

    #[test]
    fn invalid_and_required_defaults_and_tokens() {
        let invalid = |v: Option<&str>| {
            let node = create_test_node("1", "textbox", None);
            match v {
                Some(v) => with_prop(node, "invalid", AXValue::String(v.into())),
                None => node,
            }
            .is_invalid()
        };
        assert!(!invalid(None));
        assert!(!invalid(Some("false")));
        assert!(invalid(Some("true")));
        assert!(invalid(Some("grammar")));
        assert!(invalid(Some("spelling")));

        let plain = create_test_node("1", "textbox", None);
        assert!(!plain.is_required());
        assert!(with_prop(plain, "required", AXValue::Bool(true)).is_required());
    }

    #[test]
    fn an_empty_tree_is_empty_and_a_filled_one_is_not() {
        assert!(AXTree::new().is_empty());
        assert!(AXTree::default().is_empty());
        let tree = AXTree::from_nodes(vec![create_test_node("1", "WebArea", None)]);
        assert!(!tree.is_empty());
        assert_eq!(tree.len(), 1);
    }
}
