#![no_main]
//! A whole page through the static host: parser, cascade, accessible names, rules.
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &str| {
    let _ = a11y_static::audit(data, &[], Default::default());
});
