//! A schema nested deeper than the crate follows is a typed error, never a
//! stack overflow. Runs on a 2 MiB thread, the default for worker threads.

mod common;

use common::RoxmlElement;
use relax_ng::{
    DatatypeRegistry, ResolveError, Schema, SchemaResolver, SchemaSource, SchemaSyntax,
};

struct NoResolver;

impl SchemaResolver for NoResolver {
    fn resolve(&self, href: &str, _base_uri: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new(format!("no resolver for `{href}`")))
    }
}

/// The error of the schema, `None` if it compiles and validates a document.
fn compile(schema: String, syntax: SchemaSyntax) -> Option<String> {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            let schema = match Schema::compile(&SchemaSource::new(schema, "", syntax), &NoResolver)
            {
                Ok(schema) => schema,
                Err(error) => return Some(error.to_string()),
            };
            // The validator walks the same patterns.
            let document = roxmltree::Document::parse("<a><e>x<e/></e></a>").expect("well-formed");
            schema
                .validate(
                    &DatatypeRegistry::new(),
                    &RoxmlElement(document.root_element()),
                )
                .expect("known datatypes");
            None
        })
        .expect("spawn test thread")
        .join()
        .expect("compiling must not overflow the stack")
}

fn compact(schema: String) -> Option<String> {
    compile(schema, SchemaSyntax::Compact)
}

fn nested(before: &str, open: &str, inner: &str, close: &str, after: &str, n: usize) -> String {
    format!(
        "{before}{}{inner}{}{after}",
        open.repeat(n),
        close.repeat(n)
    )
}

#[test]
fn deeply_nested_compact_schema_is_an_error() {
    for (before, open, inner, close, after) in [
        ("element a { ", "(", "empty", ")", " }"),
        ("", "element a { ", "empty", " }", ""),
        ("element a { ", "mixed { ", "empty", " }", " }"),
        ("element a { ", "grammar { start = ", "text", " }", " }"),
        ("", "div { ", "start = element a { empty }", " }", ""),
        ("element ", "(", "a", ")", " { empty }"),
        ("element ", "* - ", "a", "", " { empty }"),
        ("element ", "* - (", "a", ")", " { empty }"),
        ("element a { ", "xsd:string - (", "\"x\"", ")", " }"),
    ] {
        let error = compact(nested(before, open, inner, close, after, 5_000));
        assert_eq!(
            error.as_deref(),
            Some("schema is nested too deeply (limit 64)"),
            "{open}"
        );
    }
}

#[test]
fn deeply_nested_annotations_do_not_overflow_stack() {
    let leading = format!(
        "[ {} ] element r {{ empty }}",
        "a [ ".repeat(10_000) + &"] ".repeat(10_000)
    );
    assert_eq!(
        compact(leading).as_deref(),
        Some("schema is nested too deeply (limit 64)")
    );

    let standalone = format!(
        "{}start = element r {{ empty }}",
        "a [ ".repeat(10_000) + &"] ".repeat(10_000)
    );
    assert_eq!(
        compact(standalone).as_deref(),
        Some("schema is nested too deeply (limit 64)")
    );

    let follow = format!(
        "start = element r {{ empty }} >> {}",
        "a [ ".repeat(10_000) + &"] ".repeat(10_000)
    );
    assert_eq!(
        compact(follow).as_deref(),
        Some("schema is nested too deeply (limit 64)")
    );
}

#[test]
fn deeply_nested_xml_schema_is_an_error() {
    let schema = nested(
        "<element name=\"a\" xmlns=\"http://relaxng.org/ns/structure/1.0\">",
        "<group>",
        "<text/>",
        "</group>",
        "</element>",
        100,
    );
    assert_eq!(
        compile(schema, SchemaSyntax::Xml).as_deref(),
        Some("schema is nested too deeply (limit 64)")
    );
}

#[test]
fn nesting_below_the_limit_compiles() {
    assert_eq!(
        compact(nested("", "element a { ", "empty", " }", "", 60)),
        None
    );
    assert_eq!(
        compact(nested("element a { ", "(", "text", ")", " }", 60)),
        None
    );
}

/// The compact syntax repeats a pattern once; `text??…` used to nest as deep
/// as it is long.
#[test]
fn second_repetition_operator_is_a_syntax_error() {
    assert_eq!(compact("element a { text? }".to_owned()), None);
    assert!(compact("element a { text?* }".to_owned()).is_some());
    assert!(compact(format!("element a {{ text{} }}", "?".repeat(50_000))).is_some());
}

/// `d0 = d1`, `d1 = d2`, …: each definition is shallow, the way through them
/// is not.
#[test]
fn long_chain_of_definitions() {
    let chain = |n: usize, wrap: fn(usize) -> String| {
        let mut schema = "start = element a { d0 }\n".to_owned();
        for i in 0..n {
            schema.push_str(&format!("d{i} = {}\n", wrap(i + 1)));
        }
        schema + &format!("d{n} = empty\n")
    };
    let plain = |i: usize| format!("d{i}");
    assert_eq!(compact(chain(500, plain)), None);
    let error = compact(chain(5_000, plain)).expect("too long a chain");
    assert!(error.contains("more than 512 nested patterns"), "{error}");
    // An `element` in between ends the way: any length is fine.
    let through_elements = |i: usize| format!("element e {{ d{i} }}");
    assert_eq!(compact(chain(5_000, through_elements)), None);
}

/// Each definition refers to the next one twice, so the number of ways
/// through them doubles with every definition.
#[test]
fn chain_of_doubled_references_compiles() {
    let doubled = |start: &str, pair: fn(usize) -> String, end: &str| {
        let mut schema = format!("start = {start}\n");
        for i in 0..60 {
            schema.push_str(&format!("d{i} = {}\n", pair(i + 1)));
        }
        schema + &format!("d60 = {end}\n")
    };
    let choice = |i: usize| format!("d{i} | d{i}");
    let group = |i: usize| format!("d{i}, d{i}");
    assert_eq!(compact(doubled("d0", choice, "element a { empty }")), None);
    assert_eq!(
        compact(doubled("element a { d0, text }", choice, "text")),
        None
    );
    assert_eq!(
        compact(doubled("element a { d0 }", group, "element b { empty }?")),
        None
    );
}
