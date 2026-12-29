//! Documents of some megabytes against a schema in several files.
//!
//! The unit tests check each correction on a document of two or three
//! elements. Here all of them meet in one document that is long enough to
//! fill the derivative memos, and the test asks for the exact findings: which
//! one, on which element, and nothing else.

mod common;

use common::{RoxmlElement, manual, push_events};
use relax_ng::{DatatypeRegistry, Schema, SchemaSyntax, ValidationErrorKind};

/// Kind and position of every finding, the same from the tree and from events.
fn findings(schema: &Schema, text: &str) -> Vec<(ValidationErrorKind, usize)> {
    let registry = DatatypeRegistry::new();
    let document = roxmltree::Document::parse(text).expect("well-formed");
    let root = RoxmlElement(document.root_element());
    let tree = schema.validate(&registry, &root).expect("XSD types only");
    let mut validator = schema.stream_validator(&registry).expect("XSD types only");
    push_events(&mut validator, &root);
    assert_eq!(validator.finish().expect("complete document"), tree);
    tree.into_iter()
        .map(|error| {
            let at = *error.location().expect("every element has a position");
            (error.kind().clone(), at)
        })
        .collect()
}

/// About 108,000 elements and 2.8 MB.
const CHAPTERS: usize = 1200;

#[test]
fn a_long_valid_document_has_no_findings() {
    let (text, _) = manual::document(CHAPTERS, &[]);
    assert!(text.len() > 2_500_000, "{} bytes", text.len());
    // `figure` in the XML syntax makes no difference.
    for figure in [SchemaSyntax::Compact, SchemaSyntax::Xml] {
        assert_eq!(findings(&manual::schema(figure), &text), []);
    }
}

#[test]
fn each_defect_in_a_long_document_is_found_where_it_is() {
    let defects = manual::defects();
    let (text, expected) = manual::document(CHAPTERS, &defects);
    for figure in [SchemaSyntax::Compact, SchemaSyntax::Xml] {
        assert_eq!(findings(&manual::schema(figure), &text), expected);
    }
}
