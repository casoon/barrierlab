//! Deklaration aller Regeln: Kennung, WCAG-Bezug, Voraussetzungen.
//!
//! Wie in `a11y-rules` steht jede Kennung, die dieses Crate ausgeben kann,
//! vorab hier. Ein Test lässt alle Regeln über Fixtures laufen und prüft, dass
//! `findings` und `rule_runs` keine hier nicht deklarierte Kennung enthalten.

use a11y_report::{Severity, WcagLevel};

use crate::locale::{Locale, de_text, pick};

/// Was über eine Regel unabhängig vom Lauf feststeht.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Meta {
    /// Befund-Kennung, stabil über alle Oberflächen.
    pub id: &'static str,
    /// WCAG-Erfolgskriterien, die mit der Regel stehen und fallen. Leer bei
    /// Prüfungen ohne Erfolgskriterium (Empfehlungen, [`Basis::BestPractice`]).
    ///
    /// [`Basis::BestPractice`]: a11y_report::Basis::BestPractice
    pub wcag: &'static [&'static str],
    pub primary_wcag: Option<&'static str>,
    /// Vorgabeschwere; einzelne Befunde dürfen abweichen.
    pub severity: Severity,
    /// Braucht die Regel Layout-Boxen?
    pub needs_boxes: bool,
    /// Braucht die Regel einen Screenshot?
    pub needs_screenshot: bool,
    /// Kann die Regel `Outcome::Fail` liefern? Alles andere ist `Review`.
    pub may_fail: bool,
    pub help: &'static str,
    /// Derselbe Hinweis auf Deutsch; ohne das Feature `de` leer.
    pub help_de: &'static str,
}

impl Meta {
    pub fn help_in(&self, locale: Locale) -> &'static str {
        pick!(locale, self.help, self.help_de)
    }

    pub fn level(&self) -> Option<WcagLevel> {
        self.primary_wcag.and_then(WcagLevel::of_criterion)
    }
}

/// Alle Regeln dieses Crates. `visual/regression` läuft nicht über
/// [`run`](crate::run), sondern über [`baseline_report`](crate::baseline_report).
pub static METAS: &[Meta] = &[
    Meta {
        id: "visual/text-overlap",
        wcag: &["1.4.4", "1.4.12"],
        primary_wcag: Some("1.4.12"),
        severity: Severity::Medium,
        needs_boxes: true,
        needs_screenshot: false,
        may_fail: false,
        help: "Text boxes that are neither nested nor adjacent should not overlap; \
               overlapping text is unreadable when text is enlarged or spaced.",
        help_de: de_text!(
            "Textboxen, die weder verschachtelt noch benachbart sind, sollten sich nicht \
             überlappen; überlappender Text ist bei Vergrößerung oder Abstandsänderung \
             nicht lesbar."
        ),
    },
    Meta {
        id: "visual/viewport-overflow",
        wcag: &["1.4.10"],
        primary_wcag: Some("1.4.10"),
        severity: Severity::High,
        needs_boxes: true,
        needs_screenshot: false,
        may_fail: true,
        help: "At a viewport of 320 CSS pixels content must not need horizontal scrolling \
               (except two-dimensional content such as tables, maps and images).",
        help_de: de_text!(
            "Bei 320 CSS-Pixeln Viewportbreite darf Inhalt kein waagerechtes Scrollen \
             erfordern (ausgenommen zweidimensionaler Inhalt wie Tabellen, Karten und Bilder)."
        ),
    },
    Meta {
        id: "visual/container-clipped",
        wcag: &["1.4.4", "1.4.12"],
        primary_wcag: Some("1.4.12"),
        severity: Severity::Medium,
        needs_boxes: true,
        needs_screenshot: false,
        may_fail: false,
        help: "Text must not extend beyond a container that clips its overflow; \
               the cut-off part is lost to the reader.",
        help_de: de_text!(
            "Text darf nicht über einen Container hinausragen, der Überlauf abschneidet; \
             der abgeschnittene Teil geht für Lesende verloren."
        ),
    },
    Meta {
        id: "visual/target-size-minimum",
        wcag: &["2.5.8"],
        primary_wcag: Some("2.5.8"),
        severity: Severity::Medium,
        needs_boxes: true,
        needs_screenshot: false,
        may_fail: true,
        help: "Targets need at least 24 × 24 CSS pixels, or enough spacing: a 24 px circle \
               centred on the target must not touch another target or the circle of \
               another undersized target.",
        help_de: de_text!(
            "Ziele brauchen mindestens 24 × 24 CSS-Pixel oder genug Abstand: Ein Kreis von \
             24 px Durchmesser um die Mitte des Ziels darf kein anderes Ziel und nicht den \
             Kreis eines anderen zu kleinen Ziels berühren."
        ),
    },
    Meta {
        id: "visual/fixed-obscures-content",
        wcag: &["2.4.11", "2.4.12"],
        primary_wcag: Some("2.4.11"),
        severity: Severity::Medium,
        needs_boxes: true,
        needs_screenshot: false,
        may_fail: false,
        help: "A fixed or sticky element should not cover interactive content; a focused \
               component must not be entirely hidden (2.4.11) and ideally not partly (2.4.12).",
        help_de: de_text!(
            "Ein fixiertes oder klebendes Element sollte interaktiven Inhalt nicht \
             überdecken; ein fokussiertes Bedienelement darf nicht ganz (2.4.11) und \
             idealerweise nicht teilweise (2.4.12) verdeckt sein."
        ),
    },
    Meta {
        id: "visual/blank-viewport",
        wcag: &[],
        primary_wcag: None,
        severity: Severity::Medium,
        needs_boxes: false,
        needs_screenshot: true,
        may_fail: false,
        help: "A viewport that is almost entirely one colour usually means a render error, \
               missing CSS or a script that did not finish.",
        help_de: de_text!(
            "Ein Viewport in nahezu einer einzigen Farbe deutet meist auf einen \
             Darstellungsfehler, fehlendes CSS oder ein nicht fertiges Skript."
        ),
    },
    Meta {
        id: "visual/broken-image-box",
        wcag: &[],
        primary_wcag: None,
        severity: Severity::Medium,
        needs_boxes: true,
        needs_screenshot: true,
        may_fail: false,
        help: "An image box of significant size that rendered as one flat colour may be \
               a broken or empty image.",
        help_de: de_text!(
            "Eine Bildbox von nennenswerter Größe, die in einer einzigen Farbfläche \
             gerendert wurde, kann ein defektes oder leeres Bild sein."
        ),
    },
    Meta {
        id: "visual/text-edge-clip",
        wcag: &["1.4.4", "1.4.12"],
        primary_wcag: Some("1.4.12"),
        severity: Severity::Medium,
        needs_boxes: true,
        needs_screenshot: true,
        may_fail: false,
        help: "Glyph pixels directly at the clip edge of a text box suggest that the text \
               is cut off.",
        help_de: de_text!(
            "Glyphenpixel unmittelbar an der Beschneidungskante einer Textbox deuten auf \
             abgeschnittenen Text."
        ),
    },
    Meta {
        id: "visual/regression",
        wcag: &[],
        primary_wcag: None,
        severity: Severity::Low,
        needs_boxes: false,
        needs_screenshot: true,
        may_fail: false,
        help: "The screenshot differs from the stored baseline beyond the configured tolerance.",
        help_de: de_text!(
            "Der Screenshot weicht über die eingestellte Toleranz hinaus von der \
             gespeicherten Baseline ab."
        ),
    },
];

/// Die Deklaration zu einer Kennung.
pub fn meta(id: &str) -> Option<&'static Meta> {
    METAS.iter().find(|m| m.id == id)
}
