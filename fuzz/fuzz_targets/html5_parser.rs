#![no_main]
//! Tokenizer and tree construction on any text.
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &str| {
    let _ = html5_parser::parse(data);
});
