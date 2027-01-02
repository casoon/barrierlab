//! `name_rendered`: Trenner und Verstecktheit aus dem berechneten Stil.
//!
//! Der Test-Host liest `display` und `visibility` aus `data-display` /
//! `data-visibility`; ohne Angabe ist ein Element `inline`. `data-kein-stil`
//! simuliert ein Element, für das der Host keinen Stil kennt.
//!
//! Erzeugter Text steht in `data-before` und `data-after` (`?`: nicht
//! ermittelbar), abgesetzt mit `data-pseudo-block`, als Alternativtext mit
//! `data-alt`. `data-transform` ist `text-transform` und gilt auch für die
//! Pseudo-Elemente des Elements. Unter `display: none` misst der Host beides nicht.

use a11y_dom::{
    Arena, ArenaNode, ComputedStyle, Document, GeneratedText, Node, PseudoElement, Rect, Rendering,
    TextTransform, ancestors, elements,
};
use accname::{IdIndex, description_rendered, name, name_rendered};

struct Gestylt<'d>(&'d Arena);

impl Document for Gestylt<'_> {
    type N<'a>
        = ArenaNode<'a>
    where
        Self: 'a;

    fn root(&self) -> Self::N<'_> {
        self.0.root()
    }
}

impl Rendering for Gestylt<'_> {
    fn computed_style<'n>(&'n self, node: Self::N<'n>) -> Option<ComputedStyle> {
        if node.has_attr("data-kein-stil") {
            return None;
        }
        Some(ComputedStyle {
            color: None,
            background_color: None,
            font_size_px: None,
            font_weight: None,
            display: Some(node.attr("data-display").unwrap_or("inline").to_string()),
            visibility: Some(
                node.attr("data-visibility")
                    .unwrap_or("visible")
                    .to_string(),
            ),
            ..Default::default()
        })
    }

    fn bounds<'n>(&'n self, _node: Self::N<'n>) -> Option<Rect> {
        None
    }

    fn generated_text<'n>(
        &'n self,
        node: Self::N<'n>,
        pseudo: PseudoElement,
    ) -> Option<GeneratedText> {
        if nicht_dargestellt(node) {
            return None;
        }
        let attribut = match pseudo {
            PseudoElement::Before => "data-before",
            _ => "data-after",
        };
        Some(match node.attr(attribut) {
            None => GeneratedText::Absent,
            Some("?") => GeneratedText::Undetermined,
            Some(text) => {
                let alt = node.has_attr("data-alt");
                let transform = self.text_transform(node).filter(|_| !alt);
                GeneratedText::Text {
                    text: text.to_string(),
                    transform: transform.unwrap_or(TextTransform::None),
                    set_apart: node.has_attr("data-pseudo-block"),
                }
            }
        })
    }

    fn text_transform<'n>(&'n self, node: Self::N<'n>) -> Option<TextTransform> {
        if nicht_dargestellt(node) {
            return None;
        }
        Some(match node.attr("data-transform") {
            None => TextTransform::None,
            Some("uppercase") => TextTransform::Uppercase,
            Some("lowercase") => TextTransform::Lowercase,
            Some(_) => TextTransform::Other,
        })
    }
}

fn nicht_dargestellt(node: ArenaNode<'_>) -> bool {
    std::iter::once(node)
        .chain(ancestors(node))
        .any(|n| n.attr("data-display") == Some("none"))
}

fn finde<'a>(doc: &'a Arena, tag: &str) -> ArenaNode<'a> {
    elements(doc).find(|n| n.local_name() == tag).unwrap()
}

fn gerendert(doc: &Arena, tag: &str) -> Option<String> {
    let host = Gestylt(doc);
    let ids = IdIndex::build(doc.root());
    name_rendered(&host, finde(doc, tag), &ids)
}

/// Ein Element mit Attributen und einem Text.
fn mit(tag: &str, attribute: &[(&str, &str)], text: &str) -> Arena {
    let mut b = Arena::builder().open(tag);
    for (k, v) in attribute {
        b = b.attr(k, v);
    }
    b.text(text).close().build()
}

#[test]
fn erzeugter_text_umschliesst_den_inhalt_ohne_leerzeichen() {
    let inline = [("data-before", "vor"), ("data-after", "nach")];
    let doc = mit("button", &inline, "Text");
    assert_eq!(gerendert(&doc, "button").as_deref(), Some("vorTextnach"));
    // Ohne Darstellung bleibt der Name, wie er ist.
    let ids = IdIndex::build(doc.root());
    assert_eq!(name(finde(&doc, "button"), &ids).as_deref(), Some("Text"));

    let leer = Arena::builder()
        .open("button")
        .attr("data-before", "Schließen")
        .attr("title", "Fenster")
        .close()
        .build();
    assert_eq!(gerendert(&leer, "button").as_deref(), Some("Schließen"));
}

#[test]
fn nicht_inline_gesetztes_pseudo_element_wird_abgesetzt() {
    let block = [
        ("data-before", "vor"),
        ("data-after", "nach"),
        ("data-pseudo-block", ""),
    ];
    let doc = mit("button", &block, "Text");
    assert_eq!(gerendert(&doc, "button").as_deref(), Some("vor Text nach"));
}

#[test]
fn nicht_ermittelbarer_text_wird_nicht_erfunden() {
    let doc = mit("button", &[("data-before", "?")], "Text");
    assert_eq!(gerendert(&doc, "button").as_deref(), Some("Text"));
    // Der Rückfall auf `title` bleibt.
    let leer = mit(
        "button",
        &[("data-before", "?"), ("data-after", " "), ("title", "Zu")],
        "",
    );
    assert_eq!(gerendert(&leer, "button").as_deref(), Some("Zu"));
}

#[test]
fn aria_label_und_rollen_ohne_namen_lassen_erzeugten_text_aus() {
    let doc = mit(
        "button",
        &[
            ("aria-label", "Zu"),
            ("data-before", "x"),
            ("data-transform", "uppercase"),
        ],
        "Text",
    );
    assert_eq!(gerendert(&doc, "button").as_deref(), Some("Zu"));
    let doc = mit("p", &[("data-before", "x")], "Text");
    assert_eq!(gerendert(&doc, "p"), None);
}

#[test]
fn label_legende_und_beschreibung_tragen_erzeugten_text() {
    let doc = Arena::builder()
        .open("form")
        .open("fieldset")
        .open("legend")
        .attr("data-before", "1. ")
        .open("span")
        .attr("data-transform", "uppercase")
        .attr("data-after", "!")
        .text("Daten")
        .close()
        .attr("data-after", ":")
        .close()
        .open("label")
        .attr("for", "f")
        .attr("id", "l")
        .attr("data-after", " *")
        .text("Name")
        .close()
        .open("input")
        .attr("id", "f")
        .attr("aria-describedby", "l")
        .close()
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "input").as_deref(), Some("Name *"));
    assert_eq!(gerendert(&doc, "fieldset").as_deref(), Some("1. DATEN!:"));
    let ids = IdIndex::build(doc.root());
    assert_eq!(
        description_rendered(&Gestylt(&doc), finde(&doc, "input"), &ids).as_deref(),
        Some("Name *")
    );
}

#[test]
fn versteckter_verweis_liefert_den_quelltext() {
    // Unter `display: none` wird weder umgewandelt noch etwas erzeugt.
    let baum = |display: &str| {
        Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "l")
            .attr("data-display", display)
            .attr("data-before", "x ")
            .attr("data-transform", "uppercase")
            .text("Suche")
            .close()
            .open("input")
            .attr("aria-labelledby", "l")
            .close()
            .close()
            .build()
    };
    assert_eq!(gerendert(&baum("none"), "input").as_deref(), Some("Suche"));
    assert_eq!(
        gerendert(&baum("inline"), "input").as_deref(),
        Some("X SUCHE")
    );
}

#[test]
fn text_transform_wandelt_nur_wo_das_ergebnis_sicher_ist() {
    let fall = |wert: &str, lang: &str, text: &str| {
        let doc = mit("h1", &[("data-transform", wert), ("lang", lang)], text);
        gerendert(&doc, "h1").unwrap()
    };
    assert_eq!(fall("uppercase", "de", "Straße über"), "STRASSE ÜBER");
    assert_eq!(fall("lowercase", "en", "CALL Us"), "call us");
    assert_eq!(fall("uppercase", "", "Call us"), "CALL US");
    // Eigene Regeln der Sprache, andere Werte und Σ: unverändert.
    assert_eq!(fall("uppercase", "tr-TR", "izmir"), "izmir");
    assert_eq!(fall("uppercase", "EL", "άλφα"), "άλφα");
    assert_eq!(fall("lowercase", "", "ΟΔΟΣ"), "ΟΔΟΣ");
    assert_eq!(fall("capitalize", "en", "call us"), "call us");
}

#[test]
fn die_naechste_sprachangabe_gilt() {
    let doc = Arena::builder()
        .open("div")
        .attr("lang", "tr")
        .open("h1")
        .attr("data-transform", "uppercase")
        .text("izmir ")
        .open("span")
        .attr("lang", "en")
        .attr("data-transform", "uppercase")
        .text("city")
        .close()
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "h1").as_deref(), Some("izmir CITY"));
}

#[test]
fn alternativtext_wird_nicht_umgewandelt() {
    let doc = mit(
        "button",
        &[
            ("data-before", "weiter "),
            ("data-alt", ""),
            ("data-transform", "uppercase"),
        ],
        "Text",
    );
    assert_eq!(gerendert(&doc, "button").as_deref(), Some("weiter TEXT"));
}

#[test]
fn inline_elemente_schliessen_direkt_an() {
    // Korpusfälle aus auditmysite; Chrome: „EU-Arktis", „Rechenpower".
    let abbr = Arena::builder()
        .open("a")
        .attr("href", "/")
        .open("abbr")
        .text("EU")
        .close()
        .text("-Arktis")
        .close()
        .build();
    assert_eq!(gerendert(&abbr, "a").as_deref(), Some("EU-Arktis"));

    let span = Arena::builder()
        .open("a")
        .attr("href", "/")
        .text("Rechen")
        .open("span")
        .text("power")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&span, "a").as_deref(), Some("Rechenpower"));
}

#[test]
fn block_spans_bleiben_getrennt() {
    // Der Fall, an dem die Tag-Regel aus 0.11.1 scheiterte.
    let doc = Arena::builder()
        .open("a")
        .attr("href", "/")
        .open("span")
        .attr("data-display", "block")
        .text("Cloud & Hosting")
        .close()
        .open("span")
        .attr("data-display", "block")
        .text("Edge-Hosting")
        .close()
        .close()
        .build();
    assert_eq!(
        gerendert(&doc, "a").as_deref(),
        Some("Cloud & Hosting Edge-Hosting")
    );
}

#[test]
fn inline_block_wird_abgesetzt() {
    // WPT comp_name_from_content: „for each child (display:inline-block)".
    let doc = Arena::builder()
        .open("a")
        .attr("href", "/")
        .open("span")
        .attr("data-display", "inline-block")
        .text("one")
        .close()
        .open("span")
        .attr("data-display", "inline-block")
        .text("two")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "a").as_deref(), Some("one two"));
}

#[test]
fn ersetzte_elemente_bleiben_abgesetzt() {
    let doc = Arena::builder()
        .open("a")
        .attr("href", "/")
        .text("Foto")
        .open("img")
        .attr("alt", "Logo")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "a").as_deref(), Some("Foto Logo"));
}

#[test]
fn ohne_stil_fuer_ein_element_gilt_der_rueckfall() {
    let doc = Arena::builder()
        .open("a")
        .attr("href", "/")
        .text("Rechen")
        .open("span")
        .attr("data-kein-stil", "")
        .text("power")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "a").as_deref(), Some("Rechen power"));
}

#[test]
fn label_mit_inline_stern_bleibt_zusammen() {
    let doc = Arena::builder()
        .open("form")
        .attr("data-display", "block")
        .open("label")
        .attr("for", "f")
        .text("abholen")
        .open("span")
        .text("*")
        .close()
        .close()
        .open("input")
        .attr("type", "checkbox")
        .attr("id", "f")
        .attr("data-display", "inline-block")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "input").as_deref(), Some("abholen*"));
}

#[test]
fn per_css_versteckter_inhalt_zaehlt_nicht() {
    let none = Arena::builder()
        .open("button")
        .text("Senden")
        .open("span")
        .attr("data-display", "none")
        .text(" (Formular)")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&none, "button").as_deref(), Some("Senden"));

    let hidden = Arena::builder()
        .open("button")
        .text("Senden")
        .open("span")
        .attr("data-visibility", "hidden")
        .text(" (Formular)")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&hidden, "button").as_deref(), Some("Senden"));
}

#[test]
fn per_verweis_zaehlt_auch_versteckter_text() {
    // 2A: ausdrücklich per aria-labelledby herangezogen, zählt er trotzdem.
    let doc = Arena::builder()
        .open("div")
        .attr("data-display", "block")
        .open("span")
        .attr("id", "l")
        .attr("data-display", "none")
        .text("Suche")
        .close()
        .open("input")
        .attr("aria-labelledby", "l")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "input").as_deref(), Some("Suche"));
}

#[test]
fn knoten_unter_verstecktem_vorfahren_hat_keinen_namen() {
    let doc = Arena::builder()
        .open("nav")
        .attr("data-display", "none")
        .open("a")
        .attr("href", "/")
        .text("Start")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "a"), None);
    // Ohne Stil bleibt es beim Namen — die Verstecktheit ist nicht erkennbar.
    let ids = IdIndex::build(doc.root());
    assert_eq!(name(finde(&doc, "a"), &ids).as_deref(), Some("Start"));
}

#[test]
fn zeilenumbruch_trennt() {
    let doc = Arena::builder()
        .open("h2")
        .text("Austauschbar.")
        .open("br")
        .close()
        .open("span")
        .text("Oder unverwechselbar.")
        .close()
        .close()
        .build();
    assert_eq!(
        gerendert(&doc, "h2").as_deref(),
        Some("Austauschbar. Oder unverwechselbar.")
    );
}

/// Ein Label mit `display: none` benennt nichts — Chrome gibt dem Feld dann
/// den Namen `""` (per CDP nachgemessen auf barrierlab.eu/experience/, wo ein
/// Schalter die Labels ausblendet).
#[test]
fn nicht_dargestelltes_label_benennt_nicht() {
    let doc = Arena::builder()
        .open("form")
        .open("label")
        .attr("for", "e")
        .attr("data-display", "none")
        .text("E-Mail")
        .close()
        .open("input")
        .attr("id", "e")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "input"), None);

    // Ohne Stil ist die Verstecktheit nicht erkennbar; das Label zählt.
    let ids = IdIndex::build(doc.root());
    assert_eq!(name(finde(&doc, "input"), &ids).as_deref(), Some("E-Mail"));
}

/// Per `aria-labelledby` zählt versteckter Inhalt weiterhin.
#[test]
fn verstecktes_label_zaehlt_ueber_labelledby() {
    let doc = Arena::builder()
        .open("form")
        .open("label")
        .attr("id", "l")
        .attr("data-display", "none")
        .text("E-Mail")
        .close()
        .open("input")
        .attr("aria-labelledby", "l")
        .close()
        .close()
        .build();
    assert_eq!(gerendert(&doc, "input").as_deref(), Some("E-Mail"));
}
