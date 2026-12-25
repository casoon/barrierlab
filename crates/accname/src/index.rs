//! The ID index.
//!
//! The name computation resolves `aria-labelledby`, `aria-describedby` and
//! `label[for]` through IDs. Rebuilding this index for every node would be
//! quadratic, so it is built once per document and passed along.

use std::collections::HashMap;

use a11y_dom::{Node, NodeKind, ScopedId, scoped_id, self_and_descendants};

/// Lookup from ID to node, plus the `label[for]` mapping.
///
/// IDs apply per tree scope ([`a11y_dom::TreeScope`]): a reference only finds a
/// target in the scope of the referencing node, and a `<label for>` only a
/// control in its own scope (barrierlab#23).
pub struct IdIndex<'a, N: Node<'a>> {
    nach_id: HashMap<ScopedId<'a>, N>,
    labels: HashMap<ScopedId<'a>, Vec<N>>,
}

impl<'a, N: Node<'a>> IdIndex<'a, N> {
    /// Builds the index over the subtree starting at `root`.
    ///
    /// With duplicate IDs in the same scope the first occurrence wins, as with
    /// `getElementById`.
    pub fn build(root: N) -> Self {
        let mut nach_id: HashMap<ScopedId<'a>, N> = HashMap::new();
        let mut labels: HashMap<ScopedId<'a>, Vec<N>> = HashMap::new();

        for n in self_and_descendants(root) {
            if n.kind() != NodeKind::Element {
                continue;
            }
            if let Some(id) = n.attr("id") {
                if !id.is_empty() {
                    nach_id.entry(scoped_id(n, id)).or_insert(n);
                }
            }
            if n.is_element("label") {
                if let Some(target) = n.attr("for") {
                    if !target.is_empty() {
                        labels.entry(scoped_id(n, target)).or_default().push(n);
                    }
                }
            }
        }

        IdIndex { nach_id, labels }
    }

    /// The target of the ID `id` as seen from `from`, in the scope of `from`.
    pub fn get(&self, from: N, id: &str) -> Option<N> {
        self.nach_id
            .get(&ScopedId {
                scope: from.tree_scope(),
                id,
            })
            .copied()
    }

    /// All `<label for="…">` in the scope of `control` that point to its ID,
    /// in document order.
    pub fn labels_for(&self, control: N) -> &[N] {
        control
            .attr("id")
            .and_then(|id| self.labels.get(&scoped_id(control, id)))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn len(&self) -> usize {
        self.nach_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nach_id.is_empty()
    }
}
