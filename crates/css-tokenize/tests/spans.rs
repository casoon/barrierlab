//! Byte ranges of `tokenize_with_spans` in the input as given.

use css_tokenize::{Token, tokenize, tokenize_with_spans};

/// The source text of every token.
fn slices(css: &str) -> Vec<&str> {
    tokenize_with_spans(css).map(|(_, r)| &css[r]).collect()
}

fn check_tokens_match(css: &str) {
    let tokens: Vec<Token> = tokenize_with_spans(css).map(|(t, _)| t).collect();
    assert_eq!(tokens, tokenize(css), "{css:?}");
}

#[test]
fn crlf_cr_and_form_feed_keep_original_offsets() {
    let css = "a\r\nb\rc\u{c}d\r\n\r\ne";
    assert_eq!(
        slices(css),
        [
            "a", "\r\n", "b", "\r", "c", "\u{c}", "d", "\r\n\r\n", "e", ""
        ]
    );
    check_tokens_match(css);
}

#[test]
fn multi_byte_characters_and_nul() {
    let css = "é€𝄞 { content: \"ü\0ß\" } \0x";
    assert_eq!(
        slices(css),
        [
            "é€𝄞",
            " ",
            "{",
            " ",
            "content",
            ":",
            " ",
            "\"ü\0ß\"",
            " ",
            "}",
            " ",
            "\0x",
            ""
        ]
    );
    check_tokens_match(css);
}

#[test]
fn escapes_cover_their_source_text() {
    // A hex escape takes one following newline with it, CRLF being one.
    let css = "\\41\r\nb c\\{ \"x\\\r\ny\" url(a\\ b)";
    assert_eq!(
        slices(css),
        [
            "\\41\r\nb",
            " ",
            "c\\{",
            " ",
            "\"x\\\r\ny\"",
            " ",
            "url(a\\ b)",
            ""
        ]
    );
    check_tokens_match(css);
}

#[test]
fn comments_belong_to_no_token() {
    let css = "/* é */a/**//* b */b /* open";
    assert_eq!(slices(css), ["a", "b", " ", ""]);
    let spans: Vec<_> = tokenize_with_spans(css).map(|(_, r)| r).collect();
    assert_eq!(spans.last(), Some(&(css.len()..css.len())));
    check_tokens_match(css);
}

#[test]
fn empty_input() {
    let spans: Vec<_> = tokenize_with_spans("").collect();
    assert_eq!(spans, [(Token::Eof, 0..0)]);
}

#[test]
fn ranges_are_ordered_and_on_char_boundaries() {
    let pieces = [
        "a", "é", "𝄞", "\r", "\n", "\u{c}", "\0", "\\", "/*", "*/", "\"", "'", "url(", "(", ")",
        "<!--", "-->", "-", "+", ".", "1", "e", "%", "#", "@", " ", "{", "}", ";",
    ];
    // All triples of the pieces that exercise the look-ahead paths.
    for a in pieces {
        for b in pieces {
            for c in pieces {
                let css = format!("{a}{b}{c}");
                let mut last = 0;
                for (_, r) in tokenize_with_spans(&css) {
                    assert!(r.start >= last && r.end >= r.start, "{css:?}");
                    assert!(css.get(r.clone()).is_some(), "{css:?}");
                    last = r.end;
                }
                assert_eq!(last, css.len(), "{css:?}");
                check_tokens_match(&css);
            }
        }
    }
}
