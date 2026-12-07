//! Test glue: `roxmltree` text into the `xml-adapters` document model, which
//! the `xpath-eval` integration tests in this directory share. They live here
//! (not in `xpath-eval`) so that `xpath-eval` needs no dev-dependency on this
//! crate.

#![allow(dead_code)]

pub use xml_adapters::{XmlDoc as Doc, XmlNode as N};

/// Parses `xml` (DTD allowed) into the document model.
pub fn parse_xml(xml: &str) -> Doc {
    let x = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    Doc::from_roxmltree(&x)
}
