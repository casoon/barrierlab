#![no_main]
//! XPath 1.0 and the 2.0 subset: parse, then evaluate on a small document.
use libfuzzer_sys::fuzz_target;
use xpath_eval::{Document, EvaluationContext, XPathVersion, evaluate_versioned, parse_versioned};
fuzz_target!(|data: &str| {
    let document = xml_adapters::XmlDoc::parse(
        "<a x='1' y='2026-12-30'>t<b>2</b><!--c--><b xml:lang='de'>x y</b></a>",
    )
    .expect("well-formed");
    for version in [XPathVersion::V1, XPathVersion::V2] {
        if let Ok(expression) = parse_versioned(data, version) {
            let _ = evaluate_versioned(&expression, &EvaluationContext::new(document.root()));
        }
    }
});
