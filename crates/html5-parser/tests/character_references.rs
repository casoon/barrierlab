//! A `&` that starts no character reference is text, and what follows it stays intact.

use html5_parser::{Document, NodeId, NodeKind, ParseErrorKind, parse};

/// The body's content as markup, attribute values included.
fn body(html: &str) -> String {
    fn write(document: &Document, id: NodeId, out: &mut String) {
        match &document.node(id).kind {
            NodeKind::Element {
                name, attributes, ..
            } => {
                out.push_str(&format!("<{name}"));
                for attribute in attributes {
                    out.push_str(&format!(" {}=[{}]", attribute.name, attribute.value));
                }
                out.push('>');
                for child in document.children(id) {
                    write(document, child, out);
                }
                out.push_str(&format!("</{name}>"));
            }
            NodeKind::Text { content, .. } => out.push_str(content),
            _ => {
                for child in document.children(id) {
                    write(document, child, out);
                }
            }
        }
    }
    let document = parse(html).document;
    let mut out = String::new();
    write(&document, document.root(), &mut out);
    let start = out.find("<body>").expect("a body") + "<body>".len();
    let end = out.rfind("</body>").expect("a body");
    out[start..end].to_owned()
}

/// `&t` starts names such as `&tau;`. The character after the unfinished name
/// was swallowed with it: here the quote, and with it the rest of the document.
#[test]
fn the_end_of_an_attribute_value() {
    for (html, expected) in [
        (
            r#"<a href="?x=1&t">Hi</a><p>Rest</p>"#,
            "<a href=[?x=1&t]>Hi</a><p>Rest</p>",
        ),
        (
            "<a href='?x=1&t'>Hi</a><p>Rest</p>",
            "<a href=[?x=1&t]>Hi</a><p>Rest</p>",
        ),
        (
            "<a href=?x=1&t>Hi</a><p>Rest</p>",
            "<a href=[?x=1&t]>Hi</a><p>Rest</p>",
        ),
        (
            "<a href=?x=1&t id=b>Hi</a>",
            "<a href=[?x=1&t] id=[b]>Hi</a>",
        ),
    ] {
        assert_eq!(body(html), expected, "{html}");
    }
}

#[test]
fn a_tag_or_reference_after_text() {
    for (html, expected) in [
        ("a&b<b>x</b>", "a&b<b>x</b>"),
        ("a&t&amp;b", "a&t&b"),
        ("a&t", "a&t"),
        ("<textarea>a&t</textarea>b", "<textarea>a&t</textarea>b"),
    ] {
        assert_eq!(body(html), expected, "{html}");
    }
}

/// The semicolon is what makes an unknown name an error.
#[test]
fn an_unknown_name_is_reported_at_its_semicolon() {
    let errors = |html: &str| {
        parse(html)
            .errors
            .iter()
            .filter(|error| error.kind == ParseErrorKind::UnknownNamedCharacterReference)
            .count()
    };
    assert_eq!(errors("<!DOCTYPE html><p>&t;"), 1);
    assert_eq!(errors("<!DOCTYPE html><p>&t "), 0);
    assert_eq!(body("<p>&t;</p>"), "<p>&t;</p>");
}
