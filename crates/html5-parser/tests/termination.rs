//! Every input is parsed to its end.

use html5_parser::{NodeKind, parse};

/// Names of all elements, in document order.
fn elements(html: &str) -> Vec<String> {
    let document = parse(html).document;
    let mut names = Vec::new();
    let mut pending = vec![document.root()];
    while let Some(id) = pending.pop() {
        if let NodeKind::Element { name, .. } = &document.node(id).kind {
            names.push(name.clone());
        }
        let children: Vec<_> = document.children(id).collect();
        pending.extend(children.into_iter().rev());
    }
    names
}

/// `</p>` and `</br>` inside an integration point were handed back to foreign
/// content forever, with one more parse error each time.
#[test]
fn p_and_br_end_tags_in_an_integration_point() {
    for (root, point) in [
        ("math", "mi"),
        ("math", "mo"),
        ("math", "mn"),
        ("math", "ms"),
        ("math", "mtext"),
        ("svg", "desc"),
        ("svg", "title"),
        ("svg", "foreignObject"),
    ] {
        for end_tag in ["p", "br"] {
            assert_eq!(
                elements(&format!("<{root}><{point}>x</{end_tag}>")),
                ["html", "head", "body", root, point, end_tag],
                "</{end_tag}> in {point}"
            );
        }
    }
    assert_eq!(
        elements("<math><annotation-xml encoding=text/html>x</p>"),
        ["html", "head", "body", "math", "annotation-xml", "p"]
    );
}
