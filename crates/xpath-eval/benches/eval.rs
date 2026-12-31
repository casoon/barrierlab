// SPDX-License-Identifier: MIT
//! Wall-clock throughput benchmark for `xpath-eval` (XPath 1.0 and 2.0).

use std::cmp::Ordering;
use std::hint::black_box;
use std::time::Instant;
use xpath_eval::{
    Document, DocumentCache, EvaluationContext, ExpandedName, Node, NodeKind, XPathVersion,
    evaluate, evaluate_boolean_versioned, parse, parse_versioned,
};

struct BenchArena {
    nodes: Vec<Entry>,
}

enum Entry {
    Root {
        children: Vec<usize>,
    },
    Element {
        parent: usize,
        name: &'static str,
        attrs: Vec<usize>,
        children: Vec<usize>,
        text: String,
    },
    Attr {
        parent: usize,
        name: &'static str,
        value: String,
    },
    Text {
        parent: usize,
        value: String,
    },
}

#[derive(Clone, Copy)]
struct BenchNode<'a> {
    arena: &'a BenchArena,
    id: usize,
}

impl PartialEq for BenchNode<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for BenchNode<'_> {}

impl Document for BenchArena {
    type N<'a> = BenchNode<'a>;
    fn root(&self) -> Self::N<'_> {
        BenchNode { arena: self, id: 0 }
    }
}

impl<'a> Node<'a> for BenchNode<'a> {
    fn kind(self) -> NodeKind {
        match &self.arena.nodes[self.id] {
            Entry::Root { .. } => NodeKind::Root,
            Entry::Element { .. } => NodeKind::Element,
            Entry::Attr { .. } => NodeKind::Attribute,
            Entry::Text { .. } => NodeKind::Text,
        }
    }

    fn parent(self) -> Option<Self> {
        match &self.arena.nodes[self.id] {
            Entry::Root { .. } => None,
            Entry::Element { parent, .. }
            | Entry::Attr { parent, .. }
            | Entry::Text { parent, .. } => Some(BenchNode {
                arena: self.arena,
                id: *parent,
            }),
        }
    }

    fn children(self) -> impl Iterator<Item = Self> + 'a {
        let slice: &[usize] = match &self.arena.nodes[self.id] {
            Entry::Root { children } | Entry::Element { children, .. } => children,
            _ => &[],
        };
        slice.iter().copied().map(move |id| BenchNode {
            arena: self.arena,
            id,
        })
    }

    fn attributes(self) -> impl Iterator<Item = Self> + 'a {
        let slice: &[usize] = match &self.arena.nodes[self.id] {
            Entry::Element { attrs, .. } => attrs,
            _ => &[],
        };
        slice.iter().copied().map(move |id| BenchNode {
            arena: self.arena,
            id,
        })
    }

    fn namespaces(self) -> impl Iterator<Item = Self> + 'a {
        std::iter::empty()
    }

    fn expanded_name(self) -> Option<ExpandedName> {
        match &self.arena.nodes[self.id] {
            Entry::Element { name, .. } | Entry::Attr { name, .. } => Some(ExpandedName {
                namespace_uri: None,
                local_name: (*name).to_owned(),
            }),
            _ => None,
        }
    }

    fn has_expanded_name(self, namespace_uri: Option<&str>, local_name: &str) -> bool {
        namespace_uri.is_none()
            && match &self.arena.nodes[self.id] {
                Entry::Element { name, .. } | Entry::Attr { name, .. } => *name == local_name,
                _ => false,
            }
    }

    fn string_value(self) -> String {
        self.with_string_value(str::to_owned)
    }

    fn with_string_value<R>(self, f: impl FnOnce(&str) -> R) -> R {
        match &self.arena.nodes[self.id] {
            Entry::Root { .. } => f(""),
            Entry::Element { text, .. } => f(text),
            Entry::Attr { value, .. } | Entry::Text { value, .. } => f(value),
        }
    }

    fn document_order(self, other: Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

fn build_invoice_arena(lines: usize) -> BenchArena {
    let mut nodes = vec![Entry::Root { children: vec![1] }];
    nodes.push(Entry::Element {
        parent: 0,
        name: "Invoice",
        attrs: Vec::new(),
        children: Vec::new(),
        text: String::new(),
    });
    let mut inv_children = Vec::with_capacity(lines);
    for i in 0..lines {
        let line_id = nodes.len();
        inv_children.push(line_id);
        let attr_id = line_id + 1;
        let amt_id = line_id + 2;
        let amt_txt = line_id + 3;
        let val = format!("{}.50", (i % 97) + 1);
        nodes.push(Entry::Element {
            parent: 1,
            name: "InvoiceLine",
            attrs: vec![attr_id],
            children: vec![amt_id],
            text: val.clone(),
        });
        nodes.push(Entry::Attr {
            parent: line_id,
            name: "code",
            value: if i % 25 == 0 {
                "S".to_owned()
            } else {
                "E".to_owned()
            },
        });
        nodes.push(Entry::Element {
            parent: line_id,
            name: "LineExtensionAmount",
            attrs: Vec::new(),
            children: vec![amt_txt],
            text: val.clone(),
        });
        nodes.push(Entry::Text {
            parent: amt_id,
            value: val,
        });
    }
    if let Entry::Element { children, .. } = &mut nodes[1] {
        *children = inv_children;
    }
    BenchArena { nodes }
}

fn main() {
    let arena = build_invoice_arena(2_000);
    let root = arena.root();
    let cache = DocumentCache::new();
    let mut ctx = EvaluationContext::new(root);
    ctx.cache = Some(&cache);

    let v1_eq =
        parse("//InvoiceLine/LineExtensionAmount = //InvoiceLine/LineExtensionAmount").unwrap();
    let v2_path = parse_versioned(
        "every $x in //InvoiceLine[@code = 'S']/LineExtensionAmount satisfies xs:decimal($x) gt 0",
        XPathVersion::V2,
    )
    .unwrap();

    // Warmup
    black_box(evaluate(&v1_eq, &ctx).unwrap());
    black_box(evaluate_boolean_versioned(&v2_path, &ctx).unwrap());

    let iters = 200;
    let t0 = Instant::now();
    for _ in 0..iters {
        black_box(evaluate(black_box(&v1_eq), &ctx).unwrap());
    }
    println!(
        "xpath1 nodeset=nodeset (2kx2k): {:>8.2?} / iter",
        t0.elapsed() / iters
    );

    let t1 = Instant::now();
    for _ in 0..iters {
        black_box(evaluate_boolean_versioned(black_box(&v2_path), &ctx).unwrap());
    }
    println!(
        "xpath2 cached //InvoiceLine[...] + decimal (2k lines): {:>8.2?} / iter",
        t1.elapsed() / iters
    );
}
