//! Dokument-, Sprach- und Zeitregeln nach WCAG 2.2 (2.2.1, 3.1.1, 3.1.2,
//! 3.1.4) und dem HTML-Standard (`lang`/`xml:lang`, „shared declarative
//! refresh steps").
//!
//! Portiert aus auditmysite (`language_extended`, `language_of_parts`,
//! `abbreviations`, `timing_adjustable`; casoon/barrierlab#20). auditmysite
//! ist der Vergleichspunkt, nicht die Norm — Abweichungen stehen an der
//! jeweiligen Stelle und im CHANGELOG.
//!
//! Alles hier liest Tags, Attribute und Text: Tier 1.

use a11y_dom::{Document, Node, NodeId, NodeKind, ancestors, descendants, elements};
use a11y_report::{Finding, Location, Severity};

use crate::locale::{Locale, pick, tr};

fn at(id: NodeId) -> Location {
    crate::node_loc(id)
}

/// Die Primärkennung eines Sprach-Tags, klein geschrieben: `de` aus `de-AT`.
fn primary(tag: &str) -> String {
    tag.trim()
        .split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

// --- document/lang-mismatch -------------------------------------------------

/// 3.1.1: `lang` und `xml:lang` am `<html>`-Element nennen verschiedene
/// Sprachen. Welche gilt, hängt dann vom Werkzeug ab.
///
/// Verglichen wird wie in auditmysite die Primärkennung; HTML verlangt sogar
/// denselben Wert. Ob `lang` selbst gültig ist, prüft `document/lang-invalid`.
/// Beleg: auditmysite-Korpus `misc_content_checks`
/// (`<html lang="en" xml:lang="de">`); bing.com trägt beide gleich.
pub(crate) fn lang_mismatch<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let root = doc.root();
    let (Some(lang), Some(xml)) = (root.attr("lang"), root.attr("xml:lang")) else {
        return;
    };
    if lang.trim().is_empty() || xml.trim().is_empty() || primary(lang) == primary(xml) {
        return;
    }
    out.push(
        Finding::fail(
            "document/lang-mismatch",
            tr!(
                locale,
                "lang=\"{lang}\" and xml:lang=\"{xml}\" name different languages.",
                "lang=\"{lang}\" und xml:lang=\"{xml}\" nennen verschiedene Sprachen."
            ),
        )
        .with_severity(Severity::Medium)
        .with_wcag(["3.1.1"])
        .at(at(root.id())),
    );
}

// --- language/part-unmarked -------------------------------------------------

/// Häufige Funktionswörter je Sprache, aus auditmysite übernommen. Nur
/// Deutsch und Englisch: Für andere Sprachen gibt es keine Liste.
const MARKER_DE: &[&str] = &[
    "der", "die", "das", "und", "ist", "sind", "mit", "für", "von", "auf", "eine", "einer",
    "nicht", "werden", "wird", "auch", "dass",
];
const MARKER_EN: &[&str] = &[
    "the", "and", "is", "are", "with", "for", "from", "this", "that", "not", "will", "also",
    "have", "has", "your", "our",
];

const TEXT_BLOCKS: &[&str] = &["p", "li", "dd", "td", "figcaption"];

/// Inhalt, dessen Sprache nicht zählt: Code, Adressen und was ausdrücklich
/// nicht übersetzt werden soll. Zitate zählen: 3.1.2 nimmt nur Eigennamen,
/// Fachbegriffe, Wörter unbestimmter Sprache und Lehnwörter aus, und H58
/// zeigt gerade ein fremdsprachiges Zitat.
fn exempt<'a, N: Node<'a>>(n: N) -> bool {
    std::iter::once(n).chain(ancestors(n)).any(|a| {
        matches!(a.local_name(), "code" | "pre" | "address") || a.attr("translate") == Some("no")
    })
}

/// Der Text eines Teilbaums ohne `<script>`, `<style>` und `<template>`. Ein
/// eingebettetes `<style>` ist kein Lesetext — sparkasse.de setzt es in
/// Listeneinträge, und sein CSS las sich sonst als Englisch.
fn reading_text<'a, N: Node<'a>>(n: N, out: &mut String) {
    let mut stack: Vec<N> = n.children().collect();
    stack.reverse();
    while let Some(k) = stack.pop() {
        match k.kind() {
            NodeKind::Text => {
                out.push_str(k.text());
                out.push(' ');
            }
            NodeKind::Element
                if !matches!(k.local_name(), "script" | "style" | "template")
                    && !k.attr("lang").is_some_and(|lang| !lang.trim().is_empty()) =>
            {
                let at = stack.len();
                stack.extend(k.children());
                stack[at..].reverse();
            }
            _ => {}
        }
    }
}

// --- language/part-invalid --------------------------------------------------

/// 3.1.2: Ein Element unterhalb von `<html>` trägt ein `lang`, das keine
/// Sprache nennt (`dutch`, `eng`, `#!`), und bestimmt die Sprache von Text,
/// der gezeichnet oder vorgelesen wird. Geprüft wird wie bei
/// `document/lang-invalid`.
///
/// Es zählt nur Inhalt, dessen nächstes `lang` dieses ist: Ein inneres
/// Element mit eigenem `lang` nimmt seinen Text mit (ACT de46e4, Passed
/// Example 4). Text unter `aria-hidden` oder außerhalb des Bildschirms zählt
/// mit, nicht Dargestelltes nicht (Scope `Rendered`). Ein Bild trägt Text
/// über ein nicht leeres `alt`. `lang=""` nennt ausdrücklich keine Sprache
/// und ist kein Befund. Beleg: ACT de46e4.
pub(crate) fn part_invalid<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let root = doc.root().id();
    for n in elements(doc) {
        let Some(l) = n.attr("lang") else {
            continue;
        };
        if n.id() == root || l.is_empty() || crate::structure::is_plausible_lang(l) {
            continue;
        }
        let mut stack: Vec<_> = n.children().collect();
        let mut carries = false;
        while let Some(k) = stack.pop() {
            match k.kind() {
                NodeKind::Text => carries |= !k.text().trim().is_empty(),
                NodeKind::Element if !k.has_attr("lang") => {
                    carries |=
                        k.is_element("img") && k.attr("alt").is_some_and(|a| !a.trim().is_empty());
                    stack.extend(k.children());
                }
                _ => {}
            }
        }
        if !carries {
            continue;
        }
        out.push(
            Finding::fail(
                "language/part-invalid",
                tr!(
                    locale,
                    "The language code \"{l}\" is not a valid BCP-47 tag; the text in this \
                     element gets no language.",
                    "Der Sprachcode \"{l}\" ist kein gültiges BCP-47-Kürzel; der Text in diesem \
                     Element bekommt keine Sprache."
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["3.1.2"])
            .at(at(n.id())),
        );
    }
}

/// Die erkannte Sprache eines Textes: mindestens fünf Funktionswörter der
/// einen und höchstens eines der anderen.
fn detected(words: &[String]) -> Option<&'static str> {
    let de = words
        .iter()
        .filter(|w| MARKER_DE.contains(&w.as_str()))
        .count();
    let en = words
        .iter()
        .filter(|w| MARKER_EN.contains(&w.as_str()))
        .count();
    if de >= 5 && en <= 1 {
        Some("de")
    } else if en >= 5 && de <= 1 {
        Some("en")
    } else {
        None
    }
}

/// 3.1.2: Ein langer Absatz, der deutlich nach der anderen Sprache klingt,
/// erbt die Seitensprache. Ein Screenreader liest ihn dann mit der falschen
/// Aussprache.
///
/// Heuristik wie in auditmysite, nur für deutsche und englische Seiten: ab
/// 100 Zeichen und 16 Wörtern, mit eindeutigem Überhang an Funktionswörtern
/// der anderen Sprache; Code, Adressen, Zitate und `translate="no"`
/// ausgenommen. Gemeldet wird der innerste Textblock, nicht zusätzlich der
/// umgebende (`<li><p>`). Deshalb und weil Namen und Fachbegriffe täuschen
/// `REVIEW`. Auf Seiten in einer anderen Sprache kann die Regel nichts sagen
/// und meldet `language/part-undetermined` — nicht geprüft ist nicht bestanden.
/// Beleg: auditmysite-Korpus `text_and_layout` (deutscher Absatz auf einer
/// englischen Seite).
pub(crate) fn part_unmarked<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let root = doc.root();
    let Some(page) = root.attr("lang").map(primary).filter(|l| !l.is_empty()) else {
        // Ohne Seitensprache meldet `document/lang-missing`.
        return;
    };
    if !matches!(page.as_str(), "de" | "en") {
        out.push(
            Finding::untested(
                "language/part-undetermined",
                tr!(
                    locale,
                    "Passages in another language are only recognised on German and English \
                     pages; this page is \"{page}\". Check by hand that foreign-language \
                     passages carry a lang attribute.",
                    "Anderssprachige Passagen werden nur auf deutschen und englischen Seiten \
                     erkannt; diese Seite ist \"{page}\". Von Hand prüfen, ob anderssprachige \
                     Passagen ein lang-Attribut tragen."
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["3.1.2"])
            .at(at(root.id())),
        );
        return;
    }
    for n in elements(doc) {
        if !TEXT_BLOCKS.contains(&n.local_name())
            || descendants(n).any(|d| TEXT_BLOCKS.contains(&d.local_name()))
            || exempt(n)
        {
            continue;
        }
        let mut text = String::new();
        reading_text(n, &mut text);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let words: Vec<String> = text
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .map(crate::names::lower)
            .collect();
        if text.chars().count() < 100 || words.len() < 16 {
            continue;
        }
        let explained = std::iter::once(n)
            .chain(ancestors(n))
            .find_map(|a| a.attr("lang"))
            .map(primary);
        if explained.is_some_and(|l| l != page) {
            continue;
        }
        let Some(language) = detected(&words).filter(|s| *s != page) else {
            continue;
        };
        out.push(
            Finding::review(
                "language/part-unmarked",
                tr!(
                    locale,
                    "This passage reads like \"{language}\" but inherits the page language \
                     \"{page}\". If it is in another language, mark it with lang=\"{language}\".",
                    "Die Passage liest sich wie \"{language}\", erbt aber die Seitensprache \
                     \"{page}\". Ist sie anderssprachig, mit lang=\"{language}\" auszeichnen."
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["3.1.2"])
            .at(at(n.id())),
        );
    }
}

// --- language/abbreviation-unexpanded --------------------------------------

/// 3.1.4 (AAA): `<abbr>` oder `<acronym>` ohne `title`.
///
/// `REVIEW` statt auditmysites Verstoß: 3.1.4 lässt sich auch mit der
/// Ausschreibung im Text oder einem Glossar erfüllen (G97, G55), und
/// `<abbr>` ohne `title` ist gültiges HTML. Beleg: auditmysite-Korpus
/// `misc_content_checks` (`<abbr>W3C</abbr>`); w3.org/WAI und gov.ie tragen
/// `title`.
pub(crate) fn abbreviations<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if !matches!(n.local_name(), "abbr" | "acronym")
            || n.attr("title").is_some_and(|t| !t.trim().is_empty())
        {
            continue;
        }
        out.push(
            Finding::review(
                "language/abbreviation-unexpanded",
                pick!(
                    locale,
                    "The abbreviation has no title. Check that its expansion is available, in \
                     the title, the text or a glossary.",
                    "Die Abkürzung hat kein title. Prüfen, ob die Langform verfügbar ist — im \
                     title, im Text oder in einem Glossar.",
                ),
            )
            .with_severity(Severity::Low)
            .with_wcag(["3.1.4"])
            .at(at(n.id())),
        );
    }
}

// --- timing/meta-refresh ----------------------------------------------------

/// Die erste gültige Refresh-Anweisung mit ihrer Wartezeit. Nur sie wirkt:
/// Danach ist das Dokument zum Neuladen vorgemerkt („will declaratively
/// refresh"), und der Browser übergeht jede weitere (ACT bc659a, bisz58).
fn first_refresh<'a, D: Document>(doc: &'a D) -> Option<(D::N<'a>, u64)> {
    elements(doc).find_map(|n| {
        let refresh = n.is_element("meta")
            && n.attr("http-equiv")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("refresh"));
        refresh
            .then(|| n.attr("content").and_then(wait_time))
            .flatten()
            .map(|s| (n, s))
    })
}

/// Die Wartezeit einer Refresh-Anweisung in Sekunden nach HTML („shared
/// declarative refresh steps"), `None`, wenn der Browser sie verwirft: Nach
/// Leerraum kommen Ziffern oder ein Punkt, danach Ziffern und Punkte, danach
/// das Ende oder `;`, `,` oder Leerraum. `0: url`, `+5`, `-1`, `; 30` und
/// `foo` sind ungültig (ACT bc659a, Inapplicable Examples).
fn wait_time(content: &str) -> Option<u64> {
    let ws = |c: char| matches!(c, ' ' | '\t' | '\n' | '\x0C' | '\r');
    let s = content.trim_start_matches(ws);
    let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() && !s.starts_with('.') {
        return None;
    }
    let rest = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    if rest
        .chars()
        .next()
        .is_some_and(|c| !(c == ';' || c == ',' || ws(c)))
    {
        return None;
    }
    Some(if digits.is_empty() {
        0
    } else {
        digits.parse().unwrap_or(u64::MAX)
    })
}

/// Erst *mehr* als 20 Stunden gelten als ausreichend (2.2.1, „20 Hour
/// Exception": „longer than 20 hours"; ACT bc659a: „greater than 72000").
const TWENTY_HOURS: u64 = 20 * 60 * 60;

/// 2.2.1: `<meta http-equiv="refresh">` lädt die Seite nach einer Frist neu
/// oder leitet weiter; anhalten oder verlängern lässt sich das nicht.
///
/// Anders als auditmysite nicht bei `0`: Eine sofortige Weiterleitung ist
/// keine Frist (H76, axe `meta-refresh`). web.de und gmx.net leiten so ohne
/// JavaScript weiter (`content="0;url=/?status=no-script"`). Eine Anweisung
/// ohne Ziffern führt der Browser nicht aus. Beleg: auditmysite-Korpus
/// `meta_refresh_present` (`content="120"`).
pub(crate) fn meta_refresh<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    if let Some((n, s)) = first_refresh(doc) {
        if s == 0 || s > TWENTY_HOURS {
            return;
        }
        out.push(
            Finding::fail(
                "timing/meta-refresh",
                tr!(
                    locale,
                    "The page reloads or redirects itself after {s} s via <meta \
                     http-equiv=\"refresh\">; users cannot stop or extend that.",
                    "Die Seite lädt sich per <meta http-equiv=\"refresh\"> nach {s} s neu oder \
                     leitet weiter; anhalten oder verlängern lässt sich das nicht."
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["2.2.1"])
            .at(at(n.id())),
        );
    }
}

/// 2.2.4 und 3.2.5 (AAA, ACT bisz58): Jede verzögerte Refresh-Anweisung, auch
/// über 20 Stunden — die Ausnahme von 2.2.1 gilt hier nicht. Eine sofortige
/// Weiterleitung (`0`) ist keine Unterbrechung und kein Wechsel ohne
/// Anforderung über eine Frist.
pub(crate) fn meta_refresh_enhanced<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let Some((n, s)) = first_refresh(doc) else {
        return;
    };
    if s == 0 {
        return;
    }
    out.push(
        Finding::fail(
            "timing/meta-refresh-enhanced",
            tr!(
                locale,
                "The page reloads or redirects itself after {s} s via <meta \
                 http-equiv=\"refresh\">, without a request from the user.",
                "Die Seite lädt sich per <meta http-equiv=\"refresh\"> nach {s} s neu oder \
                 leitet weiter, ohne dass jemand es angefordert hat."
            ),
        )
        .with_severity(Severity::Medium)
        .with_wcag(["2.2.4", "3.2.5"])
        .at(at(n.id())),
    );
}

// --- headings/section-without-heading -------------------------------------

fn is_heading<'a, N: Node<'a>>(n: N) -> bool {
    matches!(n.local_name(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
        || crate::structure::explicit_role(n) == Some("heading")
}

/// Ein Abschnitt, der eine Überschrift erwarten lässt: `<article>` und ein
/// benanntes `<section>` (eine `region`). Navigationen nicht — sie werden über
/// ihren Namen gefunden, eine Überschrift erwartet dort niemand.
fn is_section<'a, N: Node<'a>>(n: N) -> bool {
    n.is_element("article")
        || (n.is_element("section")
            && (n.attr("aria-label").is_some_and(|v| !v.trim().is_empty())
                || n.has_attr("aria-labelledby")))
}

/// 2.4.10 (AAA): Artikel oder benannte Abschnitte ohne eigene Überschrift.
///
/// Ein Hinweis je Seite wie in auditmysite, aber genauer gezählt: auditmysite
/// stellt alle Abschnitte samt Navigationen allen Überschriften der Seite
/// gegenüber, hier zählt jeder Abschnitt ohne Überschrift darin. `REVIEW`,
/// weil der Inhalt entscheidet, ob ein Abschnitt eine Überschrift braucht —
/// Teaser-Karten als `<article>` sind auf Nachrichtenseiten die Regel
/// (t-online.de 61, faz.net 39, bild.de 25). Die Lücken in der Gliederung
/// meldet `headings/skip-level`.
pub(crate) fn section_without_heading<D: Document>(
    doc: &D,
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let without = elements(doc)
        .filter(|n| is_section(*n) && !descendants(*n).any(is_heading))
        .count();
    if without == 0 {
        return;
    }
    out.push(
        Finding::review(
            "headings/section-without-heading",
            tr!(
                locale,
                "Articles or named sections without a heading: {without}. Check whether headings \
                 would help users find their content.",
                "Artikel oder benannte Abschnitte ohne Überschrift: {without}. Prüfen, ob \
                 Überschriften beim Auffinden des Inhalts helfen würden."
            ),
        )
        .with_severity(Severity::Low)
        .with_wcag(["2.4.10"])
        .at(at(doc.root().id())),
    );
}

// --- language/direction-mismatch --------------------------------------------

/// Eindeutige Rechts-nach-links-Sprachen (ISO 639-1 + veraltete `iw`, `ji`).
const RTL_LANGS: &[&str] = &["ar", "he", "iw", "fa", "ur", "yi", "ji", "ps", "dv"];

/// Sprachen, die in RTL- oder gemischter Schrift geschrieben werden können
/// (für die Gegenprüfung `dir="rtl"` bei klarer LTR-Sprache).
const RTL_OR_BISCRIPT: &[&str] = &[
    "ar", "az", "dv", "fa", "ha", "he", "iw", "ji", "ks", "ku", "pa", "ps", "sd", "ug", "ur", "yi",
];

fn effective_dir<'a, N: Node<'a>>(n: N) -> &'static str {
    for a in std::iter::once(n).chain(ancestors(n)) {
        if let Some(d) = a.attr("dir").map(str::trim) {
            if d.eq_ignore_ascii_case("rtl") {
                return "rtl";
            }
            if d.eq_ignore_ascii_case("ltr") {
                return "ltr";
            }
            if d.eq_ignore_ascii_case("auto") {
                return "auto";
            }
        }
    }
    "ltr"
}

fn carries_own_lang_text<'a, N: Node<'a>>(n: N) -> bool {
    let mut stack: Vec<N> = n.children().collect();
    while let Some(k) = stack.pop() {
        match k.kind() {
            NodeKind::Text if !k.text().trim().is_empty() => return true,
            NodeKind::Element
                if !matches!(k.local_name(), "script" | "style" | "template")
                    && !k.has_attr("lang")
                    && !k.has_attr("dir") =>
            {
                stack.extend(k.children());
            }
            _ => {}
        }
    }
    false
}

/// 1.3.2 (H56): Eine RTL-Sprache ohne `dir="rtl"` (oder `dir="auto"`), oder
/// ausdrückliches `dir="rtl"` an Text in einer reinen LTR-Sprache.
pub(crate) fn direction_mismatch<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        let has_lang = n.attr("lang").is_some_and(|l| !l.trim().is_empty());
        let explicit_rtl = n
            .attr("dir")
            .is_some_and(|d| d.trim().eq_ignore_ascii_case("rtl"));
        if !has_lang && !explicit_rtl {
            continue;
        }
        if !carries_own_lang_text(n) {
            continue;
        }
        let eff_lang = std::iter::once(n)
            .chain(ancestors(n))
            .find_map(|a| a.attr("lang").filter(|l| !l.trim().is_empty()))
            .map(primary);
        let Some(lang) = eff_lang else {
            continue;
        };
        let dir = effective_dir(n);
        if has_lang && RTL_LANGS.contains(&lang.as_str()) && dir == "ltr" {
            crate::emit(
                out,
                true,
                "language/direction-mismatch",
                pick!(
                    locale,
                    "Right-to-left language set without dir=\"rtl\".",
                    "Rechts-nach-links-Sprache ohne dir=\"rtl\" gesetzt.",
                ),
                Severity::Medium,
                &["1.3.2"],
                n.id(),
            );
        } else if explicit_rtl
            && lang.len() == 2
            && crate::structure::is_plausible_lang(&lang)
            && !RTL_OR_BISCRIPT.contains(&lang.as_str())
        {
            crate::emit(
                out,
                true,
                "language/direction-mismatch",
                pick!(
                    locale,
                    "dir=\"rtl\" set on a left-to-right language.",
                    "dir=\"rtl\" für eine Links-nach-rechts-Sprache gesetzt.",
                ),
                Severity::Medium,
                &["1.3.2"],
                n.id(),
            );
        }
    }
}

// --- document/lang-content-mismatch -----------------------------------------

const MARKER_FR: &[&str] = &[
    "le", "la", "les", "des", "une", "est", "sont", "dans", "pour", "avec", "sur", "pas", "plus",
    "qui", "que",
];
const MARKER_ES: &[&str] = &[
    "el", "los", "las", "una", "con", "por", "para", "que", "del", "como", "pero", "más", "este",
    "esta",
];
const MARKER_NL: &[&str] = &[
    "het", "een", "van", "dat", "niet", "zijn", "met", "voor", "maar", "ook", "naar", "wordt",
    "deze",
];

/// 3.1.1: Der Haupttext der Seite passt offensichtlich nicht zur Sprache in
/// `<html lang="…">`. Heuristisch über Funktionswörter ab 20 Wörtern: `REVIEW`.
pub(crate) fn lang_content_mismatch<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let root = doc.root();
    if !root.is_element("html") {
        return;
    }
    let Some(raw) = root.attr("lang").filter(|l| !l.trim().is_empty()) else {
        return;
    };
    if !crate::structure::is_plausible_lang(raw) {
        return;
    }
    let declared = primary(raw);
    let Some(body) = elements(doc).find(|n| n.is_element("body")) else {
        return;
    };
    let mut text = String::new();
    reading_text(body, &mut text);
    let profiles: &[(&str, &[&str])] = &[
        ("en", MARKER_EN),
        ("de", MARKER_DE),
        ("fr", MARKER_FR),
        ("es", MARKER_ES),
        ("nl", MARKER_NL),
    ];
    let mut scores = [0usize; 5];
    let mut word_count = 0usize;
    for w in text
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
    {
        word_count += 1;
        for (i, &(_, list)) in profiles.iter().enumerate() {
            if list.iter().any(|m| w.eq_ignore_ascii_case(m)) {
                scores[i] += 1;
            }
        }
    }
    if word_count < 20 {
        return;
    }
    let mut best = ("", 0usize);
    let mut declared_score = 0usize;
    for (i, &(code, _)) in profiles.iter().enumerate() {
        let s = scores[i];
        if code == declared {
            declared_score = s;
        }
        if s > best.1 {
            best = (code, s);
        }
    }
    if !best.0.is_empty()
        && best.0 != declared
        && best.1 >= 5
        && declared_score <= 1
        && best.1 >= declared_score.saturating_mul(3).max(5)
    {
        crate::emit(
            out,
            false,
            "document/lang-content-mismatch",
            pick!(
                locale,
                "The page text does not appear to match the lang attribute on <html>.",
                "Der Seitentext scheint nicht zum lang-Attribut an <html> zu passen.",
            ),
            Severity::Medium,
            &["3.1.1"],
            root.id(),
        );
    }
}
