//! Die Kaskade über kleine Seiten: Spezifität, Reihenfolge, Wichtigkeit,
//! Vererbung, `var()`, Medien, Ebenen und der effektive Hintergrund.

use a11y_dom::{Arena, Color, Node, elements};
use style_cascade::{
    Cascade, Environment, FocusIndicator, Import, Resolution, RuleSet, Specified, expand_imports,
    imports_in,
};
use stylesheet_parse::{Rule, Stylesheet, parse_stylesheet};

fn seite(inneres: &str) -> Arena {
    seite_kopf("", inneres)
}

fn kopiere_baum(
    d: &html5_parser::Document,
    id: html5_parser::NodeId,
    b: a11y_dom::ArenaBuilder,
) -> a11y_dom::ArenaBuilder {
    use html5_parser::NodeKind as H;
    match &d.node(id).kind {
        H::Element {
            name, attributes, ..
        } => {
            let mut b = b.open(name);
            for a in attributes {
                b = b.attr(&a.name, &a.value);
            }
            // Template-Inhalt ist inert, außer bei einer deklarativen Shadow
            // Root (wie der Adapter in `a11y-dom`).
            let schatten = attributes.iter().any(|a| {
                a.name == "shadowrootmode"
                    && (a.value.eq_ignore_ascii_case("open")
                        || a.value.eq_ignore_ascii_case("closed"))
            });
            for k in d.children(id) {
                if schatten || !matches!(d.node(k).kind, H::DocumentFragment) {
                    b = kopiere_baum(d, k, b);
                }
            }
            b.close()
        }
        H::DocumentFragment => d.children(id).fold(b, |b, k| kopiere_baum(d, k, b)),
        H::Text { content } => b.text(content),
        _ => b,
    }
}

// Ein Mini-Parser reicht nicht für beliebiges HTML: der Aufbau steht hier
// von Hand, je Test eine Kette `<body><p id=...>`.
fn seite_kopf(kopf: &str, inneres: &str) -> Arena {
    let doc = html5_parser::parse(&format!(
        "<!DOCTYPE html><html><head>{kopf}</head><body>{inneres}</body></html>"
    ))
    .document;
    let wurzel = doc
        .children(doc.root())
        .find(|&c| matches!(doc.node(c).kind, html5_parser::NodeKind::Element { .. }))
        .unwrap();
    kopiere_baum(&doc, wurzel, Arena::builder()).build()
}

fn kaskade(css: &str) -> Cascade {
    Cascade::new(&[parse_stylesheet(css)], Environment::default())
}

fn finde<'a>(d: &'a Arena, id: &str) -> a11y_dom::ArenaNode<'a> {
    elements(d).find(|n| n.attr("id") == Some(id)).unwrap()
}

fn farbe(c: &Cascade, d: &Arena, id: &str) -> Option<Color> {
    c.color(finde(d, id))
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

#[test]
fn zweites_dokument_bekommt_eigene_werte() {
    let c = kaskade(
        ".x { color: #010101; font-size: clamp(20px, 5vw, 30px); font-weight: bold;
              background-color: #020202 }",
    );
    let eins = seite(r#"<p id="a" class="x">t</p>"#);
    let zwei = seite(r#"<p id="a" style="font-size: 10px">t</p>"#);
    // Abwechselnd: keines darf die Werte des anderen bekommen.
    for _ in 0..2 {
        let a = finde(&eins, "a");
        assert_eq!(c.color(a), Some(rgb(1, 1, 1)));
        assert_eq!(c.font_size_px(a), None);
        assert_eq!(c.font_size_min_px(a), Some(20.0));
        assert_eq!(c.font_weight(a), Some(700));
        assert_eq!(c.effective_background(a), Some(rgb(2, 2, 2)));
        let b = finde(&zwei, "a");
        assert_eq!(c.color(b), Some(rgb(0, 0, 0)));
        assert_eq!(c.font_size_px(b), Some(10.0));
        assert_eq!(c.font_size_min_px(b), Some(10.0));
        assert_eq!(c.font_weight(b), Some(400));
        assert_eq!(c.effective_background(b), Some(rgb(255, 255, 255)));
    }
}

#[test]
fn initial_bei_groesse_und_gewicht_ist_der_anfangswert_nicht_der_elternwert() {
    let d = seite(r#"<div><p id="a">t</p><p id="b">t</p><p id="c">t</p></div>"#);
    let c = kaskade(
        "div { font-size: 30px; font-weight: 700 }
         #a { font-size: initial; font-weight: initial }
         #b { font: initial }
         #c { --g: initial; font-size: var(--x, initial); font-weight: var(--x, initial) }",
    );
    for id in ["a", "b", "c"] {
        assert_eq!(c.font_size_px(finde(&d, id)), Some(16.0), "{id}");
        assert_eq!(c.font_weight(finde(&d, id)), Some(400), "{id}");
    }
}

#[test]
fn rechenfunktion_in_border_und_outline_ist_die_breite() {
    let d = seite(r#"<p id="a">t</p>"#);
    let c =
        kaskade("#a { border: calc(1px + 1px) solid red; outline: MAX(2px, 0.1em) dotted blue }");
    let wert = |p| c.specified(finde(&d, "a"), p);
    let set = |v: &str| Specified::Set(v.to_string());
    assert_eq!(wert("border-top-width"), set("calc(1px + 1px)"));
    assert_eq!(wert("border-top-color"), set("red"));
    assert_eq!(wert("outline-width"), set("MAX(2px, 0.1em)"));
    assert_eq!(wert("outline-color"), set("blue"));
}

#[test]
fn inhalt_eines_templates_gehoert_nicht_zur_seite() {
    let d = seite(
        r#"<template><p id="a">t</p></template>
           <div><template shadowrootmode="open"><p id="b">t</p></template></div>"#,
    );
    assert!(elements(&d).all(|n| n.attr("id") != Some("a")));
    assert!(elements(&d).any(|n| n.attr("id") == Some("b")));
}

#[test]
fn spezifitaet_schlaegt_reihenfolge() {
    let d = seite(r#"<p id="a" class="x">t</p>"#);
    let c = kaskade("#a { color: #010101 } .x { color: #020202 } p { color: #030303 }");
    assert_eq!(farbe(&c, &d, "a"), Some(rgb(1, 1, 1)));
    let c = kaskade(".x { color: #020202 } p { color: #030303 }");
    assert_eq!(farbe(&c, &d, "a"), Some(rgb(2, 2, 2)));
}

#[test]
fn gleiche_spezifitaet_spaeter_gewinnt() {
    let d = seite(r#"<p id="a" class="x y">t</p>"#);
    let c = kaskade(".x { color: #010101 } .y { color: #020202 }");
    assert_eq!(farbe(&c, &d, "a"), Some(rgb(2, 2, 2)));
}

#[test]
fn wichtig_und_stilattribut() {
    let d =
        seite(r#"<p id="a" style="color: #020202">t</p><p id="b" style="color: #020202">t</p>"#);
    let c = kaskade("p { color: #010101 } #b { color: #030303 !important }");
    // Das Stilattribut schlägt eine Regel ohne !important …
    assert_eq!(farbe(&c, &d, "a"), Some(rgb(2, 2, 2)));
    // … aber nicht eine mit.
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(3, 3, 3)));
}

#[test]
fn vererbung_und_ua_link() {
    let d = seite(
        r##"<div id="a" style="color: #333"><span id="b">x</span><a id="l" href="#">l</a></div>"##,
    );
    let c = kaskade("");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(0x33, 0x33, 0x33)));
    // Ein Link behält die UA-Farbe, auch wenn der Elternteil eine setzt.
    assert_eq!(farbe(&c, &d, "l"), Some(rgb(0, 0, 0xee)));
    let c = kaskade("a { color: inherit }");
    assert_eq!(farbe(&c, &d, "l"), Some(rgb(0x33, 0x33, 0x33)));
}

#[test]
fn schriftgroesse_relativ_und_vererbt() {
    let d = seite(
        r#"<div id="a" style="font-size: 20px"><p id="b" style="font-size: 1.5em"><span id="c">x</span></p></div>"#,
    );
    let c = kaskade("");
    assert_eq!(c.font_size_px(finde(&d, "b")), Some(30.0));
    // Der Enkel erbt 30 px, nicht noch einmal 1,5 em.
    assert_eq!(c.font_size_px(finde(&d, "c")), Some(30.0));
    let d = seite(r#"<h1 id="h">x</h1>"#);
    assert_eq!(kaskade("").font_size_px(finde(&d, "h")), Some(32.0));
}

/// casoon/barrierlab#302: die Tailwind-v4-Fußzeile. Die genaue Größe hängt am
/// Viewport und bleibt unbestimmt; die Untergrenze 1,55 × 17 px gilt immer und
/// vererbt sich anteilig.
#[test]
fn schriftgroesse_untergrenze_aus_clamp() {
    let d = seite(
        r#"<p id="a" class="claim"><span id="b">x</span><small id="c">y</small><i id="d">z</i></p>"#,
    );
    let c = kaskade(
        ":root { font-size: 106.25% }
         .claim { font-size: clamp(1.55rem, 2.4vw, 2.25rem) }
         small { font-size: 50% }
         i { font-size: min(2rem, 3vw) }",
    );
    let nah = |x: Option<f32>, y: f32| x.is_some_and(|x| (x - y).abs() < 1e-3);
    for id in ["a", "b", "c", "d"] {
        assert_eq!(c.font_size_px(finde(&d, id)), None, "{id}");
    }
    assert!(nah(c.font_size_min_px(finde(&d, "a")), 26.35));
    assert!(nah(c.font_size_min_px(finde(&d, "b")), 26.35));
    assert!(nah(c.font_size_min_px(finde(&d, "c")), 13.175));
    assert_eq!(c.font_size_min_px(finde(&d, "d")), None);
    // Wo die Größe genau bekannt ist, ist sie auch die Untergrenze.
    assert_eq!(
        c.font_size_min_px(finde(&d, "a").parent().unwrap()),
        Some(17.0)
    );
}

#[test]
fn var_wird_aufgeloest() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let c = kaskade(
        ":root { --text: #101010 } #a { --akzent: #202020 } p { color: var(--text) } #a { background: var(--akzent, #fff) }",
    );
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(0x10, 0x10, 0x10)));
    // Ersatzwert, wenn die Variable fehlt.
    let c = kaskade("p { color: var(--fehlt, #303030) }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(0x30, 0x30, 0x30)));
    // Fehlt sie ganz, gilt die Vererbung.
    let c = kaskade("#a { color: #404040 } p { color: var(--fehlt) }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(0x40, 0x40, 0x40)));
}

#[test]
fn var_vervielfacht_den_wert_nicht_unbegrenzt() {
    use std::fmt::Write as _;
    let mut css = String::from("p { color: var(--v0) }\n:root { --v30: red;");
    for i in 0..30 {
        let j = i + 1;
        write!(
            css,
            "--v{i}: var(--v{j}) var(--v{j}) var(--v{j}) var(--v{j});"
        )
        .unwrap();
    }
    css.push('}');
    let d = seite(r#"<p id="a">t</p>"#);
    assert_eq!(farbe(&kaskade(&css), &d, "a"), None);
}

#[test]
fn verschachtelte_groesse_und_medienbedingung_ohne_stapelueberlauf() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let n = 10_000;
            let (auf, zu) = ("(".repeat(n), ")".repeat(n));
            let d = seite(r#"<p id="a">t</p>"#);
            let c = kaskade(&format!(
                "@media {auf}(color){zu} {{ p {{ color: red }} }}
                 p {{ font-size: {}1vw{zu} }}",
                "min(".repeat(n)
            ));
            assert_eq!(c.font_size_min_px(finde(&d, "a")), None);
            let _ = farbe(&c, &d, "a");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn import_mit_umlaut_im_dateinamen() {
    let css = "@import \"grün.css\"; @import 'aü€.css' print;";
    let urls: Vec<String> = imports_in(css).into_iter().map(|i| i.url).collect();
    assert_eq!(urls, ["grün.css", "aü€.css"]);
}

#[test]
fn tailwind_theme_unter_root_und_host() {
    // Tailwind v4 schreibt sein Theme als `:root, :host { … }`. `:host` trifft
    // im Dokument nichts und darf die Variablen nicht unbestimmt machen.
    let d = seite(r#"<p id="b" class="text-ink">t</p>"#);
    let c = kaskade(
        "@layer theme { :root, :host { --color-ink: #2f2824 } } @layer utilities { .text-ink { color: var(--color-ink) } }",
    );
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(0x2f, 0x28, 0x24)));
}

#[test]
fn var_zyklus_ist_unbestimmt() {
    let d = seite(r#"<p id="b">t</p>"#);
    let c = kaskade("p { --a: var(--b); --b: var(--a); color: var(--a) }");
    assert_eq!(farbe(&c, &d, "b"), None);
}

#[test]
fn medien() {
    let d = seite(r#"<p id="b">t</p>"#);
    let css = "p { color: #010101 } @media (max-width: 600px) { p { color: #020202 } } @media print { p { color: #030303 } }";
    assert_eq!(farbe(&kaskade(css), &d, "b"), Some(rgb(1, 1, 1)));
    let schmal = Environment {
        width: 500.0,
        ..Default::default()
    };
    let c = Cascade::new(&[parse_stylesheet(css)], schmal);
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(2, 2, 2)));
}

#[test]
fn unbekannte_bedingung_macht_unbestimmt() {
    let d = seite(r#"<p id="b">t</p>"#);
    let c = kaskade("p { color: #010101 } @media (resolution: 2dppx) { p { color: #020202 } }");
    assert_eq!(farbe(&c, &d, "b"), None);
    // Gewinnt die sichere Regel ohnehin, bleibt der Wert bestimmt.
    let c = kaskade(
        "@media (resolution: 2dppx) { p { color: #020202 } } p { color: #010101 !important }",
    );
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 1, 1)));
}

#[test]
fn unbekannter_selektor_macht_unbestimmt() {
    let d = seite(r#"<p id="b">t</p>"#);
    let c = kaskade("p { color: #010101 } p:lang(de) { color: #020202 }");
    assert_eq!(farbe(&c, &d, "b"), None);
}

#[test]
fn has_entscheidet_den_hintergrund_des_geschwisters() {
    // Home-Footer von geographia.eu: `.banner:has(.stage)~:not(main)`.
    let css =
        "footer { background: #ffffff } .banner:has(.stage) ~ :not(main) { background: #000000 }";
    let mit = seite(r#"<div class="banner"><i class="stage"></i></div><footer id="b">t</footer>"#);
    let ohne = seite(r#"<div class="banner"><i></i></div><footer id="b">t</footer>"#);
    // Je Dokument eine Kaskade: die Zwischenspeicher sind nach Knoten geordnet.
    let hinter = |d: &Arena| kaskade(css).effective_background(finde(d, "b"));
    assert_eq!(hinter(&mit), Some(rgb(0, 0, 0)));
    assert_eq!(hinter(&ohne), Some(rgb(255, 255, 255)));
}

#[test]
fn has_vergleichsfaelle_wie_chrome() {
    // Je Fall: Selektor, Inhalt von `body`, was Chrome an `#b` berechnet
    // (`true`: die Regel gilt). `None`: die Kaskade darf es offen lassen.
    let faelle = [
        (
            ".a:has(.s) #b",
            r#"<div class="a"><i><i class="s"></i></i><p id="b">t</p></div>"#,
            Some(true),
        ),
        (
            ".a:has(.s) #b",
            r#"<div class="a"><p id="b">t</p></div><i class="s"></i>"#,
            Some(false),
        ),
        (
            ".a:has(> .s) #b",
            r#"<div class="a"><i class="s"></i><p id="b">t</p></div>"#,
            Some(true),
        ),
        (
            ".a:has(> .s) #b",
            r#"<div class="a"><i><i class="s"></i></i><p id="b">t</p></div>"#,
            Some(false),
        ),
        (
            ".a:has(+ .s) + #b",
            r#"<div class="a"></div><p id="b" class="s">t</p>"#,
            Some(true),
        ),
        (
            ".a:has(+ .s) ~ #b",
            r#"<div class="a"></div><i></i><i class="s"></i><p id="b">t</p>"#,
            Some(false),
        ),
        (
            ".a:has(~ .s) ~ #b",
            r#"<div class="a"></div><i></i><i class="s"></i><p id="b">t</p>"#,
            Some(true),
        ),
        (
            ".a:has(~ .s) + #b",
            r#"<i class="s"></i><div class="a"></div><p id="b">t</p>"#,
            Some(false),
        ),
        // Kombinatoren im Argument: das linke Ende der Kette hängt am Bezugselement.
        (
            ".a:has(.m .s) + #b",
            r#"<div class="a"><i class="m"><i class="s"></i></i></div><p id="b">t</p>"#,
            Some(true),
        ),
        (
            ".a:has(.m .s) + #b",
            r#"<div class="a"><i class="m"></i></div><p id="b">t</p>"#,
            Some(false),
        ),
        (
            ".a:has(> .m .s) + #b",
            r#"<div class="a"><i class="m"><i class="s"></i></i></div><p id="b">t</p>"#,
            Some(true),
        ),
        (
            ".a:has(> .m > .s) + #b",
            r#"<div class="a"><i class="m"><i class="s"></i></i></div><p id="b">t</p>"#,
            Some(true),
        ),
        (
            ".a:has(+ .m .s) + #b",
            r#"<div class="a"></div><p id="b" class="m"><i class="s"></i></p>"#,
            Some(true),
        ),
        // `:has()` in `:has()` ist ungültig (Selectors 4 §4.5), Chrome verwirft die Regel.
        (
            ".a:has(:has(.s)) + #b",
            r#"<div class="a"><i><i class="s"></i></i></div><p id="b">t</p>"#,
            None,
        ),
    ];
    for (selektor, inhalt, gilt) in faelle {
        let c = kaskade(&format!(
            "#b {{ color: #010101 }} {selektor} {{ color: #020202 }}"
        ));
        let erwartet = gilt.map(|g| if g { rgb(2, 2, 2) } else { rgb(1, 1, 1) });
        assert_eq!(
            farbe(&c, &seite(inhalt), "b"),
            erwartet,
            "{selektor} in {inhalt}"
        );
    }
}

#[test]
fn formularzustaende_entscheiden_die_farbe() {
    // Bootstrap: `.btn:not(:disabled):not(.disabled)`
    let d = seite(
        r#"<button id="a" class="btn">t</button><button id="b" class="btn" disabled>t</button>"#,
    );
    let c =
        kaskade(".btn { color: #010101 } .btn:not(:disabled):not(.disabled) { color: #020202 }");
    assert_eq!(farbe(&c, &d, "a"), Some(rgb(2, 2, 2)));
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 1, 1)));
}

#[test]
fn nth_child_entscheidet_die_farbe() {
    let d = seite(r#"<ul><li id="a">1</li><li id="b">2</li><li id="c">3</li></ul>"#);
    let c = kaskade("li { color: #010101 } li:nth-child(odd) { color: #020202 }");
    assert_eq!(farbe(&c, &d, "a"), Some(rgb(2, 2, 2)));
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 1, 1)));
    assert_eq!(farbe(&c, &d, "c"), Some(rgb(2, 2, 2)));
}

#[test]
fn hover_ohne_umgebung_ist_unbestimmt() {
    let d = seite(r#"<p id="b">t</p>"#);
    let css = "p { color: #010101 } @media (hover: hover) { p { color: #020202 } }";
    assert_eq!(farbe(&kaskade(css), &d, "b"), None);
    let maus = Environment {
        hover: Some(true),
        ..Default::default()
    };
    let c = Cascade::new(&[parse_stylesheet(css)], maus);
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(2, 2, 2)));
}

#[test]
fn zustaende_gelten_im_ruhezustand_nicht() {
    let d = seite(r#"<p id="b" class="k">t</p>"#);
    let c =
        kaskade(".k { color: #010101 } .k:hover { color: #020202 } .k::before { color: #030303 }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 1, 1)));
}

#[test]
fn ebenen() {
    let d = seite(r#"<p id="b">t</p>"#);
    // Ohne Ebene schlägt jede Ebene, auch bei geringerer Spezifität.
    let c = kaskade("@layer base { #b { color: #010101 } } p { color: #020202 }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(2, 2, 2)));
    // Spätere Ebene schlägt frühere.
    let c = kaskade(
        "@layer a, b; @layer b { p { color: #020202 } } @layer a { #b { color: #010101 } }",
    );
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(2, 2, 2)));
}

/// Hilfe für die Ebenentests: `p { color }` mit Wert `n` heißt `#0n0n0n`.
fn ebenen_farbe(css: &str) -> Specified {
    let d = seite(r#"<p id="p">t</p>"#);
    kaskade(css).specified(finde(&d, "p"), "color")
}

fn grau(n: u8) -> Specified {
    Specified::Set(format!("#0{n}0{n}0{n}"))
}

// CSS Cascade 5 §6.4.2: Unterebenen stehen in ihrer Ebene; die Regeln der
// Ebene selbst zählen wie eine letzte, implizite Unterebene.
#[test]
fn verschachtelte_ebene_schlaegt_ihre_unterebene() {
    let css = "@layer a { #p { color: #020202 } @layer b { #p { color: #010101 } } }";
    assert_eq!(ebenen_farbe(css), grau(2));
    // Auch bei geringerer Spezifität und später in der Quelle.
    let css = "@layer a { @layer b { #p { color: #010101 } } p { color: #020202 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
}

#[test]
fn unterebene_folgt_ihrer_elternebene() {
    // a.b liegt in a und damit vor c, obwohl der Block später steht.
    let css = "@layer a, c; @layer c { p { color: #020202 } } @layer a { @layer b { #p { color: #010101 } } }";
    assert_eq!(ebenen_farbe(css), grau(2));
}

#[test]
fn punktname_ist_verschachtelt() {
    let css = "@layer a.b { #p { color: #010101 } } @layer a { p { color: #020202 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
    // `a.b` und `a { @layer b }` sind dieselbe Ebene; später gewinnt dort.
    let css = "@layer a.b { p { color: #010101 } } @layer a { @layer b { p { color: #020202 } } }";
    assert_eq!(ebenen_farbe(css), grau(2));
}

#[test]
fn reihenfolge_der_unterebenen_per_anweisung() {
    let css = "@layer a { @layer x, y; } @layer a { @layer y { p { color: #020202 } } @layer x { #p { color: #010101 } } }";
    assert_eq!(ebenen_farbe(css), grau(2));
    let css =
        "@layer a.x, a.y; @layer a.y { p { color: #020202 } } @layer a.x { #p { color: #010101 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
}

#[test]
fn erstes_auftreten_zaehlt_in_dokumentreihenfolge() {
    // `@layer y, x;` steht nach dem Block von x und ordnet nichts mehr um.
    let css = "@layer x { #p { color: #010101 } } @layer y { p { color: #020202 } } @layer y, x;";
    assert_eq!(ebenen_farbe(css), grau(2));
}

#[test]
fn wichtig_kehrt_auch_verschachtelte_ebenen_um() {
    // Wichtig: die Unterebene schlägt ihre Elternebene, die frühere die spätere.
    let css =
        "@layer a { p { color: #020202 !important } @layer b { p { color: #010101 !important } } }";
    assert_eq!(ebenen_farbe(css), grau(1));
    let css =
        "@layer a { p { color: #010101 !important } } @layer b { p { color: #020202 !important } }";
    assert_eq!(ebenen_farbe(css), grau(1));
}

#[test]
fn anonyme_ebenen_sind_je_eine_neue_ebene() {
    let css = "@layer { #p { color: #010101 } } @layer { p { color: #020202 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
    let css = "@layer { #p { color: #010101 } } @layer a { p { color: #020202 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
    // In einer benannten Ebene: die anonyme Unterebene liegt unter deren Regeln.
    let css = "@layer a { @layer { #p { color: #010101 } } p { color: #020202 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
}

#[test]
fn ebene_in_scheiternder_bedingung_zaehlt_nicht() {
    let css = "@media print { @layer q { p { color: #030303 } } } @layer r { #p { color: #020202 } } @layer q { p { color: #040404 } }";
    assert_eq!(ebenen_farbe(css), grau(4));
}

#[test]
fn ebene_nur_unter_unbekannter_bedingung_ist_unbestimmt() {
    // Ob `q` vor `r` steht, hängt vom `@container` ab.
    let css = "@container (min-width: 1px) { @layer q { p { color: #030303 } } } @layer r { p { color: #020202 } } @layer q { p { color: #040404 } }";
    assert_eq!(ebenen_farbe(css), Specified::Unknown);
    // Eigenschaften, die die unsichere Ebene nicht berührt, bleiben bestimmt.
    let css = "@container (min-width: 1px) { @layer q { p { margin: 0 } } } @layer r { p { color: #020202 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
}

#[test]
fn ungueltiger_ebenenname_ist_unbestimmt() {
    assert_eq!(
        ebenen_farbe("@layer a..b { p { color: #020202 } }"),
        Specified::Unknown
    );
}

#[test]
fn kurzschreibweise_hintergrund() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let c = kaskade("#a { background: #fff url(x.png) }");
    assert_eq!(c.effective_background(finde(&d, "b")), None);
    let c = kaskade("#a { background: #102030 }");
    assert_eq!(
        c.effective_background(finde(&d, "b")),
        Some(rgb(0x10, 0x20, 0x30))
    );
}

#[test]
fn hintergrund_ueberlagert_und_standard_weiss() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let c = kaskade("");
    assert_eq!(
        c.effective_background(finde(&d, "b")),
        Some(rgb(255, 255, 255))
    );
    let c = kaskade("#a { background-color: rgba(0,0,0,0.5) }");
    assert_eq!(
        c.effective_background(finde(&d, "b")),
        Some(rgb(127, 127, 127))
    );
}

#[test]
fn deckkraft_und_position_machen_unbestimmt() {
    let d = seite(
        r#"<div id="a" style="opacity: .5"><p id="b">t</p></div><div id="c" style="position: absolute"><p id="e">t</p></div>"#,
    );
    let c = kaskade("");
    assert_eq!(c.effective_background(finde(&d, "b")), None);
    assert_eq!(c.computed_style(finde(&d, "b")).color, None);
    assert_eq!(c.effective_background(finde(&d, "e")), None);
}

/// Eine Hinterlegung neben der Kette (casoon/barrierlab#303): ein
/// `absolute`-Geschwister mit `inset: 0` und eigenem Hintergrund, das unter
/// dem Text gemalt wird, macht den Hintergrund unbestimmt.
#[test]
fn hinterlegung_neben_der_kette() {
    let hg = |css: &str, inneres: &str| {
        let d = seite(&format!(
            r#"<section style="position: relative">{inneres}</section>"#
        ));
        let c = kaskade(&format!("body {{ background: #fff }} {css}"));
        c.effective_background(finde(&d, "t"))
    };
    let weiss = Some(rgb(255, 255, 255));
    let schicht = r#"<div class="h"></div>"#;
    // Inhalt `relative` nach der Schicht: liegt darüber.
    let unter = format!(r#"{schicht}<div style="position: relative"><p id="t">t</p></div>"#);
    let css = ".h { position: absolute; inset: 0; background: #222 }";
    assert_eq!(hg(css, &unter), None);
    // Langschreibweise und Tailwind-v4-Produkt mit 0.
    let lang = ".h { position: absolute; top: 0; right: 0; bottom: 0; left: 0; \
                background-color: #222 }";
    assert_eq!(hg(lang, &unter), None);
    let tw = ":root { --spacing: .25rem } .h { position: absolute; \
              inset: calc(var(--spacing) * 0); background-image: linear-gradient(#000, #333) }";
    assert_eq!(hg(tw, &unter), None);
    // Negatives `z-index`: auch unter Text im Fluss.
    let neg = ".h { position: absolute; inset: 0; z-index: -1; background: #222 }";
    assert_eq!(hg(neg, r#"<div class="h"></div><p id="t">t</p>"#), None);
    // Gegenproben: Text im Fluss unter einer `auto`-Schicht (sie liegt
    // darüber), Schicht ohne Hintergrund, nicht überdeckend, verborgen.
    assert_eq!(hg(css, r#"<div class="h"></div><p id="t">t</p>"#), weiss);
    assert_eq!(hg(".h { position: absolute; inset: 0 }", &unter), weiss);
    let ecke = ".h { position: absolute; inset: 0 auto auto 0; background: #222 }";
    assert_eq!(hg(ecke, &unter), weiss);
    let weg = ".h { position: absolute; inset: 0; background: #222; display: none }";
    assert_eq!(hg(weg, &unter), weiss);
    // Hinter der deckenden Fläche, die den Hintergrund stellt, zählt nichts.
    let deckend = format!(
        r#"{schicht}<div style="position: relative; background: #fff"><p id="t">t</p></div>"#
    );
    assert_eq!(hg(css, &deckend), weiss);
}

#[test]
fn berechneter_stil_fuer_kontrast() {
    let d = seite(
        r#"<p id="b" style="color: #777; background: #fff; font-weight: bold; font-size: 14px">t</p>"#,
    );
    let s = kaskade("").computed_style(finde(&d, "b"));
    assert_eq!(s.color, Some(rgb(0x77, 0x77, 0x77)));
    assert_eq!(s.background_color, Some(rgb(255, 255, 255)));
    assert_eq!(s.font_size_px, Some(14.0));
    assert_eq!(s.font_weight, Some(700));
    assert_eq!(s.display.as_deref(), Some("block"));
}

#[test]
fn specified_unterscheidet_unset_und_unknown() {
    let d = seite(r#"<p id="b">t</p>"#);
    let c = kaskade("");
    assert_eq!(
        c.specified(finde(&d, "b"), "text-transform"),
        Specified::Unset
    );
}

#[test]
fn kurzschreibweise_mit_var() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let c = kaskade(":root { --bg: #102030; --bild: url(x.png) } #a { background: var(--bg) }");
    assert_eq!(
        c.effective_background(finde(&d, "b")),
        Some(rgb(0x10, 0x20, 0x30))
    );
    // Steckt ein Bild in der Variable, ist der Hintergrund unbestimmt.
    let c = kaskade(":root { --bild: url(x.png) } #a { background: #fff var(--bild) }");
    assert_eq!(c.effective_background(finde(&d, "b")), None);
}

#[test]
fn verlauf_gibt_proben() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let c = kaskade("#a { background: linear-gradient(160deg, #fff, #000 55%, #888) }");
    assert_eq!(c.effective_background(finde(&d, "b")), None);
    let l = c.backdrop_luminances(finde(&d, "b")).expect("Proben");
    // Drei Stufen und zwei Mitten.
    assert_eq!(l.len(), 5);
    assert!(l.iter().any(|v| *v > 0.99) && l.iter().any(|v| *v < 0.01));
    // Ein Bild ist nicht abtastbar.
    let c = kaskade("#a { background: url(x.png), linear-gradient(#fff, #000) }");
    assert_eq!(c.backdrop_luminances(finde(&d, "b")), None);
    // Eine feststehende Farbe braucht keine Proben.
    let c = kaskade("#a { background: #fff }");
    assert_eq!(c.backdrop_luminances(finde(&d, "b")), None);
}

/// CSS Color 4 §15.1: `opacity` mischt die fertige Gruppe linear mit dem,
/// was dahinter liegt — Text und Hintergrund gleichermaßen.
#[test]
fn farbpaare_unter_deckkraft() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let c = kaskade("#a { background: #fff } #b { color: #000; opacity: .3 }");
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs, vec![(rgb(179, 179, 179), rgb(255, 255, 255))]);
    assert!(p.halo.is_empty());
    // Prozent wie Zahl; 0 macht Text und Grund gleich.
    let c = kaskade("#a { background: #fff } #b { color: #000; opacity: 0% }");
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs[0].0, p.pairs[0].1);
    // Deckkraft an einem Vorfahren mit deckendem Grund: dahinter die Leinwand.
    let c = kaskade("#a { background: #000; opacity: .5 } #b { color: #fff }");
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs, vec![(rgb(255, 255, 255), rgb(128, 128, 128))]);
}

/// casoon/barrierlab#342: Bei `background-clip: text` mit durchsichtiger
/// Füllung ist der Verlauf der Vordergrund; gemessen wird er gegen den Grund
/// der Vorfahren, je Stufe und Mitte ein Paar.
#[test]
fn farbpaare_verlaufstext_gegen_grund_des_vorfahren() {
    let d = seite(r#"<div id="a"><span id="b">t</span></div>"#);
    let grund = rgb(250, 250, 250);
    let stufen = [rgb(2, 78, 99), rgb(2, 139, 170)];
    for clip in [
        "background-clip: text",
        "-webkit-background-clip: text",
        "background-clip: text, border-box",
    ] {
        let c = kaskade(&format!(
            "#a {{ background: #fafafa }} #b {{ color: #028baa; \
             -webkit-text-fill-color: transparent; \
             background-image: linear-gradient(45deg, #024e63, #028baa); {clip} }}"
        ));
        let p = c.color_pairs(finde(&d, "b")).expect("Paare");
        assert_eq!(p.pairs.len(), 3, "{clip}");
        assert!(p.pairs.iter().all(|(_, b)| *b == grund), "{clip}");
        assert_eq!(p.pairs[0].0, stufen[0], "{clip}");
        assert_eq!(p.pairs[1].0, stufen[1], "{clip}");
    }
    // Die Kurzschreibweise mit `text` schneidet ebenso zu.
    let c = kaskade(
        "#a { background: #fafafa } #b { -webkit-text-fill-color: transparent; \
         background: linear-gradient(45deg, #024e63, #028baa) text }",
    );
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs.len(), 3);
    assert!(p.pairs.iter().all(|(_, b)| *b == grund));
}

/// Mehrere Ebenen: Die Zuschnitt-Liste wiederholt sich auf die Zahl der
/// Bildebenen. Alle auf den Text: Füllung; teils Kasten, teils Text: nicht
/// bestimmbar; nur Kasten: gewöhnlicher Hintergrund.
#[test]
fn farbpaare_verlaufstext_mit_mehreren_ebenen() {
    let d = seite(r#"<div id="a"><span id="b">t</span></div>"#);
    let basis = "#a { background: #fff } #b { -webkit-text-fill-color: transparent; \
         background-image: linear-gradient(#000, #111), linear-gradient(#222, #333);";
    // Liste kürzer als die Ebenen: wiederholt, also beide auf den Text.
    let c = kaskade(&format!("{basis} background-clip: text }}"));
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert!(!p.pairs.is_empty());
    assert!(p.pairs.iter().all(|(_, b)| *b == rgb(255, 255, 255)));
    assert!(p.pairs.contains(&(rgb(0, 0, 0), rgb(255, 255, 255))));
    assert!(p.pairs.contains(&(rgb(51, 51, 51), rgb(255, 255, 255))));
    // Eine Ebene auf den Kasten: ihr Verlauf liegt hinter dem Text.
    let c = kaskade(&format!("{basis} background-clip: text, border-box }}"));
    assert!(
        c.color_pairs(finde(&d, "b"))
            .expect("Paare")
            .pairs
            .is_empty()
    );
    // Nur Kasten: der Verlauf ist der Hintergrund wie bisher (zwei Ebenen).
    let c = kaskade(&format!("{basis} background-clip: border-box }}"));
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert!(!p.pairs.is_empty());
    // `-webkit-background-clip` ist derselbe Name: die spätere Angabe gilt.
    let c = kaskade(&format!(
        "{basis} background-clip: text; -webkit-background-clip: border-box }}"
    ));
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert!(
        p.pairs.iter().any(|(_, b)| *b != rgb(255, 255, 255)),
        "Kasten"
    );
    let c = kaskade(&format!(
        "{basis} -webkit-background-clip: border-box; background-clip: text }}"
    ));
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert!(p.pairs.contains(&(rgb(0, 0, 0), rgb(255, 255, 255))));
    // Durchsichtige Stufe: was durchscheint, ist nicht gelesen.
    let c = kaskade(
        "#a { background: #fff } #b { -webkit-text-fill-color: transparent; \
         background: linear-gradient(rgba(0,0,0,0), #000) text }",
    );
    assert!(
        c.color_pairs(finde(&d, "b"))
            .expect("Paare")
            .pairs
            .is_empty()
    );
}

/// Verlaufstext über einem Verlauf-Grund: jede Stufe des Texts gegen jede
/// Stufe und Mitte des Grunds, weil die Lage nicht bekannt ist.
#[test]
fn farbpaare_verlaufstext_ueber_verlauf() {
    let d = seite(r#"<div id="a"><span id="b">t</span></div>"#);
    let c = kaskade(
        "#a { background: linear-gradient(#fff, #eee) } \
         #b { -webkit-text-fill-color: transparent; \
         background: linear-gradient(#000, #111) text }",
    );
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    // 3 Füllungen (2 Stufen, 1 Mitte) × 3 Grundstellen.
    assert_eq!(p.pairs.len(), 9);
    assert!(p.pairs.contains(&(rgb(0, 0, 0), rgb(255, 255, 255))));
    assert!(p.pairs.contains(&(rgb(17, 17, 17), rgb(238, 238, 238))));
    // Zwei Verläufe im Grund (Vorfahren): nicht bestimmbar.
    let d2 = seite(r#"<div id="o"><div id="a"><span id="b">t</span></div></div>"#);
    let c = kaskade(
        "#o { background: linear-gradient(#fff, #eee) } \
         #a { background: linear-gradient(#ddd, #ccc) } \
         #b { -webkit-text-fill-color: transparent; \
         background: linear-gradient(#000, #111) text }",
    );
    assert!(
        c.color_pairs(finde(&d2, "b"))
            .expect("Paare")
            .pairs
            .is_empty()
    );
}

/// Die Füllung erbt (`-webkit-text-fill-color`); deckende Füllung ist die
/// Textfarbe, der Verlauf darunter ist verdeckt.
#[test]
fn farbpaare_hintergrund_auf_text_mit_deckender_fuellung() {
    let d = seite(r#"<div id="a"><span id="b">t</span></div>"#);
    let c = kaskade(
        "#a { background: #fff } #b { color: #000; \
         background: linear-gradient(red, blue) text }",
    );
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs, vec![(rgb(0, 0, 0), rgb(255, 255, 255))]);
    // Vom Vorfahren geerbte durchsichtige Füllung.
    let c = kaskade(
        "#a { background: #fff; -webkit-text-fill-color: transparent } \
         #b { background: linear-gradient(#000, #000) text }",
    );
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert!(
        p.pairs
            .iter()
            .all(|(t, b)| *t == rgb(0, 0, 0) && *b == rgb(255, 255, 255))
    );
}

/// casoon/barrierlab#348: Text in einem Nachfahren liegt auf der Füllung des
/// Vorfahren mit `background-clip: text`, wenn er sie erbt und nichts
/// dazwischenmalt.
#[test]
fn farbpaare_text_auf_fuellung_des_vorfahren() {
    let d = seite(r#"<div id="o"><h2 id="a">x <em id="b">t</em></h2></div>"#);
    let css = "#o { background: #fafafa } #a { -webkit-text-fill-color: transparent; \
               background: linear-gradient(#024e63, #028baa) text }";
    let p = kaskade(css).color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs.len(), 3);
    assert!(p.pairs.iter().all(|(_, b)| *b == rgb(250, 250, 250)));
    assert_eq!(p.pairs[0].0, rgb(2, 78, 99));
    // Eigene Fläche dazwischen, Float, zwei Füllungen: nicht bestimmbar.
    for extra in [
        "#b { background: #fff }",
        "#b { float: left }",
        "#b { background: linear-gradient(red, blue) text }",
    ] {
        let p = kaskade(&format!("{css} {extra}"))
            .color_pairs(finde(&d, "b"))
            .expect("Paare");
        assert!(p.pairs.is_empty(), "{extra}");
    }
    // Deckende Füllung am Text: die Textfarbe zählt.
    let p = kaskade(&format!("{css} #b {{ -webkit-text-fill-color: #000 }}"))
        .color_pairs(finde(&d, "b"))
        .expect("Paare");
    assert_eq!(p.pairs, vec![(rgb(0, 0, 0), rgb(250, 250, 250))]);
}

/// Je Stufe und Mitte ein Paar; halbdurchsichtiger Text liegt auf jeder
/// Stelle anders.
#[test]
fn farbpaare_ueber_verlauf() {
    let d = seite(r#"<div id="a"><span id="b">t</span></div>"#);
    let c = kaskade(
        "#a { background-image: linear-gradient(90deg, transparent, black) } \
         #b { color: rgba(90, 90, 90, .8) }",
    );
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs.len(), 3);
    assert_eq!(p.pairs[0], (rgb(123, 123, 123), rgb(255, 255, 255)));
    assert_eq!(p.pairs[1], (rgb(72, 72, 72), rgb(0, 0, 0)));
    // Ein Bild ist keine bekannte Farbe.
    let c = kaskade("#a { background: url(x.png), linear-gradient(#fff, #000) }");
    assert_eq!(c.color_pairs(finde(&d, "b")), None);
}

/// `text-shadow` erbt (CSS Text Decoration 3 §4) und kommt als Halo mit.
#[test]
fn farbpaare_mit_schatten() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let c = kaskade("#a { background: #737373; text-shadow: white 0 0 3px } #b { color: #000 }");
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.pairs, vec![(rgb(0, 0, 0), rgb(0x73, 0x73, 0x73))]);
    assert_eq!(p.halo, vec![rgb(255, 255, 255)]);
    // Ohne Farbangabe gilt currentcolor.
    let c = kaskade("#a { background: #fff } #b { color: #123456; text-shadow: 1px 1px 2px }");
    let p = c.color_pairs(finde(&d, "b")).expect("Paare");
    assert_eq!(p.halo, vec![rgb(0x12, 0x34, 0x56)]);
    // Nichts davon: die berechneten Farben gelten.
    let c = kaskade("#a { background: #fff } #b { color: #000 }");
    assert_eq!(c.color_pairs(finde(&d, "b")), None);
    let c = kaskade("#a { background: #fff } #b { color: #000; text-shadow: none }");
    assert_eq!(c.color_pairs(finde(&d, "b")), None);
}

#[test]
fn verlauf_mit_halbdurchsichtiger_flaeche() {
    let d = seite(r#"<div id="a"><div id="k"><p id="b">t</p></div></div>"#);
    let c = kaskade(
        "#a { background: linear-gradient(#000, #000) } #k { background: rgba(255,255,255,.5) }",
    );
    let l = c.backdrop_luminances(finde(&d, "b")).expect("Proben");
    // 50 % Weiß über Schwarz: mittleres Grau, nicht Schwarz.
    assert!(l.iter().all(|v| *v > 0.15 && *v < 0.25), "{l:?}");
}

#[test]
fn position_zaehlt_nur_bis_zur_deckenden_flaeche() {
    let d = seite(
        r#"<div id="a" style="position: fixed"><div id="k" style="background: #123456"><p id="b">t</p></div></div><div id="c" style="position: fixed"><p id="e">t</p></div>"#,
    );
    let c = kaskade("");
    // Die deckende Fläche steht vor dem fixierten Vorfahren.
    assert_eq!(
        c.effective_background(finde(&d, "b")),
        Some(rgb(0x12, 0x34, 0x56))
    );
    // Ohne eigene Fläche ist der Hintergrund hinter dem fixierten Kasten unbekannt.
    assert_eq!(c.effective_background(finde(&d, "e")), None);
}

#[test]
fn darstellungsattribute() {
    let d = seite(
        r##"<table><tr><td id="a" bgcolor="#ff6600"><font id="f" color="red">x</font></td></tr></table><table><tr><td id="b" bgcolor="#ff6600">y</td></tr></table>"##,
    );
    let c = kaskade("");
    assert_eq!(
        c.effective_background(finde(&d, "a")),
        Some(rgb(255, 102, 0))
    );
    assert_eq!(farbe(&c, &d, "f"), Some(rgb(255, 0, 0)));
    // Eine Regel der Seite schlägt das Attribut.
    let c = kaskade("#b { background-color: #112233 }");
    assert_eq!(
        c.effective_background(finde(&d, "b")),
        Some(rgb(0x11, 0x22, 0x33))
    );
}

#[test]
fn darstellungsattribut_verliert_gegen_ebene() {
    let d = seite(r##"<table id="b" bgcolor="#ff0000"><tr><td>t</td></tr></table>"##);
    let c = kaskade("@layer base { table { background-color: #00ff00 } }");
    assert_eq!(
        c.specified(finde(&d, "b"), "background-color"),
        Specified::Set("#00ff00".into())
    );
}

#[test]
fn style_attribut_wichtig_schlaegt_wichtig_in_ebene() {
    let d = seite(r#"<p id="p" style="color:#010101 !important">t</p>"#);
    let c = kaskade("@layer a { #p { color: #020202 !important } }");
    assert_eq!(farbe(&c, &d, "p"), Some(rgb(1, 1, 1)));
}

#[test]
fn rangfolge_normal_bleibt() {
    let d = seite(r#"<p id="p" style="color:#010101">t</p>"#);
    let c = kaskade("#p { color: #020202 }");
    assert_eq!(farbe(&c, &d, "p"), Some(rgb(1, 1, 1)));
    let d = seite(r#"<p id="p">t</p>"#);
    let c = kaskade("@layer a { #p { color: #010101 } } p { color: #020202 }");
    assert_eq!(farbe(&c, &d, "p"), Some(rgb(2, 2, 2)));
}

#[test]
fn unaufgeloestes_import_macht_unbekannt() {
    let css = "@import url(theme.css); p { color: #010101 }";
    let d = seite(r#"<p id="p">t</p>"#);
    let c = kaskade(css);
    assert_eq!(c.unresolved_imports(), ["url(theme.css)"]);
    assert_eq!(c.specified(finde(&d, "p"), "color"), Specified::Unknown);
    // Nur ein `!important` im `style`-Attribut kann der Import nicht überstimmen.
    let d = seite(r#"<p id="p" style="color:#030303 !important">t</p>"#);
    let c = kaskade(css);
    assert_eq!(farbe(&c, &d, "p"), Some(rgb(3, 3, 3)));
}

#[test]
fn ohne_import_unveraendert() {
    let d = seite(r#"<p id="p">t</p>"#);
    let c = kaskade("p { color: #010101 }");
    assert!(c.unresolved_imports().is_empty());
    assert_eq!(farbe(&c, &d, "p"), Some(rgb(1, 1, 1)));
}

#[test]
fn aufgeloester_import_gibt_klare_antwort() {
    // Ein Host, der `@import` auflöst, reicht die importierten Regeln
    // stattdessen mit (hier einfach vorangestellt) und bekommt eine Antwort.
    let d = seite(r#"<p id="p">t</p>"#);
    let c = kaskade("p { color: #020202 } p { color: #010101 }");
    assert!(c.unresolved_imports().is_empty());
    assert_eq!(farbe(&c, &d, "p"), Some(rgb(1, 1, 1)));
}

/// Ersetzt jedes `@import`, dessen URL in `geliefert` steht, durch
/// `Import::wrap` des gelieferten Textes (was ein Host tut, der lädt).
fn mit_importen(css: &str, geliefert: &[(&str, &str)]) -> Cascade {
    let rules = parse_stylesheet(css)
        .rules
        .into_iter()
        .flat_map(|r| match &r {
            Rule::Other(a) if a.name == "import" => {
                let imp = Import::parse(&a.prelude).unwrap();
                match geliefert.iter().find(|(u, _)| *u == imp.url) {
                    Some((_, text)) => imp.wrap(parse_stylesheet(text).rules),
                    None => vec![r],
                }
            }
            _ => vec![r],
        })
        .collect();
    Cascade::new(&[Stylesheet::new(rules)], Environment::default())
}

fn p_farbe(c: &Cascade) -> Option<Color> {
    farbe(c, &seite(r#"<p id="p">t</p>"#), "p")
}

// CSS Cascade 5 §6.4.1: `@import url() layer(x)` legt die Regeln des Imports in
// die Ebene x, als stünden sie in `@layer x { … }`.
#[test]
fn import_mit_ebene_legt_regeln_in_die_ebene() {
    let x = "#p { color: #020202 }";
    // Ohne Ebene gewinnt die Spezifität des Imports …
    let c = mit_importen("@import url(x.css); p { color: #010101 }", &[("x.css", x)]);
    assert_eq!(p_farbe(&c), Some(rgb(2, 2, 2)));
    // … in einer Ebene verliert er gegen jede Regel ohne Ebene (§6.4.2).
    let c = mit_importen(
        "@import url(x.css) layer(x); p { color: #010101 }",
        &[("x.css", x)],
    );
    assert!(c.unresolved_imports().is_empty());
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1)));
    // Ebene ohne Namen: dasselbe.
    let c = mit_importen(
        "@import url(x.css) layer; p { color: #010101 }",
        &[("x.css", x)],
    );
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1)));
}

#[test]
fn import_ebene_ordnet_nach_erstem_auftreten() {
    // Der Import steht vor dem Block: x kommt zuerst, y schlägt x.
    let c = mit_importen(
        "@import url(x.css) layer(x); @layer y { p { color: #010101 } }",
        &[("x.css", "#p { color: #020202 }")],
    );
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1)));
    // `@layer y;` vor dem Import legt y zuerst an: jetzt schlägt x.
    let c = mit_importen(
        "@layer y; @import url(x.css) layer(x); @layer y { p { color: #010101 } }",
        &[("x.css", "p { color: #020202 }")],
    );
    assert_eq!(p_farbe(&c), Some(rgb(2, 2, 2)));
}

#[test]
fn import_mit_gleichem_ebenennamen_teilt_die_ebene() {
    // Gleiche Ebene: die Spezifität entscheidet, nicht die Reihenfolge.
    let c = mit_importen(
        "@import url(x.css) layer(x); @layer x { p { color: #010101 } }",
        &[("x.css", "#p { color: #020202 }")],
    );
    assert_eq!(p_farbe(&c), Some(rgb(2, 2, 2)));
    // Punktname: Unterebene a.b.
    let c = mit_importen(
        "@import url(x.css) layer(a.b); @layer a { @layer b { p { color: #010101 } } }",
        &[("x.css", "#p { color: #020202 }")],
    );
    assert_eq!(p_farbe(&c), Some(rgb(2, 2, 2)));
}

#[test]
fn import_ohne_namen_ist_je_eine_neue_ebene() {
    let c = mit_importen(
        "@import url(a.css) layer; @import url(b.css) layer;",
        &[
            ("a.css", "#p { color: #020202 }"),
            ("b.css", "p { color: #010101 }"),
        ],
    );
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1)));
}

// CSS Conditional 3 §7.1 und Media Queries 4: `supports()` und Medienliste am
// Import gelten für das ganze importierte Blatt.
#[test]
fn import_mit_supports_und_medien() {
    let x = &[("x.css", "p { color: #020202 }")];
    let base = "p { color: #010101 }";
    let c = mit_importen(
        &format!("@import url(x.css) supports(display: grid); {base}"),
        x,
    );
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1))); // Import steht davor, später gewinnt: 1
    let c = mit_importen(
        &format!("{base} @import url(x.css) supports(display: grid);"),
        x,
    );
    assert_eq!(p_farbe(&c), Some(rgb(2, 2, 2)));
    // Nicht erfüllte Bedingung: der Import zählt nicht.
    let c = mit_importen(
        &format!("{base} @import url(x.css) supports(not (display: grid));"),
        x,
    );
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1)));
    let c = mit_importen(&format!("{base} @import url(x.css) print;"), x);
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1)));
    let c = mit_importen(&format!("{base} @import url(x.css) screen;"), x);
    assert_eq!(p_farbe(&c), Some(rgb(2, 2, 2)));
    let c = mit_importen(
        &format!("{base} @import url(x.css) layer(l) supports(display: grid) screen;"),
        x,
    );
    assert_eq!(p_farbe(&c), Some(rgb(1, 1, 1))); // in Ebene: Regel ohne Ebene gewinnt
}

#[test]
fn import_ohne_gelieferte_datei_bleibt_unbekannt() {
    let d = seite(r#"<p id="p">t</p>"#);
    let c = mit_importen("@import url(x.css) layer(x); p { color: #010101 }", &[]);
    assert_eq!(c.unresolved_imports(), ["url(x.css) layer(x)"]);
    assert_eq!(c.specified(finde(&d, "p"), "color"), Specified::Unknown);
    // Ein unaufgelöster Import im gelieferten Blatt bleibt sichtbar.
    let c = mit_importen(
        "@import url(x.css) layer(x); p { color: #010101 }",
        &[("x.css", "@import url(y.css); p { color: #020202 }")],
    );
    assert_eq!(c.unresolved_imports(), ["url(y.css)"]);
    assert_eq!(c.specified(finde(&d, "p"), "color"), Specified::Unknown);
}

// CSS Syntax 3 §4.3.7: `\61` und `a` sind derselbe Name.
#[test]
fn ebenennamen_werden_nach_unescape_verglichen() {
    // Gleiche Ebene `a`: die Spezifität entscheidet (2). Als zwei Ebenen
    // gelesen, gewänne die spätere (1).
    let css = "@layer a { #p { color: #020202 } } @layer \\61 { p { color: #010101 } }";
    assert_eq!(ebenen_farbe(css), grau(2));
    let css =
        "@layer a\\.b { #p { color: #020202 } } @layer a { @layer b { p { color: #010101 } } }";
    assert_eq!(ebenen_farbe(css), grau(1)); // maskierter Punkt: Name „a.b", nicht a → b
    // Über einen Import.
    let c = mit_importen(
        "@import url(x.css) layer(\\78); @layer x { p { color: #010101 } }",
        &[("x.css", "#p { color: #020202 }")],
    );
    assert_eq!(p_farbe(&c), Some(rgb(2, 2, 2)));
}

// ---------------------------------------------------------------------------
// Geteilter Regelsatz (RuleSet)
// ---------------------------------------------------------------------------

#[test]
fn regelsatz_ist_send_und_sync_und_teilbar() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<RuleSet>();
    let sheet = parse_stylesheet("p { color: #010101 }");
    let rules = std::sync::Arc::new(RuleSet::new(&[&sheet], Environment::default()));
    let d = seite(r#"<p id="a">t</p>"#);
    let eins = Cascade::with_rules(std::sync::Arc::clone(&rules));
    let zwei = Cascade::with_rules(std::sync::Arc::clone(&rules));
    assert_eq!(farbe(&eins, &d, "a"), Some(rgb(1, 1, 1)));
    assert_eq!(farbe(&zwei, &d, "a"), Some(rgb(1, 1, 1)));
    assert!(std::sync::Arc::ptr_eq(eins.rules(), zwei.rules()));
    // Über Threads: je Thread eine Kaskade, ein Regelsatz.
    std::thread::scope(|s| {
        for _ in 0..4 {
            let rules = std::sync::Arc::clone(&rules);
            s.spawn(move || {
                let d = seite(r#"<p id="a">t</p>"#);
                let c = Cascade::with_rules(rules);
                assert_eq!(farbe(&c, &d, "a"), Some(rgb(1, 1, 1)));
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Import-Auflösung
// ---------------------------------------------------------------------------

#[test]
fn expand_imports_ersetzt_geliefertes_und_laesst_den_rest_stehen() {
    let mut gefragt = Vec::new();
    let out = expand_imports(
        "@import url(a.css) layer(x); @import url(fehlt.css); @import url(kaputt.css); p { color: red }",
        &mut |imp, kette| {
            gefragt.push((imp.url.clone(), kette.to_vec()));
            match imp.url.as_str() {
                "a.css" => Resolution::Css("@import url(b.css); a { color: blue }".into()),
                "b.css" => Resolution::Css("b { color: green }".into()),
                "kaputt.css" => Resolution::Failed("HTTP 500".into()),
                _ => Resolution::Unresolved,
            }
        },
    );
    // b.css wurde mit der Kette [a.css] erfragt.
    assert!(gefragt.contains(&("b.css".to_string(), vec!["a.css".to_string()])));
    assert_eq!(
        out.failures,
        vec![("url(kaputt.css)".to_string(), "HTTP 500".to_string())]
    );
    let sheet = Stylesheet::new(out.rules);
    let c = Cascade::new(&[sheet], Environment::default());
    assert_eq!(
        c.unresolved_imports(),
        ["url(fehlt.css)", "url(kaputt.css)"]
    );
}

#[test]
fn expand_imports_inert_faellt_weg_und_macht_nichts_unbestimmt() {
    let out = expand_imports(
        "@import url(https://fonts.example/css?family=X); p { color: #010101 }",
        &mut |_, _| Resolution::Inert,
    );
    assert!(out.failures.is_empty());
    let d = seite(r#"<p id="a">t</p>"#);
    let c = Cascade::new(&[Stylesheet::new(out.rules)], Environment::default());
    assert!(c.unresolved_imports().is_empty());
    assert_eq!(farbe(&c, &d, "a"), Some(rgb(1, 1, 1)));
    // Ohne die Erklärung des Hosts bleibt es unbestimmt.
    let c = kaskade("@import url(https://fonts.example/css?family=X); p { color: #010101 }");
    assert_eq!(farbe(&c, &d, "a"), None);
}

#[test]
fn expand_imports_zyklus_und_imports_in() {
    let out = expand_imports("@import url(a.css);", &mut |_, _| {
        Resolution::Css("@import url(a.css);".into())
    });
    assert_eq!(out.failures.len(), 1);
    assert!(out.failures[0].1.contains("cycle"));
    let imps = imports_in("@import url(a.css) screen; @import 'b.css'; p{}");
    assert_eq!(imps.len(), 2);
    assert_eq!(imps[0].url, "a.css");
    assert_eq!(imps[0].media.as_deref(), Some("screen"));
}

// ---------------------------------------------------------------------------
// color-scheme (CSS Color Adjustment 1 §2: Color Scheme; HTML: meta color-scheme)
// ---------------------------------------------------------------------------

fn kaskade_env(css: &str, dark: bool) -> Cascade {
    let env = Environment {
        dark,
        ..Environment::default()
    };
    Cascade::new(&[parse_stylesheet(css)], env)
}

const LINK: &str = r##"<p id="p">t</p><a id="l" href="#">l</a>"##;
const LINK_HELL: Color = rgb(0x00, 0x00, 0xee);
const LINK_DUNKEL: Color = rgb(0x9e, 0x9e, 0xff);

fn standardfarben(c: &Cascade, d: &Arena) -> (Option<Color>, Option<Color>, Option<Color>) {
    (
        farbe(c, d, "l"),
        farbe(c, d, "p"),
        c.effective_background(finde(d, "p")),
    )
}

#[test]
fn color_scheme_dark_kippt_die_ua_standardfarben() {
    let d = seite(LINK);
    // Ohne color-scheme: hell, auch wenn die Umgebung dunkel bevorzugt
    // (`normal` ist hell; es gibt kein automatisches Abdunkeln).
    for env_dark in [false, true] {
        let c = kaskade_env("", env_dark);
        assert_eq!(
            standardfarben(&c, &d),
            (
                Some(LINK_HELL),
                Some(rgb(0, 0, 0)),
                Some(rgb(255, 255, 255))
            )
        );
    }
    // `dark`: Link, Text und Leinwand kippen, unabhängig von der Vorliebe.
    for env_dark in [false, true] {
        let c = kaskade_env("html { color-scheme: dark }", env_dark);
        assert_eq!(
            standardfarben(&c, &d),
            (
                Some(LINK_DUNKEL),
                Some(rgb(255, 255, 255)),
                Some(rgb(0x12, 0x12, 0x12))
            )
        );
    }
}

#[test]
fn color_scheme_light_dark_folgt_der_vorliebe_der_umgebung() {
    let d = seite(LINK);
    let hell = (
        Some(LINK_HELL),
        Some(rgb(0, 0, 0)),
        Some(rgb(255, 255, 255)),
    );
    let dunkel = (
        Some(LINK_DUNKEL),
        Some(rgb(255, 255, 255)),
        Some(rgb(0x12, 0x12, 0x12)),
    );
    let css = "html { color-scheme: light dark }";
    assert_eq!(standardfarben(&kaskade_env(css, false), &d), hell);
    assert_eq!(standardfarben(&kaskade_env(css, true), &d), dunkel);
    // Steht die Vorliebe nicht in der Liste, gilt das erste der Liste.
    let css = "html { color-scheme: light }";
    assert_eq!(standardfarben(&kaskade_env(css, true), &d), hell);
    let css = "html { color-scheme: only dark }";
    assert_eq!(standardfarben(&kaskade_env(css, false), &d), dunkel);
}

#[test]
fn color_scheme_erbt_und_gilt_je_element() {
    let d = seite(r##"<div id="dunkel"><a id="l" href="#">l</a></div><a id="m" href="#">m</a>"##);
    let c = kaskade_env("#dunkel { color-scheme: dark }", false);
    assert_eq!(farbe(&c, &d, "l"), Some(LINK_DUNKEL));
    assert_eq!(farbe(&c, &d, "m"), Some(LINK_HELL));
    // Die Leinwand gehört dem Wurzelelement: sie bleibt hell.
    assert_eq!(
        c.effective_background(finde(&d, "l")),
        Some(rgb(255, 255, 255))
    );
}

#[test]
fn light_dark_waehlt_nach_dem_farbschema_nicht_nach_der_vorliebe() {
    let d = seite(r#"<p id="p">t</p>"#);
    let css = "p { color: light-dark(#111111, #eeeeee) }";
    // Ohne color-scheme gilt hell, auch bei dunkler Vorliebe.
    assert_eq!(
        farbe(&kaskade_env(css, true), &d, "p"),
        Some(rgb(0x11, 0x11, 0x11))
    );
    let css = "html { color-scheme: light dark } p { color: light-dark(#111111, #eeeeee) }";
    assert_eq!(
        farbe(&kaskade_env(css, false), &d, "p"),
        Some(rgb(0x11, 0x11, 0x11))
    );
    assert_eq!(
        farbe(&kaskade_env(css, true), &d, "p"),
        Some(rgb(0xee, 0xee, 0xee))
    );
}

#[test]
fn meta_color_scheme_wirkt_wie_color_scheme_an_der_wurzel() {
    let d = seite_kopf(r#"<meta name="color-scheme" content="light dark">"#, LINK);
    assert_eq!(farbe(&kaskade_env("", true), &d, "l"), Some(LINK_DUNKEL));
    assert_eq!(farbe(&kaskade_env("", false), &d, "l"), Some(LINK_HELL));
    // Eine Angabe des Autors geht vor.
    let c = kaskade_env("html { color-scheme: light }", true);
    assert_eq!(farbe(&c, &d, "l"), Some(LINK_HELL));
}

#[test]
fn formularfelder_folgen_dem_farbschema() {
    let d = seite(r#"<input id="i"><button id="b">b</button>"#);
    let c = kaskade_env("html { color-scheme: dark }", false);
    assert_eq!(farbe(&c, &d, "i"), Some(rgb(255, 255, 255)));
    assert_eq!(
        c.computed_style(finde(&d, "i")).own_background_color,
        Some(rgb(0x3b, 0x3b, 0x3b))
    );
    assert_eq!(
        c.computed_style(finde(&d, "b")).own_background_color,
        Some(rgb(0x6b, 0x6b, 0x6b))
    );
}

// --- Fokus je Element (casoon/barrierlab#228, A1) -------------------------

fn fokus(css: &str, html: &str, id: &str) -> FocusIndicator {
    let d = seite(html);
    kaskade(css).focus_indicator(finde(&d, id))
}

#[test]
fn fokus_ohne_eigene_angabe_zeichnet_der_browser_den_rahmen() {
    assert_eq!(
        fokus("", r#"<a id="a" href="/">x</a>"#, "a"),
        FocusIndicator::Shown
    );
}

#[test]
fn fokus_global_sichtbar_aber_im_bereich_entfernt_pruefstand() {
    // Die Seite „Formular" des Prüfstands: :focus-visible gilt überall, ein
    // Bereich nimmt den Rahmen wieder weg.
    let css = ":focus-visible { outline: 2px solid #00f }
               .no-focus :focus, .no-focus :focus-visible { outline: none }";
    let html = r#"<div class="no-focus"><input id="a"></div><input id="b">"#;
    assert_eq!(fokus(css, html, "a"), FocusIndicator::Removed);
    assert_eq!(fokus(css, html, "b"), FocusIndicator::Shown);
}

#[test]
fn fokus_am_vorfahren_mit_focus_within_ist_unbestimmt() {
    // casoon-landing-pitches: der Rahmen des Felds ist weg, das Blatt darum
    // bekommt beim Fokus einen Ring.
    let html = r#"<div class="blatt"><p><input id="a"></p></div><input id="b">"#;
    let css =
        |blatt: &str| format!("input:focus {{ outline: 0 }} .blatt:focus-within {{ {blatt} }}");
    let ring = css("box-shadow: 0 0 0 3px blue");
    assert_eq!(fokus(&ring, html, "a"), FocusIndicator::Unknown);
    assert_eq!(fokus(&ring, html, "b"), FocusIndicator::Removed);
    let rahmen = css("outline: 2px solid blue");
    assert_eq!(fokus(&rahmen, html, "a"), FocusIndicator::Unknown);
    let nichts = css("z-index: 2");
    assert_eq!(fokus(&nichts, html, "a"), FocusIndicator::Removed);
}

#[test]
fn fokus_ersatz_durch_schatten_oder_farbe_zaehlt() {
    let html = r#"<a id="a" href="/">x</a>"#;
    assert_eq!(
        fokus(
            "a:focus { outline: none; box-shadow: 0 0 0 2px red }",
            html,
            "a"
        ),
        FocusIndicator::Shown
    );
    assert_eq!(
        fokus(
            "a { outline: none } a:focus { background-color: #ff0 }",
            html,
            "a"
        ),
        FocusIndicator::Shown
    );
}

#[test]
fn fokus_rahmen_entfernt_ohne_ersatz() {
    let html = r#"<button id="b">x</button>"#;
    assert_eq!(
        fokus("button { outline: 0 }", html, "b"),
        FocusIndicator::Removed
    );
    assert_eq!(
        fokus("button:focus { outline-style: none }", html, "b"),
        FocusIndicator::Removed
    );
}

#[test]
fn fokus_spaeter_wiederhergestellt_nach_kurzschreibweise() {
    let css =
        "a:focus { outline: none } a:focus-visible { outline-style: solid; outline-width: 2px }";
    assert_eq!(
        fokus(css, r#"<a id="a" href="/">x</a>"#, "a"),
        FocusIndicator::Shown
    );
}

#[test]
fn fokus_dauerhafter_rahmen_ist_kein_hinweis() {
    assert_eq!(
        fokus(
            "a { outline: 2px solid red }",
            r#"<a id="a" href="/">x</a>"#,
            "a"
        ),
        FocusIndicator::Removed
    );
}

#[test]
fn fokus_auf_anderes_element_oder_unbekanntes_ist_unbestimmt() {
    let html = r#"<input id="a"><label id="l">x</label>"#;
    assert_eq!(
        fokus(
            "input { outline: none } input:focus + label { color: red }",
            html,
            "a"
        ),
        FocusIndicator::Unknown
    );
    assert_eq!(
        fokus(
            "input { outline: none } input:lang(de):focus { color: red }",
            html,
            "a"
        ),
        FocusIndicator::Unknown
    );
}

#[test]
fn fokus_within_am_vorfahren_ist_unbestimmt_und_am_element_selbst_bestimmt() {
    // Vor einem Kombinator wirkt der Fokus auch auf andere Elemente.
    let css = ".f:focus-within input { outline: 2px solid red } input { outline: none }";
    let html = r#"<div class="f"><input id="a"></div>"#;
    assert_eq!(fokus(css, html, "a"), FocusIndicator::Unknown);
    // Am Element selbst: bestimmt.
    let css = "input:focus-within { outline: 2px solid red } input { outline: none }";
    assert_eq!(fokus(css, html, "a"), FocusIndicator::Shown);
}

// --- Bilder aus dem Stylesheet (casoon/barrierlab#273) ---------------------

fn bilder(
    css: &str,
    html: &str,
    id: &str,
) -> Option<Vec<(a11y_dom::GeneratedImageSource, String)>> {
    let d = seite(html);
    kaskade(css)
        .generated_images(finde(&d, id))
        .map(|v| v.into_iter().map(|g| (g.source, g.url)).collect())
}

#[test]
fn bild_auf_pseudo_element_und_hintergrund() {
    use a11y_dom::GeneratedImageSource::*;
    let css = ".i::before { content: url(a.svg) } .i::after { content: url('b.png') }
               .h { background-image: url(c.jpg), linear-gradient(red, blue) }";
    assert_eq!(
        bilder(css, r#"<span id="x" class="i"></span>"#, "x"),
        Some(vec![(Before, "a.svg".into()), (After, "b.png".into())])
    );
    assert_eq!(
        bilder(css, r#"<div id="x" class="h"></div>"#, "x"),
        Some(vec![(Background, "c.jpg".into())])
    );
}

#[test]
fn bild_spaetere_regel_mit_text_gewinnt() {
    let css = ".i::before { content: url(a.svg) } .i.t::before { content: \"x\" }";
    assert_eq!(
        bilder(css, r#"<i id="x" class="i t"></i>"#, "x"),
        Some(vec![])
    );
}

#[test]
fn bild_mit_textersatz_im_content_zaehlt_nicht() {
    let css = ".i::before { content: url(a.svg) / \"Start\" }";
    assert_eq!(
        bilder(css, r#"<i id="x" class="i"></i>"#, "x"),
        Some(vec![])
    );
}

#[test]
fn bild_ohne_treffendes_element_und_mit_unaufgeloestem_import() {
    assert_eq!(
        bilder(
            ".i::before { content: url(a.svg) }",
            r#"<i id="x"></i>"#,
            "x"
        ),
        Some(vec![])
    );
    assert_eq!(
        bilder("@import url(x.css);", r#"<i id="x"></i>"#, "x"),
        None
    );
}

/// casoon/astro-post-audit#164: Tailwind-v4-Preflight enthält
/// `::-webkit-calendar-picker-indicator { line-height: 1 }`; das gestaltet nur
/// das Pseudo-Element, nie den Absatz.
#[test]
fn pseudo_element_regel_aendert_das_ursprungselement_nicht() {
    let d = seite(r#"<p id="a">t</p>"#);
    for css in [
        "body{line-height:1.6}",
        "body{line-height:1.6}::-webkit-calendar-picker-indicator{line-height:1}",
        "body{line-height:1.6}::placeholder{line-height:1}",
        "body{line-height:1.6}p::before{line-height:1}p:after{line-height:1}",
    ] {
        let c = kaskade(css);
        assert_eq!(
            c.specified(finde(&d, "a"), "line-height"),
            Specified::Set("1.6".into()),
            "{css}"
        );
    }
}

/// The colour of `#b` with `selector` setting it to 2 over a base of 1.
fn has_applies(selector: &str, inner: &str) -> Option<Color> {
    let c = kaskade(&format!(
        "#b {{ color: #010101 }} {selector} {{ color: #020202 }}"
    ));
    farbe(&c, &seite(inner), "b")
}

#[test]
fn has_binds_the_leftmost_compound_to_the_anchor() {
    let direct = r#"<main><article><a id="b">t</a></article></main>"#;
    let wrapped = r#"<main><div><article><a id="b">t</a></article></div></main>"#;
    let yes = Some(rgb(2, 2, 2));
    let no = Some(rgb(1, 1, 1));
    assert_eq!(has_applies("main:has(> article a) #b", direct), yes);
    assert_eq!(has_applies("main:has(> article a) #b", wrapped), no);
    assert_eq!(has_applies("main:has(article a) #b", wrapped), yes);
    assert_eq!(has_applies("main:not(:has(> article a)) #b", direct), no);
    assert_eq!(has_applies("main:not(:has(> article a)) #b", wrapped), yes);
    // The compound left of the subject must not be found outside the anchor.
    let outside =
        r#"<div class="m"><section class="x"><i class="s"></i></section></div><p id="b">t</p>"#;
    assert_eq!(has_applies("section:has(.m .s) ~ #b", outside), no);
    let sib = r#"<i class="x"></i><h2></h2><div><p class="s"></p></div><p id="b">t</p>"#;
    assert_eq!(has_applies(".x:has(+ h2 + div .s) ~ #b", sib), yes);
    assert_eq!(has_applies(".x:has(+ div .s) ~ #b", sib), no);
    assert_eq!(has_applies(".x:has(~ div > .s) ~ #b", sib), yes);
    assert_eq!(has_applies(".x:has(~ h2 > .s) ~ #b", sib), no);
    assert_eq!(has_applies(".x:has(~ h2 ~ p) ~ #b", sib), yes);
}

#[test]
fn focus_styled_through_has_or_is_is_not_reported_as_removed() {
    let d = seite(r#"<div class="field"><input id="i"></div>"#);
    for selector in [
        ".field:has(input:focus)",
        ".field:has(:focus-visible)",
        ":is(.field:focus-within) input",
        ".field:is(:has(input:focus))",
        ":where(input:focus + .x, .field) input",
        ":not(.a:focus) > input",
    ] {
        let c = kaskade(&format!(
            "{selector} {{ outline: 2px solid blue }} input:focus {{ outline: none }}"
        ));
        assert_eq!(
            c.focus_indicator(finde(&d, "i")),
            FocusIndicator::Unknown,
            "{selector}"
        );
    }
    // Focus on the subject itself stays decidable.
    let c = kaskade("input:not(:focus) { color: red } input:is(:focus) { outline: none }");
    assert_ne!(c.focus_indicator(finde(&d, "i")), FocusIndicator::Unknown);
}

fn svg_over(before: &str, css: &str) -> bool {
    let d = seite(&format!(r#"<svg>{before}<text id="b">t</text></svg>"#));
    kaskade(css).svg_text_ueber_formen(finde(&d, "b"))
}

#[test]
fn svg_shapes_that_do_not_paint_in_place_leave_the_text_measurable() {
    for tag in [
        "defs",
        "clipPath",
        "mask",
        "pattern",
        "symbol",
        "marker",
        "linearGradient",
        "radialGradient",
        "filter",
    ] {
        assert!(!svg_over(&format!("<{tag}><rect/></{tag}>"), ""), "{tag}");
    }
    assert!(!svg_over(r#"<rect display="none"/>"#, ""));
    assert!(!svg_over("<g class=h><rect/></g>", ".h { display: none }"));
    assert!(!svg_over(r#"<rect style="display:none"/>"#, ""));
    // CSS beats the presentation attribute.
    assert!(svg_over(
        r#"<rect display="none"/>"#,
        "rect { display: inline }"
    ));
    assert!(svg_over("<rect/>", ""));
}

#[test]
fn svg_images_use_and_foreign_content_paint_whatever_fill_says() {
    let d =
        seite(r#"<svg fill="none"><image href="a.png"/><text id="b" fill="black">t</text></svg>"#);
    let c = kaskade("");
    let style = c.computed_style(finde(&d, "b"));
    assert_eq!((style.color, style.background_color), (None, None));
    assert!(svg_over(r##"<use fill="none" href="#x"/>"##, ""));
    assert!(svg_over("<foreignObject><div></div></foreignObject>", ""));
    // A nested `svg` does not hide the shapes of the outer one.
    let d = seite(r#"<svg><rect/><svg><text id="b">t</text></svg></svg>"#);
    assert!(kaskade("").svg_text_ueber_formen(finde(&d, "b")));
}

#[test]
fn html_text_in_a_foreign_object_lies_over_earlier_shapes() {
    let d = seite(
        r#"<svg><rect/><foreignObject><p id="b">t</p><p id="o" style="background:#fff">t</p></foreignObject></svg>"#,
    );
    let c = kaskade("");
    assert_eq!(c.effective_background(finde(&d, "b")), None);
    assert_eq!(
        c.effective_background(finde(&d, "o")),
        Some(rgb(255, 255, 255))
    );
}

fn text_color(svg: &str, css: &str) -> Option<Color> {
    let d = seite(svg);
    kaskade(css).text_color(finde(&d, "b"))
}

#[test]
fn fill_keywords_follow_presentation_attributes_of_ancestors() {
    let black = Some(rgb(0, 0, 0));
    let white = Some(rgb(255, 255, 255));
    let t =
        |style: &str| format!(r#"<svg fill="white"><text id="b" style="{style}">t</text></svg>"#);
    for keyword in ["inherit", "unset", "revert"] {
        assert_eq!(
            text_color(&t(&format!("fill: {keyword}")), ""),
            white,
            "{keyword}"
        );
    }
    assert_eq!(text_color(&t("fill: initial"), ""), black);
    assert_eq!(
        text_color(&t(""), "svg { fill: red } text { fill: inherit }"),
        Some(rgb(255, 0, 0))
    );
    assert_eq!(text_color(&t("fill: var(--x)"), ""), white);
}

#[test]
fn fill_opacity_and_the_color_attribute_reach_the_text_colour() {
    let faint = Some(Color {
        r: 0,
        g: 0,
        b: 0,
        a: 26,
    });
    assert_eq!(
        text_color(
            r##"<svg><text id="b" fill="#000" fill-opacity="0.1">t</text></svg>"##,
            ""
        ),
        faint
    );
    assert_eq!(
        text_color(
            r#"<svg><g fill-opacity="10%"><text id="b">t</text></g></svg>"#,
            ""
        ),
        faint
    );
    assert_eq!(
        text_color(
            r#"<svg><text id="b" fill-opacity="1">t</text></svg>"#,
            "text { fill-opacity: 0.1 }"
        ),
        faint
    );
    assert_eq!(
        text_color(
            r#"<svg color="white"><text id="b" fill="currentColor">t</text></svg>"#,
            ""
        ),
        Some(rgb(255, 255, 255))
    );
    assert_eq!(
        text_color(
            r#"<svg color="white"><text id="b" fill="currentColor">t</text></svg>"#,
            "svg { color: red }"
        ),
        Some(rgb(255, 0, 0))
    );
}

#[test]
fn deep_documents_inherit_without_a_depth_limit_or_stack_overflow() {
    let mut b = Arena::builder().open("html");
    for _ in 0..5000 {
        b = b.open("div");
    }
    b = b.open("p").attr("id", "b").close();
    for _ in 0..5001 {
        b = b.close();
    }
    let d = b.build();
    let c = kaskade(
        ":root { --x: #010203; color: var(--x); font-size: 20px; font-weight: 700; background: #fff } \
         div { color: currentcolor }",
    );
    let style = c.computed_style(finde(&d, "b"));
    assert_eq!(style.color, Some(rgb(1, 2, 3)));
    assert_eq!(style.font_size_px, Some(20.0));
    assert_eq!(style.font_weight, Some(700));
    assert_eq!(style.background_color, Some(rgb(255, 255, 255)));
    assert_eq!(
        c.specified(finde(&d, "b"), "--x"),
        Specified::Set("#010203".into())
    );
    let d = seite(r#"<p id="b">t</p>"#);
    let c = kaskade(":root { --a: var(--b); --b: var(--a) } p { color: var(--a) }");
    assert_eq!(farbe(&c, &d, "b"), None);
}

#[test]
fn an_unreadable_selector_does_not_lose_to_a_weaker_rule() {
    let d = seite(r#"<div id="main" data-x="a)b"><p id="b">t</p></div>"#);
    // Brackets and strings inside the argument are read.
    let c = kaskade(r#"#main:is([data-x="a)b"]) p { color: #020202 } p { color: #010101 }"#);
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(2, 2, 2)));
    let c = kaskade("#main:is(>) p { color: #020202 } p { color: #010101 }");
    assert_eq!(farbe(&c, &d, "b"), None);
    let c = kaskade("#main:is(>) p { color: #020202 } p { color: #010101 !important }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 1, 1)));
    let c = kaskade("@layer l { #main:is(>) p { color: #020202 } } p { color: #010101 }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 1, 1)));
    let c = kaskade("p:where(>) { color: #020202 } p { color: #010101 }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 1, 1)));
}

#[test]
fn css_wide_keywords_from_var_act_as_keywords() {
    let d = seite(r#"<div id="a"><p id="b">t</p></div>"#);
    let base = "#a { color: #010203; top: 1px; visibility: hidden } ";
    for css in [
        "p { color: #fff } #b { color: var(--x, inherit) }",
        "#b { --y: var(--x, unset); color: var(--y) }",
    ] {
        let c = kaskade(&format!("{base}{css}"));
        assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 2, 3)), "{css}");
    }
    let c = kaskade(&format!("{base}p {{ inset: var(--x, inherit) }}"));
    assert_eq!(
        c.specified(finde(&d, "b"), "top"),
        Specified::Set("1px".into())
    );
    let c = kaskade(&format!("{base}#b {{ visibility: var(--x, initial) }}"));
    assert_eq!(c.specified(finde(&d, "b"), "visibility"), Specified::Unset);
}

#[test]
fn revert_goes_back_to_the_browser_stylesheet() {
    let d = seite(r##"<div id="a"><p id="b">t</p><a id="l" href="#">t</a></div>"##);
    let css = "#a { color: #010203 } p, a { color: #fff; font-size: 30px } \
               #b, #l { color: revert; font-size: revert }";
    let c = kaskade(css);
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 2, 3)));
    assert_eq!(farbe(&c, &d, "l"), Some(rgb(0, 0, 238)));
    assert_eq!(c.font_size_px(finde(&d, "b")), Some(16.0));
    let c = kaskade("#a { color: #010203 } #b { color: var(--x, revert) }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(1, 2, 3)));
    // Beide Regeln stehen in derselben (impliziten) Ebene: auch `p` fällt weg.
    let c = kaskade("p { color: #fff } #b { color: revert-layer }");
    assert_eq!(farbe(&c, &d, "b"), Some(rgb(0, 0, 0)));
    let c = kaskade(
        "input:focus { outline-style: none } input:focus-visible { outline-style: revert }",
    );
    let d = seite(r#"<input id="i">"#);
    assert_eq!(c.focus_indicator(finde(&d, "i")), FocusIndicator::Shown);
}

/// Textfarbe von `#b` in `<div id="a"><p id="b" style="…">`, `#a` ist `#090909`.
fn zurueckgerollt(style: &str, css: &str) -> Option<Color> {
    let d = seite(&format!(
        r#"<div id="a"><p id="b" style="{style}">t</p></div>"#
    ));
    farbe(&kaskade(&format!("#a {{ color: #090909 }} {css}")), &d, "b")
}

const fn g(n: u8) -> Option<Color> {
    Some(rgb(n, n, n))
}

// CSS Cascade 5 §7.3.5: die Kaskade ohne die Ebene des Gewinners.
#[test]
fn revert_layer_normal() {
    for (css, soll) in [
        // Ohne Ebene → oberste Ebene, nicht die schwächere Regel daneben.
        (
            "@layer x { p { color: #010101 } } p { color: #020202 } #b { color: revert-layer }",
            g(1),
        ),
        // Ebene → frühere Ebene; die ganze Ebene fällt weg.
        (
            "@layer x { p { color: #010101 } } @layer y { p { color: #020202 } #b { color: revert-layer } }",
            g(1),
        ),
        // Mehrfach.
        (
            "@layer x { p { color: #010101 } } @layer y { p { color: revert-layer } } p { color: REVERT-LAYER }",
            g(1),
        ),
        // Nichts darunter: vererbt.
        ("@layer x { p { color: revert-layer } }", g(9)),
        // Eine spätere Ebene ist nicht „darunter", die Regel gewinnt dort aber nicht.
        (
            "@layer x { #b { color: revert-layer } } @layer y { p { color: #020202 } }",
            g(2),
        ),
        // Verschachtelt: die Unterebene liegt unter den Regeln ihrer Ebene …
        (
            "@layer x { p { color: #010101 } @layer u { p { color: #020202 } } #b { color: revert-layer } }",
            g(2),
        ),
        // … und rollt selbst hinter die Elternebene zurück.
        (
            "@layer w { p { color: #010101 } } @layer x { @layer u { p { color: revert-layer } } }",
            g(1),
        ),
        // Anonyme Ebenen sind je eine eigene.
        (
            "@layer { p { color: #010101 } } @layer { p { color: #020202 } #b { color: revert-layer } }",
            g(1),
        ),
    ] {
        assert_eq!(zurueckgerollt("", css), soll, "{css}");
    }
}

#[test]
fn revert_layer_wichtig_und_style_attribut() {
    for (style, css, soll) in [
        // Wichtig in y: normale und wichtige Angaben von y aufwärts fallen weg.
        (
            "color: #050505",
            "@layer x { p { color: #010101 } } @layer y { p { color: #020202 } #b { color: revert-layer !important } } \
             @layer z { p { color: #030303 !important } } p { color: #040404 }",
            g(1),
        ),
        // Wichtig in der ersten Ebene: darunter liegt nichts mehr.
        (
            "",
            "@layer x { p { color: revert-layer !important } } @layer y { p { color: #020202 !important } }",
            g(9),
        ),
        // Wichtig ohne Ebene: normale Angaben der Ebenen bleiben.
        (
            "color: #050505",
            "@layer x { p { color: #010101 } } p { color: #020202 } #b { color: revert-layer !important }",
            g(1),
        ),
        // Eine wichtige Angabe in einer Ebene schlägt das wichtige ohne Ebene.
        (
            "",
            "@layer x { p { color: #010101 !important } } p { color: revert-layer !important }",
            g(1),
        ),
        // `style` nimmt nur sich selbst zurück.
        ("color: revert-layer", "p { color: #020202 }", g(2)),
        (
            "color: #050505; color: revert-layer",
            "@layer x { p { color: #010101 } }",
            g(1),
        ),
        // Auch wichtig: wichtige Regeln bleiben, das normale `style` nicht.
        (
            "color: revert-layer !important",
            "p { color: #020202 !important } #b { color: #030303 }",
            g(2),
        ),
        (
            "color: #050505; color: revert-layer !important",
            "p { color: #020202 }",
            g(2),
        ),
        // `style` wichtig → Regel wichtig → normale Ebene darunter.
        (
            "color: revert-layer !important",
            "@layer x { p { color: #010101 } } @layer y { p { color: revert-layer !important } } p { color: #020202 }",
            g(1),
        ),
    ] {
        assert_eq!(zurueckgerollt(style, css), soll, "{style} | {css}");
    }
}

#[test]
fn revert_layer_bleibt_bei_unsicherheit_unbestimmt() {
    for (style, css) in [
        // Unlesbarer Selektor und unbekannte Bedingung in der Ebene darunter.
        (
            "",
            "@layer x { p { color: #010101 } p:is(>) { color: #020202 } } p { color: revert-layer }",
        ),
        (
            "",
            "@layer x { p { color: #010101 } @container (width > 1px) { p { color: #020202 } } } p { color: revert-layer }",
        ),
        // Das `revert-layer` selbst ist unsicher.
        (
            "",
            "@layer x { p { color: #010101 } } @container (width > 1px) { p { color: revert-layer } }",
        ),
        // Ebene ohne sichere Stelle, auch unter einem wichtigen Gewinner.
        (
            "",
            "@container (width > 1px) { @layer q { p { color: #030303 } } } @layer x { p { color: #010101 } } p { color: revert-layer }",
        ),
        (
            "",
            "@container (width > 1px) { @layer q { p { color: #030303 } } } @layer x { p { color: #010101 } } \
             @layer y { p { color: revert-layer !important } }",
        ),
        // Unaufgelöstes `@import`.
        (
            "color: revert-layer !important",
            "p { color: #020202 !important }",
        ),
    ] {
        let d = seite(&format!(r#"<p id="b" style="{style}">t</p>"#));
        let import = if style.is_empty() {
            ""
        } else {
            "@import url(x.css); "
        };
        assert_eq!(
            farbe(&kaskade(&format!("{import}{css}")), &d, "b"),
            None,
            "{css}"
        );
    }
    // Gegenfall: Das Unsichere liegt in der entfernten Ebene und verliert dort
    // gegen den Gewinner; es kann nichts mehr ändern.
    assert_eq!(
        zurueckgerollt(
            "",
            "@layer x { p { color: #010101 } } @container (width > 1px) { p { color: #020202 } } #b { color: revert-layer }"
        ),
        g(1)
    );
}

#[test]
fn revert_layer_durch_var() {
    for (css, soll) in [
        (
            "@layer x { p { color: #010101 } } p { color: var(--x, revert-layer) }",
            g(1),
        ),
        (
            "@layer x { p { color: #010101 } } @layer y { p { color: var(--x, revert-layer) } } p { color: var(--x, revert-layer) }",
            g(1),
        ),
        // Die eigene Eigenschaft rollt selbst zurück, nicht `color`.
        (
            "@layer x { p { --c: #010101; color: #020202 } } p { --c: revert-layer; color: var(--c) }",
            g(1),
        ),
    ] {
        assert_eq!(zurueckgerollt("", css), soll, "{css}");
    }
}

#[test]
fn revert_layer_hintergrund_und_kurzschreibweise() {
    let d = seite(r#"<p id="b">t</p>"#);
    let hg = |css: &str| kaskade(css).effective_background(finde(&d, "b"));
    for (css, soll) in [
        (
            "@layer x { p { background: #010101 } } p { background: url(x.png) } #b { background: revert-layer }",
            g(1),
        ),
        // Kurz zurück, Einzeleigenschaft darunter, und umgekehrt.
        (
            "@layer x { p { background-color: #010101 } } p { background: revert-layer }",
            g(1),
        ),
        (
            "@layer x { p { background: #010101 } } p { background: #020202; background-color: revert-layer }",
            g(1),
        ),
        (
            "@layer x { p { background: #010101 } } p { background: var(--x, revert-layer) }",
            g(1),
        ),
        // Nicht vererbt: ohne Angabe darunter durchsichtig.
        (
            "body { background: #090909 } p { background: #020202 } #b { background: revert-layer }",
            g(9),
        ),
        // Das Bild der unteren Ebene kommt zurück: unbestimmt.
        (
            "@layer x { p { background: url(x.png) } } p { background: #020202 } #b { background: revert-layer }",
            None,
        ),
    ] {
        assert_eq!(hg(css), soll, "{css}");
    }
    // Neben anderen Werten ist das Schlüsselwort ungültig und wirkt nicht.
    let c =
        kaskade("@layer x { p { border-color: #010101 } } p { border: 1px solid revert-layer }");
    assert_eq!(
        c.specified(finde(&d, "b"), "border-top-color"),
        Specified::Unknown
    );
}

#[test]
fn revert_layer_schriftgroesse_und_gewicht() {
    let d = seite(r#"<div id="a"><p id="b">t</p><h1 id="h">t</h1></div>"#);
    let px = |css: &str, id: &str| {
        kaskade(&format!("#a {{ font-size: 20px }} {css}")).font_size_px(finde(&d, id))
    };
    let css =
        "@layer x { p { font-size: 1.5em } } p { font-size: 50px } #b { font-size: revert-layer }";
    assert_eq!(px(css, "b"), Some(30.0));
    let css = "@layer x { p { font: bold 24px serif } } p { font: revert-layer }";
    assert_eq!(px(css, "b"), Some(24.0));
    assert_eq!(kaskade(css).font_weight(finde(&d, "b")), Some(700));
    // Nichts darunter: vererbt, bei `h1` das Browser-Stylesheet (2em).
    let css = "p, h1 { font-size: 50px } #b, #h { font-size: revert-layer }";
    assert_eq!(px(css, "b"), Some(20.0));
    assert_eq!(px(css, "h"), Some(40.0));
    let css = "@layer x { p { font-size: calc(1vw + 1px) } } p { font-size: revert-layer }";
    assert_eq!(px(css, "b"), None);
}

#[test]
fn revert_layer_faellt_auf_darstellungsattribute_und_browser() {
    let d = seite(
        r##"<font id="f" color="#010101">t</font><a id="l" href="#">t</a>
            <table><tr><td id="t" bgcolor="#020202">t</td></tr></table>"##,
    );
    let c = kaskade(
        "font, a { color: #fff } #f, #l { color: revert-layer } \
         td { background: #fff } #t { background-color: revert-layer !important }",
    );
    assert_eq!(farbe(&c, &d, "f"), g(1));
    assert_eq!(farbe(&c, &d, "l"), Some(rgb(0, 0, 238)));
    assert_eq!(
        c.specified(finde(&d, "t"), "background-color"),
        Specified::Set("#020202".into())
    );
    // `revert` geht im Unterschied dazu hinter das Attribut zurück.
    let c = kaskade("#f { color: revert }");
    assert_eq!(farbe(&c, &d, "f"), Some(rgb(0, 0, 0)));
}

#[test]
fn revert_layer_bei_svg_fill() {
    let svg = r##"<svg fill="#090909"><text id="b" fill="#010101">t</text></svg>"##;
    let ohne = r##"<svg fill="#090909"><text id="b">t</text></svg>"##;
    let css = "text { fill: #fff } #b { fill: revert-layer }";
    assert_eq!(text_color(svg, css), g(1));
    assert_eq!(text_color(ohne, css), g(9));
    assert_eq!(
        text_color(
            svg,
            "@layer x { text { fill: #020202 } } text { fill: var(--x, revert-layer) }"
        ),
        g(2)
    );
    let attribut = r#"<svg><text id="b" fill="revert-layer">t</text></svg>"#;
    assert_eq!(text_color(attribut, ""), None);
}

#[test]
fn imported_rules_name_the_imported_sheet_as_their_source() {
    let out = expand_imports(
        "@import url(a.css) layer(base);\np { color: red }",
        &mut |import, _chain| match import.url.as_str() {
            "a.css" => Resolution::Css("@import url(b.css) screen;\n\n.a { x: y }".into()),
            "b.css" => Resolution::Css("@media print { .b { &:hover { x: y } } }".into()),
            _ => Resolution::Unresolved,
        },
    );
    let sheet = Stylesheet::new(out.rules);
    let origins: Vec<_> = sheet
        .style_rules()
        .iter()
        .map(|r| (r.selectors.join(", "), r.source, r.position.unwrap().line))
        .collect();
    assert_eq!(
        origins,
        [
            (".b".to_string(), Some("b.css"), 1),
            (".b:hover".to_string(), Some("b.css"), 1),
            (".a".to_string(), Some("a.css"), 3),
            ("p".to_string(), None, 2),
        ]
    );
}

#[test]
fn regressionen_selektoren_var_farben_und_fokus_rahmen() {
    use style_cascade::selector::{Match, Mode, any_match};

    // 1. `:nth-child` Overflow-Sicherheit (i64::MIN / große Zahlen), `of.foo` ohne Leerzeichen
    //    und strikte `an+b`-Token-Grenzen (`o d d`, `2 n` ungültig).
    let d = seite(r#"<ul><li id="a" class="foo">1</li><li id="b">2</li></ul>"#);
    assert_eq!(
        any_match(&d, "li:nth-child(-1n-9223372036854775808)", Mode::Resting),
        Match::No
    );
    assert_eq!(
        any_match(&d, "li:nth-child(2n+1 of.foo)", Mode::Resting),
        Match::Yes
    );
    assert_eq!(
        any_match(&d, "li:nth-child(o d d)", Mode::Resting),
        Match::Unknown
    );
    assert_eq!(
        any_match(&d, "li:nth-child(2 n)", Mode::Resting),
        Match::Unknown
    );

    // 2. Elternloses Wurzelelement `<html>` zählt nach Selectors 4 §13.3 als 1 von 1.
    for sel in [
        "html:first-child",
        "html:last-child",
        "html:only-child",
        "html:nth-child(1)",
        "html:nth-last-child(1)",
        "html:first-of-type",
        "html:last-of-type",
        "html:only-of-type",
    ] {
        assert_eq!(any_match(&d, sel, Mode::Resting), Match::Yes, "{sel}");
    }
    assert_eq!(any_match(&d, "html:nth-child(2)", Mode::Resting), Match::No);
    let html = a11y_dom::elements(&d)
        .find(|n| n.local_name() == "html")
        .unwrap();
    let c_root = kaskade(":first-child { color: #123 }");
    assert_eq!(
        c_root.specified(html, "color"),
        Specified::Set("#123".into())
    );

    // 3. Attribut-Escapes (`\"`), ASCII-`i` vs. ungültiges Flag (`z`) und `:is(])`.
    let d_attr = seite(r#"<p id="q" data-q='a"b'>t</p>"#);
    assert_eq!(
        any_match(&d_attr, r#"p[data-q="a\"B" i]"#, Mode::Resting),
        Match::Yes
    );
    assert_eq!(
        any_match(&d_attr, r#"p[data-q="a\"b" s]"#, Mode::Resting),
        Match::Yes
    );
    assert_eq!(
        any_match(&d_attr, r#"p[data-q="a\"b" z]"#, Mode::Resting),
        Match::Unknown
    );
    assert_eq!(any_match(&d_attr, "p:is(])", Mode::Resting), Match::Unknown);

    // 4. `:focus { border-left: 3px solid blue }` als gültiger Fokushinweis.
    assert_eq!(
        fokus(
            "a { outline: none } a:focus { border-left: 3px solid blue }",
            r#"<a id="a" href="/">x</a>"#,
            "a",
        ),
        FocusIndicator::Shown
    );

    // 5. `var()`: Nicht-Custom-Property (`var(color, #010203)`) ist unbestimmt,
    //    `var(` innerhalb eines Strings wird nicht ersetzt.
    let d_var = seite(r#"<p id="b">t</p>"#);
    let c_bad_var = kaskade("p { color: var(color, #010203) }");
    assert_eq!(farbe(&c_bad_var, &d_var, "b"), None);
    let c_str = kaskade(r#"p { --x: "var(--fehlt)"; font-family: var(--x) }"#);
    assert_eq!(
        c_str.specified(finde(&d_var, "b"), "font-family"),
        Specified::Set(r#""var(--fehlt)""#.into())
    );

    // 6. `border-top-width`: Prozentwerte sind ungültig (`None`), `rem` nutzt Wurzel-Schriftgröße.
    let d_bw = seite(r#"<p id="p1">t</p><p id="p2">t</p>"#);
    let c_bw = kaskade(
        ":root { font-size: 20px }
         #p1 { border-top: 0.5rem solid red; font-size: clamp(1rem, 2vw, 2rem) }
         #p2 { border-top-style: solid; border-top-width: 50% }",
    );
    assert_eq!(
        c_bw.computed_style(finde(&d_bw, "p1")).border_top_width_px,
        Some(10.0)
    );
    assert_eq!(
        c_bw.computed_style(finde(&d_bw, "p2")).border_top_width_px,
        None
    );

    // 7. `hsl(0.5turn 100% 50%)` und ungültige `color-mix()`-Prozente (> 100%).
    assert_eq!(
        style_cascade::parse_color("hsl(0.5turn 100% 50%)", false),
        Some(rgb(0, 255, 255))
    );
    assert_eq!(
        style_cascade::parse_color("color-mix(in srgb, red 120%, blue)", false),
        None
    );
    assert_eq!(style_cascade::parse_color("rgb(inf 0 0)", false), None);

    // 8. Hex-Escapes in Selektoren schlucken höchstens einen CSS-Leerraum,
    //    kein NBSP (`U+00A0`, CSS Syntax 3 §4.3.7).
    let d_nbsp = seite("<p title=\"A\u{00A0}b\" class=\"A\u{00A0}b\">x</p>");
    assert_eq!(
        any_match(&d_nbsp, "p[title=\"\\41\u{00A0}b\"]", Mode::Resting),
        Match::Yes
    );
    assert_eq!(
        any_match(&d_nbsp, "p.\\41\u{00A0}b", Mode::Resting),
        Match::Yes
    );
    let d_ws = seite("<p title=\"Ab\" data-sp=\"A b\">x</p>");
    assert_eq!(
        any_match(&d_ws, r#"p[title="\41 b"]"#, Mode::Resting),
        Match::Yes
    );
    assert_eq!(
        any_match(&d_ws, "p[title=\"\\41\r\nb\"]", Mode::Resting),
        Match::Yes
    );
    assert_eq!(
        any_match(&d_ws, r#"p[data-sp="\41  b"]"#, Mode::Resting),
        Match::Yes
    );

    // 9. Leere Klammern `()` in `@media` sind `<general-enclosed>` (`Unknown`),
    //    so dass `(min-width: 1px) or ()` bei gültigem erstem Zweig greift.
    let c_mq = kaskade("@media (min-width: 1px) or () { p { color: #123 } }");
    assert_eq!(
        c_mq.specified(finde(&d_var, "b"), "color"),
        Specified::Set("#123".into())
    );
}

#[test]
fn var_expansion_allows_66kb_data_url_within_1mib_limit() {
    let payload = "A".repeat(66 * 1024);
    let css = format!(
        r#"p {{ --i: url("data:image/png;base64,{payload}"); background-image: var(--i) }}"#
    );
    let d = seite(r#"<p id="p">t</p>"#);
    let c = kaskade(&css);
    let imgs = c.generated_images(finde(&d, "p"));
    assert_eq!(imgs.as_ref().map(Vec::len), Some(1));
}

#[test]
fn large_custom_property_cache_stays_fast_and_accurate() {
    use std::fmt::Write as _;

    let mut css = String::from("html {");
    for i in 0..1000 {
        let r = i % 256;
        let g = (i / 256) % 256;
        let _ = write!(css, " --v{i}: rgb({r}, {g}, 1);");
    }
    css.push_str(" }");

    let mut html = String::new();
    for i in 0..200 {
        let _ = write!(html, r#"<p id="p{i}">t</p>"#);
        let _ = write!(css, " #p{i} {{ color: var(--v{i}); }}");
    }
    let d = seite(&html);
    let c = kaskade(&css);

    let start = std::time::Instant::now();
    for i in 0..1000 {
        let p = finde(&d, &format!("p{}", i % 200));
        let expected = format!("rgb({}, {}, 1)", i % 256, (i / 256) % 256);
        assert_eq!(c.specified(p, &format!("--v{i}")), Specified::Set(expected));
    }
    for i in 0..200 {
        assert_eq!(
            farbe(&c, &d, &format!("p{i}")),
            Some(rgb((i % 256) as u8, ((i / 256) % 256) as u8, 1))
        );
    }
    assert!(
        start.elapsed() < std::time::Duration::from_secs(2),
        "1000 custom properties across 200 elements took {:?}",
        start.elapsed()
    );
}
