#![no_main]
//! A schema in either syntax, then a document against it.
use libfuzzer_sys::fuzz_target;
use relax_ng::{
    DatatypeRegistry, ResolveError, Schema, SchemaResolver, SchemaSource, SchemaSyntax,
};

struct NoFiles;
impl SchemaResolver for NoFiles {
    fn resolve(&self, _: &str, _: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new("no files"))
    }
}

fuzz_target!(|data: &str| {
    let syntax = if data.trim_start().starts_with('<') {
        SchemaSyntax::Xml
    } else {
        SchemaSyntax::Compact
    };
    let Ok(schema) = Schema::compile(&SchemaSource::new(data, "", syntax), &NoFiles) else {
        return;
    };
    let document = roxmltree::Document::parse("<a x='1'>t<b>2026-12-30</b><b/></a>").unwrap();
    let root = xml_adapters::RngElement::root(&document);
    let _ = schema.validate(&DatatypeRegistry::new(), &root);
});
