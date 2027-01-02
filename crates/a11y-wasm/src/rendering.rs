//! Tier 3 über der Arena: berechnete Stile, wie der Collector sie liefert.
//!
//! Dieses Modul rechnet nichts aus. Es reicht durch, was `packages/browser`
//! in einem eigenen Durchgang gesammelt hat — insbesondere den **effektiven**
//! Hintergrund, den der Collector über die Vorfahren auflöst. Genau das
//! verlangt `a11y_dom::ComputedStyle::background_color`, und genau dort sitzt
//! auch die Merkliste, ohne die Tier 3 nach der Messung vom 20.09.2026 nicht
//! tragbar wäre.
//!
//! Layout und Geometrie kommen in eigenen Spalten ([`LayoutColumns`]) für die
//! heuristischen Regeln. Geometrie (`bounds`, in Dokumentkoordinaten) erhebt der
//! Collector nur, wo eine Regel sie liest: `getBoundingClientRect()` je Knoten
//! kostet laut derselben Messung so viel wie der ganze Collector.

#[cfg(feature = "probes")]
use a11y_dom::{
    BoxTransform, FocusCover, GeneratedText, MediaPlayback, PasteProbe, PseudoElement, SpacingClip,
};
use a11y_dom::{
    Color, ComputedStyle, Document, Layout, NameSource, Node, Rect, Rendering, Semantics,
    TextTransform,
};

use crate::arena::{Arena, ArenaNode};
#[cfg(feature = "probes")]
use crate::probes::ProbeColumns;
use crate::probes::text_transform;
use crate::semantics::SemanticArena;

/// Bit 0: `display: none`. Bit 1: `visibility: hidden`. Bit 2: Stil erfasst.
/// Bit 3: optisch verborgen (`.sr-only`-Muster), siehe
/// `Rendering::visually_hidden`. Bit 4: `display: inline`. Bit 5:
/// `display: contents`. Ohne die beiden gilt jedes dargestellte Element als
/// `block`. Bit 6 und 7: `text-transform`, siehe [`text_transform`]; 0 setzt
/// auch ein Collector, der es nicht misst.
const FLAG_DISPLAY_NONE: u8 = 1;
const FLAG_VISIBILITY_HIDDEN: u8 = 2;
const FLAG_ERFASST: u8 = 4;
const FLAG_VISUELL_VERBORGEN: u8 = 8;
const FLAG_INLINE: u8 = 16;
const FLAG_CONTENTS: u8 = 32;
const FLAG_TEXT_TRANSFORM_SHIFT: u8 = 6;

/// Ein Farbwert aus dem Collector, gepackt als `0xRRGGBBAA`. `0` heißt
/// „nicht bestimmbar" — nicht „schwarz und durchsichtig".
fn farbe(gepackt: u32) -> Option<Color> {
    if gepackt == 0 {
        return None;
    }
    Some(Color {
        r: (gepackt >> 24) as u8,
        g: (gepackt >> 16) as u8,
        b: (gepackt >> 8) as u8,
        a: gepackt as u8,
    })
}

/// Die Tier-3-Spalten, parallel zu den Arena-Indizes.
#[derive(Default)]
pub struct RenderingColumns {
    pub color: Vec<u32>,
    pub background: Vec<u32>,
    pub font_size_px: Vec<f32>,
    pub font_weight: Vec<u16>,
    pub flags: Vec<u8>,
}

/// Prüft, dass alle Tier-3-Spalten genau einen Eintrag je Arena-Knoten tragen.
/// Zu kurze oder abweichende Spalten sind ein Fehler, kein stiller Erfolg.
pub fn check_rendering(
    node_count: usize,
    color: &[u32],
    background: &[u32],
    font_size_px: &[f32],
    font_weight: &[u16],
    flags: &[u8],
) -> Result<(), String> {
    for (name, len) in [
        ("color", color.len()),
        ("background", background.len()),
        ("font_size_px", font_size_px.len()),
        ("font_weight", font_weight.len()),
        ("flags", flags.len()),
    ] {
        if len != node_count {
            return Err(format!(
                "{name} length {len} does not match node count {node_count}"
            ));
        }
    }
    Ok(())
}

/// Formatversion der Layout-Spalten, die dieses Paket versteht. Ein Collector
/// nennt sie bei `withLayout`; jede andere Version wird abgewiesen, statt die
/// Bits falsch zu deuten. Neue Bits ab 8 gibt es nur mit einer höheren Version.
pub const LAYOUT_VERSION: u32 = 1;

/// Bits der Layout-Spalte (Version 1). Ohne `LAYOUT_ERFASST` hat der Collector
/// für den Knoten nichts erhoben. Die Bits 8 bis 15 sind reserviert und müssen
/// 0 sein.
const LAYOUT_ERFASST: u16 = 1;
const LAYOUT_UMGEKEHRT: u16 = 2;
const LAYOUT_ZEIGER: u16 = 4;
const LAYOUT_ENDLOS: u16 = 8;
const LAYOUT_VERDECKT: u16 = 16;
const LAYOUT_FOKUS_GEMESSEN: u16 = 32;
const LAYOUT_FOKUS_SICHTBAR: u16 = 64;
const LAYOUT_VERSTECKT_FOKUS: u16 = 128;
/// Alle in Version 1 belegten Bits.
const LAYOUT_V1_MASKE: u16 = 0x00ff;

/// Prüft Version und Flag-Bits der Layout-Spalte. Eine unbekannte Version ist
/// ein Fehler, kein stiller Erfolg: Die Regeln liefen sonst auf falsch
/// gedeuteten Daten.
pub fn check_layout(version: u32, flags: &[u16]) -> Result<(), String> {
    if version != LAYOUT_VERSION {
        return Err(format!(
            "unsupported layout version {version} (supported: {LAYOUT_VERSION})"
        ));
    }
    match flags.iter().position(|f| f & !LAYOUT_V1_MASKE != 0) {
        Some(i) => Err(format!(
            "flags[{i}] = {} has reserved bits set (version {LAYOUT_VERSION} uses bits 0-7)",
            flags[i]
        )),
        None => Ok(()),
    }
}

/// Die Layout-Spalten für die heuristischen Regeln, parallel zu den
/// Arena-Indizes. `bounds` hält vier Werte je Knoten (x, y, Breite, Höhe) in
/// Dokumentkoordinaten; eine Breite `NaN` heißt „nicht erhoben" — der Collector
/// misst Geometrie nur, wo eine Regel sie liest, weil sie je Knoten so viel
/// kostet wie der ganze Scan.
pub struct LayoutColumns {
    pub flags: Vec<u16>,
    pub order: Vec<i32>,
    pub min_width_px: Vec<f32>,
    pub bounds: Vec<f32>,
}

/// Die Arena plus Semantik plus Darstellung — der vollständige Host.
///
/// Erfüllt `Document`, `Semantics` und `Rendering` und ist damit der Fall, für
/// den `a11y_rules::run_full` gedacht ist: Kein Tier fehlt, der Bericht enthält
/// keinen `CapabilityMissing`-Vermerk mehr.
pub struct RenderArena<'a> {
    semantik: SemanticArena<'a>,
    spalten: &'a RenderingColumns,
    layout: Option<&'a LayoutColumns>,
    #[cfg(feature = "probes")]
    probes: Option<&'a ProbeColumns>,
}

impl<'a> RenderArena<'a> {
    pub fn new(arena: &'a Arena, spalten: &'a RenderingColumns) -> Self {
        RenderArena {
            semantik: SemanticArena::new(arena),
            spalten,
            layout: None,
            #[cfg(feature = "probes")]
            probes: None,
        }
    }

    #[cfg(feature = "probes")]
    /// Mit den Messungen an der laufenden Seite (Rahmen, Drehung, Einfügen,
    /// Fokusabdeckung, Textabstand). Eine Spalte, die fehlt, ist nicht
    /// gemessen.
    pub fn with_probes(mut self, probes: &'a ProbeColumns) -> Self {
        self.probes = Some(probes);
        self
    }

    /// Mit den Layout-Spalten für die heuristischen Regeln.
    pub fn with_layout(mut self, layout: &'a LayoutColumns) -> Self {
        self.layout = Some(layout);
        self
    }

    fn erfasst(&self, index: usize) -> bool {
        self.spalten
            .flags
            .get(index)
            .is_some_and(|f| f & FLAG_ERFASST != 0)
    }
}

impl Document for RenderArena<'_> {
    type N<'n>
        = ArenaNode<'n>
    where
        Self: 'n;

    fn root(&self) -> Self::N<'_> {
        self.semantik.root()
    }

    fn node_count(&self) -> Option<usize> {
        self.semantik.node_count()
    }
}

impl Semantics for RenderArena<'_> {
    fn role<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        self.semantik.role(node)
    }

    /// Mit Stil gerechnet: Per `display: none` versteckte Labels und
    /// Teilbäume tragen dann nichts bei, wie im Browser.
    fn accessible_name<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::name_rendered(self, node, &self.semantik.ids)
    }

    fn name_source<'n>(&'n self, node: Self::N<'n>) -> Option<NameSource> {
        self.semantik.name_source(node)
    }

    /// Mit Stil gerechnet: Per `display: none` versteckte Teilbäume in
    /// `aria-describedby`-Zielen tragen nichts bei, wie im Browser.
    fn accessible_description<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::description_rendered(self, node, &self.semantik.ids)
    }

    fn is_ignored<'n>(&'n self, node: Self::N<'n>) -> bool {
        self.semantik.is_ignored(node)
    }
}

impl Rendering for RenderArena<'_> {
    fn computed_style<'n>(&'n self, node: Self::N<'n>) -> Option<ComputedStyle> {
        let index = node.id().0 as usize;
        if !self.erfasst(index) {
            return None;
        }
        let flags = self.spalten.flags[index];
        Some(ComputedStyle {
            color: farbe(self.spalten.color.get(index).copied().unwrap_or(0)),
            background_color: farbe(self.spalten.background.get(index).copied().unwrap_or(0)),
            font_size_px: self
                .spalten
                .font_size_px
                .get(index)
                .copied()
                .filter(|px| px.is_finite() && *px > 0.0),
            font_weight: self
                .spalten
                .font_weight
                .get(index)
                .copied()
                .filter(|w| *w > 0),
            display: Some(
                if flags & FLAG_DISPLAY_NONE != 0 {
                    "none"
                } else if flags & FLAG_CONTENTS != 0 {
                    "contents"
                } else if flags & FLAG_INLINE != 0 {
                    "inline"
                } else {
                    "block"
                }
                .to_string(),
            ),
            visibility: Some(if flags & FLAG_VISIBILITY_HIDDEN != 0 {
                "hidden".to_string()
            } else {
                "visible".to_string()
            }),
            ..Default::default()
        })
    }

    /// Bit 3 der Rendering-Flags. Der Collector erkennt das Muster (Kasten von
    /// höchstens 1 px mit `overflow: hidden`, `clip` oder weit außerhalb);
    /// ein Collector, der das Bit nicht setzt, meldet `Some(false)` wie bisher
    /// in der Wirkung, weil die Kontrastregel nur auf `Some(true)` reagiert.
    fn visually_hidden<'n>(&'n self, node: Self::N<'n>) -> Option<bool> {
        let index = node.id().0 as usize;
        if !self.erfasst(index) {
            return None;
        }
        Some(self.spalten.flags[index] & FLAG_VISUELL_VERBORGEN != 0)
    }

    /// Nur mit Layout-Spalten, und nur wo der Collector gemessen hat.
    fn bounds<'n>(&'n self, node: Self::N<'n>) -> Option<Rect> {
        let i = (node.id().0 as usize).checked_mul(4)?;
        let b = self.layout?.bounds.get(i..i + 4)?;
        if !b[0].is_finite()
            || !b[1].is_finite()
            || !b[2].is_finite()
            || !b[3].is_finite()
            || b[2] < 0.0
            || b[3] < 0.0
        {
            return None;
        }
        Some(Rect {
            x: b[0],
            y: b[1],
            width: b[2],
            height: b[3],
        })
    }

    fn layout<'n>(&'n self, node: Self::N<'n>) -> Option<Layout> {
        let spalten = self.layout?;
        let i = node.id().0 as usize;
        let f = *spalten.flags.get(i)?;
        if f & LAYOUT_ERFASST == 0 {
            return None;
        }
        let order = *spalten.order.get(i)?;
        let min_width_px = spalten
            .min_width_px
            .get(i)
            .copied()
            .filter(|w| w.is_finite() && *w >= 0.0);
        Some(Layout {
            flex_reversed: Some(f & LAYOUT_UMGEKEHRT != 0),
            order: Some(order),
            min_width_px,
            cursor_pointer: Some(f & LAYOUT_ZEIGER != 0),
            infinite_animation: Some(f & LAYOUT_ENDLOS != 0),
            obscured: Some(f & LAYOUT_VERDECKT != 0),
            hides_focus: Some(f & LAYOUT_VERSTECKT_FOKUS != 0),
            focus_visible: (f & LAYOUT_FOKUS_GEMESSEN != 0)
                .then_some(f & LAYOUT_FOKUS_SICHTBAR != 0),
            // Der Browser bewegt den Fokus; die Kaskade für den fokussierten
            // Zustand rechnet dieses Paket nicht.
            focus_outline_removed: None,
            // Misst dieses Paket noch nicht.
            pointer_events_none: None,
            animating: None,
        })
    }

    /// Bits 6 und 7. `none` und „nicht gemessen" sehen in den Bits gleich aus;
    /// beides ist hier `None`.
    fn text_transform<'n>(&'n self, node: Self::N<'n>) -> Option<TextTransform> {
        let bits = self.spalten.flags.get(node.id().0 as usize)? >> FLAG_TEXT_TRANSFORM_SHIFT;
        (bits != 0).then(|| text_transform(bits))
    }

    #[cfg(feature = "probes")]
    fn generated_text<'n>(
        &'n self,
        node: Self::N<'n>,
        pseudo: PseudoElement,
    ) -> Option<GeneratedText> {
        self.probes?.generated_of(node.id(), pseudo)
    }

    #[cfg(feature = "probes")]
    fn frame_reachable<'n>(&'n self, node: Self::N<'n>) -> Option<bool> {
        self.probes?.frame(node.id())
    }

    #[cfg(feature = "probes")]
    fn box_transform<'n>(&'n self, node: Self::N<'n>) -> Option<BoxTransform> {
        self.probes?.transform(node.id())
    }

    #[cfg(feature = "probes")]
    fn paste_probe<'n>(&'n self, node: Self::N<'n>) -> Option<PasteProbe> {
        self.probes?.paste_of(node.id())
    }

    #[cfg(feature = "probes")]
    fn focus_cover<'n>(&'n self, node: Self::N<'n>) -> Option<FocusCover> {
        self.probes?.focus_of(node.id())
    }

    #[cfg(feature = "probes")]
    fn text_spacing_clip<'n>(&'n self, node: Self::N<'n>) -> Option<SpacingClip> {
        self.probes?.spacing_of(node.id())
    }

    #[cfg(feature = "probes")]
    fn media_playback<'n>(&'n self, node: Self::N<'n>) -> Option<MediaPlayback> {
        self.probes?.media_of(node.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::build;

    /// Baut Spalten, in denen jedes Element dieselben Farben trägt.
    fn spalten(nodes: usize, vorn: u32, hinten: u32) -> RenderingColumns {
        RenderingColumns {
            color: vec![vorn; nodes],
            background: vec![hinten; nodes],
            font_size_px: vec![16.0; nodes],
            font_weight: vec![400; nodes],
            flags: vec![FLAG_ERFASST; nodes],
        }
    }

    fn dokument() -> Arena {
        build(|b| {
            b.open("html")
                .attr("lang", "de")
                .open("head")
                .open("title")
                .text("Seite")
                .close()
                .close()
                .open("body")
                .open("h1")
                .text("Titel")
                .close()
                .open("p")
                .text("Ein Absatz")
                .close()
                .close()
                .close();
        })
    }

    /// casoon/barrierlab#292: Mit Bit 3 gilt der Text als optisch verborgen und
    /// bekommt keinen Kontrastbefund.
    #[test]
    fn optisch_verborgener_text_bekommt_keinen_kontrastbefund() {
        let arena = dokument();
        let mut s = spalten(arena.len(), 0x9999_99ff, 0xffff_ffff);
        s.flags = vec![FLAG_ERFASST | FLAG_VISUELL_VERBORGEN; arena.len()];
        let host = RenderArena::new(&arena, &s);
        let report = a11y_rules::run_full(&host);
        assert!(
            !report
                .findings
                .iter()
                .any(|f| f.rule_id == "contrast/text-insufficient"),
            "unerwartet: {:?}",
            report.findings
        );
    }

    /// Bit 4 und 5 tragen `display: inline` und `contents`; der Name eines
    /// Knopfs fügt inline gesetzte Teile ohne Leerzeichen zusammen.
    #[test]
    fn inline_und_contents_setzen_im_namen_nicht_ab() {
        let arena = build(|b| {
            b.open("body")
                .open("button")
                .open("span")
                .text("Bar")
                .close()
                .text("riere")
                .close()
                .close();
        });
        let span = elements_mit_tag(&arena, "span");
        let button = a11y_dom::elements(&arena)
            .find(|n| n.local_name() == "button")
            .unwrap();
        let name = |bit: u8| {
            let mut s = spalten(arena.len(), 0, 0);
            s.flags[span] |= bit;
            RenderArena::new(&arena, &s).accessible_name(button)
        };
        assert_eq!(name(FLAG_INLINE).as_deref(), Some("Barriere"));
        assert_eq!(name(FLAG_CONTENTS).as_deref(), Some("Barriere"));
        // Ein Aufrufer ohne die Bits bekommt wie bisher `block`.
        assert_eq!(name(0).as_deref(), Some("Bar riere"));
    }

    /// Bits 6 und 7 und die Spalten für erzeugten Text erreichen den Namen.
    #[cfg(feature = "probes")]
    #[test]
    fn erzeugter_text_und_text_transform_erreichen_den_namen() {
        use crate::probes::{GENERATED_TEXT, GENERATED_UNDETERMINED};
        let arena = build(|b| {
            b.open("body").open("button").text("Senden").close().close();
        });
        let i = elements_mit_tag(&arena, "button");
        let button = a11y_dom::elements(&arena)
            .find(|n| n.local_name() == "button")
            .unwrap();
        let mut s = spalten(arena.len(), 0, 0);
        let mut p = ProbeColumns::default();
        let name = |s: &RenderingColumns, p: &ProbeColumns| {
            RenderArena::new(&arena, s)
                .with_probes(p)
                .accessible_name(button)
        };
        assert_eq!(name(&s, &p).as_deref(), Some("Senden"));

        let n = arena.len();
        let node = vec![i as u32];
        p.set_generated(
            n,
            false,
            node.clone(),
            &[GENERATED_TEXT],
            vec!["jetzt ".into()],
        )
        .unwrap();
        p.set_generated(
            n,
            true,
            node.clone(),
            &[GENERATED_UNDETERMINED],
            vec!["geraten".into()],
        )
        .unwrap();
        assert_eq!(name(&s, &p).as_deref(), Some("jetzt Senden"));
        let host = RenderArena::new(&arena, &s).with_probes(&p);
        assert_eq!(
            host.generated_text(button, PseudoElement::After),
            Some(GeneratedText::Undetermined)
        );
        assert_eq!(
            host.generated_text(host.root(), PseudoElement::After),
            None,
            "nicht genannt heißt nicht gemessen"
        );

        // Bit 3 der Spalte: uppercase nur am Pseudo-Element.
        p.set_generated(
            n,
            true,
            node.clone(),
            &[GENERATED_TEXT | 1 << 3],
            vec![" neu".into()],
        )
        .unwrap();
        // Ohne Bit 0 und 1: gemessen, kein Text.
        p.set_generated(n, false, node.clone(), &[0], vec![String::new()])
            .unwrap();
        assert_eq!(name(&s, &p).as_deref(), Some("Senden NEU"));
        s.flags[i] |= 1 << FLAG_TEXT_TRANSFORM_SHIFT;
        assert_eq!(name(&s, &p).as_deref(), Some("SENDEN NEU"));

        let falsch = |flags: &[u8], text| {
            ProbeColumns::default()
                .set_generated(n, false, node.clone(), flags, text)
                .is_err()
        };
        assert!(falsch(&[32], vec![String::new()]));
        assert!(falsch(&[1], vec![]));
    }

    /// HTML, „The inert attribute": Was inert ist, steht nicht im
    /// Accessibility-Tree. Ein offener `<dialog>` kann per `showModal()` der
    /// Inertness seiner Vorfahren entgehen und wird deshalb weiter geprüft.
    #[test]
    fn inerte_teilbaeume_erzeugen_keine_namensbefunde() {
        let arena = build(|b| {
            b.open("body")
                .open("div")
                .attr("inert", "")
                .open("button")
                .attr("id", "unter-inert")
                .close()
                .open("dialog")
                .attr("open", "")
                .open("button")
                .attr("id", "im-dialog")
                .close()
                .close()
                .close()
                .open("button")
                .attr("id", "selbst-inert")
                .attr("inert", "")
                .close()
                .close();
        });
        let s = spalten(arena.len(), 0x3333_33ff, 0xffff_ffff);
        let id = |wert: &str| {
            a11y_dom::elements(&arena)
                .find(|n| n.attr("id") == Some(wert))
                .unwrap()
                .id()
                .to_string()
        };
        for report in [
            a11y_rules::run_full(&RenderArena::new(&arena, &s)),
            a11y_rules::run_with_semantics(&SemanticArena::new(&arena)),
        ] {
            let knoten = |regel: &str| -> Vec<String> {
                report
                    .findings
                    .iter()
                    .filter(|f| f.rule_id == regel)
                    .filter_map(|f| f.location.node.clone())
                    .collect()
            };
            assert_eq!(knoten("buttons/name-missing"), vec![id("im-dialog")]);
            // Die Regel über inerte Dialoge sieht ihren Fall weiterhin.
            assert_eq!(knoten("inert/dialog-inert").len(), 1);
        }
    }

    #[test]
    fn schwacher_kontrast_wird_gemeldet() {
        let arena = dokument();
        // #999999 auf Weiß: 2,85:1.
        let s = spalten(arena.len(), 0x9999_99ff, 0xffff_ffff);
        let host = RenderArena::new(&arena, &s);
        let report = a11y_rules::run_full(&host);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.rule_id == "contrast/text-insufficient"),
            "unerwartet: {:?}",
            report
                .findings
                .iter()
                .map(|f| &f.rule_id)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn guter_kontrast_meldet_nichts() {
        let arena = dokument();
        let s = spalten(arena.len(), 0x3333_33ff, 0xffff_ffff);
        let host = RenderArena::new(&arena, &s);
        let report = a11y_rules::run_full(&host);
        assert!(
            !report
                .findings
                .iter()
                .any(|f| f.rule_id == "contrast/text-insufficient")
        );
    }

    /// Der fachliche Kern: Was der Collector nicht auflösen konnte, wird
    /// `UNTESTED` — nicht stillschweigend bestanden.
    #[test]
    fn unbestimmbarer_hintergrund_wird_untested() {
        let arena = dokument();
        let s = spalten(arena.len(), 0x0000_00ff, 0);
        let host = RenderArena::new(&arena, &s);
        let report = a11y_rules::run_full(&host);
        let befund = report
            .findings
            .iter()
            .find(|f| f.rule_id == "contrast/text-undetermined")
            .expect("muss einen Befund erzeugen");
        assert_eq!(befund.outcome, a11y_report::Outcome::Untested);
    }

    /// Mit vollständigem Tier-Satz bleiben nur die Regeln über Stylesheets
    /// als „nicht gelaufen" vermerkt — dieses Paket gibt noch keine weiter.
    #[test]
    fn run_full_laesst_keine_regel_ungeprueft() {
        let arena = dokument();
        let s = spalten(arena.len(), 0x3333_33ff, 0xffff_ffff);
        let host = RenderArena::new(&arena, &s);
        let report = a11y_rules::run_full(&host);
        let offen: Vec<&str> = report
            .rule_runs
            .iter()
            .filter(|r| !r.did_run())
            // Messungen an der laufenden Seite, die dieses Paket noch nicht
            // liefert (casoon/barrierlab#130).
            .filter(|r| {
                ![
                    "orientation/root-rotated",
                    "auth/paste-blocked",
                    "focus/obscured-enhanced",
                    "text-spacing/clipped",
                    // Ohne Layout-Spalten messen die Heuristiken nichts und
                    // stehen als nicht gelaufen im Bericht.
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
                ]
                .contains(&r.rule_id.as_str())
            })
            .map(|r| r.rule_id.as_str())
            .collect();
        let stile: Vec<&str> = a11y_rules::stylesheet_metas()
            .iter()
            .flat_map(|m| m.ids.iter().copied())
            .collect();
        assert_eq!(offen, stile);
    }

    /// Die Layout-Spalten kommen bei den Regeln an: jedes Feld einmal gefüllt
    /// gesehen, nicht nur deklariert.
    #[test]
    fn layout_spalten_erreichen_die_heuristiken() {
        let arena = dokument();
        let n = arena.len();
        let s = spalten(n, 0x3333_33ff, 0xffff_ffff);
        let absatz = elements_mit_tag(&arena, "p");
        let mut layout = LayoutColumns {
            flags: vec![LAYOUT_ERFASST; n],
            order: vec![0; n],
            min_width_px: vec![0.0; n],
            bounds: vec![f32::NAN; n * 4],
        };
        layout.min_width_px[absatz] = 640.0;
        layout.flags[absatz] |= LAYOUT_ENDLOS | LAYOUT_ZEIGER;
        let host = RenderArena::new(&arena, &s).with_layout(&layout);
        let report = a11y_rules::run_full(&host);
        let ids: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
        for erwartet in [
            "reflow/min-width",
            "motion/infinite-animation",
            "keyboard/pointer-only",
        ] {
            assert!(ids.contains(&erwartet), "{erwartet} fehlt in {ids:?}");
        }
    }

    #[test]
    fn layout_version_und_reservierte_bits_werden_geprüft() {
        assert!(check_layout(LAYOUT_VERSION, &[0, 0x00ff]).is_ok());
        for falsch in [0, 2, LAYOUT_VERSION + 1] {
            let e = check_layout(falsch, &[0]).unwrap_err();
            assert!(e.contains("unsupported layout version"), "{e}");
        }
        let e = check_layout(LAYOUT_VERSION, &[1, 0x0100]).unwrap_err();
        assert!(e.contains("flags[1]") && e.contains("reserved"), "{e}");
    }

    #[test]
    fn rendering_spaltenlaengen_werden_geprueft() {
        assert!(check_rendering(3, &[0; 3], &[0; 3], &[16.0; 3], &[400; 3], &[4; 3]).is_ok());
        let err = check_rendering(3, &[0; 1], &[0; 3], &[16.0; 3], &[400; 3], &[4; 3]).unwrap_err();
        assert!(
            err.contains("color") && err.contains("1") && err.contains("3"),
            "{err}"
        );
    }

    /// Regression #423: truncated rendering columns must never silently pass
    /// `contrast/text-insufficient` with 0 findings.
    #[test]
    fn gekuerzte_farbspalte_ergibt_kein_stilles_bestehen() {
        let arena = dokument();
        let n = arena.len();
        let s = RenderingColumns {
            color: vec![0x9999_99ff; 1],
            background: vec![0xffff_ffff; n],
            font_size_px: vec![16.0; n],
            font_weight: vec![400; n],
            flags: vec![FLAG_ERFASST; n],
        };
        let report = a11y_rules::run_full(&RenderArena::new(&arena, &s));
        let contrast_run = report
            .rule_runs
            .iter()
            .find(|r| r.rule_id == "contrast/text-insufficient")
            .unwrap();
        assert!(!contrast_run.did_run(), "{contrast_run:?}");
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.rule_id == "contrast/text-undetermined")
        );
    }

    /// Regression #423: `accessible_description` on `RenderArena` must respect
    /// computed styles such as `display: none` inside the referenced element.
    #[test]
    fn accessible_description_respektiert_display_none() {
        let arena = build(|b| {
            b.open("body")
                .open("div")
                .attr("id", "d")
                .text("ab")
                .open("span")
                .text("c")
                .close()
                .close()
                .open("input")
                .attr("aria-describedby", "d")
                .close()
                .close();
        });
        let span = elements_mit_tag(&arena, "span");
        let input = a11y_dom::elements(&arena)
            .find(|n| n.local_name() == "input")
            .unwrap();
        let mut s = spalten(arena.len(), 0, 0);
        s.flags[span] |= FLAG_DISPLAY_NONE;
        let host = RenderArena::new(&arena, &s);
        assert_eq!(host.accessible_description(input).as_deref(), Some("ab"));
    }

    fn elements_mit_tag(arena: &Arena, tag: &str) -> usize {
        a11y_dom::elements(arena)
            .find(|n| n.local_name() == tag)
            .map(|n| n.id().0 as usize)
            .unwrap()
    }
}
