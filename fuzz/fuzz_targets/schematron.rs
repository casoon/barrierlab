#![no_main]
//! A Schematron schema, then a document against it.
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &str| {
    let Ok(schema) = schematron_engine::parse(data) else {
        return;
    };
    let document = xml_adapters::XmlDoc::parse("<a x='1'>t<b>2</b><b/></a>").expect("well-formed");
    let _ = schematron_engine::evaluate(&schema, &document);
});
