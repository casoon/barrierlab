use super::*;

/// True if `(namespace, name)` is in the boundary list for "has a
/// particular element in scope" (§13.2.4.2, default scope).
pub(super) fn is_in_default_scope(namespace: &str, name: &str) -> bool {
    if namespace == HTML_NAMESPACE {
        matches!(
            name,
            "applet"
                | "caption"
                | "html"
                | "table"
                | "td"
                | "th"
                | "marquee"
                | "object"
                | "select"
                | "template"
        )
    } else if namespace == MATHML_NAMESPACE {
        matches!(name, "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml")
    } else if namespace == SVG_NAMESPACE {
        matches!(name, "foreignObject" | "desc" | "title")
    } else {
        false
    }
}

/// True if `(namespace, name)` is in the boundary list for "has a
/// particular element in list item scope" (§13.2.4.2).
#[cfg_attr(not(target_arch = "wasm32"), inline)]
pub(super) fn is_in_list_item_scope(namespace: &str, name: &str) -> bool {
    is_in_default_scope(namespace, name)
        || (namespace == HTML_NAMESPACE && matches!(name, "ol" | "ul"))
}

/// True if `(namespace, name)` is in the boundary list for "has a
/// particular element in button scope" (§13.2.4.2).
#[cfg_attr(not(target_arch = "wasm32"), inline)]
pub(super) fn is_in_button_scope(namespace: &str, name: &str) -> bool {
    is_in_default_scope(namespace, name) || (namespace == HTML_NAMESPACE && name == "button")
}

/// True if `(namespace, name)` is in the boundary list for "has a
/// particular element in table scope" (§13.2.4.2).
#[cfg_attr(not(target_arch = "wasm32"), inline)]
pub(super) fn is_in_table_scope(namespace: &str, name: &str) -> bool {
    namespace == HTML_NAMESPACE && matches!(name, "html" | "table" | "template")
}

/// True if `(namespace, name)` is in the "special" category (§13.2.4.2:
/// 83 HTML elements, 6 MathML, 3 SVG).
pub(super) fn is_special_element(namespace: &str, name: &str) -> bool {
    if namespace == HTML_NAMESPACE {
        matches!(
            name,
            "address"
                | "applet"
                | "area"
                | "article"
                | "aside"
                | "base"
                | "basefont"
                | "bgsound"
                | "blockquote"
                | "body"
                | "br"
                | "button"
                | "caption"
                | "center"
                | "col"
                | "colgroup"
                | "dd"
                | "details"
                | "dir"
                | "div"
                | "dl"
                | "dt"
                | "embed"
                | "fieldset"
                | "figcaption"
                | "figure"
                | "footer"
                | "form"
                | "frame"
                | "frameset"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "head"
                | "header"
                | "hgroup"
                | "hr"
                | "html"
                | "iframe"
                | "img"
                | "input"
                | "keygen"
                | "li"
                | "link"
                | "listing"
                | "main"
                | "marquee"
                | "menu"
                | "meta"
                | "nav"
                | "noembed"
                | "noframes"
                | "noscript"
                | "object"
                | "ol"
                | "p"
                | "param"
                | "plaintext"
                | "pre"
                | "script"
                | "search"
                | "section"
                | "select"
                | "source"
                | "style"
                | "summary"
                | "table"
                | "tbody"
                | "td"
                | "template"
                | "textarea"
                | "tfoot"
                | "th"
                | "thead"
                | "title"
                | "tr"
                | "track"
                | "ul"
                | "wbr"
                | "xmp"
        )
    } else if namespace == MATHML_NAMESPACE {
        matches!(name, "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml")
    } else if namespace == SVG_NAMESPACE {
        matches!(name, "foreignObject" | "desc" | "title")
    } else {
        false
    }
}

#[cfg_attr(not(target_arch = "wasm32"), inline)]
pub(super) fn is_special(document: &Document, node: NodeId) -> bool {
    let NodeKind::Element {
        name, namespace, ..
    } = &document.node(node).kind
    else {
        return false;
    };
    is_special_element(namespace.as_deref().unwrap_or(""), name)
}

/// True for the element types "generate implied end tags" pops through (§13.2.6.3).
pub(super) fn is_implied_end_tag(namespace: &str, name: &str) -> bool {
    namespace == HTML_NAMESPACE
        && matches!(
            name,
            "dd" | "dt" | "li" | "optgroup" | "option" | "p" | "rb" | "rp" | "rt" | "rtc"
        )
}

/// True for the element types "generate all implied end tags thoroughly"
/// pops through (§13.2.6.3).
pub(super) fn is_implied_end_tag_thoroughly(namespace: &str, name: &str) -> bool {
    namespace == HTML_NAMESPACE
        && matches!(
            name,
            "caption"
                | "colgroup"
                | "dd"
                | "dt"
                | "li"
                | "optgroup"
                | "option"
                | "p"
                | "rb"
                | "rp"
                | "rt"
                | "rtc"
                | "tbody"
                | "td"
                | "tfoot"
                | "th"
                | "thead"
                | "tr"
        )
}

/// The stack of open elements (§13.2.4.2).
#[derive(Debug, Default)]
pub(crate) struct OpenElementsStack {
    pub(super) entries: Vec<NodeId>,
}

impl OpenElementsStack {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push(&mut self, node: NodeId) {
        self.entries.push(node);
    }

    pub(crate) fn pop(&mut self) -> Option<NodeId> {
        self.entries.pop()
    }

    /// The current node (§13.2.4.2): the bottommost node on the stack.
    pub(crate) fn current_node(&self) -> Option<NodeId> {
        self.entries.last().copied()
    }

    /// True if `node` is currently on the stack.
    pub(crate) fn contains(&self, node: NodeId) -> bool {
        self.entries.contains(&node)
    }

    fn has_element_in_scope_where(
        &self,
        document: &Document,
        target_namespace: &str,
        target_name: &str,
        is_boundary: fn(&str, &str) -> bool,
    ) -> bool {
        for &node in self.entries.iter().rev() {
            let NodeKind::Element {
                name, namespace, ..
            } = &document.node(node).kind
            else {
                continue;
            };
            let namespace = namespace.as_deref().unwrap_or("");
            if namespace == target_namespace && name == target_name {
                return true;
            }
            if is_boundary(namespace, name) {
                return false;
            }
        }
        false
    }

    /// "Have a particular element in scope" (default scope, §13.2.4.2).
    pub(crate) fn has_element_in_scope(&self, document: &Document, name: &str) -> bool {
        self.has_element_in_scope_where(document, HTML_NAMESPACE, name, is_in_default_scope)
    }

    /// "Have a particular element in list item scope" (§13.2.4.2).
    pub(crate) fn has_element_in_list_item_scope(&self, document: &Document, name: &str) -> bool {
        self.has_element_in_scope_where(document, HTML_NAMESPACE, name, is_in_list_item_scope)
    }

    /// "Have a particular element in button scope" (§13.2.4.2).
    pub(crate) fn has_element_in_button_scope(&self, document: &Document, name: &str) -> bool {
        self.has_element_in_scope_where(document, HTML_NAMESPACE, name, is_in_button_scope)
    }

    /// "Have a particular element in table scope" (§13.2.4.2).
    pub(crate) fn has_element_in_table_scope(&self, document: &Document, name: &str) -> bool {
        self.has_element_in_scope_where(document, HTML_NAMESPACE, name, is_in_table_scope)
    }

    /// The topmost node on the stack — the `html` element, once one has
    /// been pushed.
    pub(super) fn topmost(&self) -> Option<NodeId> {
        self.entries.first().copied()
    }

    /// The last (most recently pushed, i.e. bottommost) element on the
    /// stack matching `namespace`/`name`, if any.
    pub(super) fn last_matching(
        &self,
        document: &Document,
        namespace: &str,
        name: &str,
    ) -> Option<NodeId> {
        self.entries.iter().rev().copied().find(|&node| {
            let NodeKind::Element {
                name: node_name,
                namespace: node_namespace,
                ..
            } = &document.node(node).kind
            else {
                return false;
            };
            node_namespace.as_deref() == Some(namespace) && node_name == name
        })
    }

    /// True if `a` is lower (more recently added, i.e. further from the
    /// top) than `b` in the stack. Both must currently be on the stack.
    pub(super) fn is_lower(&self, a: NodeId, b: NodeId) -> bool {
        let position_of = |target: NodeId| {
            self.entries
                .iter()
                .position(|&node| node == target)
                .expect("is_lower called with a node that isn't on the stack")
        };
        position_of(a) > position_of(b)
    }

    /// The element immediately above `node` on the stack.
    pub(super) fn element_immediately_above(&self, node: NodeId) -> Option<NodeId> {
        let position = self.entries.iter().position(|&entry| entry == node)?;
        position.checked_sub(1).map(|above| self.entries[above])
    }

    /// The topmost node lower in the stack than `formatting_element` that
    /// is an element in the special category (§13.2.4.2).
    pub(super) fn topmost_special_element_below(
        &self,
        document: &Document,
        formatting_element: NodeId,
    ) -> Option<NodeId> {
        let position = self
            .entries
            .iter()
            .position(|&entry| entry == formatting_element)?;
        self.entries[position + 1..]
            .iter()
            .copied()
            .find(|&node| is_special(document, node))
    }

    #[cfg(test)]
    pub(crate) fn generate_implied_end_tags(&mut self, document: &Document, exclude: Option<&str>) {
        self.generate_implied_end_tags_where(document, is_implied_end_tag, exclude);
    }

    #[cfg(test)]
    pub(crate) fn generate_implied_end_tags_thoroughly(&mut self, document: &Document) {
        self.generate_implied_end_tags_where(document, is_implied_end_tag_thoroughly, None);
    }

    #[cfg(test)]
    fn generate_implied_end_tags_where(
        &mut self,
        document: &Document,
        matches_list: fn(&str, &str) -> bool,
        exclude: Option<&str>,
    ) {
        while let Some(node) = self.current_node() {
            let NodeKind::Element {
                name, namespace, ..
            } = &document.node(node).kind
            else {
                break;
            };
            let namespace = namespace.as_deref().unwrap_or("");
            if Some(name.as_str()) == exclude || !matches_list(namespace, name) {
                break;
            }
            self.pop();
        }
    }
}
