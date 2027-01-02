//! Die WASM-Grenze von LiveAudit.
//!
//! Dieses Crate enthält **keinen eigenen Regelbestand**. Es bindet `a11y-dom`,
//! `a11y-rules`, `accname` und `a11y-report` aus
//! [a11y-core](https://github.com/casoon/a11y-core) ein und stellt nur zweierlei
//! bereit: den Arena-Adapter über den Baum, den der Collector liefert, und die
//! `wasm-bindgen`-Grenze darüber. Fehlt eine Regel, gehört sie nach
//! `a11y-rules` — eine Regel hier zu duplizieren bräche die Zusicherung, dass
//! ein Befund über alle drei Oberflächen gleich heißt.

#![forbid(unsafe_code)]

mod arena;
#[cfg(all(test, feature = "probes"))]
mod probe_rules;
#[cfg_attr(not(feature = "probes"), allow(dead_code))]
mod probes;
mod rendering;
mod semantics;
#[cfg(test)]
mod testing;

use wasm_bindgen::prelude::*;

pub use arena::{Arena, ArenaNode};
pub use probes::{
    GENERATED_SET_APART, GENERATED_TEXT, GENERATED_TRANSFORM_SHIFT, GENERATED_UNDETERMINED,
    PASTE_CANCELLED, PASTE_INSERTED, ProbeColumns, SPACING_AFTER, SPACING_BEFORE, Sparse,
};
pub use rendering::{LAYOUT_VERSION, LayoutColumns, RenderArena, RenderingColumns};
pub use semantics::SemanticArena;

#[wasm_bindgen(typescript_custom_section)]
const _REPORT_TS: &str = include_str!("report.d.ts");

/// Ein Scan: die Arena eines Dokuments, über die der Regelbestand läuft.
///
/// Die Arena wird einmal je Scan aufgebaut und gehalten. Der `IdIndex` für die
/// Namensauflösung entsteht in [`SemanticArena`] ebenfalls einmal je Lauf.
#[wasm_bindgen]
pub struct Scan {
    arena: Arena,
    /// Tier 3, wenn der Collector den zweiten Durchgang gefahren hat. Fehlt er,
    /// laufen die Kontrastregeln nicht — und werden als solche vermerkt, nicht
    /// uebergangen.
    rendering: Option<RenderingColumns>,
    /// Layout und Geometrie für die heuristischen Regeln. Fehlen sie, melden
    /// diese Regeln nichts.
    layout: Option<LayoutColumns>,
    /// Messungen an der laufenden Seite, je Spalte optional. Eine fehlende
    /// Spalte ist „nicht gemessen"; die Regel dazu steht als nicht gelaufen im
    /// Bericht.
    #[cfg(feature = "probes")]
    probes: ProbeColumns,
}

/// Der Fehler an der JS-Grenze: ein `Error` mit Angabe der Spalte.
fn invalid(what: &str, msg: String) -> JsValue {
    JsValue::from(JsError::new(&format!("invalid {what} columns: {msg}")))
}

#[wasm_bindgen]
impl Scan {
    /// Baut die Arena aus den Spalten des Collectors.
    ///
    /// `tag_dict` und `attr_dict` sind die internierten Namen, mit `\u{1}`
    /// verbunden — ein Zeichen, das in Tag- und Attributnamen nicht vorkommt.
    ///
    /// Wirft einen `Error`, wenn die Spalten einander widersprechen (Längen,
    /// Indizes, Bereiche) — siehe `arena::validate_columns`.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tag: Vec<u32>,
        parent: Vec<i32>,
        text_off: Vec<u32>,
        text_len: Vec<u32>,
        attr_start: Vec<u32>,
        attr_name: Vec<u32>,
        attr_val_off: Vec<u32>,
        attr_val_len: Vec<u32>,
        blob: Vec<u8>,
        tag_dict: String,
        attr_dict: String,
    ) -> Result<Scan, JsValue> {
        let split = |s: String| -> Vec<String> {
            if s.is_empty() {
                Vec::new()
            } else {
                s.split('\u{1}').map(str::to_string).collect()
            }
        };
        let arena = Arena::from_columns(
            &tag,
            &parent,
            &text_off,
            &text_len,
            &attr_start,
            attr_name,
            attr_val_off,
            attr_val_len,
            blob,
            split(tag_dict),
            split(attr_dict),
        )
        .map_err(|msg| JsValue::from(JsError::new(&format!("invalid arena columns: {msg}"))))?;
        Ok(Scan {
            rendering: None,
            layout: None,
            #[cfg(feature = "probes")]
            probes: ProbeColumns::default(),
            arena,
        })
    }

    /// Wie viele Knoten die Arena trägt. Der Collector vergleicht das gegen
    /// seine eigene Zählung.
    #[wasm_bindgen(getter, js_name = nodeCount)]
    pub fn node_count(&self) -> u32 {
        self.arena.len() as u32
    }

    /// Nimmt die Tier-3-Spalten entgegen, die der Collector in einem eigenen
    /// Durchgang gesammelt hat.
    ///
    /// Getrennt vom Konstruktor, weil der Durchgang teuer ist und nicht zu
    /// jedem Scan gehört — siehe `packages/browser/src/rendering.ts`. Ohne ihn
    /// bleibt der Scan auf Tier 2.
    ///
    /// `flags`: Bit 0 = `display: none`, Bit 1 = `visibility: hidden`, Bit 2 =
    /// Stil erfasst, Bit 3 = optisch verborgen (`.sr-only`-Muster); Text darin
    /// bekommt keinen Kontrastbefund. Bit 4 = `display: inline`, Bit 5 =
    /// `display: contents`; ohne die beiden gilt ein dargestelltes Element als
    /// `block`. Bits 6 und 7 = `text-transform`: 0 `none` oder nicht gemessen,
    /// 1 `uppercase`, 2 `lowercase`, 3 ein anderer Wert; unter `display: none`
    /// immer 0.
    #[wasm_bindgen(js_name = withRendering)]
    pub fn with_rendering(
        &mut self,
        color: Vec<u32>,
        background: Vec<u32>,
        font_size_px: Vec<f32>,
        font_weight: Vec<u16>,
        flags: Vec<u8>,
    ) -> Result<(), JsValue> {
        rendering::check_rendering(
            self.arena.len(),
            &color,
            &background,
            &font_size_px,
            &font_weight,
            &flags,
        )
        .map_err(|msg| invalid("rendering", msg))?;
        self.rendering = Some(RenderingColumns {
            color,
            background,
            font_size_px,
            font_weight,
            flags,
        });
        Ok(())
    }

    /// Lässt den Regelbestand über der Arena laufen.
    ///
    /// Der Host bedient Tier 2 immer, weil `accname` Rolle und Accessible Name
    /// über der Arena berechnet. Tier 3 nur, wenn `withRendering` gerufen
    /// wurde. Regeln oberhalb des verfügbaren Tiers vermerkt der Bericht als
    /// nicht gelaufen; sie erscheinen nie als bestanden.
    /// Layout und Geometrie für die heuristischen Regeln. Nur zusammen mit
    /// [`Scan::with_rendering`] wirksam. `bounds` hält vier Werte je Knoten.
    ///
    /// `version` ist die Formatversion der Spalten (derzeit `1`: `flags` als
    /// `u16`, Bits 0 bis 7 belegt, 8 bis 15 reserviert). Eine andere Version
    /// oder ein gesetztes reserviertes Bit wirft einen `Error`; die Spalten
    /// werden dann nicht übernommen.
    #[wasm_bindgen(js_name = withLayout)]
    pub fn with_layout(
        &mut self,
        version: u32,
        flags: Vec<u16>,
        order: Vec<i32>,
        min_width_px: Vec<f32>,
        bounds: Vec<f32>,
    ) -> Result<(), JsValue> {
        rendering::check_layout(version, &flags).map_err(|msg| invalid("layout", msg))?;
        let n = self.arena.len();
        if flags.len() != n
            || order.len() != n
            || min_width_px.len() != n
            || bounds.len() != n.saturating_mul(4)
        {
            return Err(invalid("layout", "column length mismatch".into()));
        }
        self.layout = Some(LayoutColumns {
            flags,
            order,
            min_width_px,
            bounds,
        });
        Ok(())
    }

    /// Der Baumbereich je Knoten, damit ID-Verweise (`aria-labelledby`,
    /// `label[for]`, …) nur Ziele im eigenen Bereich treffen.
    ///
    /// `scopes` hat einen Eintrag je Knoten: `0` ist das Dokument, jede andere
    /// Zahl eine Shadow Root (je Dokument eindeutig, vom Collector gewählt).
    /// Per `<slot>` eingesetzte Knoten tragen den Bereich des äußeren Baums.
    /// Ohne diesen Aufruf liegen alle Knoten im Dokument. Wirft einen `Error`,
    /// wenn die Länge nicht zur Arena passt oder ein Wert außerhalb liegt.
    #[wasm_bindgen(js_name = withScopes)]
    pub fn with_scopes(&mut self, scopes: Vec<u32>) -> Result<(), JsValue> {
        self.arena
            .set_scopes(scopes)
            .map_err(|msg| invalid("scope", msg))
    }
}

/// Messspalten für die seitenabhängigen Regeln (Feature `probes`): Sie ziehen
/// den Rumpf der fünf Regeln in das Artefakt und liegen deshalb hinter einem
/// Feature, bis über das Größenbudget entschieden ist.
#[cfg(feature = "probes")]
#[wasm_bindgen]
impl Scan {
    /// Messung `frame_reachable` je `<iframe>`/`<frame>`: `nodes` sind
    /// Knotenindizes (streng aufsteigend), `reachable` je Knoten 1 (Dokument
    /// lesbar) oder 0 (nicht lesbar). Nur zusammen mit `withRendering`
    /// wirksam, wie alle Messspalten.
    #[wasm_bindgen(js_name = withFrames)]
    pub fn with_frames(&mut self, nodes: Vec<u32>, reachable: Vec<u8>) -> Result<(), JsValue> {
        let n = self.arena.len();
        (self.probes.set_frames(n, nodes, &reachable)).map_err(|m| invalid("frame", m))
    }

    /// Messung `box_transform` (mindestens `html` und `body`): berechnetes
    /// `transform` und `rotate` als Zeichenketten, wie der Browser sie
    /// serialisiert. Eine leere Zeichenkette heißt: Feld nicht gemessen.
    #[wasm_bindgen(js_name = withTransforms)]
    pub fn with_transforms(
        &mut self,
        nodes: Vec<u32>,
        transform: Vec<String>,
        rotate: Vec<String>,
    ) -> Result<(), JsValue> {
        let n = self.arena.len();
        (self.probes.set_transforms(n, nodes, transform, rotate))
            .map_err(|m| invalid("transform", m))
    }

    /// Messung `paste_probe` je Passwort- oder Codefeld. `flags`: Bit 0 =
    /// Ereignis abgebrochen (`cancelled`), Bit 1 = Probetext stand danach im
    /// Feld (`inserted`).
    #[wasm_bindgen(js_name = withPasteProbes)]
    pub fn with_paste_probes(&mut self, nodes: Vec<u32>, flags: Vec<u8>) -> Result<(), JsValue> {
        let n = self.arena.len();
        (self.probes.set_paste(n, nodes, &flags)).map_err(|m| invalid("paste", m))
    }

    /// Messung `focus_cover` je fokussiertem Bedienelement: Abtastpunkte,
    /// davon überdeckte, und der Knotenindex des obersten überdeckenden
    /// Elements (`-1`: keines).
    #[wasm_bindgen(js_name = withFocusCover)]
    pub fn with_focus_cover(
        &mut self,
        nodes: Vec<u32>,
        points: Vec<u32>,
        covered: Vec<u32>,
        blocker: Vec<i32>,
    ) -> Result<(), JsValue> {
        let n = self.arena.len();
        (self.probes.set_focus(n, nodes, &points, &covered, &blocker))
            .map_err(|m| invalid("focus", m))
    }

    /// Messung `text_spacing_clip` je Textcontainer. `flags`: Bit 0 = vor dem
    /// Überschreiben des Textabstands abgeschnitten, Bit 1 = danach.
    #[wasm_bindgen(js_name = withTextSpacing)]
    pub fn with_text_spacing(&mut self, nodes: Vec<u32>, flags: Vec<u8>) -> Result<(), JsValue> {
        let n = self.arena.len();
        (self.probes.set_spacing(n, nodes, &flags)).map_err(|m| invalid("spacing", m))
    }

    /// Messung `media_playback` je `<audio autoplay>`/`<video autoplay>`.
    /// `paused`, `muted` und `has_audio` sind 1 (ja), 0 (nein) oder -1 (nicht
    /// bestimmt); `duration` in Sekunden, `Infinity` für einen Datenstrom,
    /// `NaN` für nicht bestimmt.
    #[wasm_bindgen(js_name = withMedia)]
    pub fn with_media(
        &mut self,
        nodes: Vec<u32>,
        paused: Vec<i8>,
        muted: Vec<i8>,
        duration: Vec<f64>,
        has_audio: Vec<i8>,
    ) -> Result<(), JsValue> {
        let n = self.arena.len();
        (self
            .probes
            .set_media(n, nodes, &paused, &muted, &duration, &has_audio))
        .map_err(|m| invalid("media", m))
    }

    /// Messung `generated_text` je Element: der Text aus `content` an
    /// `::before` oder, mit `after`, an `::after`. Er geht in Namen und
    /// Beschreibungen ein. `flags`: Bit 0 = es gibt Text, Bit 1 = nicht
    /// ermittelbar (etwa `counter()`), beide 0 = gemessen, kein Text; Bit 2 =
    /// abgesetzt (`display` weder `inline` noch `contents`); Bits 3 und 4 =
    /// `text-transform` wie in `withRendering`, 0 bei Alternativtext. `text`
    /// ist der Alternativtext, sonst der sichtbare Text.
    #[wasm_bindgen(js_name = withGeneratedText)]
    pub fn with_generated_text(
        &mut self,
        after: bool,
        nodes: Vec<u32>,
        flags: Vec<u8>,
        text: Vec<String>,
    ) -> Result<(), JsValue> {
        let n = self.arena.len();
        (self.probes.set_generated(n, after, nodes, &flags, text))
            .map_err(|m| invalid("generated text", m))
    }
}

#[wasm_bindgen]
impl Scan {
    #[wasm_bindgen(unchecked_return_type = "Report")]
    pub fn run(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.report()).map_err(JsValue::from)
    }
}

impl Scan {
    /// Der Bericht, bevor er über die Grenze geht — auch ohne WASM prüfbar.
    fn report(&self) -> a11y_report::Report {
        match &self.rendering {
            Some(spalten)
                if rendering::check_rendering(
                    self.arena.len(),
                    &spalten.color,
                    &spalten.background,
                    &spalten.font_size_px,
                    &spalten.font_weight,
                    &spalten.flags,
                )
                .is_ok() =>
            {
                let mut host = RenderArena::new(&self.arena, spalten);
                #[cfg(feature = "probes")]
                {
                    host = host.with_probes(&self.probes);
                }
                if let Some(layout) = &self.layout {
                    host = host.with_layout(layout);
                }
                a11y_rules::run_full(&host)
            }
            // Derselbe Host-Typ mit leeren Spalten: Über `SemanticArena` stünde
            // jede Regel ein zweites Mal im Artefakt.
            _ => {
                let leer = RenderingColumns::default();
                a11y_rules::run_with_semantics(&RenderArena::new(&self.arena, &leer))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::build;
    use super::*;
    use std::collections::BTreeSet;

    /// Derselbe Text, den `typescript_custom_section` in die `.d.ts` schreibt.
    const REPORT_TS: &str = include_str!("report.d.ts");

    fn rule_ids(arena: &Arena) -> BTreeSet<String> {
        let host = SemanticArena::new(arena);
        a11y_rules::run_with_semantics(&host)
            .findings
            .into_iter()
            .map(|f| f.rule_id)
            .collect()
    }

    /// Ein Dokument mit bekannten Fehlern. Die erwarteten Kennungen stammen aus
    /// `a11y-rules` — sie werden hier geprüft, nicht definiert.
    #[test]
    fn bekannte_fehler_erzeugen_die_erwarteten_rule_ids() {
        let arena = build(|b| {
            b.open("html") // kein lang
                .open("head")
                .open("title")
                .close() // leerer Titel
                .close()
                .open("body")
                .open("h3")
                .text("Übersprungene Ebene")
                .close() // kein h1, Sprung
                .open("img")
                .attr("src", "logo.png")
                .close() // kein alt
                .open("input")
                .attr("type", "text")
                .attr("id", "dup")
                .close() // kein Label
                .open("span")
                .attr("id", "dup")
                .close() // doppelte ID
                .open("a")
                .attr("href", "/a")
                .close() // kein Name
                .open("button")
                .attr("tabindex", "3")
                // Verweist auf die doppelte ID; erst damit ist sie unter
                // WCAG 2.2 ein Befund. Eine Beschreibung ist kein Name.
                .attr("aria-describedby", "dup")
                .close() // positiver tabindex, kein Name
                .close()
                .close();
        });

        let ids = rule_ids(&arena);
        for erwartet in [
            "document/lang-missing",
            "document/title-empty",
            "headings/h1-missing",
            "images/alt-missing",
            "forms/label-missing",
            "ids/duplicate",
            "links/name-missing",
            "buttons/name-missing",
            "keyboard/positive-tabindex",
        ] {
            assert!(ids.contains(erwartet), "{erwartet} fehlt in {ids:?}");
        }
    }

    /// Der wahrscheinlichste Fehler ist ein Adapter-Bug: „Regel feuert in der
    /// CLI, aber nicht in-page." Dagegen hilft nur, denselben Baum über beide
    /// Hosts zu schicken und die Kennungen zu vergleichen.
    #[test]
    fn adapter_liefert_dieselben_kennungen_wie_die_referenz_arena() {
        let referenz = a11y_dom::Arena::builder()
            .open("html")
            .open("body")
            .open("img")
            .attr("src", "logo.png")
            .close()
            .open("a")
            .attr("href", "/a")
            .close()
            .open("ul")
            .open("div")
            .close()
            .close()
            .close()
            .close()
            .build();

        let eigene = build(|b| {
            b.open("html")
                .open("body")
                .open("img")
                .attr("src", "logo.png")
                .close()
                .open("a")
                .attr("href", "/a")
                .close()
                .open("ul")
                .open("div")
                .close()
                .close()
                .close()
                .close();
        });

        let referenz_ids: BTreeSet<String> = a11y_rules::run(&referenz)
            .findings
            .into_iter()
            .map(|f| f.rule_id)
            .collect();
        let eigene_ids: BTreeSet<String> = a11y_rules::run(&eigene)
            .findings
            .into_iter()
            .map(|f| f.rule_id)
            .collect();

        assert_eq!(referenz_ids, eigene_ids);
    }

    /// `Scan::report` nimmt ohne Tier 3 den `RenderArena` mit leeren Spalten.
    /// Der Bericht muss derselbe sein wie über `SemanticArena`.
    #[test]
    fn leere_spalten_ergeben_denselben_bericht_wie_ohne_tier_3() {
        let arena = build(|b| {
            b.open("body")
                .open("div")
                .attr("hidden", "")
                .open("button")
                .close()
                .close()
                .open("button")
                .close()
                .open("button")
                .attr("aria-label", "Suche")
                .open("span")
                .text("Bar")
                .close()
                .text("riere")
                .close()
                .open("div")
                .attr("aria-hidden", "true")
                .open("a")
                .attr("href", "/x")
                .text("Mehr")
                .close()
                .close()
                .open("label")
                .attr("for", "f")
                .open("span")
                .attr("hidden", "")
                .text("weg")
                .close()
                .close()
                .open("input")
                .attr("id", "f")
                .close()
                .close();
        });
        let ohne = a11y_rules::run_with_semantics(&SemanticArena::new(&arena));
        let leer = RenderingColumns::default();
        let mit = a11y_rules::run_with_semantics(&RenderArena::new(&arena, &leer));
        assert!(!ohne.findings.is_empty());
        assert_eq!(
            serde_json::to_value(&mit).unwrap(),
            serde_json::to_value(&ohne).unwrap()
        );
    }

    /// Nicht gelaufen ist nicht bestanden: Der Bericht benennt Regeln, die der
    /// Host nicht bedienen konnte, statt zu schweigen.
    ///
    /// Ohne den Tier-3-Durchgang des Collectors sind das die Kontrastregeln und
    /// die Heuristiken über Layout und Geometrie.
    /// Sie verschwinden nicht aus dem Bericht — sie stehen mit
    /// `CapabilityMissing` darin.
    #[test]
    fn ohne_tier3_werden_die_kontrastregeln_vermerkt_nicht_uebergangen() {
        let arena = build(|b| {
            b.open("html").attr("lang", "de").close();
        });
        let host = SemanticArena::new(&arena);
        let report = a11y_rules::run_with_semantics(&host);

        let offen: Vec<&str> = report
            .rule_runs
            .iter()
            .filter(|r| r.not_run.is_some())
            .map(|r| r.rule_id.as_str())
            .collect();
        // Dazu die Regeln über Stylesheets: Dieses Paket gibt noch keine weiter.
        let tier3: Vec<&str> = a11y_rules::rendering_metas()
            .iter()
            .chain(a11y_rules::stylesheet_metas())
            .flat_map(|m| m.ids.iter().copied())
            .collect();
        assert!(offen.contains(&"contrast/text-insufficient"));
        assert_eq!(offen, tier3);

        // Kein Befund wird als bestanden ausgegeben, den niemand geprüft hat.
        assert_eq!(report.summary.pass, 0);
    }

    /// Mit dem Tier-3-Durchgang bleiben nur die Regeln über Stylesheets offen,
    /// die dieses Paket noch nicht bedient.
    #[test]
    fn mit_tier3_bleibt_keine_regel_ungeprueft() {
        let arena = build(|b| {
            b.open("html").attr("lang", "de").close();
        });
        let spalten = RenderingColumns {
            color: vec![0; arena.len()],
            background: vec![0; arena.len()],
            font_size_px: vec![0.0; arena.len()],
            font_weight: vec![0; arena.len()],
            flags: vec![4; arena.len()],
        };
        let report = a11y_rules::run_full(&RenderArena::new(&arena, &spalten));
        // Messungen an der laufenden Seite, die dieses Paket noch nicht liefert
        // (casoon/barrierlab#130): ihre Kennungen stehen als nicht gelaufen im
        // Bericht, nicht als bestanden.
        const NOCH_NICHT_GEMESSEN: &[&str] = &[
            "orientation/root-rotated",
            "auth/paste-blocked",
            "focus/obscured-enhanced",
            "text-spacing/clipped",
            // Ohne Layout-Spalten messen die Heuristiken nichts und stehen
            // als nicht gelaufen im Bericht.
            "order/visual-mismatch",
            "motion/infinite-animation",
            "motion/long-animation",
            "reflow/min-width",
            "keyboard/pointer-only",
            "focus/obscured",
            "keyboard/scrollable-region-not-focusable",
            "images/css-image-text-alternative",
            // Dem Collector fehlen Textauszeichnung, Schnitt, Schrift, Unterkante und
            // `appearance` (casoon/barrierlab#291).
            "color/link-indistinct",
            "contrast/control-insufficient",
            "contrast/control-undetermined",
            // Der Live-DOM-Collector kennt keine HTML-Tokenizer-Duplikate.
            "markup/duplicate-attribute",
        ];
        let offen = report
            .rule_runs
            .iter()
            .filter(|r| !r.did_run() && !NOCH_NICHT_GEMESSEN.contains(&r.rule_id.as_str()))
            .count();
        assert_eq!(
            offen,
            a11y_rules::stylesheet_metas()
                .iter()
                .map(|m| m.ids.len())
                .sum::<usize>()
        );
        assert_eq!(report.summary.pass, 0);
    }

    /// Regression #423: mismatched rendering column lengths on `Scan` must not
    /// silently mark `contrast/text-insufficient` as passed.
    #[test]
    fn scan_mit_ungleichen_rendering_spalten_meldet_contrast_als_not_run() {
        let arena = build(|b| {
            b.open("html")
                .attr("lang", "en")
                .open("body")
                .open("p")
                .text("Low contrast")
                .close()
                .close()
                .close();
        });
        let n = arena.len();
        let scan = Scan {
            arena,
            rendering: Some(RenderingColumns {
                color: vec![0x9999_99ff; 1],
                background: vec![0xffff_ffff; n],
                font_size_px: vec![16.0; n],
                font_weight: vec![400; n],
                flags: vec![4; n],
            }),
            layout: None,
            #[cfg(feature = "probes")]
            probes: ProbeColumns::default(),
        };
        let report = scan.report();
        let contrast = report
            .rule_runs
            .iter()
            .find(|r| r.rule_id == "contrast/text-insufficient")
            .unwrap();
        assert!(!contrast.did_run(), "{contrast:?}");
    }

    /// `withScopes` erreicht den Bericht: dieselbe ID zweimal ist ein Duplikat,
    /// bis die zweite in eine Shadow Root verlegt wird.
    #[test]
    fn with_scopes_wirkt_auf_den_bericht() {
        let arena = build(|b| {
            b.open("body")
                .open("span")
                .attr("id", "d")
                .close()
                .open("div")
                .open("span")
                .attr("id", "d")
                .close()
                .close()
                // Verweist auf "d"; erst damit ist die doppelte ID ein Befund.
                .open("button")
                .attr("aria-describedby", "d")
                .close()
                .close();
        });
        let mut scan = Scan {
            arena,
            rendering: None,
            layout: None,
            #[cfg(feature = "probes")]
            probes: ProbeColumns::default(),
        };
        let dupliziert = |s: &Scan| {
            s.report()
                .findings
                .iter()
                .any(|f| f.rule_id == "ids/duplicate")
        };
        assert!(dupliziert(&scan));
        scan.with_scopes(vec![0, 0, 0, 1, 0]).unwrap();
        assert!(!dupliziert(&scan));
    }

    /// Die Doku driftet nicht: jede Methode mit eigenem JS-Namen steht in
    /// `docs/packages/a11y-wasm.md`.
    #[test]
    fn doku_nennt_jede_exportierte_methode() {
        let doku = include_str!("../../../docs/packages/a11y-wasm.md");
        let namen: Vec<&str> = include_str!("lib.rs")
            .lines()
            .filter_map(|z| z.trim().strip_prefix("#[wasm_bindgen(js_name = "))
            .filter_map(|r| r.strip_suffix(")]"))
            .collect();
        assert!(namen.len() >= 8, "gefunden: {namen:?}");
        for name in namen {
            assert!(
                doku.contains(&format!("{name}(")),
                "{name} fehlt in der Doku"
            );
        }
    }

    /// Die Felder eines `export interface <name> { … }` aus dem TypeScript-Text.
    fn ts_felder(quelle: &str, name: &str) -> BTreeSet<String> {
        let kopf = format!("export interface {name} {{");
        let rest = quelle.split(&kopf).nth(1).expect("Interface fehlt");
        rest.split("\n}")
            .next()
            .unwrap()
            .lines()
            .filter_map(|z| z.trim().split(':').next())
            .filter(|f| !f.is_empty() && !f.starts_with("/**"))
            .map(|f| f.trim_end_matches('?').to_string())
            .collect()
    }

    fn json_felder(v: &serde_json::Value) -> BTreeSet<String> {
        v.as_object().unwrap().keys().cloned().collect()
    }

    /// Die von Hand gepflegten Berichtstypen der Pakete.
    const BERICHTSTYPEN: [(&str, &str); 4] = [
        ("a11y-wasm", REPORT_TS),
        (
            "visual-wasm",
            include_str!("../../visual-wasm/src/report.d.ts"),
        ),
        (
            "html-conform-wasm",
            include_str!("../../html-conform-wasm/src/report.d.ts"),
        ),
        (
            "a11y-browser",
            include_str!("../../../packages/a11y-browser/src/report.ts"),
        ),
    ];

    /// Die Typen driften nicht: ein vollständig gefüllter Bericht, wie
    /// `a11y-report` ihn serialisiert, trägt genau die Felder jedes Interface.
    #[test]
    fn typescript_interface_deckt_die_serialisierung_von_a11y_report() {
        use a11y_report::{
            Basis, Evidence, Finding, InputKind, InputNote, Location, NotRun, Outcome, Report,
            RuleRun, Severity, SourcePosition, WcagLevel,
        };
        let mut report = Report::new();
        let mut befund = Finding::best_practice("r/x", "m");
        befund.outcome = Outcome::Fail;
        report.push(
            befund
                .with_rule_name("n")
                .with_severity(Severity::High)
                .at(Location::file("f")
                    .with_url("u")
                    .with_selector("s")
                    .with_source_hint("h")
                    .with_node("n")
                    .with_position(SourcePosition::new(1, 1, 0))
                    .with_end(SourcePosition::new(1, 2, 1)))
                .with_element(Some("button".into()), Some("Name".into()))
                .with_wcag(["1.1.1"])
                .with_wcag_level(WcagLevel::AA)
                .with_tags(["t"])
                .with_help("h")
                .with_help_url("u")
                .with_suggestion("s")
                .with_suggested_code("c")
                .with_snippet("<a>")
                .add_evidence(Evidence::new("s").with_field("f").with_value("v")),
        );
        report.record(
            RuleRun::not_run("r/y", NotRun::CapabilityMissing)
                .in_viewport("mobile")
                .with_wcag(["1.4.3"])
                .with_reason("why"),
        );
        report.note_input(
            InputNote::new(InputKind::Other)
                .with_subject("s")
                .with_detail("d"),
        );
        let json = serde_json::to_value(report.finish()).unwrap();

        let befund = &json["findings"][0];
        for (paket, ts) in BERICHTSTYPEN {
            for (name, wert) in [
                ("Report", &json),
                ("InputNote", &json["inputs"][0]),
                ("Summary", &json["summary"]),
                ("Finding", befund),
                ("Location", &befund["location"]),
                ("SourcePosition", &befund["location"]["position"]),
                ("Evidence", &befund["evidence"][0]),
                ("RuleRun", &json["rule_runs"][0]),
            ] {
                assert_eq!(json_felder(wert), ts_felder(ts, name), "{paket}: {name}");
            }

            // Aufzählungen: jede Variante steht als Literal im Typ.
            let steht = |lit: String| assert!(ts.contains(&lit), "{paket}: {lit}");
            for o in [
                Outcome::Fail,
                Outcome::Review,
                Outcome::Pass,
                Outcome::Untested,
            ] {
                steht(format!("\"{}\"", o.as_str()));
            }
            for s in [
                Severity::Low,
                Severity::Medium,
                Severity::High,
                Severity::Critical,
            ] {
                steht(format!("\"{}\"", s.as_str()));
            }
            for l in [WcagLevel::A, WcagLevel::AA, WcagLevel::AAA] {
                steht(format!("\"{}\"", l.as_str()));
            }
            for b in [Basis::Criterion, Basis::BestPractice] {
                steht(serde_json::to_string(&b).unwrap());
            }
            for k in [
                InputKind::StylesheetUnavailable,
                InputKind::StylesheetUnresolved,
                InputKind::DocumentIncomplete,
                InputKind::Other,
            ] {
                steht(serde_json::to_string(&k).unwrap());
            }
            for n in [
                NotRun::CapabilityMissing,
                NotRun::Disabled,
                NotRun::NotApplicable,
                NotRun::Errored,
            ] {
                steht(serde_json::to_string(&n).unwrap());
            }
        }
    }
}
