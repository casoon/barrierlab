#![no_main]
//! From raw CSS to the cascade: tokens, rules, imports, selectors, values.
use libfuzzer_sys::fuzz_target;
use style_cascade::selector::Selector;
fuzz_target!(|data: &str| {
    let _ = css_tokenize::tokenize_with_spans(data).count();
    let _ = stylesheet_parse::parse_stylesheet(data).style_rules();
    let _ = style_cascade::imports_in(data);
    let _ = style_cascade::parse_color(data, false);
    let _ = style_cascade::gradient_stops(data, false);
    let _ = Selector::parse(data).specificity();
});
