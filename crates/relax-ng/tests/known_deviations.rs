//! Where relax-ng departs from the specification, found by `tests/jing.rs`.
//!
//! The list is checked both ways: once relax-ng gets a case right, its test fails, and the
//! case moves to the regular tests.

mod common;

use common::RoxmlElement;
use relax_ng::{
    DatatypeRegistry, ResolveError, Schema, SchemaResolver, SchemaSource, SchemaSyntax,
};

struct NoResolver;

impl SchemaResolver for NoResolver {
    fn resolve(&self, href: &str, _base: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new(format!("unexpected reference to {href}")))
    }
}

fn compile(schema: &str) -> Option<Schema> {
    let source = SchemaSource::new(schema, "", SchemaSyntax::Compact);
    Schema::compile(&source, &NoResolver).ok()
}

fn is_valid(schema: &str, document: &str) -> bool {
    let document = roxmltree::Document::parse(document).expect("well-formed");
    compile(schema)
        .expect("schema compiles")
        .validate(
            &DatatypeRegistry::new(),
            &RoxmlElement(document.root_element()),
        )
        .expect("known datatypes")
        .is_empty()
}

/// A choice of an attribute or an element, followed by more content. Neither is there, and
/// the document passes.
#[test]
fn a_missing_attribute_with_an_element_as_alternative_is_not_noticed() {
    let schema = "element r {
        (attribute x { text } | element c { empty }), element a { empty }
    }";
    assert!(is_valid(schema, r#"<r x=""><a/></r>"#));
    assert!(is_valid(schema, "<r><c/><a/></r>"));
    // Should be invalid.
    assert!(is_valid(schema, "<r><a/></r>"), "fixed");
}

/// A definition `start` does not reach is removed (4.19), also if only `notAllowed` cuts it
/// off (4.20). The restrictions of section 7 hold for what is left.
#[test]
fn a_definition_out_of_reach_can_make_a_schema_incorrect() {
    for schema in [
        "start = element a { empty }
         unused = element b { attribute x { text }, attribute x { text } }",
        "start = element a { empty | (notAllowed, unused) }
         unused = element b { attribute x { text }, attribute x { text } }",
    ] {
        // Should compile.
        assert!(compile(schema).is_none(), "fixed: {schema}");
    }
}

/// 7.2: `data` and `value` cannot be grouped with themselves, so not repeated either.
#[test]
fn a_repeated_data_pattern_is_not_rejected() {
    for schema in ["element a { string* }", "element a { \"on\"+ }"] {
        // Should not compile.
        assert!(compile(schema).is_some(), "fixed: {schema}");
    }
}
