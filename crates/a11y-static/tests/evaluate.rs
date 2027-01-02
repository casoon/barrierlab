//! `Page::evaluate`: outcomes per target, end to end (casoon/barrierlab#434).

use a11y_report::EvaluationOutcome::{
    self, CantTell, Failed, Inapplicable, Passed, Untested as NotTested,
};
use a11y_report::{Evaluation, EvaluationSummary, Evaluations, InputKind, InputNote, NotRun};
use a11y_static::{Environment, Locale, Page, Sheet};

const LANG: &str = "document/lang-missing";
const BUTTON: &str = "buttons/name-missing";
const GENERIC: &str = "buttons/generic-name";
const ARIA: &str = "aria/attribute-value-invalid";
const FRAME: &str = "frames/negative-tabindex-interactive";

fn doc(head: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><title>t</title>{head}</head><body>{body}</body></html>"
    )
}

fn evaluate(html: &str, sheets: &[Sheet]) -> Evaluations {
    Page::parse(html).evaluate(sheets, Environment::default(), Locale::default())
}

fn summary(e: &Evaluations, id: &str) -> EvaluationSummary {
    e.summaries()
        .into_iter()
        .find(|s| s.rule_id == id)
        .unwrap_or_else(|| panic!("{id} missing"))
}

fn outcome(e: &Evaluations, id: &str) -> EvaluationOutcome {
    summary(e, id).outcome
}

fn of_rule<'e>(e: &'e Evaluations, id: &str) -> Vec<&'e Evaluation> {
    e.evaluations.iter().filter(|e| e.rule_id == id).collect()
}

#[test]
fn all_targets_pass() {
    let e = evaluate(
        &doc(
            "",
            "<button aria-expanded=false>Menu</button>\
             <iframe title=f tabindex=-1 srcdoc=\"<p>text</p>\"></iframe>",
        ),
        &[],
    );
    for id in [LANG, BUTTON, ARIA, FRAME] {
        assert_eq!(outcome(&e, id), Passed, "{id}");
    }
    // Not on the list of generic names is no proof of a descriptive one.
    assert_eq!(outcome(&e, GENERIC), NotTested);
}

#[test]
fn no_target_is_inapplicable() {
    let e = evaluate(&doc("", "<p>text</p><button hidden></button>"), &[]);
    for id in [BUTTON, GENERIC, ARIA, FRAME] {
        assert_eq!(outcome(&e, id), Inapplicable, "{id}");
    }
}

#[test]
fn a_failure_is_not_hidden_by_passes() {
    let e = evaluate(
        &doc(
            "",
            "<button>Save</button><button></button><button>click</button>",
        ),
        &[],
    );
    let s = summary(&e, BUTTON);
    assert_eq!((s.outcome, s.passed, s.failed), (Failed, 2, 1));
    let s = summary(&e, GENERIC);
    assert_eq!((s.outcome, s.cant_tell, s.untested), (CantTell, 1, 1));
}

/// The static host reads `srcdoc`, not `src`: that frame stays untested, next
/// to frames that were inspected.
#[test]
fn a_frame_the_host_cannot_inspect_is_untested() {
    let frame = |attr: &str| format!("<iframe title=f tabindex=-1 {attr}></iframe>");
    let unread = frame("src=a.html");
    let fine = frame("srcdoc=\"<p>x</p>\"");
    let bad = frame("srcdoc=\"<a href=b>x</a>\"");

    let e = evaluate(&doc("", &unread), &[]);
    let frames = of_rule(&e, FRAME);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].outcome, NotTested);
    assert_eq!(frames[0].not_run, Some(NotRun::CapabilityMissing));
    assert!(frames[0].reason.is_some());

    let e = evaluate(&doc("", &format!("{fine}{unread}")), &[]);
    let s = summary(&e, FRAME);
    assert_eq!((s.outcome, s.passed, s.untested), (NotTested, 1, 1));
    let e = evaluate(&doc("", &format!("{fine}{unread}{bad}")), &[]);
    assert_eq!(outcome(&e, FRAME), Failed);
}

#[test]
fn missing_styles_leave_no_pass_and_no_inapplicable_on_rendered_content() {
    let head = "<link rel=stylesheet href=a.css>";
    let failed = [Sheet::failed("a.css", "HTTP 404")];
    let e = evaluate(&doc(head, "<button>Save</button>"), &failed);
    assert_eq!(e.inputs.len(), 1);
    assert_eq!(e.inputs[0].kind, InputKind::StylesheetUnavailable);
    // A passing button and an absent ARIA value: both may change with the sheet.
    for id in [BUTTON, ARIA, FRAME] {
        assert_eq!(outcome(&e, id), NotTested, "{id}");
        assert_eq!(
            of_rule(&e, id)[0].reason.as_deref(),
            Some("an input was incomplete: a.css: HTTP 404")
        );
    }
    // The page language does not depend on styles; a failure stays a failure,
    // as the finding does.
    assert_eq!(outcome(&e, LANG), Passed);
    let e = evaluate(&doc(head, "<button></button>"), &failed);
    assert_eq!(outcome(&e, BUTTON), Failed);
    // With the sheet the button passes.
    let sheet = [Sheet::new("a.css", "p{color:red}")];
    let e = evaluate(&doc(head, "<button>Save</button>"), &sheet);
    assert!(e.inputs.is_empty());
    assert_eq!(outcome(&e, BUTTON), Passed);
}

#[test]
fn incomplete_document_disabled_and_errored_rules() {
    let mut e = evaluate(&doc("", "<button>Save</button>"), &[]);
    e.set_not_run(ARIA, NotRun::Disabled, "switched off");
    e.set_not_run(FRAME, NotRun::Errored, "aborted");
    assert_eq!(outcome(&e, ARIA), NotTested);
    assert_eq!(outcome(&e, FRAME), NotTested);
    assert_eq!(outcome(&e, BUTTON), Passed);
    e.note_input(InputNote::new(InputKind::DocumentIncomplete), |_| true);
    assert!(
        e.summaries()
            .iter()
            .all(|s| !matches!(s.outcome, Passed | Inapplicable))
    );
}

/// Zero findings of a rule without outcomes per target prove nothing.
#[test]
fn rules_without_outcomes_per_target_are_untested() {
    let html = doc("", "<h1>Title</h1>");
    let report = Page::parse(&html).audit(&[], Environment::default(), Locale::default());
    let e = evaluate(&html, &[]);
    for id in [
        "document/title-missing",
        "images/alt-missing",
        "focus/outline-removed",
    ] {
        assert!(report.findings.iter().all(|f| f.rule_id != id));
        assert_eq!(outcome(&e, id), NotTested, "{id}");
    }
    let runs: std::collections::BTreeSet<_> = report.rule_runs.iter().map(|r| &r.rule_id).collect();
    let evaluated: std::collections::BTreeSet<_> =
        e.evaluations.iter().map(|e| &e.rule_id).collect();
    assert_eq!(runs, evaluated);
}

#[test]
fn failures_sit_where_the_findings_sit() {
    let html = "<html lang=eng>\n<body><p>ä</p>\n<button id=a>ok</button><button id=b></button>\n\
                <div aria-hidden=maybe aria-busy=1></div>\
                <iframe tabindex=-1 srcdoc=\"<button>x</button>\"></iframe>";
    let page = Page::parse(html);
    let report = page.audit(&[], Environment::default(), Locale::default());
    let e = evaluate(html, &[]);
    for id in ["document/lang-invalid", BUTTON, ARIA, FRAME] {
        let findings: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.rule_id == id)
            .map(|f| (f.location.clone(), f.id()))
            .collect();
        let failures: Vec<_> = of_rule(&e, id)
            .into_iter()
            .filter(|e| e.outcome == Failed)
            .map(|e| (e.target.location.clone(), e.id()))
            .collect();
        assert!(!findings.is_empty(), "{id}");
        assert_eq!(failures, findings, "{id}");
    }
    // A passed target points at its own start tag.
    let passed = of_rule(&e, BUTTON)[0];
    let start = passed.target.location.position.unwrap().byte_offset;
    let end = passed.target.location.end.unwrap().byte_offset;
    assert_eq!(&html[start..end], "<button id=a>");
}

#[test]
fn the_viewport_reaches_evaluations_and_summaries() {
    let e = evaluate(&doc("", ""), &[]).in_viewport("mobile");
    assert!(
        e.evaluations
            .iter()
            .all(|e| e.viewport.as_deref() == Some("mobile"))
    );
    assert_eq!(summary(&e, LANG).viewport.as_deref(), Some("mobile"));
}
