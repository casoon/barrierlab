//! Source positions of style rules and declarations.

use stylesheet_parse::{Declaration, Position, Rule, StyleRule, parse_stylesheet};

/// `(line, column)` and the source text from the position on.
fn at(css: &str, p: Option<Position>) -> (u32, u32, &str) {
    let p = p.expect("parsed, so it has a position");
    (p.line, p.column, &css[p.byte_offset..])
}

#[test]
fn line_column_and_offset_count_in_the_source_as_given() {
    // CRLF, CR and form feed end a line; `é𝄞` are two columns, six bytes.
    let css = "/* é */\r\n\ré𝄞 > a,\u{c}b {\r\n\t/*x*/color: red; é: 1;width:0\r\n}";
    let sheet = parse_stylesheet(css);
    let rules = sheet.style_rules();
    let (line, column, rest) = at(css, rules[0].position);
    assert_eq!((line, column), (3, 1));
    assert!(rest.starts_with("é𝄞 > a,"));
    let d = rules[0].declarations;
    let (line, column, rest) = at(css, d[0].position);
    assert_eq!((line, column), (5, 7));
    assert!(rest.starts_with("color: red"));
    assert_eq!(at(css, d[1].position).1, 19);
    assert_eq!(
        (at(css, d[2].position).0, at(css, d[2].position).1),
        (5, 24)
    );
}

#[test]
fn a_leading_byte_order_mark_is_not_content() {
    let css = "\u{feff}@media print { .a { color: red } }\n.b { top: 0 }";
    let sheet = parse_stylesheet(css);
    assert_eq!(sheet, parse_stylesheet(css.trim_start_matches('\u{feff}')));
    let rules = sheet.style_rules();
    assert_eq!(rules[0].selectors, [".a"]);
    assert_eq!(rules[0].context.media, ["print"]);
    let (line, column, rest) = at(css, rules[0].position);
    assert_eq!((line, column), (1, 16));
    assert!(rest.starts_with(".a {"));
    let (line, column, rest) = at(css, rules[1].position);
    assert_eq!((line, column), (2, 1));
    assert!(rest.starts_with(".b {"));

    let sheet = parse_stylesheet("\u{feff}.a { top: 0 }");
    assert_eq!(sheet.style_rules()[0].selectors, [".a"]);
}

#[test]
fn nested_rules_and_at_rules_point_at_their_origin() {
    let css = ".a {\n  &:focus { outline: none }\n  @media print {\n    color: red;\n  }\n}\n@font-face { font-family: x }";
    let sheet = parse_stylesheet(css);
    let rules = sheet.style_rules();
    let positions: Vec<_> = rules
        .iter()
        .map(|r| (at(css, r.position).0, at(css, r.position).1))
        .collect();
    // The `&` rule made of the declarations in the nested `@media` sits at
    // the first of them.
    assert_eq!(positions, [(1, 1), (2, 3), (4, 5)]);
    assert_eq!(rules[2].selectors, [".a"]);
    assert_eq!(at(css, rules[2].declarations[0].position).0, 4);
    let Rule::Other(font_face) = &sheet.rules[1] else {
        panic!("{sheet:?}");
    };
    assert_eq!(at(css, font_face.declarations[0].position).0, 7);
}

#[test]
fn keyframe_declarations_have_positions() {
    let css = "@keyframes a {\n  to { top: 0 }\n}";
    let sheet = parse_stylesheet(css);
    let frames = &sheet.keyframes()[0].0.frames;
    assert_eq!(at(css, frames[0].declarations[0].position).1, 8);
}

#[test]
fn equality_ignores_origin() {
    let one = parse_stylesheet("a { color: red }");
    let mut two = parse_stylesheet("\n\n  a { color: red }");
    two.source = Some("two.css".into());
    assert_eq!(one, two);
    assert_eq!(one.style_rules(), two.style_rules());
    let built = StyleRule::new(
        vec!["a".into()],
        vec![Declaration::new("color", "red", false)],
        Vec::new(),
    );
    assert_eq!(one.rules[0], Rule::Style(built.clone()));
    assert_eq!(built.position, None);
    assert_eq!(built.declarations[0].position, None);
    assert_ne!(one, parse_stylesheet("a { color: blue }"));
}

#[test]
fn source_of_a_rule_reaches_the_flattened_form() {
    let mut sheet = parse_stylesheet("a { color: red }");
    assert_eq!(sheet.source, None);
    assert_eq!(sheet.style_rules()[0].source, None);
    let Rule::Style(rule) = &mut sheet.rules[0] else {
        panic!("{sheet:?}");
    };
    rule.source = Some("imported.css".into());
    assert_eq!(sheet.style_rules()[0].source, Some("imported.css"));
}
