//! Der Lauf über alle Regeln und die Bestandsführung in `rule_runs`.

use a11y_report::{Finding, NotRun, Report, RuleRun};

use crate::anomalies;
use crate::geometry::Tree;
use crate::layout;
use crate::locale::{Locale, tr};
use crate::model::VisualSnapshot;
use crate::pixels::{Pixels, view_is_valid};
use crate::registry::{METAS, Meta};

/// Was eine Regel nach dem Lauf über sich sagt.
pub(crate) enum Applic {
    /// Gelaufen, die Befunde stehen in der Ausgabe (gegebenenfalls keine).
    Ran,
    /// Auf dieser Seite gibt es nichts zu prüfen.
    NotApplicable(String),
    /// Die Eingabe ist in sich unbrauchbar.
    Errored(String),
    /// Der Regel fehlt ein Teil der Eingabe, den nur der Host liefern kann.
    Missing(String),
}

pub(crate) type GeometryRule = fn(&VisualSnapshot<'_>, &Tree, Locale, &mut Vec<Finding>) -> Applic;
pub(crate) type PixelRule =
    fn(&VisualSnapshot<'_>, &Pixels<'_>, Locale, &mut Vec<Finding>) -> Applic;

pub(crate) enum Runner {
    Geometry(GeometryRule),
    Pixel(PixelRule),
}

/// Die Läufer in Berichtsreihenfolge. Jede Kennung in [`METAS`] außer
/// `visual/regression` steht genau einmal darin (ein Test prüft das).
pub(crate) static RUNNERS: &[(&str, Runner)] = &[
    (
        "visual/text-overlap",
        Runner::Geometry(layout::text_overlap),
    ),
    (
        "visual/viewport-overflow",
        Runner::Geometry(layout::viewport_overflow),
    ),
    (
        "visual/container-clipped",
        Runner::Geometry(layout::container_clipped),
    ),
    (
        "visual/fixed-obscures-content",
        Runner::Geometry(layout::fixed_obscures_content),
    ),
    (
        "visual/blank-viewport",
        Runner::Pixel(anomalies::blank_viewport),
    ),
    (
        "visual/broken-image-box",
        Runner::Pixel(anomalies::broken_image_box),
    ),
];

/// Führt alle Regeln aus, mit englischen Texten.
///
/// Keine Regel verschwindet still aus dem Bericht:
///
/// - ohne Screenshot stehen die pixelbasierten Regeln mit
///   `NotRun::CapabilityMissing` und Grund in `rule_runs`,
/// - ohne Boxen die geometriebasierten,
/// - ein in sich unbrauchbarer Screenshot (Pufferlänge, ungültiges
///   `device_pixel_ratio`) oder Viewport ergibt `NotRun::Errored`,
/// - eine Regel, auf die die Seite nichts anbietet (kein Bild, keine fixierte
///   Box), steht mit `NotRun::NotApplicable`.
///
/// `visual/regression` läuft nicht hier, sondern über
/// [`baseline_report`](crate::baseline_report): Ein Baseline-Vergleich
/// braucht ein zweites Bild.
pub fn run(snapshot: &VisualSnapshot<'_>) -> Report {
    run_in(snapshot, Locale::En)
}

/// Wie [`run`], mit Befundtexten in der gewählten Sprache.
pub fn run_in(snapshot: &VisualSnapshot<'_>, locale: Locale) -> Report {
    let mut report = Report::new();
    let screenshot = check_screenshot(snapshot, locale);
    let tree = (!snapshot.boxes.is_empty()).then(|| Tree::new(&snapshot.boxes));

    for (id, runner) in RUNNERS {
        let Some(meta) = METAS.iter().find(|m| m.id == *id) else {
            continue;
        };
        let record = |r: RuleRun| r.with_wcag(meta.wcag.iter().copied());

        if meta.needs_boxes && snapshot.boxes.is_empty() {
            report.record(record(
                RuleRun::not_run(meta.id, NotRun::CapabilityMissing).with_reason(tr!(
                    locale,
                    "no layout boxes supplied",
                    "keine Layout-Boxen übergeben"
                )),
            ));
            continue;
        }
        let pixels = match (&screenshot, meta.needs_screenshot) {
            (Screenshot::Missing, true) => {
                report.record(record(
                    RuleRun::not_run(meta.id, NotRun::CapabilityMissing).with_reason(tr!(
                        locale,
                        "no screenshot supplied",
                        "kein Screenshot übergeben"
                    )),
                ));
                continue;
            }
            (Screenshot::Invalid(why), true) => {
                report.record(record(
                    RuleRun::not_run(meta.id, NotRun::Errored).with_reason(why.clone()),
                ));
                continue;
            }
            (Screenshot::Valid(p), _) => Some(p),
            _ => None,
        };
        let mut found = Vec::new();
        let applic = match (runner, pixels) {
            (Runner::Geometry(f), _) => {
                let Some(t) = tree.as_ref() else {
                    continue;
                };
                f(snapshot, t, locale, &mut found)
            }
            (Runner::Pixel(f), Some(p)) => f(snapshot, p, locale, &mut found),
            // Pixelregeln brauchen `needs_screenshot`; die Tabelle ist per Test abgesichert.
            (Runner::Pixel(_), None) => Applic::Errored(tr!(
                locale,
                "no screenshot supplied",
                "kein Screenshot übergeben"
            )),
        };
        match applic {
            Applic::Ran => {
                let stamped = found.into_iter().map(|f| stamp(meta, locale, f));
                let found: Vec<Finding> = stamped.collect();
                report.record(record(RuleRun::ran(meta.id, found.len())));
                report.extend(found);
            }
            Applic::NotApplicable(why) => {
                report.record(record(
                    RuleRun::not_run(meta.id, NotRun::NotApplicable).with_reason(why),
                ));
            }
            Applic::Missing(why) => {
                report.record(record(
                    RuleRun::not_run(meta.id, NotRun::CapabilityMissing).with_reason(why),
                ));
            }
            Applic::Errored(why) => {
                report.record(record(
                    RuleRun::not_run(meta.id, NotRun::Errored).with_reason(why),
                ));
            }
        }
    }
    report.finish()
}

/// Ergänzt, was aus der Deklaration folgt: WCAG-Bezug (sofern die Regel keinen
/// engeren gesetzt hat und der Befund keine Empfehlung ist), Stufe und Hinweis.
pub(crate) fn stamp(meta: &Meta, locale: Locale, mut f: Finding) -> Finding {
    if f.basis.is_criterion() && f.wcag.is_empty() {
        f.wcag = meta.wcag.iter().map(|s| (*s).to_string()).collect();
    }
    if f.wcag_level.is_none() {
        f.wcag_level = f
            .wcag
            .first()
            .and_then(|c| a11y_report::WcagLevel::of_criterion(c));
    }
    if f.help.is_none() {
        f.help = Some(meta.help_in(locale).to_string());
    }
    f
}

enum Screenshot<'a> {
    Missing,
    Invalid(String),
    Valid(Pixels<'a>),
}

fn check_screenshot<'a>(s: &VisualSnapshot<'a>, locale: Locale) -> Screenshot<'a> {
    let Some(view) = s.screenshot else {
        return Screenshot::Missing;
    };
    if !view_is_valid(&view) {
        return Screenshot::Invalid(tr!(
            locale,
            "the screenshot buffer does not match width × height × 4",
            "der Screenshot-Puffer passt nicht zu Breite × Höhe × 4"
        ));
    }
    let dpr = s.device_pixel_ratio;
    if !(dpr.is_finite() && dpr > 0.0) {
        return Screenshot::Invalid(tr!(
            locale,
            "device_pixel_ratio is not a positive number",
            "device_pixel_ratio ist keine positive Zahl"
        ));
    }
    if !(s.viewport.x.is_finite() && s.viewport.y.is_finite()) {
        return Screenshot::Invalid(tr!(
            locale,
            "the viewport origin is not finite",
            "der Ursprung des Viewports ist nicht endlich"
        ));
    }
    Screenshot::Valid(Pixels {
        view,
        dpr,
        origin: (s.viewport.x, s.viewport.y),
    })
}
