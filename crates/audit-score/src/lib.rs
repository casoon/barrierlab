//! Transparente, profilbasierte Bewertung über einem [`a11y_report::Report`].
//!
//! `a11y-report` hat bewusst keinen Score: Ein Prozentwert würde die vier
//! Zustände `Fail`, `Review`, `Pass` und `Untested` und die Frage „lief die
//! Regel überhaupt?" einebnen. Dieses Crate ist das **Opt-in** für Hosts, die
//! trotzdem eine Kennzahl brauchen (Dashboards, CI-Gates) — und es hält die
//! Aussage ehrlich, indem es **zwei getrennte Zahlen** liefert, die nie
//! verrechnet werden:
//!
//! - [`ScoreResult::score`] — Abzüge aus den tatsächlich gelaufenen Befunden,
//!   `0.0..=100.0`, auf eine Nachkommastelle gerundet.
//! - [`ScoreResult::coverage`] — Anteil der Regeln, die tatsächlich gelaufen
//!   sind, `0.0..=1.0`. „100 Punkte bei 35 % Abdeckung" bleibt sichtbar.
//!
//! Jeder Abzug steht im [`ScoreResult::breakdown`]; [`GatePolicy`] macht daraus
//! eine deterministische Entscheidung [`GateDecision`] (`Pass`, `Warn`, `Fail`).
//!
//! # Abbildung auf `a11y-report`
//!
//! | `a11y-report` | hier |
//! |---|---|
//! | `Outcome::Fail` | Abzug nach [`ScoringProfile::fail_penalties`] |
//! | `Outcome::Review` | Abzug nach [`ScoringProfile::review_penalties`], zählt in `open_reviews` |
//! | `Outcome::Review` + `Basis::BestPractice` | kein Abzug, eigener Zähler `best_practice_notes` |
//! | `Outcome::Pass` | kein Abzug |
//! | `Outcome::Untested` | kein Abzug, Zähler `untested_findings` (kein Urteil, kein Punkt) |
//! | `RuleRun` mit `not_run == None` | gelaufen, zählt für `coverage` |
//! | `RuleRun` mit `NotRun::{CapabilityMissing, Disabled, Errored}` | Lücke, senkt `coverage` |
//! | `RuleRun` mit `NotRun::NotApplicable` | nichts zu prüfen: weder Lücke noch gelaufen |
//!
//! `Severity` hat vier Stufen (`Low`, `Medium`, `High`, `Critical`); eine Stufe
//! „Info" gibt es im Befundmodell nicht, also auch keine Gewichtung dafür.
//!
//! Das Crate rechnet nur: kein Dateisystem, keine Uhr, keine Zufallswerte;
//! Ausgaben sind in fester Reihenfolge (`BTreeMap`, sortierte `Vec`).

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

use std::collections::BTreeMap;

use a11y_report::{Basis, NotRun, Outcome, Report, Severity};
use serde::{Deserialize, Serialize};

/// Gewichte je Schweregrad, passend 1:1 zu [`a11y_report::Severity`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SeverityWeights {
    pub critical: f64,
    pub high: f64,
    pub medium: f64,
    pub low: f64,
}

impl SeverityWeights {
    /// Alle Gewichte null.
    pub const ZERO: SeverityWeights = SeverityWeights {
        critical: 0.0,
        high: 0.0,
        medium: 0.0,
        low: 0.0,
    };

    /// Gewicht für einen Schweregrad.
    pub fn get(&self, severity: Severity) -> f64 {
        match severity {
            Severity::Critical => self.critical,
            Severity::High => self.high,
            Severity::Medium => self.medium,
            Severity::Low => self.low,
        }
    }
}

/// Zähler je Schweregrad.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeverityCounts {
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
}

impl SeverityCounts {
    fn bump(&mut self, severity: Severity) {
        match severity {
            Severity::Critical => self.critical += 1,
            Severity::High => self.high += 1,
            Severity::Medium => self.medium += 1,
            Severity::Low => self.low += 1,
        }
    }

    /// Anzahl mit Schweregrad `min` oder höher.
    pub fn at_least(&self, min: Severity) -> usize {
        let mut n = self.critical;
        if min <= Severity::High {
            n += self.high;
        }
        if min <= Severity::Medium {
            n += self.medium;
        }
        if min <= Severity::Low {
            n += self.low;
        }
        n
    }
}

/// Bewertungsprofil: wie viele Punkte welcher Befund kostet.
///
/// Ein Profil ist reine Konfiguration und serialisierbar, damit ein Host es in
/// seiner Konfigurationsdatei ablegen kann. Mit `..ScoringProfile::balanced()`
/// lässt sich ein eigenes Profil aus einem Vorbild ableiten.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoringProfile {
    pub name: String,
    /// Abzug in Punkten je `Outcome::Fail` nach Schweregrad.
    pub fail_penalties: SeverityWeights,
    /// Abzug in Punkten je `Outcome::Review` nach Schweregrad (Empfehlungen
    /// mit `Basis::BestPractice` zählen nie).
    pub review_penalties: SeverityWeights,
    /// Höchster Gesamtabzug je `rule_id`. Verhindert, dass eine Massenregel
    /// (50 fehlende `alt`-Attribute) alles andere unsichtbar macht.
    #[serde(default)]
    pub max_penalty_per_rule: Option<f64>,
    /// Multiplikatoren je Regel-Präfix, z. B. `("visual/", 1.5)`.
    ///
    /// **Der längste passende Präfix gewinnt**; bei gleichem Präfix zweimal die
    /// erste Angabe. Der leere Präfix `""` passt auf jede Regel und wirkt damit
    /// als Standardgewicht. Ohne Treffer gilt 1.0. Der Multiplikator wirkt auf
    /// jeden Abzug der Regel, vor dem Deckel.
    #[serde(default)]
    pub prefix_weights: Vec<(String, f64)>,
}

impl ScoringProfile {
    /// Strenge WCAG-Sicht: harte Abzüge, nur gesicherte Fails zählen.
    ///
    /// - Fail 20 / 10 / 5 / 1 (kritisch/hoch/mittel/niedrig): zwei kritische
    ///   Fails ziehen 40 Punkte, fünf mittlere 25 — ein Verstoß gegen ein
    ///   Erfolgskriterium soll schmerzen, nicht in der Masse verschwinden.
    /// - Review 0: ein heuristischer Verdacht ist kein Verstoß; er erscheint in
    ///   `open_reviews`, kostet aber keine Punkte.
    /// - Deckel 50 je Regel: eine Regel allein kann nie mehr als die Hälfte
    ///   nehmen, damit die übrigen Befunde sichtbar bleiben.
    pub fn wcag_strict() -> Self {
        ScoringProfile {
            name: "wcag_strict".into(),
            fail_penalties: SeverityWeights {
                critical: 20.0,
                high: 10.0,
                medium: 5.0,
                low: 1.0,
            },
            review_penalties: SeverityWeights::ZERO,
            max_penalty_per_rule: Some(50.0),
            prefix_weights: Vec::new(),
        }
    }

    /// Ausgewogenes Standardprofil für Dashboards.
    ///
    /// - Fail 10 / 5 / 2 / 0.5: etwa halb so streng wie `wcag_strict`; zehn
    ///   gleichartige mittlere Fails kosten 20 Punkte, nicht 50.
    /// - Review 2 / 1 / 0.5 / 0: offene Fragen drücken den Score leicht, damit
    ///   ungeprüfte Verdachtsfälle nicht gratis sind, aber nie so stark wie ein
    ///   bestätigter Fail (höchstens ein Fünftel).
    /// - Deckel 15 je Regel: eine Massenregel kostet höchstens 15 Punkte.
    pub fn balanced() -> Self {
        ScoringProfile {
            name: "balanced".into(),
            fail_penalties: SeverityWeights {
                critical: 10.0,
                high: 5.0,
                medium: 2.0,
                low: 0.5,
            },
            review_penalties: SeverityWeights {
                critical: 2.0,
                high: 1.0,
                medium: 0.5,
                low: 0.0,
            },
            max_penalty_per_rule: Some(15.0),
            prefix_weights: Vec::new(),
        }
    }

    /// Wie `balanced`, aber mit Schwerpunkt auf visuellen Regeln.
    ///
    /// Gleiche Abzüge und Deckel wie [`balanced`](Self::balanced); zusätzlich
    /// zählen Regeln mit dem Präfix `visual/` das 1,5-fache, alle übrigen das
    /// 0,75-fache (leerer Präfix als Standardgewicht, der längere `visual/`
    /// gewinnt). So bleibt ein Verstoß außerhalb der visuellen Prüfung
    /// sichtbar, steht aber nicht im Vordergrund.
    pub fn visual_focus() -> Self {
        ScoringProfile {
            name: "visual_focus".into(),
            prefix_weights: vec![("visual/".into(), 1.5), (String::new(), 0.75)],
            ..Self::balanced()
        }
    }

    /// Multiplikator für eine Regel: längster passender Präfix, sonst 1.0.
    pub fn prefix_weight(&self, rule_id: &str) -> f64 {
        let mut best: Option<(usize, f64)> = None;
        for (prefix, weight) in &self.prefix_weights {
            if rule_id.starts_with(prefix.as_str())
                && best.is_none_or(|(len, _)| prefix.len() > len)
            {
                best = Some((prefix.len(), *weight));
            }
        }
        best.map_or(1.0, |(_, w)| w)
    }
}

impl Default for ScoringProfile {
    fn default() -> Self {
        Self::balanced()
    }
}

/// Wie sich der Abzug einer Regel zusammensetzt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleDeduction {
    pub rule_id: String,
    /// Anzahl der Befunde, die einen Abzug größer null erzeugt haben.
    pub finding_count: usize,
    /// Summe der Abzüge vor dem Deckel.
    pub raw_deduction: f64,
    /// Abzug nach `max_penalty_per_rule`. `raw > capped` heißt: der Deckel griff.
    pub capped_deduction: f64,
}

/// Ergebnis von [`evaluate`]. `score` und `coverage` sind getrennt und werden
/// nie zu einer Zahl verrechnet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreResult {
    pub profile: String,
    /// `0.0..=100.0`, auf eine Nachkommastelle gerundet.
    pub score: f64,
    /// `0.0..=1.0`: `executed / (executed + not_run)`. Ohne jeden Vermerk
    /// (0/0) ist die Abdeckung `0.0`, nie `NaN`.
    pub coverage: f64,
    pub executed_rules: usize,
    /// Regeln, die nicht liefen und eine Lücke sind (`CapabilityMissing`,
    /// `Disabled`, `Errored`).
    pub not_run_rules: usize,
    /// Regeln mit `NotRun::NotApplicable`: nichts zu prüfen, nicht in `coverage`.
    pub not_applicable_rules: usize,
    /// `Outcome::Review`-Befunde, ohne Empfehlungen.
    pub open_reviews: usize,
    /// Empfehlungen (`Basis::BestPractice`); kosten nie Punkte.
    pub best_practice_notes: usize,
    /// `Outcome::Untested`-Befunde: manuelle Prüfliste, kein Urteil.
    pub untested_findings: usize,
    /// `Outcome::Fail`-Befunde je Schweregrad (Grundlage von [`GatePolicy`]).
    pub fail_counts: SeverityCounts,
    /// Summe aller gedeckelten Abzüge vor Rundung und Clamping.
    pub total_deduction: f64,
    /// Nach `capped_deduction` absteigend, dann `rule_id` aufsteigend sortiert;
    /// nur Regeln mit Abzug größer null.
    pub breakdown: Vec<RuleDeduction>,
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// Berechnet Score und Abdeckung eines Berichts nach einem Profil.
pub fn evaluate(report: &Report, profile: &ScoringProfile) -> ScoreResult {
    let mut raw: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    let mut open_reviews = 0;
    let mut best_practice_notes = 0;
    let mut untested_findings = 0;
    let mut fail_counts = SeverityCounts::default();

    for f in &report.findings {
        let weights = match f.outcome {
            Outcome::Fail => {
                fail_counts.bump(f.severity);
                Some(&profile.fail_penalties)
            }
            Outcome::Review if f.basis == Basis::BestPractice => {
                best_practice_notes += 1;
                None
            }
            Outcome::Review => {
                open_reviews += 1;
                Some(&profile.review_penalties)
            }
            Outcome::Untested => {
                untested_findings += 1;
                None
            }
            Outcome::Pass => None,
        };
        let Some(weights) = weights else { continue };
        // `max(0.0)`: ein negatives oder NaN-Gewicht darf nie Punkte schenken.
        let deduction = (weights.get(f.severity) * profile.prefix_weight(&f.rule_id)).max(0.0);
        if deduction > 0.0 {
            let e = raw.entry(f.rule_id.as_str()).or_insert((0, 0.0));
            e.0 += 1;
            e.1 += deduction;
        }
    }

    let mut breakdown: Vec<RuleDeduction> = raw
        .into_iter()
        .map(|(rule_id, (finding_count, raw_deduction))| RuleDeduction {
            rule_id: rule_id.to_owned(),
            finding_count,
            raw_deduction,
            capped_deduction: match profile.max_penalty_per_rule {
                Some(cap) => raw_deduction.min(cap.max(0.0)),
                None => raw_deduction,
            },
        })
        .collect();
    breakdown.sort_by(|a, b| {
        b.capped_deduction
            .total_cmp(&a.capped_deduction)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });

    let total_deduction: f64 = breakdown.iter().map(|d| d.capped_deduction).sum();
    let score = round1((100.0 - total_deduction).clamp(0.0, 100.0));

    let (mut executed, mut gaps, mut not_applicable) = (0usize, 0usize, 0usize);
    for run in &report.rule_runs {
        match run.not_run {
            None => executed += 1,
            Some(NotRun::NotApplicable) => not_applicable += 1,
            // `NotRun` ist `non_exhaustive`: Unbekanntes gilt vorsichtig als Lücke.
            Some(_) => gaps += 1,
        }
    }
    let denominator = executed + gaps;
    let coverage = if denominator == 0 {
        0.0
    } else {
        executed as f64 / denominator as f64
    };

    ScoreResult {
        profile: profile.name.clone(),
        score,
        coverage,
        executed_rules: executed,
        not_run_rules: gaps,
        not_applicable_rules: not_applicable,
        open_reviews,
        best_practice_notes,
        untested_findings,
        fail_counts,
        total_deduction,
        breakdown,
    }
}

/// Entscheidung eines CI-Gates. Geordnet: `Pass < Warn < Fail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GateDecision {
    Pass,
    Warn,
    Fail,
}

/// Welche Prüfung des Gates angeschlagen hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateCheck {
    Score,
    Coverage,
    BlockingFails,
}

/// Ein einzelner Grund für `Warn` oder `Fail`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GateReason {
    pub check: GateCheck,
    /// `Warn` oder `Fail`.
    pub level: GateDecision,
    pub actual: f64,
    pub threshold: f64,
}

/// Ergebnis von [`GatePolicy::decide`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateResult {
    /// Schwerste Entscheidung über alle Gründe, ohne Gründe `Pass`.
    pub decision: GateDecision,
    pub reasons: Vec<GateReason>,
}

/// Schwellen eines CI-Gates. `None` schaltet die Prüfung ab.
///
/// Grenzwerte: Score und Abdeckung schlagen **strikt unterhalb** der Schwelle
/// an (`score < min_score`); ein Wert genau auf der Schwelle besteht. Bei den
/// blockierenden Fails schlägt das Gate an, wenn die Anzahl **größer** als
/// `max_blocking_fails` ist. Lässt sich ein Wert nicht mit der Schwelle
/// vergleichen (`NaN`), gilt die Prüfung als nicht bestanden.
///
/// Fail-Schwellen führen zu [`GateDecision::Fail`], Warn-Schwellen zu
/// [`GateDecision::Warn`]. Gilt für dieselbe Größe beides, steht nur der
/// `Fail`-Grund im Ergebnis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GatePolicy {
    /// `Fail`, wenn `score` darunter liegt.
    #[serde(default)]
    pub min_score: Option<f64>,
    /// `Warn`, wenn `score` darunter liegt.
    #[serde(default)]
    pub warn_score: Option<f64>,
    /// `Fail`, wenn `coverage` darunter liegt.
    #[serde(default)]
    pub min_coverage: Option<f64>,
    /// `Warn`, wenn `coverage` darunter liegt.
    #[serde(default)]
    pub warn_coverage: Option<f64>,
    /// `Fail`, wenn mehr `Outcome::Fail`-Befunde ab `blocking_severity`
    /// vorliegen. `Some(0)` heißt „kein einziger".
    #[serde(default)]
    pub max_blocking_fails: Option<usize>,
    /// Ab welchem Schweregrad ein Fail blockiert (`High` = hoch und kritisch).
    /// Fehlt das Feld im JSON, gilt `High` wie in [`GatePolicy::default`].
    #[serde(default = "default_blocking_severity")]
    pub blocking_severity: Severity,
}

fn default_blocking_severity() -> Severity {
    Severity::High
}

impl Default for GatePolicy {
    /// Score unter 70 oder Abdeckung unter 0,5 oder irgendein kritischer/hoher
    /// Fail: `Fail`. Score unter 90 oder Abdeckung unter 0,8: `Warn`.
    fn default() -> Self {
        GatePolicy {
            min_score: Some(70.0),
            warn_score: Some(90.0),
            min_coverage: Some(0.5),
            warn_coverage: Some(0.8),
            max_blocking_fails: Some(0),
            blocking_severity: Severity::High,
        }
    }
}

impl GatePolicy {
    /// Wertet ein [`ScoreResult`] gegen die Schwellen aus.
    pub fn decide(&self, result: &ScoreResult) -> GateResult {
        let mut reasons = Vec::new();
        // Unvergleichbares (NaN) besteht nicht.
        let misses = |actual: f64, t: f64| {
            actual
                .partial_cmp(&t)
                .is_none_or(|o| o == std::cmp::Ordering::Less)
        };
        let mut below = |check, actual: f64, fail: Option<f64>, warn: Option<f64>| {
            if let Some(t) = fail.filter(|t| misses(actual, *t)) {
                reasons.push(GateReason {
                    check,
                    level: GateDecision::Fail,
                    actual,
                    threshold: t,
                });
            } else if let Some(t) = warn.filter(|t| misses(actual, *t)) {
                reasons.push(GateReason {
                    check,
                    level: GateDecision::Warn,
                    actual,
                    threshold: t,
                });
            }
        };
        below(
            GateCheck::Score,
            result.score,
            self.min_score,
            self.warn_score,
        );
        below(
            GateCheck::Coverage,
            result.coverage,
            self.min_coverage,
            self.warn_coverage,
        );
        if let Some(max) = self.max_blocking_fails {
            let n = result.fail_counts.at_least(self.blocking_severity);
            if n > max {
                reasons.push(GateReason {
                    check: GateCheck::BlockingFails,
                    level: GateDecision::Fail,
                    actual: n as f64,
                    threshold: max as f64,
                });
            }
        }
        let decision = reasons
            .iter()
            .map(|r| r.level)
            .max()
            .unwrap_or(GateDecision::Pass);
        GateResult { decision, reasons }
    }
}

/// Kurzform: [`evaluate`] und danach [`GatePolicy::decide`].
pub fn evaluate_gate(
    report: &Report,
    profile: &ScoringProfile,
    policy: &GatePolicy,
) -> (ScoreResult, GateResult) {
    let result = evaluate(report, profile);
    let gate = policy.decide(&result);
    (result, gate)
}
