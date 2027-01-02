//! Auswertung je Ziel auf einem Host, der nur Struktur liefert
//! (casoon/barrierlab#434). Mit allen Tiers: `korpus.rs` und die Tests von
//! `a11y-static`.

use a11y_dom::Arena;
use a11y_report::EvaluationOutcome::{self, CantTell, Failed, Inapplicable, Passed, Untested};
use a11y_report::{Evaluations, NotRun, TargetKind};
use a11y_rules::{Locale, evaluate};

const LANG_MISSING: &str = "document/lang-missing";
const LANG_INVALID: &str = "document/lang-invalid";
const TITLE_MISSING: &str = "document/title-missing";
const TITLE_EMPTY: &str = "document/title-empty";
const IMAGE_ALT: &str = "images/alt-missing";
const IMAGE_PRESENTATION_ALT: &str = "images/presentation-with-alt";
const ARIA_VALUE: &str = "aria/attribute-value-invalid";

fn outcome(e: &Evaluations, id: &str) -> EvaluationOutcome {
    e.summaries()
        .iter()
        .find(|s| s.rule_id == id)
        .unwrap_or_else(|| panic!("{id} fehlt"))
        .outcome
}

fn with_lang(lang: &str) -> Evaluations {
    let doc = Arena::builder()
        .open("html")
        .attr("lang", lang)
        .close()
        .build();
    evaluate(&doc, Locale::En)
}

#[test]
fn document_language() {
    for (lang, missing, invalid) in [
        ("de-AT", Passed, Passed),
        ("", Failed, Inapplicable),
        ("eng", Passed, Failed),
        // Der Form nach gültig, aber nicht mit der Registry abgeglichen.
        ("gsw", Passed, CantTell),
    ] {
        let e = with_lang(lang);
        assert_eq!(outcome(&e, LANG_MISSING), missing, "{lang:?}");
        assert_eq!(outcome(&e, LANG_INVALID), invalid, "{lang:?}");
    }
    let svg = Arena::builder().open("svg").close().build();
    let e = evaluate(&svg, Locale::En);
    assert_eq!(outcome(&e, LANG_MISSING), Inapplicable);
    assert_eq!(outcome(&e, LANG_INVALID), Inapplicable);
}

#[test]
fn aria_values_per_attribute() {
    let doc = Arena::builder()
        .open("html")
        .open("div")
        .attr("aria-expanded", "true")
        .attr("aria-level", "zwei")
        .attr("aria-label", "x")
        .attr("aria-busy", "")
        .close()
        .close()
        .build();
    let e = evaluate(&doc, Locale::En);
    let got: Vec<_> = e
        .evaluations
        .iter()
        .filter(|e| e.rule_id == ARIA_VALUE)
        .map(|e| (e.evidence[0].field.clone().unwrap(), e.outcome))
        .collect();
    assert_eq!(
        got,
        [
            ("aria-expanded".to_string(), Passed),
            ("aria-level".to_string(), Failed)
        ]
    );
    assert_eq!(outcome(&e, ARIA_VALUE), Failed);
}

/// Über `aria-current` urteilt die Regel nicht: weder bestanden noch „kein
/// Ziel", auch neben einem gültigen Wert.
#[test]
fn an_unjudged_aria_value_stays_visible() {
    let doc = Arena::builder()
        .open("html")
        .open("a")
        .attr("aria-current", "here")
        .attr("aria-expanded", "true")
        .close()
        .close()
        .build();
    let e = evaluate(&doc, Locale::En);
    assert_eq!(outcome(&e, ARIA_VALUE), Untested);
}

#[test]
fn a_missing_tier_is_untested_with_a_reason() {
    let e = evaluate(&Arena::builder().open("html").close().build(), Locale::En);
    for id in [
        "buttons/name-missing",
        "frames/negative-tabindex-interactive",
    ] {
        let of_rule: Vec<_> = e.evaluations.iter().filter(|e| e.rule_id == id).collect();
        assert_eq!(of_rule.len(), 1, "{id}");
        assert_eq!(of_rule[0].outcome, Untested);
        assert_eq!(of_rule[0].target.kind, TargetKind::Document);
        assert_eq!(of_rule[0].not_run, Some(NotRun::CapabilityMissing));
        assert!(of_rule[0].reason.is_some());
    }
    // Eine noch nicht umgestellte Regel lief womöglich, belegt hier aber nichts.
    let forms = e
        .evaluations
        .iter()
        .find(|e| e.rule_id == "forms/label-missing")
        .unwrap();
    assert_eq!((forms.outcome, forms.not_run), (Untested, None));
}

#[test]
fn document_title_and_images_alt() {
    let missing_title = Arena::builder().open("html").close().build();
    let e = evaluate(&missing_title, Locale::En);
    assert_eq!(outcome(&e, TITLE_MISSING), Failed);
    assert_eq!(outcome(&e, TITLE_EMPTY), Inapplicable);
    assert_eq!(outcome(&e, IMAGE_ALT), Inapplicable);
    assert_eq!(outcome(&e, IMAGE_PRESENTATION_ALT), Inapplicable);

    let empty_title = Arena::builder()
        .open("html")
        .open("head")
        .open("title")
        .text("  ")
        .close()
        .close()
        .close()
        .build();
    let e = evaluate(&empty_title, Locale::En);
    assert_eq!(outcome(&e, TITLE_MISSING), Passed);
    assert_eq!(outcome(&e, TITLE_EMPTY), Failed);

    let images = Arena::builder()
        .open("html")
        .open("head")
        .open("title")
        .text("Home")
        .close()
        .close()
        .open("body")
        .open("img")
        .attr("src", "a.png")
        .attr("alt", "Logo")
        .close()
        .open("img")
        .attr("src", "b.png")
        .close()
        .open("img")
        .attr("src", "c.png")
        .attr("role", "presentation")
        .attr("alt", "Oops")
        .close()
        .close()
        .close()
        .build();
    let e = evaluate(&images, Locale::En);
    assert_eq!(outcome(&e, TITLE_MISSING), Passed);
    assert_eq!(outcome(&e, TITLE_EMPTY), Passed);
    assert_eq!(outcome(&e, IMAGE_ALT), Failed);
    assert_eq!(outcome(&e, IMAGE_PRESENTATION_ALT), Failed);

    let clean = Arena::builder()
        .open("html")
        .open("body")
        .open("img")
        .attr("src", "a.png")
        .attr("alt", "Logo")
        .close()
        .open("img")
        .attr("src", "b.png")
        .attr("role", "none")
        .attr("alt", "")
        .close()
        .close()
        .close()
        .build();
    let e = evaluate(&clean, Locale::En);
    assert_eq!(outcome(&e, IMAGE_ALT), Passed);
    assert_eq!(outcome(&e, IMAGE_PRESENTATION_ALT), Passed);
}
