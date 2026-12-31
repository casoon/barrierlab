//! Baseline-Vergleich: Entscheidungslogik über `pixel_diff`.
//!
//! Kein Dateisystem, kein Git: Der Host lädt die Baseline und übergibt sie.
//! Dieses Modul entscheidet nur, ob eine Abweichung die Toleranz übersteigt.

use a11y_report::{Evidence, Finding, NotRun, Report, RuleRun, Severity};
use pixel_diff::{DiffOptions, PixelError, PixelRect, RgbaView, diff, ssim_ignoring};
use serde::{Deserialize, Serialize};

use crate::locale::{Locale, tr};

const RULE: &str = "visual/regression";

/// Ein benannter Bereich, der beim Vergleich ausgespart wird (Uhr, Werbung,
/// Zufallsbild). Der Name hält fest, *warum*; `rect` liegt in Gerätepixeln
/// der Bilder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IgnoreRegion {
    pub name: String,
    pub rect: PixelRect,
}

/// Toleranz des Vergleichs. Die Vorgaben sind ein Ausgangspunkt, kein Urteil:
/// Wie viel Abweichung eine Seite verträgt, hängt von ihr ab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BaselinePolicy {
    /// Größter erlaubter Anteil abweichender Pixel (0 bis 1), bezogen auf die
    /// nicht ausgesparten Pixel.
    pub max_diff_ratio: f64,
    /// Kleinste erlaubte strukturelle Ähnlichkeit (SSIM, 0 bis 1). `None`
    /// schaltet die Prüfung ab.
    pub min_ssim: Option<f64>,
    /// Farbschwelle von `pixel_diff` (0 bis 1; kleiner ist strenger).
    pub threshold: f64,
    /// Kantenglättung als Abweichung zählen?
    pub include_aa: bool,
    /// Rasterweite, mit der abweichende Pixel zu Bereichen zusammengefasst
    /// werden; `None` liefert keine Cluster.
    pub cluster_distance: Option<u32>,
    pub ignore_regions: Vec<IgnoreRegion>,
}

impl Default for BaselinePolicy {
    fn default() -> Self {
        BaselinePolicy {
            max_diff_ratio: 0.001,
            min_ssim: Some(0.99),
            threshold: 0.1,
            include_aa: false,
            cluster_distance: Some(8),
            ignore_regions: Vec::new(),
        }
    }
}

/// Ergebnis des Vergleichs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum BaselineVerdict {
    /// Innerhalb der Toleranz.
    Match,
    /// Über der Toleranz (Pixelanteil oder SSIM).
    Regressed {
        diff_ratio: f64,
        ssim: f64,
        /// Bereiche der Abweichung, nach `y`, dann `x` sortiert.
        clusters: Vec<PixelRect>,
    },
    /// Die Bilder sind verschieden groß; ein Pixelvergleich ist nicht möglich.
    DimensionChanged {
        baseline: (u32, u32),
        current: (u32, u32),
    },
    /// Es gibt keine Baseline.
    MissingBaseline,
}

/// Vergleicht einen Screenshot mit der Baseline.
///
/// Fehler nur für unbrauchbare Bilder (Pufferlänge, Nullgröße), eine
/// ungültige Farbschwelle, eine Toleranz `NaN` und Aussparungen, die das ganze
/// Bild bedecken (dann wurde nichts verglichen); unterschiedliche Größen sind
/// ein Ergebnis ([`BaselineVerdict::DimensionChanged`]), kein Fehler.
///
/// Ausgesparte Bereiche gelten auch für die SSIM, siehe
/// [`pixel_diff::ssim_ignoring`].
pub fn compare_baseline(
    baseline: Option<RgbaView<'_>>,
    current: RgbaView<'_>,
    policy: &BaselinePolicy,
) -> Result<BaselineVerdict, PixelError> {
    // Gegen `NaN` ist jeder Vergleich falsch; die Toleranz würde alles durchlassen.
    for tolerance in [Some(policy.max_diff_ratio), policy.min_ssim]
        .into_iter()
        .flatten()
    {
        if tolerance.is_nan() {
            return Err(PixelError::InvalidThreshold(tolerance));
        }
    }
    let current = RgbaView::new(current.width, current.height, current.data)?;
    let Some(baseline) = baseline else {
        return Ok(BaselineVerdict::MissingBaseline);
    };
    let baseline = RgbaView::new(baseline.width, baseline.height, baseline.data)?;
    if (baseline.width, baseline.height) != (current.width, current.height) {
        return Ok(BaselineVerdict::DimensionChanged {
            baseline: (baseline.width, baseline.height),
            current: (current.width, current.height),
        });
    }
    let options = DiffOptions {
        threshold: policy.threshold,
        include_aa: policy.include_aa,
        ignore_regions: policy.ignore_regions.iter().map(|r| r.rect).collect(),
        cluster_distance: policy.cluster_distance,
        compute_ssim: policy.min_ssim.is_some(),
        ..DiffOptions::default()
    };
    let result = diff(baseline, current, &options)?;
    if result.ignored_pixels == result.total_pixels {
        return Err(PixelError::NothingCompared);
    }
    if let Some(min_ssim) = policy.min_ssim {
        let Some(similarity) = result.ssim else {
            return Err(PixelError::NothingCompared);
        };
        if result.diff_ratio > policy.max_diff_ratio || similarity < min_ssim {
            return Ok(BaselineVerdict::Regressed {
                diff_ratio: result.diff_ratio,
                ssim: similarity,
                clusters: result.clusters,
            });
        }
        Ok(BaselineVerdict::Match)
    } else if result.diff_ratio > policy.max_diff_ratio {
        let similarity = ssim_ignoring(baseline, current, &options.ignore_regions)?.unwrap_or(1.0);
        Ok(BaselineVerdict::Regressed {
            diff_ratio: result.diff_ratio,
            ssim: similarity,
            clusters: result.clusters,
        })
    } else {
        Ok(BaselineVerdict::Match)
    }
}

impl BaselineVerdict {
    /// Der Befund zum Ergebnis: `Review` bei [`Regressed`](Self::Regressed) und
    /// [`DimensionChanged`](Self::DimensionChanged), sonst keiner.
    pub fn finding(&self, locale: Locale) -> Option<Finding> {
        match self {
            BaselineVerdict::Regressed {
                diff_ratio,
                ssim,
                clusters,
            } => Some(
                Finding::best_practice(
                    RULE,
                    tr!(
                        locale,
                        "The screenshot differs from the baseline: {:.3}% of the pixels changed, \
                         SSIM {:.3}, in {} region(s).",
                        "Der Screenshot weicht von der Baseline ab: {:.3} % der Pixel \
                         verändert, SSIM {:.3}, in {} Bereich(en).",
                        diff_ratio * 100.0,
                        ssim,
                        clusters.len()
                    ),
                )
                .with_severity(Severity::Low)
                .with_evidence([
                    Evidence::computed("diff_ratio", format!("{diff_ratio:.6}")),
                    Evidence::computed("ssim", format!("{ssim:.4}")),
                    Evidence::computed("clusters", clusters.len().to_string()),
                ]),
            ),
            BaselineVerdict::DimensionChanged { baseline, current } => Some(
                Finding::best_practice(
                    RULE,
                    tr!(
                        locale,
                        "The screenshot is {}×{}px, the baseline {}×{}px; the pixels cannot be \
                         compared.",
                        "Der Screenshot misst {}×{}px, die Baseline {}×{}px; die Pixel lassen \
                         sich nicht vergleichen.",
                        current.0,
                        current.1,
                        baseline.0,
                        baseline.1
                    ),
                )
                .with_severity(Severity::Low)
                .with_evidence([
                    Evidence::computed("baseline_size", format!("{}x{}", baseline.0, baseline.1)),
                    Evidence::computed("current_size", format!("{}x{}", current.0, current.1)),
                ]),
            ),
            BaselineVerdict::Match | BaselineVerdict::MissingBaseline => None,
        }
    }
}

/// Der Bericht zum Ergebnis, im selben Modell wie [`run`](crate::run), mit
/// englischen Texten.
///
/// Eine fehlende Baseline ist `NotRun::CapabilityMissing`, **nicht**
/// bestanden: Ohne Vergleichsbild wurde nichts verglichen.
pub fn baseline_report(verdict: &BaselineVerdict) -> Report {
    baseline_report_in(verdict, Locale::En)
}

/// Wie [`baseline_report`], mit Texten in der gewählten Sprache.
pub fn baseline_report_in(verdict: &BaselineVerdict, locale: Locale) -> Report {
    let meta = crate::registry::meta(RULE);
    let help = meta.map(|m| m.help_in(locale));
    let mut report = Report::new();
    match (verdict, verdict.finding(locale)) {
        (BaselineVerdict::MissingBaseline, _) => report.record(
            RuleRun::not_run(RULE, NotRun::CapabilityMissing).with_reason(tr!(
                locale,
                "no baseline supplied",
                "keine Baseline übergeben"
            )),
        ),
        (_, Some(mut f)) => {
            f.help = help.map(str::to_string);
            report.record(RuleRun::ran(RULE, 1));
            report.push(f);
        }
        (_, None) => report.record(RuleRun::ran(RULE, 0)),
    }
    report.finish()
}
