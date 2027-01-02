//! Auswertung je Ziel auf Wunsch: bestanden, verletzt, nicht anwendbar, nicht
//! entscheidbar oder ungeprüft ([`a11y_report::Evaluation`]).
//!
//! Der Diagnosepfad (`run_*`) ruft hier nichts auf. Umgestellt sind erst wenige
//! Regeln; jede benutzt dasselbe Prädikat wie ihre Befunde, damit beide nicht
//! auseinanderlaufen. Alle übrigen Kennungen stehen als `untested` mit Grund
//! darin: Null Befunde belegen weder ein Ziel noch eine erfüllte Erwartung.

use std::collections::HashSet;

use a11y_dom::{Document, Node, NodeId, Rendering, Semantics, ancestors, elements, subtree_text};
use a11y_report::{Evaluation, EvaluationTarget, Evaluations, Evidence, NotRun};

use crate::aria::{
    UNJUDGED_VALUES, checked_value, has_required_reference, required_reference_missing,
};
use crate::locale::{Locale, pick};
use crate::probes::negative_tabindex_target;
use crate::registry::Meta;
use crate::semantics::{ButtonName, button_name};
use crate::structure::{
    PageLang, alternative_without_alt, explicit_role, explicitly_decorative, is_list, is_list_item,
    list_children, page_lang, presentational, primary_subtag_unverified,
};
use crate::visibility::{Hidden, Scope, Visibility};

const LANG_MISSING: &str = "document/lang-missing";
const LANG_INVALID: &str = "document/lang-invalid";
const TITLE_MISSING: &str = "document/title-missing";
const TITLE_EMPTY: &str = "document/title-empty";
const IMAGE_ALT: &str = "images/alt-missing";
const IMAGE_PRESENTATION_ALT: &str = "images/presentation-with-alt";
const LIST_STRUCTURE: &str = "lists/invalid-structure";
const ARIA_VALUE: &str = "aria/attribute-value-invalid";
const BUTTON_NAME: &str = "buttons/name-missing";
const BUTTON_GENERIC: &str = "buttons/generic-name";
const FRAME_TABINDEX: &str = "frames/negative-tabindex-interactive";

/// Wertet ein Dokument aus, das nur Struktur liefert.
///
/// Das Ergebnis enthält zu jeder Kennung aus [`crate::catalogue`] mindestens
/// eine Auswertung. Regeln, deren Tier der Host nicht bedient, sind `untested`
/// mit [`NotRun::CapabilityMissing`], noch nicht umgestellte `untested` mit
/// Grund. `failed` entspricht einem `Fail`-Befund von [`crate::run`] am selben
/// Ort, ein `Review`-Befund ist `cantTell`.
///
/// ```
/// use a11y_dom::Arena;
/// use a11y_report::EvaluationOutcome;
/// use a11y_rules::{Locale, evaluate};
///
/// let doc = Arena::builder().open("html").attr("lang", "en").close().build();
/// let summaries = evaluate(&doc, Locale::En).summaries();
/// let outcome = |id: &str| summaries.iter().find(|s| s.rule_id == id).unwrap().outcome;
/// assert_eq!(outcome("document/lang-missing"), EvaluationOutcome::Passed);
/// assert_eq!(outcome("aria/attribute-value-invalid"), EvaluationOutcome::Inapplicable);
/// assert_eq!(outcome("buttons/name-missing"), EvaluationOutcome::Untested);
/// ```
pub fn evaluate<D: Document>(doc: &D, locale: Locale) -> Evaluations {
    let hidden = Hidden::by_attribute(doc);
    let mut out = Vec::new();
    structure(doc, &hidden, locale, &mut out);
    complete(out, false, false, locale)
}

/// Wie [`evaluate`], für ein Dokument, das zusätzlich Rolle und Accessible Name
/// liefert.
pub fn evaluate_with_semantics<D: Semantics>(doc: &D, locale: Locale) -> Evaluations {
    let hidden = Hidden::by_attribute(doc);
    let mut out = Vec::new();
    structure(doc, &hidden, locale, &mut out);
    button_names(&view(doc, &hidden, BUTTON_NAME), locale, &mut out);
    complete(out, true, false, locale)
}

/// Wie [`evaluate`], für ein Dokument mit Struktur, Semantik und Darstellung.
pub fn evaluate_full<D: Semantics + Rendering>(doc: &D, locale: Locale) -> Evaluations {
    let hidden = Hidden::by_style(doc);
    let mut out = Vec::new();
    structure(doc, &hidden, locale, &mut out);
    button_names(&view(doc, &hidden, BUTTON_NAME), locale, &mut out);
    frame_tabindex(&view(doc, &hidden, FRAME_TABINDEX), locale, &mut out);
    complete(out, true, true, locale)
}

/// Die Sicht, mit der auch der Diagnosepfad die Regel `id` laufen lässt.
fn view<'d, D>(doc: &'d D, hidden: &'d Hidden, id: &str) -> Visibility<'d, D> {
    let scope = crate::meta_for(id).map_or(Scope::Markup, |m| m.scope);
    Visibility::new(doc, hidden, scope, &[id])
}

/// Ergänzt jede Kennung, die keine Regel ausgewertet hat, als `untested`.
fn complete(
    mut evaluations: Vec<Evaluation>,
    semantics: bool,
    rendering: bool,
    locale: Locale,
) -> Evaluations {
    let missing_semantics = (!semantics).then(|| crate::without_semantics_reason(locale));
    let missing_rendering = (!rendering).then(|| crate::without_presentation_reason(locale));
    let tiers: [(&[Meta], Option<&str>); 4] = [
        (crate::structure_metas(), None),
        (crate::semantics_metas(), missing_semantics),
        (crate::rendering_metas(), missing_rendering),
        (crate::stylesheet_metas(), None),
    ];
    let done: HashSet<String> = evaluations.iter().map(|e| e.rule_id.clone()).collect();
    for (metas, missing) in tiers {
        for id in metas.iter().flat_map(|m| m.ids) {
            if done.contains(*id) {
                continue;
            }
            let document = EvaluationTarget::document();
            evaluations.push(match missing {
                Some(reason) => Evaluation::untested(*id, document, reason)
                    .with_not_run(NotRun::CapabilityMissing),
                None => Evaluation::untested(
                    *id,
                    document,
                    pick!(
                        locale,
                        "this rule does not report outcomes per target yet",
                        "Diese Regel meldet noch keine Ergebnisse je Ziel",
                    ),
                ),
            });
        }
    }
    let mut out = Evaluations::new();
    out.evaluations = evaluations;
    out
}

fn element(id: NodeId) -> EvaluationTarget {
    EvaluationTarget::element(crate::node_loc(id))
}

fn attribute(name: &str, value: Option<&str>) -> Evidence {
    Evidence::dom_attribute(name, value.map(str::to_string))
}

fn structure<D: Document>(doc: &D, hidden: &Hidden, locale: Locale, out: &mut Vec<Evaluation>) {
    document_language(&view(doc, hidden, LANG_MISSING), locale, out);
    document_title(&view(doc, hidden, TITLE_MISSING), locale, out);
    images_alt(&view(doc, hidden, IMAGE_ALT), locale, out);
    lists_structure(&view(doc, hidden, LIST_STRUCTURE), locale, out);
    aria_values(&view(doc, hidden, ARIA_VALUE), locale, out);
}

/// Ziel ist jede Liste (`ul`, `ol`, `menu` oder `role="list"`), sofern sie
/// keine andere explizite Rolle trägt.
fn lists_structure<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Evaluation>) {
    let before = out.len();
    for n in elements(doc) {
        if !is_list(n) || explicit_role(n).is_some_and(|r| r != "list") {
            continue;
        }
        let mut children = Vec::new();
        list_children(n, &mut children);
        let foreign = children.iter().any(|c| {
            let entry = is_list_item(*c) && explicit_role(*c).is_none_or(|r| r == "listitem");
            !entry && !matches!(c.local_name(), "script" | "template")
        });
        let evidence = Evidence::dom_attribute("tag", Some(n.local_name().to_string()));
        out.push(if foreign {
            Evaluation::failed(LIST_STRUCTURE, element(n.id()), evidence)
        } else {
            Evaluation::passed(LIST_STRUCTURE, element(n.id()), evidence)
        });
    }
    if out.len() == before {
        out.push(Evaluation::inapplicable(
            LIST_STRUCTURE,
            pick!(locale, "no list element", "Kein Listenelement"),
        ));
    }
}

/// Ziel ist das HTML-`<title>` (außerhalb von `<svg>`). `title-empty` setzt
/// ein vorhandenes `<title>` voraus.
fn document_title<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Evaluation>) {
    let root = doc.root();
    if !root.is_element("html") {
        let reason = pick!(
            locale,
            "the root element is not <html>",
            "Das Wurzelelement ist kein <html>",
        );
        out.push(Evaluation::inapplicable(TITLE_MISSING, reason));
        out.push(Evaluation::inapplicable(TITLE_EMPTY, reason));
        return;
    }
    let html_title = elements(doc)
        .find(|n| n.is_element("title") && !ancestors(*n).any(|a| a.is_element("svg")));
    match html_title {
        None => {
            out.push(Evaluation::failed(
                TITLE_MISSING,
                EvaluationTarget::document(),
                Evidence::dom_attribute("title", None),
            ));
            out.push(Evaluation::inapplicable(
                TITLE_EMPTY,
                pick!(
                    locale,
                    "the document has no <title> element",
                    "Das Dokument hat kein <title>-Element",
                ),
            ));
        }
        Some(t) => {
            let text = subtree_text(t);
            let evidence = || Evidence::dom_attribute("title", Some(text.clone()));
            out.push(Evaluation::passed(
                TITLE_MISSING,
                element(t.id()),
                evidence(),
            ));
            if text.trim().is_empty() {
                out.push(Evaluation::failed(TITLE_EMPTY, element(t.id()), evidence()));
            } else {
                out.push(Evaluation::passed(TITLE_EMPTY, element(t.id()), evidence()));
            }
        }
    }
}

/// `images/alt-missing` zielt auf nicht ausdrücklich dekorative `<img>`;
/// `images/presentation-with-alt` auf präsentationale `<img>`.
fn images_alt<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Evaluation>) {
    let (mut alt_count, mut pres_count) = (0usize, 0usize);
    for n in elements(doc).filter(|n| n.is_element("img")) {
        let evidence = || attribute("alt", n.attr("alt"));
        if explicitly_decorative(n) {
            if presentational(n) {
                pres_count += 1;
                if n.attr("alt").is_some_and(|a| !a.trim().is_empty()) {
                    out.push(Evaluation::failed(
                        IMAGE_PRESENTATION_ALT,
                        element(n.id()),
                        evidence(),
                    ));
                } else {
                    out.push(Evaluation::passed(
                        IMAGE_PRESENTATION_ALT,
                        element(n.id()),
                        evidence(),
                    ));
                }
            }
            continue;
        }
        alt_count += 1;
        match n.attr("alt") {
            None if !alternative_without_alt(n) => {
                out.push(Evaluation::failed(IMAGE_ALT, element(n.id()), evidence()));
            }
            Some(alt)
                if !alt.is_empty() && alt.trim().is_empty() && !alternative_without_alt(n) =>
            {
                out.push(Evaluation::failed(IMAGE_ALT, element(n.id()), evidence()));
            }
            _ => {
                out.push(Evaluation::passed(IMAGE_ALT, element(n.id()), evidence()));
            }
        }
    }
    if alt_count == 0 {
        out.push(Evaluation::inapplicable(
            IMAGE_ALT,
            pick!(
                locale,
                "no non-decorative <img> element",
                "Kein nicht-dekoratives <img>-Element",
            ),
        ));
    }
    if pres_count == 0 {
        out.push(Evaluation::inapplicable(
            IMAGE_PRESENTATION_ALT,
            pick!(
                locale,
                "no presentational <img> element",
                "Kein präsentationales <img>-Element",
            ),
        ));
    }
}

/// Ziel ist das `<html>`-Element. `lang-invalid` setzt ein nicht leeres `lang`
/// voraus (ACT bf051a).
fn document_language<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Evaluation>) {
    let root = doc.root();
    let Some(lang) = page_lang(root) else {
        let reason = pick!(
            locale,
            "the root element is not <html>",
            "Das Wurzelelement ist kein <html>",
        );
        out.push(Evaluation::inapplicable(LANG_MISSING, reason));
        out.push(Evaluation::inapplicable(LANG_INVALID, reason));
        return;
    };
    let target = || element(root.id());
    let evidence = || attribute("lang", root.attr("lang"));
    if matches!(lang, PageLang::Missing) {
        out.push(Evaluation::failed(LANG_MISSING, target(), evidence()));
        out.push(Evaluation::inapplicable(
            LANG_INVALID,
            pick!(
                locale,
                "the <html> element names no language",
                "Das <html>-Element nennt keine Sprache",
            ),
        ));
        return;
    }
    out.push(Evaluation::passed(LANG_MISSING, target(), evidence()));
    out.push(match lang {
        PageLang::Plausible(l) if primary_subtag_unverified(l) => Evaluation::cant_tell(
            LANG_INVALID,
            target(),
            pick!(
                locale,
                "three-letter language codes are not checked against the registry",
                "Dreibuchstabige Sprachkennungen werden nicht mit der Registry abgeglichen",
            ),
        )
        .add_evidence(evidence()),
        PageLang::Plausible(_) => Evaluation::passed(LANG_INVALID, target(), evidence()),
        PageLang::Invalid(_) | PageLang::Missing => {
            Evaluation::failed(LANG_INVALID, target(), evidence())
        }
    });
}

/// Je geprüftem Attribut eine Auswertung am Element; der Beleg nennt das
/// Attribut.
fn aria_values<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Evaluation>) {
    let before = out.len();
    let verdict = |valid: bool, id, evidence| {
        if valid {
            Evaluation::passed(ARIA_VALUE, element(id), evidence)
        } else {
            Evaluation::failed(ARIA_VALUE, element(id), evidence)
        }
    };
    for n in elements(doc) {
        for (name, value) in n.attributes() {
            let evidence = || attribute(name, Some(value));
            if let Some(checked) = checked_value(name, value) {
                out.push(verdict(checked.is_valid(), n.id(), evidence()));
            } else if !value.trim().is_empty()
                && UNJUDGED_VALUES.iter().any(|a| a.eq_ignore_ascii_case(name))
            {
                out.push(
                    Evaluation::untested(
                        ARIA_VALUE,
                        element(n.id()),
                        pick!(
                            locale,
                            "the rule does not judge the value of this attribute",
                            "Die Regel beurteilt den Wert dieses Attributs nicht",
                        ),
                    )
                    .add_evidence(evidence()),
                );
            }
        }
        if has_required_reference(n) {
            out.push(verdict(
                !required_reference_missing(doc, n),
                n.id(),
                attribute("aria-controls", n.attr("aria-controls")),
            ));
        }
    }
    if out.len() == before {
        out.push(Evaluation::inapplicable(
            ARIA_VALUE,
            pick!(
                locale,
                "no ARIA attribute with a value the rule checks",
                "Kein ARIA-Attribut mit einem Wert, den die Regel prüft",
            ),
        ));
    }
}

/// `name-missing` zielt auf jeden Button, `generic-name` auf jeden benannten.
/// Dass ein Name nicht in der Liste nichtssagender Namen steht, belegt nicht,
/// dass er die Aktion beschreibt: `untested`, nie `passed`.
fn button_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Evaluation>) {
    const NAME: &str = "accessible_name";
    let (mut required, mut descriptive) = (Vec::new(), Vec::new());
    for n in elements(doc) {
        match button_name(doc, n) {
            None => {}
            Some(ButtonName::Missing) => required.push(Evaluation::failed(
                BUTTON_NAME,
                element(n.id()),
                Evidence::new("computed").with_field(NAME),
            )),
            Some(ButtonName::Named {
                name,
                is_button,
                generic,
            }) => {
                let evidence = Evidence::computed(NAME, name);
                if is_button {
                    required.push(Evaluation::passed(
                        BUTTON_NAME,
                        element(n.id()),
                        evidence.clone(),
                    ));
                }
                let e = if generic {
                    Evaluation::cant_tell(
                        BUTTON_GENERIC,
                        element(n.id()),
                        pick!(
                            locale,
                            "the name is on the list of names that rarely describe an action",
                            "Der Name steht auf der Liste der Namen, die selten eine Aktion beschreiben",
                        ),
                    )
                } else {
                    Evaluation::untested(
                        BUTTON_GENERIC,
                        element(n.id()),
                        pick!(
                            locale,
                            "whether the name describes the action is for a person to judge",
                            "Ob der Name die Aktion beschreibt, muss ein Mensch beurteilen",
                        ),
                    )
                };
                descriptive.push(e.add_evidence(evidence));
            }
        }
    }
    if required.is_empty() {
        required.push(Evaluation::inapplicable(
            BUTTON_NAME,
            pick!(locale, "no button", "Kein Button"),
        ));
    }
    if descriptive.is_empty() {
        descriptive.push(Evaluation::inapplicable(
            BUTTON_GENERIC,
            pick!(
                locale,
                "no button with a name",
                "Kein Button mit einem Namen",
            ),
        ));
    }
    out.append(&mut required);
    out.append(&mut descriptive);
}

/// Hängt an [`Rendering::frame_has_focusable`]: Ein Rahmen, den der Host nicht
/// untersucht hat, bleibt für sich `untested`, auch neben untersuchten.
fn frame_tabindex<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Evaluation>) {
    let before = out.len();
    for n in elements(doc).filter(|n| negative_tabindex_target(doc, *n)) {
        let target = element(n.id());
        let measured = |v: bool| Evidence::computed("frame_has_focusable", v.to_string());
        let e = match doc.frame_has_focusable(n) {
            Some(true) => Evaluation::failed(FRAME_TABINDEX, target, measured(true)),
            Some(false) => Evaluation::passed(FRAME_TABINDEX, target, measured(false)),
            None => Evaluation::untested(
                FRAME_TABINDEX,
                target,
                pick!(
                    locale,
                    "host did not inspect the contents of this frame",
                    "Host hat den Inhalt dieses Rahmens nicht untersucht",
                ),
            )
            .with_not_run(NotRun::CapabilityMissing),
        };
        out.push(e.add_evidence(attribute("tabindex", n.attr("tabindex"))));
    }
    if out.len() == before {
        out.push(Evaluation::inapplicable(
            FRAME_TABINDEX,
            pick!(
                locale,
                "no visible <iframe> with a negative tabindex",
                "Kein sichtbares <iframe> mit negativem tabindex",
            ),
        ));
    }
}
