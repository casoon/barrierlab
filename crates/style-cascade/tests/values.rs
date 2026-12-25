//! Values of at-rules, colours and shorthands, seen through the public API.

use a11y_dom::{Arena, ArenaNode, Color, Node, elements};
use style_cascade::{Cascade, Environment, FocusIndicator, Specified, gradient_stops, parse_color};
use stylesheet_parse::parse_stylesheet;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

/// `<html><body><div style="…"><p id="p">t</p></div></body></html>`
fn page() -> Arena {
    Arena::builder()
        .open("html")
        .open("body")
        .open("div")
        .open("p")
        .attr("id", "p")
        .text("t")
        .close()
        .close()
        .close()
        .close()
        .build()
}

fn p(d: &Arena) -> ArenaNode<'_> {
    elements(d).find(|n| n.attr("id") == Some("p")).unwrap()
}

fn cascade(css: &str, env: Environment) -> Cascade {
    Cascade::new(&[parse_stylesheet(css)], env)
}

fn specified(css: &str, prop: &str) -> Specified {
    let d = page();
    cascade(css, Environment::default()).specified(p(&d), prop)
}

fn set(v: &str) -> Specified {
    Specified::Set(v.to_string())
}

/// Whether `condition` applies: `Some(true)`, `Some(false)`, or `None` if the
/// cascade cannot tell.
fn applies(at_rule: &str, env: Environment) -> Option<bool> {
    let d = page();
    let css = format!("p {{ color: #010101 }} {at_rule} {{ p {{ color: #020202 }} }}");
    match cascade(&css, env).color(p(&d)) {
        Some(c) if c == rgb(2, 2, 2) => Some(true),
        Some(c) if c == rgb(1, 1, 1) => Some(false),
        None => None,
        other => panic!("{other:?}"),
    }
}

fn media(condition: &str, env: Environment) -> Option<bool> {
    applies(&format!("@media {condition}"), env)
}

#[test]
fn descending_media_interval() {
    let env = Environment::default(); // 1280px wide
    assert_eq!(media("(1400px >= width >= 1000px)", env), Some(true));
    assert_eq!(media("(1000px >= width >= 1400px)", env), Some(false));
    assert_eq!(media("(1280px > width > 1000px)", env), Some(false));
    assert_eq!(media("(1280px >= width > 1000px)", env), Some(true));
}

#[test]
fn any_pointer_and_any_hover_know_only_the_primary_device() {
    let mouse = Environment {
        hover: Some(true),
        fine_pointer: Some(true),
        ..Default::default()
    };
    let touch = Environment {
        hover: Some(false),
        fine_pointer: Some(false),
        ..Default::default()
    };
    assert_eq!(media("(any-pointer: coarse)", mouse), None);
    assert_eq!(media("(any-pointer: fine)", mouse), Some(true));
    assert_eq!(media("(any-pointer: none)", mouse), Some(false));
    assert_eq!(media("(pointer: coarse)", mouse), Some(false));
    assert_eq!(media("(any-pointer: fine)", touch), None);
    assert_eq!(media("(any-hover: hover)", touch), None);
    assert_eq!(media("(any-hover: none)", touch), None);
    assert_eq!(media("(any-hover: hover)", mouse), Some(true));
    assert_eq!(media("(any-hover: none)", mouse), Some(false));
}

#[test]
fn prefers_contrast_values_exclude_each_other() {
    let more = Environment {
        contrast_more: Some(true),
        ..Default::default()
    };
    assert_eq!(media("(prefers-contrast: less)", more), Some(false));
    assert_eq!(media("(prefers-contrast: custom)", more), Some(false));
}

#[test]
fn empty_media_query_list_applies() {
    assert_eq!(media("", Environment::default()), Some(true));
}

#[test]
fn negated_supports_condition_does_not_apply() {
    let env = Environment::default();
    let s = |c: &str| applies(&format!("@supports {c}"), env);
    assert_eq!(s("(not (display: grid))"), Some(false));
    assert_eq!(
        s("((display: grid) and (not (display: flex)))"),
        Some(false)
    );
    assert_eq!(s("not (display: grid)"), Some(false));
    assert_eq!(s("(not (not (display: grid)))"), Some(true));
    assert_eq!(s("(display: grid) or (not (display: flex))"), Some(true));
    assert_eq!(s("(not (display: grid)) or (display: flex)"), Some(true));
    assert_eq!(s("(display: grid)"), Some(true));
}

#[test]
fn hwb_accepts_numbers() {
    assert_eq!(parse_color("hwb(0 50 50)", false), Some(rgb(128, 128, 128)));
    assert_eq!(
        parse_color("hwb(120 20 40)", false),
        parse_color("hwb(120 20% 40%)", false)
    );
}

#[test]
fn colour_names_starting_with_to_are_gradient_stops() {
    assert_eq!(
        gradient_stops("linear-gradient(to right, tomato, white)", false),
        Some(vec![rgb(255, 99, 71), rgb(255, 255, 255)])
    );
}

#[test]
fn css_wide_keywords_reach_every_longhand_of_a_shorthand() {
    let parent =
        "div { font: italic bold 20px/2 serif; background: red; text-decoration: underline }";
    let child = |decl: &str, prop: &str| specified(&format!("{parent} p {{ {decl} }}"), prop);
    assert_eq!(child("font: inherit", "font-style"), set("italic"));
    assert_eq!(child("font: inherit", "font-family"), set("serif"));
    assert_eq!(child("background: inherit", "background-color"), set("red"));
    assert_eq!(
        child("background: initial", "background-color"),
        Specified::Unset
    );
    assert_eq!(child("outline: revert", "outline-color"), Specified::Unset);
    assert_eq!(child("outline: UNSET", "outline-style"), Specified::Unset);
    assert_eq!(
        child("flex-flow: revert-layer", "flex-direction"),
        Specified::Unknown
    );
}

#[test]
fn outline_revert_keeps_the_focus_indicator() {
    let d = page();
    let c = cascade(
        "p:focus { outline: none } p:focus { outline: revert }",
        Environment::default(),
    );
    assert_eq!(c.focus_indicator(p(&d)), FocusIndicator::Shown);
}

#[test]
fn font_shorthand_with_spaced_slash_and_math_size() {
    for slash in ["16px / 1.5", "16px/ 1.5", "16px /1.5", "16px/1.5"] {
        let css = format!("p {{ font: {slash} sans-serif }}");
        assert_eq!(specified(&css, "font-size"), set("16px"), "{slash}");
        assert_eq!(specified(&css, "line-height"), set("1.5"), "{slash}");
        assert_eq!(specified(&css, "font-family"), set("sans-serif"), "{slash}");
    }
    let css = "p { font: 700 clamp(1.5rem, 3vw, 2.5rem)/1.2 Inter }";
    assert_eq!(specified(css, "font-weight"), set("700"));
    assert_eq!(
        specified(css, "font-size"),
        set("clamp(1.5rem, 3vw, 2.5rem)")
    );
    assert_eq!(specified(css, "line-height"), set("1.2"));
    assert_eq!(specified(css, "font-family"), set("Inter"));
    let css = "p { font: calc(32px / 2) Inter }";
    assert_eq!(specified(css, "font-size"), set("calc(32px / 2)"));
    assert_eq!(specified(css, "line-height"), set("normal"));
}
