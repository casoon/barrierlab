#![no_main]
//! The binary form of a compiled schema: damaged input is an error, never a panic.
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    let _ = relax_ng::Schema::from_bytes(data);
});
