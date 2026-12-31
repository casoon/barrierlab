//! Wall-clock benchmarks for `relax-ng`:
//! 1. 1,000,000 `<item>` elements: streaming `StreamValidator` vs in-memory tree.
//! 2. 108,000-element multi-file manual (`tests/regression/manual/`): cold
//!    one-shot `Schema::validate` vs warm reusable `Schema::validator`.

#[path = "../tests/common/mod.rs"]
mod common;

use std::rc::Rc;
use std::time::Instant;

use common::{RoxmlElement, manual};
use relax_ng::{
    Content, DatatypeRegistry, Element, ExpandedName, ResolveError, Schema, SchemaResolver,
    SchemaSource, SchemaSyntax,
};

struct NoResolver;
impl SchemaResolver for NoResolver {
    fn resolve(&self, href: &str, _base: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new(format!("no such resource: {href}")))
    }
}

struct Node {
    name: &'static str,
    attributes: Vec<(&'static str, String)>,
    children: Vec<Doc>,
    text: Option<String>,
}

#[derive(Clone)]
struct Doc(Rc<Node>);

impl Element for Doc {
    type Location = ();
    fn name(&self) -> ExpandedName {
        ExpandedName::new(None::<String>, self.0.name)
    }
    fn attributes(&self) -> impl Iterator<Item = (ExpandedName, String)> {
        self.0
            .attributes
            .iter()
            .map(|(n, v)| (ExpandedName::new(None::<String>, *n), v.clone()))
    }
    fn children(&self) -> impl Iterator<Item = Content<Self>> {
        self.0
            .children
            .iter()
            .cloned()
            .map(Content::Element)
            .chain(self.0.text.clone().map(Content::Text))
    }
}

fn plain_name(local: &str) -> ExpandedName {
    ExpandedName::new(None::<String>, local)
}

fn bench_million_items() {
    const ITEMS: usize = 1_000_000;
    let source = SchemaSource::new(
        "element list { element item { attribute id { text }, text }* }",
        "memory:/list.rnc",
        SchemaSyntax::Compact,
    );
    let schema = Schema::compile(&source, &NoResolver).expect("schema compiles");
    let registry = DatatypeRegistry::new();

    let t_stream = Instant::now();
    let mut stream = schema.stream_validator::<()>(&registry).unwrap();
    stream
        .start_element(plain_name("list"), [], [], None)
        .unwrap();
    for i in 0..ITEMS {
        let id = i.to_string();
        stream
            .start_element(plain_name("item"), [(plain_name("id"), id)], [], None)
            .unwrap();
        stream.text("entry").unwrap();
        stream.end_element().unwrap();
    }
    stream.end_element().unwrap();
    assert!(stream.finish().unwrap().is_empty());
    let stream_elapsed = t_stream.elapsed();

    let t_build = Instant::now();
    let root = Doc(Rc::new(Node {
        name: "list",
        attributes: Vec::new(),
        children: (0..ITEMS)
            .map(|i| {
                Doc(Rc::new(Node {
                    name: "item",
                    attributes: vec![("id", i.to_string())],
                    children: Vec::new(),
                    text: Some("entry".to_owned()),
                }))
            })
            .collect(),
        text: None,
    }));
    let build_elapsed = t_build.elapsed();

    let t_tree = Instant::now();
    assert!(schema.validate(&registry, &root).unwrap().is_empty());
    let tree_elapsed = t_tree.elapsed();

    println!(
        "1M <item> elements: stream = {stream_elapsed:>10?}, tree validate = {tree_elapsed:>10?} (tree build + validate = {:>10?})",
        build_elapsed + tree_elapsed
    );
}

fn bench_manual_reuse() {
    const CHAPTERS: usize = 1200; // ~108,000 elements, ~2.8 MB
    let schema = manual::schema(SchemaSyntax::Compact);
    let registry = DatatypeRegistry::new();
    let (xml, _) = manual::document(CHAPTERS, &[]);
    let parsed = roxmltree::Document::parse(&xml).expect("valid manual XML");
    let root = RoxmlElement(parsed.root_element());

    let t_cold = Instant::now();
    assert!(schema.validate(&registry, &root).unwrap().is_empty());
    let cold_elapsed = t_cold.elapsed();

    let mut validator = schema.validator(&registry).unwrap();
    // First call warms the reusable Interner and derivative memos.
    let t_first = Instant::now();
    assert!(validator.validate(&root).is_empty());
    let first_elapsed = t_first.elapsed();

    let t_warm = Instant::now();
    assert!(validator.validate(&root).is_empty());
    let warm_elapsed = t_warm.elapsed();

    println!(
        "108k-element manual ({:.2} MiB): cold one-shot = {cold_elapsed:>10?}, reusable 1st = {first_elapsed:>10?}, reusable warm = {warm_elapsed:>10?}",
        xml.len() as f64 / (1024.0 * 1024.0)
    );
}

fn main() {
    bench_million_items();
    bench_manual_reuse();
}
