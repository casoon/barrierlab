//! Auswertung je Ziel: was eine Regel an einem Element oder am Dokument
//! tatsächlich festgestellt hat, auch wenn es nichts zu beanstanden gab.
//!
//! [`Report`](crate::Report) bleibt die Diagnose: Befunde und Vermerke, ob eine
//! Regel lief. Null Befunde sagen dort nicht, ob es überhaupt ein Ziel gab und
//! ob die Erwartung geprüft wurde. Genau das hält eine [`Evaluation`] fest. Sie
//! entsteht nur auf Wunsch und steht nicht im Bericht.
//!
//! Ein Ergebnis je Regel ist keine Aussage über ein Erfolgskriterium oder über
//! die Konformität der Seite.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::finding::{Evidence, Finding, Location};
use crate::identity::FindingId;
use crate::report::{InputNote, NotRun};

/// Das Ergebnis einer Auswertung. Die JSON-Namen sind die lokalen Namen der
/// `earl:OutcomeValue`-Instanzen, siehe [`EvaluationOutcome::as_earl`].
///
/// Nicht zu verwechseln mit [`Outcome`](crate::Outcome), dem Zustand eines
/// Befunds: `Fail` entspricht `failed`, `Review` entspricht `cantTell`;
/// `passed` und `inapplicable` lassen sich aus Befunden nicht ableiten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum EvaluationOutcome {
    /// Die Regel ist anwendbar, ihre Erwartung wurde geprüft und ist erfüllt.
    Passed,
    /// Die Erwartung ist nachweislich verletzt.
    Failed,
    /// Die Anwendbarkeit wurde vollständig ausgewertet, es gibt kein Ziel.
    Inapplicable,
    /// Geprüft, aber maschinell nicht entscheidbar.
    CantTell,
    /// Nicht oder nicht vollständig geprüft.
    Untested,
}

impl EvaluationOutcome {
    /// Der lokale EARL-Name, zugleich der Name im JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            EvaluationOutcome::Passed => "passed",
            EvaluationOutcome::Failed => "failed",
            EvaluationOutcome::Inapplicable => "inapplicable",
            EvaluationOutcome::CantTell => "cantTell",
            EvaluationOutcome::Untested => "untested",
        }
    }

    /// Der Bezeichner aus EARL 1.0 (<https://www.w3.org/TR/EARL10-Schema/>),
    /// Präfix `earl:` für `http://www.w3.org/ns/earl#`.
    pub fn as_earl(self) -> &'static str {
        match self {
            EvaluationOutcome::Passed => "earl:passed",
            EvaluationOutcome::Failed => "earl:failed",
            EvaluationOutcome::Inapplicable => "earl:inapplicable",
            EvaluationOutcome::CantTell => "earl:cantTell",
            EvaluationOutcome::Untested => "earl:untested",
        }
    }

    /// Fasst die Ergebnisse mehrerer Ziele zusammen. Das erste zutreffende gilt:
    ///
    /// 1. `failed`, wenn ein Ziel verletzt ist;
    /// 2. `cantTell`, wenn eines nicht entscheidbar ist;
    /// 3. `untested`, wenn eines ungeprüft blieb — Teilabdeckung bleibt sichtbar;
    /// 4. `passed`, wenn mindestens ein Ziel besteht;
    /// 5. `inapplicable`, wenn nur das festgestellt wurde.
    ///
    /// Ohne jedes Ergebnis ist nichts festgestellt: `untested`.
    pub fn aggregate(outcomes: impl IntoIterator<Item = EvaluationOutcome>) -> EvaluationOutcome {
        outcomes
            .into_iter()
            .min_by_key(|o| match o {
                EvaluationOutcome::Failed => 0,
                EvaluationOutcome::CantTell => 1,
                EvaluationOutcome::Untested => 2,
                EvaluationOutcome::Passed => 3,
                EvaluationOutcome::Inapplicable => 4,
            })
            .unwrap_or(EvaluationOutcome::Untested)
    }
}

/// Worauf sich eine [`Evaluation`] bezieht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TargetKind {
    /// Die Seite als Ganzes.
    Document,
    /// Ein Element.
    Element,
}

/// Das Ziel einer [`Evaluation`], verortet wie ein [`Finding`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EvaluationTarget {
    pub kind: TargetKind,
    #[serde(default, skip_serializing_if = "Location::is_empty")]
    pub location: Location,
}

impl EvaluationTarget {
    /// Das ganze Dokument, ohne Ort darin.
    pub fn document() -> Self {
        EvaluationTarget {
            kind: TargetKind::Document,
            location: Location::default(),
        }
    }

    pub fn element(location: Location) -> Self {
        EvaluationTarget {
            kind: TargetKind::Element,
            location,
        }
    }
}

/// Was eine Regel an einem Ziel festgestellt hat.
///
/// Die Konstruktoren verlangen, was das Ergebnis trägt: einen Beleg für
/// `passed` und `failed`, sonst einen Grund.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Evaluation {
    /// Dieselbe Kennung wie in [`Finding::rule_id`] und
    /// [`RuleRun::rule_id`](crate::RuleRun::rule_id).
    pub rule_id: String,
    pub target: EvaluationTarget,
    /// Der Durchgang, wie in [`RuleRun::viewport`](crate::RuleRun::viewport).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<String>,
    pub outcome: EvaluationOutcome,
    /// Warum die Regel nicht lief, soweit das der Grund für `untested` ist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_run: Option<NotRun>,
    /// Lesbarer Grund. Bei `inapplicable`, `cantTell` und `untested` gesetzt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<Evidence>,
}

impl Evaluation {
    fn new(
        rule_id: impl Into<String>,
        target: EvaluationTarget,
        outcome: EvaluationOutcome,
        reason: Option<String>,
    ) -> Self {
        Evaluation {
            rule_id: rule_id.into(),
            target,
            viewport: None,
            outcome,
            not_run: None,
            reason,
            evidence: Vec::new(),
        }
    }

    /// Anwendbar, geprüft und erfüllt; `evidence` ist, was geprüft wurde.
    pub fn passed(
        rule_id: impl Into<String>,
        target: EvaluationTarget,
        evidence: Evidence,
    ) -> Self {
        Self::new(rule_id, target, EvaluationOutcome::Passed, None).add_evidence(evidence)
    }

    /// Nachweislich verletzt.
    pub fn failed(
        rule_id: impl Into<String>,
        target: EvaluationTarget,
        evidence: Evidence,
    ) -> Self {
        Self::new(rule_id, target, EvaluationOutcome::Failed, None).add_evidence(evidence)
    }

    /// Im ganzen Dokument kein Ziel. Nur nach vollständig ausgewerteter
    /// Anwendbarkeit zulässig.
    pub fn inapplicable(rule_id: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(
            rule_id,
            EvaluationTarget::document(),
            EvaluationOutcome::Inapplicable,
            Some(reason.into()),
        )
    }

    /// Geprüft, aber nicht entscheidbar.
    pub fn cant_tell(
        rule_id: impl Into<String>,
        target: EvaluationTarget,
        reason: impl Into<String>,
    ) -> Self {
        Self::new(
            rule_id,
            target,
            EvaluationOutcome::CantTell,
            Some(reason.into()),
        )
    }

    /// Nicht geprüft.
    pub fn untested(
        rule_id: impl Into<String>,
        target: EvaluationTarget,
        reason: impl Into<String>,
    ) -> Self {
        Self::new(
            rule_id,
            target,
            EvaluationOutcome::Untested,
            Some(reason.into()),
        )
    }

    /// Hält fest, warum die Regel nicht lief. Das Ergebnis ist danach immer
    /// `untested`, auch bei [`NotRun::NotApplicable`]: Der Vermerk belegt keine
    /// ausgewertete Anwendbarkeit.
    pub fn with_not_run(mut self, why: NotRun) -> Self {
        self.outcome = EvaluationOutcome::Untested;
        self.not_run = Some(why);
        self
    }

    pub fn add_evidence(mut self, e: Evidence) -> Self {
        self.evidence.push(e);
        self
    }

    /// Dieselbe Kennung, die ein [`Finding`] dieser Regel an diesem Ort trägt
    /// ([`Finding::id`]), mit derselben Grenze: `Location::node` geht nicht ein.
    #[must_use]
    pub fn id(&self) -> FindingId {
        Finding::untested(self.rule_id.as_str(), "")
            .at(self.target.location.clone())
            .id()
    }
}

/// Das Ergebnis einer Regel über alle Ziele eines Durchgangs, mit den Anzahlen
/// je Ergebnis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EvaluationSummary {
    pub rule_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<String>,
    /// Nach [`EvaluationOutcome::aggregate`].
    pub outcome: EvaluationOutcome,
    pub passed: usize,
    pub failed: usize,
    pub inapplicable: usize,
    pub cant_tell: usize,
    pub untested: usize,
}

/// Alle Auswertungen eines Laufs samt Vermerken über unvollständige Eingaben.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Evaluations {
    pub evaluations: Vec<Evaluation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<InputNote>,
}

impl Evaluations {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ordnet alle Auswertungen einem Durchgang zu.
    pub fn in_viewport(mut self, viewport: impl Into<String>) -> Self {
        let viewport = viewport.into();
        for e in &mut self.evaluations {
            e.viewport = Some(viewport.clone());
        }
        self
    }

    /// Verwirft, was über eine Regel vorliegt: abgeschaltet
    /// ([`NotRun::Disabled`]), abgebrochen ([`NotRun::Errored`]) oder sonst
    /// nicht gelaufen. Je Durchgang bleibt ein `untested` mit Grund.
    pub fn set_not_run(&mut self, rule_id: &str, why: NotRun, reason: impl Into<String>) {
        let reason = reason.into();
        let mut viewports: Vec<Option<String>> = Vec::new();
        self.evaluations.retain(|e| {
            if e.rule_id != rule_id {
                return true;
            }
            if !viewports.contains(&e.viewport) {
                viewports.push(e.viewport.clone());
            }
            false
        });
        if viewports.is_empty() {
            viewports.push(None);
        }
        for viewport in viewports {
            let mut e =
                Evaluation::untested(rule_id, EvaluationTarget::document(), reason.as_str())
                    .with_not_run(why);
            e.viewport = viewport;
            self.evaluations.push(e);
        }
    }

    /// Hält fest, dass eine Eingabe unvollständig war. Für die Regeln, auf die
    /// `affects` zutrifft, wird aus `passed` und `inapplicable` ein `untested`
    /// mit Grund; `failed` und `cantTell` bleiben, wie auch die Befunde bleiben.
    pub fn note_input(&mut self, note: InputNote, affects: impl Fn(&str) -> bool) {
        let mut reason = String::from("an input was incomplete");
        for part in [&note.subject, &note.detail].into_iter().flatten() {
            reason.push_str(": ");
            reason.push_str(part);
        }
        for e in &mut self.evaluations {
            if matches!(
                e.outcome,
                EvaluationOutcome::Passed | EvaluationOutcome::Inapplicable
            ) && affects(&e.rule_id)
            {
                e.outcome = EvaluationOutcome::Untested;
                e.reason = Some(reason.clone());
            }
        }
        self.inputs.push(note);
    }

    /// Je Regel und Durchgang ein Ergebnis, sortiert nach Kennung und Durchgang.
    /// Eine Regel ohne jede Auswertung fehlt; sie gilt nicht als bestanden.
    pub fn summaries(&self) -> Vec<EvaluationSummary> {
        let mut groups: BTreeMap<(&str, Option<&str>), Vec<EvaluationOutcome>> = BTreeMap::new();
        for e in &self.evaluations {
            groups
                .entry((&e.rule_id, e.viewport.as_deref()))
                .or_default()
                .push(e.outcome);
        }
        groups
            .into_iter()
            .map(|((rule_id, viewport), outcomes)| {
                let count = |o| outcomes.iter().filter(|x| **x == o).count();
                EvaluationSummary {
                    rule_id: rule_id.to_string(),
                    viewport: viewport.map(str::to_string),
                    outcome: EvaluationOutcome::aggregate(outcomes.iter().copied()),
                    passed: count(EvaluationOutcome::Passed),
                    failed: count(EvaluationOutcome::Failed),
                    inapplicable: count(EvaluationOutcome::Inapplicable),
                    cant_tell: count(EvaluationOutcome::CantTell),
                    untested: count(EvaluationOutcome::Untested),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::EvaluationOutcome::{CantTell, Failed, Inapplicable, Passed, Untested};
    use super::*;
    use crate::{InputKind, SourcePosition};

    fn el(selector: &str) -> EvaluationTarget {
        EvaluationTarget::element(Location::default().with_selector(selector))
    }

    fn passed(rule: &str) -> Evaluation {
        Evaluation::passed(rule, el("a"), Evidence::new("computed"))
    }

    #[test]
    fn aggregation_follows_the_documented_order() {
        let agg = |o: &[EvaluationOutcome]| EvaluationOutcome::aggregate(o.iter().copied());
        assert_eq!(
            agg(&[Passed, Untested, CantTell, Failed, Inapplicable]),
            Failed
        );
        assert_eq!(agg(&[Passed, Untested, CantTell, Inapplicable]), CantTell);
        assert_eq!(agg(&[Passed, Untested, Inapplicable]), Untested);
        assert_eq!(agg(&[Inapplicable, Passed]), Passed);
        assert_eq!(agg(&[Inapplicable]), Inapplicable);
        assert_eq!(agg(&[]), Untested);
    }

    #[test]
    fn json_names_are_the_earl_names() {
        for o in [Passed, Failed, Inapplicable, CantTell, Untested] {
            assert_eq!(serde_json::to_value(o).unwrap(), o.as_str());
            assert_eq!(o.as_earl(), format!("earl:{}", o.as_str()));
        }
    }

    #[test]
    fn id_equals_the_id_of_a_finding_at_the_same_place() {
        for loc in [
            Location::default().with_selector("ul > li:nth-child(3)"),
            Location::file("a.html").with_position(SourcePosition::new(2, 4, 9)),
            Location::default(),
        ] {
            let e = Evaluation::passed(
                "r/x",
                EvaluationTarget::element(loc.clone()),
                Evidence::new("computed"),
            );
            assert_eq!(e.id(), Finding::fail("r/x", "m").at(loc).id());
        }
    }

    #[test]
    fn disabled_and_errored_rules_keep_no_verdict() {
        let mut e = Evaluations::new();
        e.evaluations = vec![passed("r/x"), passed("r/x"), passed("r/y")];
        let mut e = e.in_viewport("mobile");
        e.set_not_run("r/x", NotRun::Disabled, "off");
        e.set_not_run("r/z", NotRun::Errored, "panicked");
        let s = e.summaries();
        let outcomes: Vec<_> = s.iter().map(|s| (s.rule_id.as_str(), s.outcome)).collect();
        assert_eq!(
            outcomes,
            [("r/x", Untested), ("r/y", Passed), ("r/z", Untested)]
        );
        assert_eq!(s[0].untested, 1);
        assert_eq!(s[0].viewport.as_deref(), Some("mobile"));
        let x = e.evaluations.iter().find(|e| e.rule_id == "r/x").unwrap();
        assert_eq!(x.not_run, Some(NotRun::Disabled));
        assert_eq!(x.reason.as_deref(), Some("off"));
    }

    #[test]
    fn not_applicable_as_a_run_note_does_not_establish_inapplicable() {
        let e = Evaluation::inapplicable("r/x", "none").with_not_run(NotRun::NotApplicable);
        assert_eq!(e.outcome, Untested);
    }

    #[test]
    fn incomplete_input_withdraws_passed_and_inapplicable_only() {
        let mut e = Evaluations::new();
        e.evaluations = vec![
            passed("r/a"),
            Evaluation::inapplicable("r/b", "none"),
            Evaluation::failed("r/c", el("a"), Evidence::new("computed")),
            Evaluation::cant_tell("r/d", el("a"), "unclear"),
            passed("r/unaffected"),
        ];
        e.note_input(
            InputNote::new(InputKind::DocumentIncomplete).with_detail("cut off"),
            |id| id != "r/unaffected",
        );
        let outcomes: Vec<_> = e.evaluations.iter().map(|e| e.outcome).collect();
        assert_eq!(outcomes, [Untested, Untested, Failed, CantTell, Passed]);
        assert_eq!(
            e.evaluations[0].reason.as_deref(),
            Some("an input was incomplete: cut off")
        );
        assert_eq!(e.inputs.len(), 1);
    }

    #[test]
    fn summaries_keep_viewports_apart() {
        let mut desktop = Evaluations::new();
        desktop.evaluations = vec![passed("r/x")];
        let mut mobile = Evaluations::new();
        mobile.evaluations = vec![Evaluation::failed(
            "r/x",
            el("a"),
            Evidence::new("computed"),
        )];
        let mut all = desktop.in_viewport("desktop");
        all.evaluations
            .extend(mobile.in_viewport("mobile").evaluations);
        let s: Vec<_> = all
            .summaries()
            .into_iter()
            .map(|s| (s.viewport.unwrap(), s.outcome))
            .collect();
        assert_eq!(
            s,
            [("desktop".into(), Passed), ("mobile".to_string(), Failed)]
        );
    }

    #[test]
    fn json_round_trip() {
        let mut e = Evaluations::new();
        e.evaluations = vec![
            passed("r/x"),
            Evaluation::untested("r/y", EvaluationTarget::document(), "no data")
                .with_not_run(NotRun::CapabilityMissing),
        ];
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["evaluations"][0]["target"]["kind"], "element");
        assert_eq!(
            json["evaluations"][1]["target"],
            serde_json::json!({"kind": "document"})
        );
        assert_eq!(json["evaluations"][1]["not_run"], "capability_missing");
        assert_eq!(serde_json::from_value::<Evaluations>(json).unwrap(), e);
    }
}
