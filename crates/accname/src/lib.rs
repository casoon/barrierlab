//! WAI-ARIA Accessible Name and Description Computation, generic over the
//! document model from [`a11y_dom`].
//!
//! An implementation of
//! [Accessible Name and Description Computation 1.2](https://w3c.github.io/accname/)
//! and the naming rules of
//! [HTML-AAM 1.0](https://www.w3.org/TR/html-aam-1.0/). Written against the
//! specification, not against an existing implementation. The step numbers in the
//! source (2A to 2I) follow the lettering of accname 1.1; 1.2 letters three of
//! these steps differently: aria-label is 2C in the source and 2D in 1.2, the
//! host language label 2D and 2E, the embedded control 2E and 2C.
//!
//! # Why this cannot be done in passing
//!
//! An approximation of "subtree text plus `aria-label`" is wrong in exactly the
//! cases where it matters: `aria-labelledby` resolves chains of references and may
//! pull in nodes that are otherwise hidden; an embedded control contributes its
//! *value* within a recursion, not its label; and for roles such as `generic` or
//! `paragraph` a name is simply forbidden.
//!
//! ```
//! use a11y_dom::{elements, Arena, Document, Node};
//! use accname::{name, IdIndex};
//!
//! let doc = Arena::builder()
//!     .open("form")
//!         .open("span").attr("id", "l").text("Vorname").close()
//!         .open("input").attr("id", "v").attr("aria-labelledby", "l").close()
//!     .close()
//!     .build();
//!
//! let ids = IdIndex::build(doc.root());
//! let feld = elements(&doc).find(|n| n.local_name() == "input").unwrap();
//! assert_eq!(name(feld, &ids).as_deref(), Some("Vorname"));
//! ```
//!
//! # Limit without rendering
//!
//! Step 2A of the specification excludes hidden nodes. Without rendering data only
//! `aria-hidden="true"` and the `hidden` attribute can be detected, not
//! `display: none` or `visibility: hidden`. The same goes for the separator in the
//! content walk: without layout every child is set apart by a space, an inline
//! element too (`<abbr>EU</abbr>-Arktis` yields "EU -Arktis").
//!
//! A host with [`a11y_dom::Rendering`] calls [`name_rendered`] instead: there,
//! elements with `display: inline` attach directly, and nodes hidden by style are
//! dropped. If the host measures them, the text of `::before`/`::after` and
//! `text-transform` count as well.

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

mod index;
mod name;
mod role;

pub use index::IdIndex;
pub use name::{description, description_rendered, name, name_rendered};
pub use role::{allows_name_from_content, implicit, name_is_prohibited, role};

#[cfg(test)]
mod tests {
    use super::*;
    use a11y_dom::{Arena, ArenaNode, Document, Node, elements};

    fn finde<'a>(doc: &'a Arena, tag: &str) -> ArenaNode<'a> {
        elements(doc).find(|n| n.local_name() == tag).unwrap()
    }

    fn mit_id<'a>(doc: &'a Arena, id: &str) -> ArenaNode<'a> {
        elements(doc).find(|n| n.attr("id") == Some(id)).unwrap()
    }

    // --- Step 2B: aria-labelledby ---------------------------------------

    #[test]
    fn labelledby_gewinnt_gegen_alles_andere() {
        let doc = Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "l")
            .text("Aus dem Verweis")
            .close()
            .open("button")
            .attr("aria-labelledby", "l")
            .attr("aria-label", "Aus aria-label")
            .attr("title", "Aus title")
            .text("Aus dem Inhalt")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Aus dem Verweis")
        );
    }

    #[test]
    fn labelledby_setzt_mehrere_verweise_zusammen() {
        let doc = Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "a")
            .text("Datei")
            .close()
            .open("span")
            .attr("id", "b")
            .text("löschen")
            .close()
            .open("button")
            .attr("aria-labelledby", "a b")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Datei löschen")
        );
    }

    #[test]
    fn labelledby_zieht_auch_versteckte_knoten_heran() {
        // Step 2A makes an exception for explicit references.
        let doc = Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "l")
            .attr("hidden", "")
            .text("Versteckt, aber gemeint")
            .close()
            .open("button")
            .attr("aria-labelledby", "l")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Versteckt, aber gemeint")
        );
    }

    #[test]
    fn labelledby_ring_endet_statt_zu_haengen() {
        let doc = Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "a")
            .attr("aria-labelledby", "b")
            .close()
            .open("span")
            .attr("id", "b")
            .attr("aria-labelledby", "a")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        // Must not run into an endless loop.
        assert!(name(mit_id(&doc, "a"), &ids).is_none());
    }

    #[test]
    fn labelledby_auf_fehlende_id_faellt_zurueck() {
        let doc = Arena::builder()
            .open("button")
            .attr("aria-labelledby", "gibtsnicht")
            .attr("aria-label", "Rückfall")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Rückfall")
        );
    }

    // --- Step 2C: aria-label --------------------------------------------

    #[test]
    fn aria_label_gewinnt_gegen_inhalt() {
        let doc = Arena::builder()
            .open("button")
            .attr("aria-label", "Schließen")
            .text("X")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Schließen")
        );
    }

    #[test]
    fn leeres_aria_label_wird_uebergangen() {
        let doc = Arena::builder()
            .open("button")
            .attr("aria-label", "   ")
            .text("Senden")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "button"), &ids).as_deref(), Some("Senden"));
    }

    // --- Step 2D: HTML text alternatives ---------------------------------

    #[test]
    fn bild_nutzt_alt() {
        let doc = Arena::builder()
            .open("img")
            .attr("src", "h.png")
            .attr("alt", "Ein Hund")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "img"), &ids).as_deref(), Some("Ein Hund"));
    }

    #[test]
    fn label_ueber_for_attribut() {
        let doc = Arena::builder()
            .open("form")
            .open("label")
            .attr("for", "v")
            .text("Vorname")
            .close()
            .open("input")
            .attr("id", "v")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "input"), &ids).as_deref(), Some("Vorname"));
    }

    #[test]
    fn umschliessendes_label_ohne_den_eigenen_wert() {
        let doc = Arena::builder()
            .open("label")
            .text("Suche")
            .open("input")
            .attr("value", "Katzen")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        // The value of the field must not flow back into its own label.
        assert_eq!(name(finde(&doc, "input"), &ids).as_deref(), Some("Suche"));
    }

    #[test]
    fn submit_hat_einen_vorgabenamen() {
        let doc = Arena::builder()
            .open("input")
            .attr("type", "submit")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "input"), &ids).as_deref(), Some("Submit"));
    }

    #[test]
    fn fieldset_nutzt_legend_table_nutzt_caption() {
        let doc = Arena::builder()
            .open("div")
            .open("fieldset")
            .open("legend")
            .text("Anschrift")
            .close()
            .close()
            .open("table")
            .open("caption")
            .text("Umsätze")
            .close()
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "fieldset"), &ids).as_deref(),
            Some("Anschrift")
        );
        assert_eq!(name(finde(&doc, "table"), &ids).as_deref(), Some("Umsätze"));
    }

    #[test]
    fn svg_nutzt_sein_title_kind() {
        let doc = Arena::builder()
            .open("svg")
            .open("title")
            .text("Logo")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "svg"), &ids).as_deref(), Some("Logo"));
    }

    // --- Step 2F: name from content --------------------------------------

    #[test]
    fn inhalt_wird_verschachtelt_zusammengesetzt() {
        let doc = Arena::builder()
            .open("a")
            .attr("href", "/x")
            .text("Zum ")
            .open("strong")
            .text("Bericht")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "a"), &ids).as_deref(), Some("Zum Bericht"));
    }

    fn link_name(doc: &Arena) -> Option<String> {
        let ids = IdIndex::build(doc.root());
        name(finde(doc, "a"), &ids)
    }

    #[test]
    fn spans_bleiben_ohne_stile_getrennt() {
        // Without a computed `display` every child is set apart: on real pages
        // such `<span>`s are often block elements (0.11.1 glued them
        // together: "Cloud & HostingEdge-Hosting").
        let doc = Arena::builder()
            .open("a")
            .attr("href", "/")
            .open("span")
            .text("Cloud & Hosting")
            .close()
            .open("span")
            .text("Edge-Hosting")
            .close()
            .close()
            .build();
        assert_eq!(
            link_name(&doc).as_deref(),
            Some("Cloud & Hosting Edge-Hosting")
        );
    }

    #[test]
    fn block_elemente_bleiben_getrennt() {
        // WPT: "for each child (display:block)" yields "one two three".
        let doc = Arena::builder()
            .open("a")
            .attr("href", "/")
            .open("div")
            .text("one")
            .close()
            .open("p")
            .text("two")
            .close()
            .text("three")
            .close()
            .build();
        assert_eq!(link_name(&doc).as_deref(), Some("one two three"));
    }

    #[test]
    fn block_elemente_im_label_bleiben_getrennt() {
        let doc = Arena::builder()
            .open("form")
            .open("label")
            .attr("for", "f")
            .open("div")
            .text("Straße")
            .close()
            .open("div")
            .text("Hausnummer")
            .close()
            .close()
            .open("input")
            .attr("id", "f")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "input"), &ids).as_deref(),
            Some("Straße Hausnummer")
        );
    }

    #[test]
    fn bild_im_link_steuert_sein_alt_bei() {
        let doc = Arena::builder()
            .open("a")
            .attr("href", "/")
            .open("img")
            .attr("src", "l.png")
            .attr("alt", "Startseite")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "a"), &ids).as_deref(), Some("Startseite"));
    }

    #[test]
    fn versteckter_inhalt_zaehlt_nicht_mit() {
        let doc = Arena::builder()
            .open("button")
            .text("Sichtbar")
            .open("span")
            .attr("aria-hidden", "true")
            .text("Versteckt")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Sichtbar")
        );
    }

    #[test]
    fn div_bekommt_keinen_namen_aus_seinem_inhalt() {
        // generic does not allow a name from content.
        let doc = Arena::builder()
            .open("div")
            .text("Nur Text")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert!(name(finde(&doc, "div"), &ids).is_none());
    }

    #[test]
    fn dt_bekommt_keinen_namen_aus_seinem_inhalt() {
        // Role `term`: "name from content" neither in ARIA 1.2 nor in 1.3, and
        // explicitly "name prohibited" in 1.3. Chrome names `<dt>` from its
        // content: a Chrome deviation, not an error here.
        let doc = Arena::builder()
            .open("dl")
            .open("dt")
            .text("Begriff")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        let dt = finde(&doc, "dt");
        assert_eq!(role(dt), Some("term"));
        assert_eq!(name(dt, &ids), None);
    }

    #[test]
    fn rollen_mit_namensverbot_ignorieren_aria_label() {
        let doc = Arena::builder()
            .open("p")
            .attr("aria-label", "Verboten")
            .text("Absatz")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert!(name(finde(&doc, "p"), &ids).is_none());
    }

    // --- Step 2E: embedded controls --------------------------------------

    #[test]
    fn eingebettetes_textfeld_steuert_seinen_wert_bei() {
        let doc = Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "l")
            .text("Ich möchte")
            .open("input")
            .attr("type", "text")
            .attr("value", "drei")
            .close()
            .text("Stück")
            .close()
            .open("button")
            .attr("aria-labelledby", "l")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Ich möchte drei Stück")
        );
    }

    // --- Step 2I and flattening -------------------------------------------

    #[test]
    fn title_ist_die_letzte_rueckfallebene() {
        let doc = Arena::builder()
            .open("a")
            .attr("href", "/x")
            .attr("title", "Mehr erfahren")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "a"), &ids).as_deref(),
            Some("Mehr erfahren")
        );
    }

    #[test]
    fn whitespace_wird_zusammengefasst() {
        let doc = Arena::builder()
            .open("button")
            .text("  Mehr \n\t  erfahren  ")
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(
            name(finde(&doc, "button"), &ids).as_deref(),
            Some("Mehr erfahren")
        );
    }

    #[test]
    fn ohne_jede_quelle_gibt_es_keinen_namen() {
        let doc = Arena::builder().open("button").close().build();
        let ids = IdIndex::build(doc.root());
        assert!(name(finde(&doc, "button"), &ids).is_none());
    }

    // --- Description -----------------------------------------------------

    #[test]
    fn beschreibung_ueber_describedby() {
        let doc = Arena::builder()
            .open("div")
            .open("p")
            .attr("id", "h")
            .text("Mindestens acht Zeichen")
            .close()
            .open("input")
            .attr("id", "p")
            .attr("aria-label", "Passwort")
            .attr("aria-describedby", "h")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        let feld = finde(&doc, "input");
        assert_eq!(name(feld, &ids).as_deref(), Some("Passwort"));
        assert_eq!(
            description(feld, &ids).as_deref(),
            Some("Mindestens acht Zeichen")
        );
    }

    #[test]
    fn title_ist_nur_beschreibung_wenn_der_name_woanders_herkommt() {
        let doc = Arena::builder()
            .open("div")
            .open("a")
            .attr("id", "eins")
            .attr("href", "/x")
            .attr("title", "Nur title")
            .close()
            .open("a")
            .attr("id", "zwei")
            .attr("href", "/y")
            .attr("aria-label", "Bericht")
            .attr("title", "Zusatzinfo")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        // First link: title provides the name, so there is no description.
        assert!(description(mit_id(&doc, "eins"), &ids).is_none());
        // Second link: the name comes from aria-label, title becomes the description.
        assert_eq!(
            description(mit_id(&doc, "zwei"), &ids).as_deref(),
            Some("Zusatzinfo")
        );
    }

    // --- Roles -----------------------------------------------------------

    #[test]
    fn implizite_rollen() {
        let doc = Arena::builder()
            .open("div")
            .open("a")
            .attr("href", "/")
            .close()
            .open("a")
            .close()
            .open("h2")
            .close()
            .open("img")
            .attr("alt", "")
            .close()
            .open("img")
            .attr("alt", "x")
            .close()
            .close()
            .build();
        let mut rollen = elements(&doc).map(role);
        assert_eq!(rollen.next(), Some(Some("generic"))); // div
        assert_eq!(rollen.next(), Some(Some("link"))); // a[href]
        assert_eq!(rollen.next(), Some(Some("generic"))); // a without href
        assert_eq!(rollen.next(), Some(Some("heading"))); // h2
        assert_eq!(rollen.next(), Some(Some("presentation"))); // img alt=""
        assert_eq!(rollen.next(), Some(Some("img"))); // img with alt
    }

    #[test]
    fn input_rollen_haengen_am_typ() {
        for (ty, erwartet) in [
            ("text", Some("textbox")),
            ("search", Some("searchbox")),
            ("checkbox", Some("checkbox")),
            ("radio", Some("radio")),
            ("range", Some("slider")),
            ("number", Some("spinbutton")),
            ("submit", Some("button")),
            ("password", None),
            ("hidden", None),
        ] {
            let doc = Arena::builder()
                .open("input")
                .attr("type", ty)
                .close()
                .build();
            assert_eq!(role(finde(&doc, "input")), erwartet, "type={ty}");
        }
    }

    #[test]
    fn explizite_rolle_gewinnt_ungueltige_nicht() {
        let doc = Arena::builder()
            .open("div")
            .open("div")
            .attr("role", "button")
            .close()
            .open("div")
            .attr("role", "buton")
            .close()
            .open("div")
            .attr("role", "buton button")
            .close()
            .close()
            .build();
        let mut r = elements(&doc).skip(1).map(role);
        assert_eq!(r.next(), Some(Some("button")));
        // Invalid: falls back to the implicit role.
        assert_eq!(r.next(), Some(Some("generic")));
        // Fallback list: the first valid one wins.
        assert_eq!(r.next(), Some(Some("button")));
    }

    #[test]
    fn header_ist_nur_ausserhalb_von_sektionen_eine_landmark() {
        let doc = Arena::builder()
            .open("body")
            .open("header")
            .attr("id", "oben")
            .close()
            .open("article")
            .open("header")
            .attr("id", "innen")
            .close()
            .close()
            .close()
            .build();
        assert_eq!(role(mit_id(&doc, "oben")), Some("banner"));
        assert_eq!(role(mit_id(&doc, "innen")), Some("generic"));
    }

    #[test]
    fn section_ist_nur_benannt_eine_region() {
        let doc = Arena::builder()
            .open("body")
            .open("section")
            .attr("id", "ohne")
            .close()
            .open("section")
            .attr("id", "mit")
            .attr("aria-label", "Zahlen")
            .close()
            .close()
            .build();
        assert_eq!(role(mit_id(&doc, "ohne")), Some("generic"));
        assert_eq!(role(mit_id(&doc, "mit")), Some("region"));
    }

    #[test]
    fn labelledby_zieht_nachkommen_eines_versteckten_ziels_heran() {
        // <span id=l hidden><b>Nested</b></span><input aria-labelledby=l>
        let doc = Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "l")
            .attr("hidden", "")
            .open("b")
            .text("Nested")
            .close()
            .close()
            .open("input")
            .attr("aria-labelledby", "l")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "input"), &ids).as_deref(), Some("Nested"));
    }

    #[test]
    fn labelledby_versteckte_wurzel_gilt_nicht_fuer_geschwister() {
        // The flag belongs to the subtree of the target: the second target is
        // visible, but its hidden child stays out.
        let doc = Arena::builder()
            .open("div")
            .open("span")
            .attr("id", "a")
            .attr("hidden", "")
            .open("b")
            .text("A")
            .close()
            .close()
            .open("span")
            .attr("id", "b")
            .text("B")
            .open("i")
            .attr("hidden", "")
            .text("X")
            .close()
            .close()
            .open("input")
            .attr("aria-labelledby", "a b")
            .close()
            .close()
            .build();
        let ids = IdIndex::build(doc.root());
        assert_eq!(name(finde(&doc, "input"), &ids).as_deref(), Some("A B"));
    }

    /// Regression #423: 20,000 nested `<span>` elements inside `<button>` must
    /// not overflow a 2 MiB stack.
    #[test]
    fn deeply_nested_button_name_does_not_overflow_stack() {
        let handle = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let mut b = Arena::builder().open("button");
                for _ in 0..20_000 {
                    b = b.open("span");
                }
                b = b.text("Click");
                for _ in 0..20_000 {
                    b = b.close();
                }
                let doc = b.close().build();
                let ids = IdIndex::build(doc.root());
                assert_eq!(name(finde(&doc, "button"), &ids).as_deref(), Some("Click"));
            })
            .expect("spawn thread");
        handle.join().expect("should not overflow 2 MiB stack");
    }
}
