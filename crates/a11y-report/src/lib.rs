//! Gemeinsames Befund- und Berichtsmodell für Accessibility-Werkzeuge.
//!
//! Ein Regelbestand bedient drei Oberflächen — Build-Zeit, CI/Crawl und die
//! laufende Seite — mit identischen Regelkennungen und identischem JSON.
//! Dieses Crate definiert, was dabei herauskommt.
//!
//! # Zwei Achsen, nicht drei
//!
//! [`Outcome`] sagt, *wie sicher* die Aussage ist; [`Severity`] sagt, *wie
//! schwer* das Problem wiegt. Eine dritte Achse „certainty" gibt es bewusst
//! nicht — eine nur heuristisch belegbare Regel liefert [`Outcome::Review`],
//! nicht [`Outcome::Fail`] mit niedriger Gewissheit.
//!
//! ```
//! use a11y_report::{Finding, Location, Report, Severity};
//!
//! let mut report = Report::new();
//!
//! // Eindeutig: das Attribut fehlt.
//! report.push(
//!     Finding::fail("images/alt-missing", "Das Bild besitzt kein alt-Attribut.")
//!         .with_severity(Severity::High)
//!         .with_wcag(["1.1.1"])
//!         .at(Location::file("about/index.html").with_selector("main > img:nth-child(2)")),
//! );
//!
//! // Heuristisch: der Alt-Text ist da, aber womöglich nichtssagend.
//! report.push(
//!     Finding::review("images/alt-suspicious", "Der Alt-Text sieht nach einem Dateinamen aus.")
//!         .with_severity(Severity::Medium)
//!         .with_wcag(["1.1.1"]),
//! );
//!
//! let report = report.finish();
//! assert_eq!(report.summary.fail, 1);
//! assert_eq!(report.summary.review, 1);
//! assert_eq!(report.summary.problems(), 2);
//! ```
//!
//! # Regeln, die nicht laufen konnten
//!
//! Der Unterschied zwischen „lief und fand nichts" und „konnte nicht laufen"
//! wird über [`RuleRun`] festgehalten. Ohne ihn liest sich eine Kontrastprüfung
//! ohne Rendering-Zugriff wie eine bestandene Prüfung.
//!
//! ```
//! use a11y_report::{NotRun, Report, RuleRun};
//!
//! let mut report = Report::new();
//! report.record(
//!     RuleRun::not_run("contrast/text", NotRun::CapabilityMissing)
//!         .with_reason("statische Analyse liefert keine Rendering-Werte"),
//! );
//! let report = report.finish();
//! assert_eq!(report.summary.rules_not_run, 1);
//! ```

//! # Unvollständige Eingaben
//!
//! [`InputNote`] hält fest, dass dem Lauf etwas fehlte — ein Stylesheet, das
//! sich nicht laden ließ, ein abgeschnittenes Dokument. Regeln lesen diese
//! Vermerke nicht; der Host trägt sie mit [`Report::note_input`] ein. Wer
//! [`InputKind::StylesheetUnavailable`] findet, darf die Kontrastregeln als
//! ungeprüft ansehen.
//!
//! ```
//! use a11y_report::{InputKind, InputNote, Report};
//!
//! let mut report = Report::new();
//! report.note_input(
//!     InputNote::new(InputKind::StylesheetUnavailable)
//!         .with_subject("https://example.com/site.css")
//!         .with_detail("HTTP 404"),
//! );
//! assert_eq!(report.finish().inputs.len(), 1);
//! ```

#![forbid(unsafe_code)]

#[cfg(all(doctest, feature = "sarif"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

mod evaluation;
mod extra;
mod finding;
mod identity;
mod outcome;
mod report;
#[cfg(feature = "sarif")]
pub mod sarif;

pub use evaluation::{
    Evaluation, EvaluationOutcome, EvaluationSummary, EvaluationTarget, Evaluations, TargetKind,
};
pub use extra::Extra;
pub use finding::{Evidence, Finding, Location, SourcePosition};
pub use identity::{
    CauseConfidence, CriterionState, EvidenceBasis, FindingId, ImpactArea, PAGEWIDE_SELECTOR,
    RootCauseId, normalize_selector,
};
pub use outcome::{Basis, Outcome, Severity, WcagLevel};
pub use report::{InputKind, InputNote, NotRun, Report, RuleRun, SCHEMA_VERSION, Summary};

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2.2 hat 86 Erfolgskriterien: 31 A, 24 AA, 31 AAA (4.1.1 ist entfallen).
    #[test]
    fn stufe_je_erfolgskriterium() {
        let mut zaehler = [0usize; 3];
        for a in 1..=4u32 {
            for b in 1..=5u32 {
                for c in 1..=13u32 {
                    match WcagLevel::of_criterion(&format!("{a}.{b}.{c}")) {
                        Some(WcagLevel::A) => zaehler[0] += 1,
                        Some(WcagLevel::AA) => zaehler[1] += 1,
                        Some(WcagLevel::AAA) => zaehler[2] += 1,
                        None => {}
                    }
                }
            }
        }
        assert_eq!(zaehler, [31, 24, 31]);
        assert_eq!(WcagLevel::of_criterion("1.4.3"), Some(WcagLevel::AA));
        assert_eq!(WcagLevel::of_criterion("2.4.11"), Some(WcagLevel::AA));
        assert_eq!(WcagLevel::of_criterion("4.1.1"), None);
        assert_eq!(WcagLevel::of_criterion("9.9.9"), None);
    }

    #[test]
    fn end_round_trips_and_is_omitted_when_absent() {
        let loc = Location::default()
            .with_position(SourcePosition::new(3, 7, 20))
            .with_end(SourcePosition::new(3, 12, 25));
        let json = serde_json::to_value(&loc).unwrap();
        assert_eq!(
            json["end"],
            serde_json::json!({"line": 3, "column": 12, "byte_offset": 25})
        );
        assert_eq!(serde_json::from_value::<Location>(json).unwrap(), loc);
        let plain = serde_json::to_value(Location::file("a.html")).unwrap();
        assert!(plain.get("end").is_none());
    }

    #[test]
    fn finding_id_follows_selector_then_position_then_page() {
        let at = |line, col| {
            Finding::fail("r/x", "m")
                .at(Location::file("a.html").with_position(SourcePosition::new(line, col, 0)))
        };
        // Selector wins and is normalised like FindingId::new.
        let by_selector =
            Finding::fail("r/x", "m").at(Location::default().with_selector("ul > li:nth-child(3)"));
        assert_eq!(
            by_selector.id(),
            FindingId::new("r/x", ["ul > li:nth-child(9)"])
        );
        // Without a selector the start position decides, and it is not normalised.
        assert_ne!(at(1, 5).id(), at(1, 6).id());
        assert_eq!(at(2, 4).id(), at(2, 4).id());
        assert_ne!(
            at(2, 4).id(),
            Finding::fail("r/y", "m")
                .at(Location::file("a.html").with_position(SourcePosition::new(2, 4, 0)))
                .id()
        );
        // Nothing to go on: the whole page.
        assert_eq!(Finding::fail("r/x", "m").id(), FindingId::new("r/x", []));
        assert!(at(1, 1).id().as_str().starts_with("F-"));
    }

    #[test]
    fn source_position_round_trips_and_is_omitted_when_absent() {
        let with = Location::default().with_position(SourcePosition::new(3, 7, 20));
        let json = serde_json::to_value(&with).unwrap();
        assert_eq!(
            json["position"],
            serde_json::json!({"line": 3, "column": 7, "byte_offset": 20})
        );
        assert_eq!(serde_json::from_value::<Location>(json).unwrap(), with);
        let without = serde_json::to_value(Location::file("a.html")).unwrap();
        assert!(without.get("position").is_none());
        assert!(!with.is_empty());
    }

    #[test]
    fn zaehlt_zustaende_und_schweregrade_getrennt() {
        let mut r = Report::new();
        r.push(Finding::fail("a", "x").with_severity(Severity::Critical));
        r.push(Finding::review("b", "x").with_severity(Severity::Low));
        r.push(Finding::pass("c", "x").with_severity(Severity::Critical));
        r.push(Finding::untested("d", "x").with_severity(Severity::High));
        let r = r.finish();

        assert_eq!(
            (
                r.summary.fail,
                r.summary.review,
                r.summary.pass,
                r.summary.untested
            ),
            (1, 1, 1, 1)
        );
        // Schweregrade zaehlen nur ueber Probleme: das Critical des Pass und das
        // High des Untested bleiben aussen vor.
        assert_eq!(
            (r.summary.critical, r.summary.high, r.summary.low),
            (1, 0, 1)
        );
        assert_eq!(r.summary.problems(), 2);
    }

    #[test]
    fn pass_wird_standardmaessig_nicht_angezeigt() {
        let mut r = Report::new();
        r.push(Finding::fail("a", "x"));
        r.push(Finding::pass("b", "x"));
        r.push(Finding::untested("c", "x"));
        assert_eq!(r.visible().count(), 2);
        assert_eq!(r.by_outcome(Outcome::Pass).count(), 1);
    }

    #[test]
    fn untested_ist_kein_problem() {
        assert!(Outcome::Fail.is_problem());
        assert!(Outcome::Review.is_problem());
        assert!(!Outcome::Pass.is_problem());
        assert!(!Outcome::Untested.is_problem());
    }

    #[test]
    fn empfehlung_ist_review_mit_eigener_basis() {
        let f = Finding::best_practice("headings/h1-missing", "keine h1");
        assert_eq!(f.outcome, Outcome::Review);
        assert_eq!(f.basis, Basis::BestPractice);
        assert!(f.is_best_practice());
        assert!(f.tags.iter().any(|t| t == "best-practice"));
        // `with_tags` nimmt das Schlagwort nicht zurück.
        let f = f.with_tags(["x"]);
        assert!(f.tags.iter().any(|t| t == "best-practice"));
        assert!(!Finding::fail("a/b", "m").is_best_practice());
    }

    #[test]
    fn basis_im_json_nur_bei_empfehlung() {
        let j = serde_json::to_value(Finding::best_practice("a/b", "m")).unwrap();
        assert_eq!(j["basis"], "best_practice");
        assert_eq!(j["outcome"], "review");
        let j = serde_json::to_value(Finding::fail("a/b", "m")).unwrap();
        assert!(j.get("basis").is_none());
        // Älteres JSON ohne `basis` bleibt lesbar.
        let f: Finding = serde_json::from_str(
            r#"{"rule_id":"a/b","outcome":"fail","severity":"low","message":"m"}"#,
        )
        .unwrap();
        assert_eq!(f.basis, Basis::Criterion);
    }

    #[test]
    fn json_bleibt_schlank_wenn_nichts_gesetzt_ist() {
        let f = Finding::fail("images/alt-missing", "kein alt");
        let j: serde_json::Value = serde_json::to_value(&f).unwrap();
        let obj = j.as_object().unwrap();
        // Nur die vier Pflichtfelder landen im JSON.
        assert_eq!(
            obj.len(),
            4,
            "unerwartete Felder: {:?}",
            obj.keys().collect::<Vec<_>>()
        );
        assert_eq!(obj["outcome"], "fail");
        assert_eq!(obj["severity"], "medium");
    }

    #[test]
    fn json_rundlauf_erhaelt_alles() {
        let f = Finding::review("aria/role-invalid", "unbekannte Rolle")
            .with_severity(Severity::High)
            .with_wcag(["4.1.2"])
            .with_wcag_level(WcagLevel::A)
            .with_tags(["best-practice"])
            .with_help("Nur Rollen aus der ARIA-Spezifikation verwenden.")
            .with_help_url("https://www.w3.org/TR/wai-aria-1.2/#roles")
            .with_suggestion("role=\"buton\" ist vermutlich role=\"button\".")
            .with_suggested_code("<div role=\"button\">")
            .with_snippet("<div role=\"buton\">")
            .at(Location::node("42").with_selector("#menu > div"))
            .add_evidence(Evidence::dom_attribute("role", Some("buton".into())));

        let json = serde_json::to_string(&f).unwrap();
        let back: Finding = serde_json::from_str(&json).unwrap();
        assert_eq!(f, back);
    }

    #[test]
    fn wcag_stufen_schliessen_ein() {
        assert!(WcagLevel::A.included_in(WcagLevel::AA));
        assert!(WcagLevel::AA.included_in(WcagLevel::AA));
        assert!(!WcagLevel::AAA.included_in(WcagLevel::AA));
        assert!(WcagLevel::AAA.included_in(WcagLevel::AAA));
    }

    #[test]
    fn severity_ordnet_sich_aufsteigend() {
        let mut v = vec![
            Severity::High,
            Severity::Low,
            Severity::Critical,
            Severity::Medium,
        ];
        v.sort();
        assert_eq!(
            v,
            vec![
                Severity::Low,
                Severity::Medium,
                Severity::High,
                Severity::Critical
            ]
        );
    }

    #[test]
    fn axe_impact_bleibt_kompatibel() {
        assert_eq!(Severity::Low.as_axe_impact(), "minor");
        assert_eq!(Severity::Medium.as_axe_impact(), "moderate");
        assert_eq!(Severity::High.as_axe_impact(), "serious");
        assert_eq!(Severity::Critical.as_axe_impact(), "critical");
    }

    #[test]
    fn nicht_gelaufene_regeln_werden_gezaehlt() {
        let mut r = Report::new();
        r.record(RuleRun::ran("images/alt-missing", 3));
        r.record(RuleRun::not_run("contrast/text", NotRun::CapabilityMissing));
        r.record(RuleRun::not_run("forms/label", NotRun::NotApplicable));
        let r = r.finish();
        assert_eq!(r.summary.rules_not_run, 2);
        assert!(r.rule_runs[0].did_run());
        assert!(!r.rule_runs[1].did_run());
    }

    // --- Erweiterungsslot ------------------------------------------------

    #[derive(Debug)]
    struct Screenshot(Vec<u8>);

    #[test]
    fn beigabe_kommt_typisiert_zurueck() {
        let f =
            Finding::fail("images/alt-missing", "kein alt").with_extra(Screenshot(vec![1, 2, 3]));
        assert_eq!(f.extra.get::<Screenshot>().map(|s| s.0.len()), Some(3));
        // Eine andere Sorte liegt nicht darin -- kein falscher Treffer.
        assert!(f.extra.get::<String>().is_none());
    }

    #[test]
    fn beigabe_landet_nicht_im_json() {
        let f = Finding::fail("a", "x").with_extra(Screenshot(vec![0; 4096]));
        let j = serde_json::to_string(&f).unwrap();
        assert!(
            !j.contains("extra"),
            "Beigabe darf nicht serialisiert werden: {j}"
        );
        // Und sie blaeht den Vertrag nicht auf.
        assert!(j.len() < 200, "{} Bytes", j.len());
    }

    #[test]
    fn beigabe_zaehlt_nicht_zur_identitaet() {
        // Sonst waeren zwei inhaltlich gleiche Befunde ungleich, nur weil an
        // einem ein Screenshot haengt.
        let ohne = Finding::fail("a", "x");
        let mit = Finding::fail("a", "x").with_extra(Screenshot(vec![9]));
        assert_eq!(ohne, mit);
    }

    #[test]
    fn beigabe_ueberlebt_das_klonen() {
        let f = Finding::fail("a", "x").with_extra(Screenshot(vec![7, 7]));
        let k = f.clone();
        assert_eq!(
            k.extra.get::<Screenshot>().map(|s| s.0.clone()),
            Some(vec![7, 7])
        );
    }

    // --- Rolle, Name, Regelname ------------------------------------------

    #[test]
    fn element_und_regelname_gehen_durch_das_json() {
        let f = Finding::fail("buttons/name-missing", "kein Name")
            .with_rule_name("Button braucht einen zugänglichen Namen")
            .with_element(Some("button".into()), None);

        let j: serde_json::Value = serde_json::to_value(&f).unwrap();
        assert_eq!(j["role"], "button");
        assert_eq!(j["rule_name"], "Button braucht einen zugänglichen Namen");
        // Ein fehlender Name ist kein leerer Name -- das Feld faellt weg.
        assert!(j.get("name").is_none());

        let zurueck: Finding = serde_json::from_value(j).unwrap();
        assert_eq!(zurueck, f);
    }

    #[test]
    fn der_schlanke_fall_bleibt_schlank() {
        // Die neuen Felder duerfen den Vertrag nicht aufblaehen, wenn sie
        // ungesetzt sind.
        let f = Finding::fail("images/alt-missing", "kein alt");
        let j: serde_json::Value = serde_json::to_value(&f).unwrap();
        assert_eq!(
            j.as_object().unwrap().len(),
            4,
            "unerwartete Felder: {:?}",
            j.as_object().unwrap().keys().collect::<Vec<_>>()
        );
    }

    // --- Vermerke je Durchgang -------------------------------------------

    #[test]
    fn derselbe_regelvermerk_kann_je_durchgang_vorkommen() {
        // Wer dieselbe Seite unter mehreren Bedingungen prueft, fuehrt je
        // Durchgang einen Vermerk. Der Schluessel ist dann (rule_id, viewport).
        let mut r = Report::new();
        r.record(RuleRun::ran("target-size/minimum", 0).in_viewport("desktop"));
        r.record(RuleRun::ran("target-size/minimum", 3).in_viewport("mobile"));
        let r = r.finish();

        assert_eq!(r.rule_runs.len(), 2);
        let mobil = r
            .rule_runs
            .iter()
            .find(|x| x.viewport.as_deref() == Some("mobile"))
            .unwrap();
        assert_eq!(mobil.findings, 3);
    }

    #[test]
    fn ein_nicht_gelaufener_vermerk_nennt_das_ungeprueffte_kriterium() {
        let mut r = Report::new();
        r.record(
            RuleRun::not_run("contrast/text", NotRun::CapabilityMissing)
                .with_wcag(["1.4.3"])
                .with_reason("statische Analyse liefert keine Rendering-Werte"),
        );
        let r = r.finish();
        assert_eq!(r.summary.rules_not_run, 1);
        assert_eq!(r.rule_runs[0].wcag, vec!["1.4.3"]);
    }

    #[test]
    fn eingaben_json_unveraendert_wenn_leer_und_alt_lesbar() {
        let golden = r#"{"schema":1,"findings":[],"summary":{"fail":0,"review":0,"pass":0,"untested":0,"critical":0,"high":0,"medium":0,"low":0,"rules_not_run":0}}"#;
        let r = Report::new();
        assert_eq!(serde_json::to_string(&r).unwrap(), golden);
        let alt: Report = serde_json::from_str(golden).unwrap();
        assert!(alt.inputs.is_empty());
    }

    #[test]
    fn eingaben_roundtrip_und_namen() {
        let mut r = Report::new();
        r.note_input(
            InputNote::new(InputKind::StylesheetUnresolved)
                .with_subject("@import url(a.css)")
                .with_detail("Host lieferte es nicht"),
        );
        r.note_input(InputNote::new(InputKind::DocumentIncomplete));
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains(r#""kind":"stylesheet_unresolved""#), "{json}");
        assert!(json.contains(r#""kind":"document_incomplete""#), "{json}");
        let back: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(back, r);
        for (k, n) in [
            (InputKind::StylesheetUnavailable, "stylesheet_unavailable"),
            (InputKind::Other, "other"),
        ] {
            assert_eq!(serde_json::to_string(&k).unwrap(), format!("\"{n}\""));
        }
    }

    #[test]
    fn schema_wird_immer_mit_serialisiert() {
        let j: serde_json::Value = serde_json::to_value(Report::new().finish()).unwrap();
        assert_eq!(j["schema"], 1);
        assert_eq!(SCHEMA_VERSION, 1);
    }

    #[test]
    fn json_ohne_schema_bleibt_lesbar() {
        let alt = r#"{"findings":[],"summary":{"fail":0,"review":0,"pass":0,"untested":0,"critical":0,"high":0,"medium":0,"low":0,"rules_not_run":0}}"#;
        let r: Report = serde_json::from_str(alt).unwrap();
        assert_eq!(r.schema, SCHEMA_VERSION);
    }

    // --- Grenzfälle, die die Mutationen in tests/mutations/ erzwingen ----

    #[test]
    fn zaehler_trennen_jede_schwere_und_jeden_zustand() {
        let mut r = Report::new();
        for (sev, n) in [
            (Severity::Critical, 1),
            (Severity::High, 2),
            (Severity::Medium, 3),
            (Severity::Low, 4),
        ] {
            for _ in 0..n {
                r.push(Finding::fail("a", "x").with_severity(sev));
            }
        }
        r.push(Finding::review("b", "x").with_severity(Severity::High));
        r.push(Finding::pass("c", "x"));
        r.push(Finding::pass("c", "x"));
        let s = r.finish().summary;
        assert_eq!((s.critical, s.high, s.medium, s.low), (1, 3, 3, 4));
        assert_eq!((s.fail, s.review, s.pass, s.untested), (10, 1, 2, 0));
        // Pass gehört nicht zu den Problemen.
        assert_eq!(s.problems(), 11);
    }

    #[test]
    fn regelvermerk_haelt_grund_art_und_anzahl() {
        let run = RuleRun::not_run("a/b", NotRun::Disabled).with_reason("abgeschaltet");
        assert_eq!(run.not_run, Some(NotRun::Disabled));
        assert_eq!(run.reason.as_deref(), Some("abgeschaltet"));
        assert_eq!(RuleRun::ran("a/b", 5).findings, 5);
        assert_eq!(RuleRun::not_run("a/b", NotRun::Errored).findings, 0);
    }

    #[test]
    fn bericht_nimmt_befunde_vermerke_und_eingaben_auf() {
        let mut r = Report::new();
        r.extend([Finding::fail("a", "x"), Finding::pass("b", "x")]);
        r.push(Finding::review("c", "x"));
        r.record(RuleRun::ran("a", 1));
        r.note_input(InputNote::new(InputKind::Other));
        assert_eq!(r.findings.len(), 3);
        assert_eq!((r.rule_runs.len(), r.inputs.len()), (1, 1));
        assert_eq!(Report::default().schema, SCHEMA_VERSION);
    }

    #[test]
    fn befund_id_aus_position_unterscheidet_zeile_spalte_und_datei() {
        let at = |file: &str, line, col| {
            Finding::fail("r/x", "m")
                .at(Location::file(file).with_position(SourcePosition::new(line, col, 0)))
                .id()
        };
        assert_ne!(at("a.html", 1, 5), at("a.html", 5, 1));
        assert_ne!(at("a.html", 1, 5), at("a.html", 2, 5));
        assert_ne!(at("a.html", 1, 5), at("b.html", 1, 5));
        assert!(at("a.html", 1, 5).as_str().starts_with("F-"));
        // Zeile vor Spalte, festgehalten wie die Selektor-ID.
        assert_eq!(
            at("a.html", 2, 5),
            FindingId::at("r/x", Some("a.html"), 2, 5)
        );
        assert_ne!(
            at("a.html", 2, 5),
            FindingId::at("r/x", Some("a.html"), 5, 2)
        );
    }

    #[test]
    fn standardwerte_und_namen_der_klassifikation() {
        assert_eq!(Outcome::default(), Outcome::Fail);
        assert_eq!(Severity::default(), Severity::Medium);
        assert_eq!(Basis::default(), Basis::Criterion);
        assert!(Basis::Criterion.is_criterion() && !Basis::BestPractice.is_criterion());
        for (o, n) in [
            (Outcome::Fail, "fail"),
            (Outcome::Review, "review"),
            (Outcome::Pass, "pass"),
            (Outcome::Untested, "untested"),
        ] {
            assert_eq!(o.as_str(), n);
            assert_eq!(serde_json::to_string(&o).unwrap(), format!("\"{n}\""));
        }
        for (s, n) in [
            (Severity::Low, "low"),
            (Severity::Medium, "medium"),
            (Severity::High, "high"),
            (Severity::Critical, "critical"),
        ] {
            assert_eq!(s.as_str(), n);
            assert_eq!(serde_json::to_string(&s).unwrap(), format!("\"{n}\""));
        }
        assert_eq!(Basis::Criterion.as_str(), "criterion");
        assert_eq!(Basis::BestPractice.as_str(), "best_practice");
        for (l, n) in [
            (WcagLevel::A, "A"),
            (WcagLevel::AA, "AA"),
            (WcagLevel::AAA, "AAA"),
        ] {
            assert_eq!(l.as_str(), n);
            assert_eq!(serde_json::to_string(&l).unwrap(), format!("\"{n}\""));
        }
    }

    #[test]
    fn stufen_und_schweregrade_sind_paarweise_geordnet() {
        let sev = [
            Severity::Low,
            Severity::Medium,
            Severity::High,
            Severity::Critical,
        ];
        for (i, a) in sev.iter().enumerate() {
            for (j, b) in sev.iter().enumerate() {
                assert_eq!(a < b, i < j, "{a:?} {b:?}");
            }
        }
        let lvl = [WcagLevel::A, WcagLevel::AA, WcagLevel::AAA];
        for (i, a) in lvl.iter().enumerate() {
            for (j, b) in lvl.iter().enumerate() {
                assert_eq!(a.included_in(*b), i <= j, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn sichtbarkeit_und_problemstatus_je_zustand() {
        for (o, visible, problem) in [
            (Outcome::Fail, true, true),
            (Outcome::Review, true, true),
            (Outcome::Pass, false, false),
            (Outcome::Untested, true, false),
        ] {
            assert_eq!(o.is_visible_by_default(), visible, "{o:?}");
            assert_eq!(o.is_problem(), problem, "{o:?}");
        }
        let mut r = Report::new();
        r.push(Finding::fail("a", "x"));
        r.push(Finding::pass("b", "x"));
        assert_eq!(r.by_outcome(Outcome::Fail).count(), 1);
        assert_eq!(r.by_outcome(Outcome::Untested).count(), 0);
        assert_eq!(r.visible().next().map(|f| f.rule_id.as_str()), Some("a"));
    }

    #[test]
    fn konstruktoren_setzen_zustand_und_vorgaben() {
        let f = Finding::fail("a", "m");
        assert_eq!(
            (f.outcome, f.severity, f.basis),
            (Outcome::Fail, Severity::Medium, Basis::Criterion)
        );
        assert_eq!(Finding::review("a", "m").outcome, Outcome::Review);
        assert_eq!(Finding::pass("a", "m").outcome, Outcome::Pass);
        assert_eq!(Finding::untested("a", "m").outcome, Outcome::Untested);
        // Das Schlagwort kommt nur zur Empfehlung, und nur einmal.
        assert_eq!(Finding::fail("a", "m").with_tags(["x"]).tags, ["x"]);
        let b = Finding::best_practice("a", "m").with_tags(["x"]);
        assert_eq!(b.tags, ["x", "best-practice"]);
        let b = Finding::best_practice("a", "m").with_tags(["best-practice"]);
        assert_eq!(b.tags, ["best-practice"]);
    }

    #[test]
    fn jede_setzer_methode_wirkt_auf_ihr_feld() {
        let f = Finding::fail("a", "m")
            .with_severity(Severity::Low)
            .with_rule_name("n")
            .with_element(Some("r".into()), Some("nm".into()))
            .with_wcag(["1.1.1"])
            .with_wcag_level(WcagLevel::AA)
            .with_help("h")
            .with_help_url("u")
            .with_suggestion("s")
            .with_suggested_code("c")
            .with_snippet("sn")
            .with_evidence([Evidence::new("e1")])
            .add_evidence(Evidence::new("e2"))
            .with_extra(7u8)
            .at(Location::default().with_node("1"));
        assert_eq!(f.severity, Severity::Low);
        assert_eq!(f.rule_name.as_deref(), Some("n"));
        assert_eq!(
            (f.role.as_deref(), f.name.as_deref()),
            (Some("r"), Some("nm"))
        );
        assert_eq!(f.wcag, ["1.1.1"]);
        assert_eq!(f.wcag_level, Some(WcagLevel::AA));
        assert_eq!(f.help.as_deref(), Some("h"));
        assert_eq!(f.help_url.as_deref(), Some("u"));
        assert_eq!(f.suggestion.as_deref(), Some("s"));
        assert_eq!(f.suggested_code.as_deref(), Some("c"));
        assert_eq!(f.snippet.as_deref(), Some("sn"));
        assert_eq!(
            f.evidence
                .iter()
                .map(|e| e.source.as_str())
                .collect::<Vec<_>>(),
            ["e1", "e2"]
        );
        assert_eq!(f.extra.get::<u8>(), Some(&7));
        assert_eq!(f.location.node.as_deref(), Some("1"));
    }

    #[test]
    fn jeder_ortsbaustein_setzt_sein_feld() {
        let pos = SourcePosition::new(3, 7, 20);
        assert_eq!((pos.line, pos.column, pos.byte_offset), (3, 7, 20));
        let loc = Location::default()
            .with_node("n")
            .with_selector("s")
            .with_url("u")
            .with_source_hint("h")
            .with_position(pos)
            .with_end(SourcePosition::new(3, 9, 22));
        assert_eq!(loc.node.as_deref(), Some("n"));
        assert_eq!(loc.selector.as_deref(), Some("s"));
        assert_eq!(loc.url.as_deref(), Some("u"));
        assert_eq!(loc.source_hint.as_deref(), Some("h"));
        assert_eq!(loc.position, Some(pos));
        assert_eq!(loc.end.map(|e| e.column), Some(9));
        assert_eq!(Location::file("f").file.as_deref(), Some("f"));
        assert_eq!(Location::node("n").node.as_deref(), Some("n"));
        assert!(Location::default().is_empty());
        assert!(!Location::node("n").is_empty());
    }

    #[test]
    fn belege_tragen_quelle_feld_und_wert() {
        let e = Evidence::ax_tree("v");
        assert_eq!(
            (e.source.as_str(), e.value.as_deref()),
            ("ax_tree", Some("v"))
        );
        let e = Evidence::dom_attribute("role", Some("button".into()));
        assert_eq!(e.source, "dom_attribute");
        assert_eq!(
            (e.field.as_deref(), e.value.as_deref()),
            (Some("role"), Some("button"))
        );
        let e = Evidence::computed("color", "red");
        assert_eq!(e.source, "computed");
        assert_eq!(
            (e.field.as_deref(), e.value.as_deref()),
            (Some("color"), Some("red"))
        );
        let e = Evidence::new("x").with_field("f").with_value("v");
        assert_eq!(
            (e.field.as_deref(), e.value.as_deref()),
            (Some("f"), Some("v"))
        );
    }
}
