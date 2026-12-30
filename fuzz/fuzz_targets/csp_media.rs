#![no_main]
//! The two attribute grammars: Content Security Policy and media queries.
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &str| {
    for policy in &csp_parse::parse_policy_list(data).policies {
        for directive in &policy.directives {
            let _ = csp_parse::parse_source_list(directive.raw_value.as_deref().unwrap_or(""));
        }
    }
    let _ = media_query_parse::parse_media_query(data);
    let _ = media_query_parse::parse_media_query_list(data);
});
