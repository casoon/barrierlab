//! Regeln über die Stylesheets der Seite (casoon/barrierlab#21): entfernter
//! Fokusrahmen (2.4.7), Bewegung ohne `prefers-reduced-motion` (2.3.3),
//! Inhalt, der je nach Ausrichtung verschwindet (1.3.4), und Blocksatz oder
//! enger Zeilenabstand in Absätzen (1.4.8).
//!
//! Portiert aus auditmysite (`focus_visible_css`, `reduced_motion`,
//! `orientation`, `visual_presentation`). Dort las JavaScript
//! `document.styleSheets` in der laufenden Seite. Hier kommen die Stylesheets
//! als Text herein, geparst von `stylesheet-parse`; der Host liefert, was er hat —
//! auditmysite die Sheets der Seite, astro-post-audit die Dateien aus `dist/`.
//! Fremde Sheets, die der Browser nicht herausgibt, fehlen in beiden Fällen.
//!
//! Der Browser hat bisher die Kurzschreibweisen zerlegt (`animation`,
//! `transition`, `outline`); das tun jetzt die Hilfen unten. Was sie nicht
//! sicher lesen, zählt nicht als Beleg.
//!
//! Die Stelle, die einen Befund auslöst, steht als Beleg daran
//! ([`declared_at`]) und nicht in `Location::position`: Die geht in
//! `Finding::id` ein, und eine Zeile verschiebt sich mit jeder Änderung
//! darüber.

use std::borrow::Cow;

use stylesheet_parse::{Declaration, Scoped, Stylesheet};

use a11y_dom::{Document, Node, elements};
use a11y_report::{Evidence, Finding, Location, Severity};

use crate::locale::{Locale, de_text, pick, tr};
use style_cascade::selector::{Match, Mode, Selector, any_match};

fn page<D: Document>(doc: &D) -> Location {
    Location::node(doc.root().id().to_string())
}

/// Eine Stilregel mit dem Namen der Quelle, in der ihre Positionen zählen.
struct Styled<'a> {
    rule: Scoped<'a>,
    source: Cow<'a, str>,
}

impl Styled<'_> {
    /// `Quelle:Zeile:Spalte` einer Deklaration dieser Regel.
    fn place(&self, declaration: &Declaration) -> Option<String> {
        let p = declaration.position?;
        Some(format!("{}:{}:{}", self.source, p.line, p.column))
    }
}

/// Alle Stilregeln. Die Quelle ist die der Regel (`@import`), sonst die des
/// Stylesheets, sonst `stylesheet n` nach seiner Stelle in `sheets`, ab 1.
fn styled(sheets: &[Stylesheet]) -> impl Iterator<Item = Styled<'_>> {
    sheets.iter().enumerate().flat_map(|(i, sheet)| {
        sheet.style_rules().into_iter().map(move |rule| {
            let source = match rule.source.or(sheet.source.as_deref()) {
                Some(name) => Cow::Borrowed(name),
                None => Cow::Owned(format!("stylesheet {}", i + 1)),
            };
            Styled { rule, source }
        })
    })
}

/// Belege zu den Stellen, jede einmal, in der gegebenen Reihenfolge:
/// `css_property`, Feld `declared_at`, Wert `Quelle:Zeile:Spalte`.
fn declared_at(places: impl IntoIterator<Item = String>) -> Vec<Evidence> {
    let mut seen = Vec::new();
    for place in places {
        if !seen.contains(&place) {
            seen.push(place);
        }
    }
    seen.into_iter()
        .map(|place| {
            Evidence::new("css_property")
                .with_field("declared_at")
                .with_value(place)
        })
        .collect()
}

fn value<'a>(decls: &'a [Declaration], name: &str) -> Option<&'a str> {
    declaration(decls, name).map(|d| d.value.as_str())
}

fn declaration<'a>(decls: &'a [Declaration], name: &str) -> Option<&'a Declaration> {
    // Die letzte Angabe gewinnt, `!important` vor allen anderen
    // (`max_by_key` liefert bei Gleichstand das letzte Element).
    decls
        .iter()
        .filter(|d| d.name == name)
        .max_by_key(|d| d.important)
}

/// Eine kommagetrennte Liste auf oberster Ebene (Kommas in Klammern zählen
/// nicht).
fn list(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in v.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(v[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(v[start..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// Die Teile einer Angabe, getrennt an Leerraum außerhalb von Klammern.
fn parts(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, None::<usize>);
    for (i, c) in v.char_indices() {
        match c {
            '(' => {
                depth += 1;
                start.get_or_insert(i);
            }
            ')' => depth -= 1,
            c if c.is_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    out.push(&v[s..i]);
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
    }
    if let Some(s) = start {
        out.push(&v[s..]);
    }
    out
}

/// Eine Zeitangabe in Millisekunden: `0.3s`, `300ms`, `.01ms`.
fn time_ms(t: &str) -> Option<f64> {
    let t = t.trim().to_ascii_lowercase();
    let ms = if let Some(n) = t.strip_suffix("ms") {
        n.parse::<f64>().ok()?
    } else {
        let n = t.strip_suffix('s')?;
        n.parse::<f64>().ok()? * 1000.0
    };
    ms.is_finite().then_some(ms)
}

const TIMING_FUNCTIONS: &[&str] = &[
    "ease",
    "linear",
    "ease-in",
    "ease-out",
    "ease-in-out",
    "step-start",
    "step-end",
];

fn is_function(t: &str) -> bool {
    t.contains('(')
}

// --- Kurzschreibweisen --------------------------------------------------------

/// Je Übergang: Eigenschaft und Dauer.
fn transitions(decls: &[Declaration]) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    if let Some(v) = value(decls, "transition") {
        for single in list(v) {
            let mut property = None;
            let mut duration = None;
            for t in parts(single) {
                let tl = t.to_ascii_lowercase();
                if let Some(ms) = time_ms(&tl) {
                    duration.get_or_insert(ms);
                } else if !is_function(&tl)
                    && !TIMING_FUNCTIONS.contains(&tl.as_str())
                    && !matches!(tl.as_str(), "normal" | "allow-discrete")
                {
                    property.get_or_insert(tl);
                }
            }
            out.push((
                property.unwrap_or_else(|| "all".into()),
                duration.unwrap_or(0.0),
            ));
        }
    }
    let properties = value(decls, "transition-property").map(list);
    let last = value(decls, "transition-duration").map(|d| {
        list(d)
            .into_iter()
            .map(|t| time_ms(t).unwrap_or(0.0))
            .collect::<Vec<_>>()
    });
    match (properties, last) {
        (Some(p), d) => {
            let d = d.unwrap_or_else(|| out.iter().map(|(_, ms)| *ms).collect());
            out = p
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let ms = if d.is_empty() { 0.0 } else { d[i % d.len()] };
                    (p.to_ascii_lowercase(), ms)
                })
                .collect();
        }
        // Nur `transition-duration`, ohne Eigenschaft: Der Browser setzt
        // damit keinen Übergang (Tailwind `.duration-200`).
        (None, Some(d)) if !d.is_empty() => {
            for (i, e) in out.iter_mut().enumerate() {
                e.1 = d[i % d.len()];
            }
        }
        _ => {}
    }
    out
}

/// Der Name aus einer einzelnen `animation`-Kurzschreibweise.
///
/// Nach CSS Animations geht ein Schlüsselwort, das auch Name sein könnte,
/// zuerst an die Eigenschaft, die es noch nicht hat — erst was übrig bleibt,
/// ist der Name. Das zählt, weil der Browser die Kurzschreibweise voll
/// ausschreibt: `2s linear 0s infinite normal none running spin`. Dort ist
/// `none` der Füllmodus, `spin` der Name. Ohne Rest heißt die Animation
/// `none`.
fn short_name(single: &str) -> Option<String> {
    let (mut timing_function, mut count, mut direction, mut fill, mut state) =
        (false, false, false, false, false);
    let mut name = None;
    for t in parts(single) {
        let tl = t.to_ascii_lowercase();
        let tl = tl.as_str();
        if time_ms(tl).is_some() || matches!(tl, "initial" | "inherit" | "unset" | "revert") {
            continue;
        }
        if is_function(tl) || (!timing_function && TIMING_FUNCTIONS.contains(&tl)) {
            timing_function = true;
        } else if !count
            && (tl == "infinite" || tl.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.0))
        {
            count = true;
        } else if !direction
            && matches!(tl, "normal" | "reverse" | "alternate" | "alternate-reverse")
        {
            direction = true;
        } else if !fill && matches!(tl, "none" | "forwards" | "backwards" | "both") {
            fill = true;
        } else if !state && matches!(tl, "running" | "paused") {
            state = true;
        } else if name.is_none() {
            name = Some(t.trim_matches(['"', '\'']).to_string());
        }
    }
    name
}

/// Die Animationsnamen einer Regel, ohne `none`.
fn animation_names(decls: &[Declaration]) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(v) = value(decls, "animation-name") {
        names.extend(list(v).into_iter().map(String::from));
    } else if let Some(v) = value(decls, "animation") {
        names.extend(list(v).into_iter().filter_map(short_name));
    }
    names.retain(|n| !n.eq_ignore_ascii_case("none"));
    names
}

/// Größte Animationsdauer einer Regel in ms, wenn angegeben.
fn animation_duration(decls: &[Declaration]) -> Option<f64> {
    if let Some(v) = value(decls, "animation-duration") {
        return list(v).into_iter().filter_map(time_ms).reduce(f64::max);
    }
    let v = value(decls, "animation")?;
    list(v)
        .into_iter()
        .filter_map(|e| parts(e).into_iter().find_map(time_ms))
        .reduce(f64::max)
}

// --- focus/outline-removed ----------------------------------------------------

fn is_zero(v: &str) -> bool {
    matches!(v.trim(), "0" | "0px" | "0em" | "0rem")
}

fn removes_frame(decls: &[Declaration]) -> bool {
    frame_removal(decls).is_some()
}

/// Die Deklaration, die den Rahmen entfernt.
fn frame_removal(decls: &[Declaration]) -> Option<&Declaration> {
    let removed = |v: &str| {
        let v = v.trim().to_ascii_lowercase();
        v == "none" || is_zero(&v) || v.split_whitespace().any(|t| t == "none")
    };
    declaration(decls, "outline")
        .filter(|d| removed(&d.value))
        .or_else(|| {
            declaration(decls, "outline-style")
                .filter(|d| d.value.trim().eq_ignore_ascii_case("none"))
        })
        .or_else(|| declaration(decls, "outline-width").filter(|d| is_zero(&d.value)))
}

/// Ein sichtbarer Hinweis in derselben Regel: ein wieder gesetzter
/// Fokusrahmen, Rahmen, Schatten, Hintergrund oder Unterstreichung.
///
/// Der wieder gesetzte Rahmen fehlte in auditmysite. sueddeutsche.de
/// (2026-10-03) entfernt ihn mit `[data-whatinput] *:focus` für alle und
/// setzt ihn mit `[data-whatintent='keyboard'] *:focus { outline: 2px solid }`
/// für die Tastatur wieder.
fn replaces_frame(decls: &[Declaration]) -> bool {
    draws_ring(decls)
        || sets_visible(
            decls,
            &[
                "background-color",
                "background",
                "text-decoration",
                "text-decoration-line",
            ],
        )
}

/// Ein Rahmen um das Element: `outline`, `box-shadow` oder `border`. Unter
/// `:focus-within` zählt nur er als Ersatz (casoon/auditmysite#1404): Ein
/// Container zeichnet ihn für das fokussierte Element darin, während
/// Hintergrund und Unterstreichung dort meist zu einem aufgeklappten Menü
/// gehören.
fn draws_ring(decls: &[Declaration]) -> bool {
    let frame_set = ["outline", "outline-style", "outline-width"]
        .iter()
        .filter_map(|n| value(decls, n))
        .any(|v| !matches!(v.trim(), "initial" | "unset" | "revert" | "inherit"))
        && !removes_frame(decls);
    frame_set
        || sets_visible(
            decls,
            &[
                "box-shadow",
                "border",
                "border-bottom",
                "border-color",
                "border-bottom-color",
            ],
        )
}

fn sets_visible(decls: &[Declaration], names: &[&str]) -> bool {
    let set = |v: &str| {
        let v = v.trim().to_ascii_lowercase();
        !v.is_empty() && v != "none" && !is_zero(&v) && v != "transparent" && v != "inherit"
    };
    decls
        .iter()
        .any(|d| names.contains(&d.name.as_str()) && set(&d.value))
}

fn focus_selector(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    s.contains(":focus") && !s.contains(":focus-within") && !s.contains(":focus-visible")
}

fn focus_within_selector(s: &str) -> bool {
    s.to_ascii_lowercase().contains(":focus-within")
}

/// `:focus:not(:focus-visible)` trifft nur den Fokus, den der Browser ohnehin
/// nicht anzeigt (Maus, Berührung); der Hinweis unter `:focus-visible` bleibt.
fn only_without_keyboard(s: &str) -> bool {
    s.to_ascii_lowercase()
        .split_whitespace()
        .collect::<String>()
        .contains(":not(:focus-visible)")
}

/// Ein Selector, unter dem das Entfernen des Rahmens den Fokushinweis trifft:
/// `:focus` und auch `:focus-visible` (F78), nicht aber `:focus-within` und
/// nicht `:focus:not(:focus-visible)`.
fn removes_focus(s: &str) -> bool {
    let k = s.to_ascii_lowercase();
    k.contains(":focus") && !k.contains(":focus-within") && !only_without_keyboard(s)
}

/// 2.4.7: Ein Stylesheet entfernt den Fokusrahmen unter `:focus`, ohne dass
/// es irgendwo einen Ersatz gibt.
///
/// Wie auditmysite seitenweit: Ein `:focus-visible` irgendwo, das den Rahmen
/// nicht selbst entfernt, oder ein Ersatz in irgendeiner `:focus`-Regel,
/// nimmt den Befund zurück — ein
/// globaler Reset mit `outline: none` und ein Hinweis per `box-shadow` in
/// einer anderen Regel sind das verbreitete Muster.
pub(crate) fn outline_removed<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let rules: Vec<Styled<'_>> = styled(sheets).collect();
    // Ein `:focus-visible`, das selbst den Rahmen entfernt, ist kein Ersatz,
    // sondern das Entfernen für die Tastatur (F78).
    let with_focus_visible = rules.iter().any(|r| {
        !removes_frame(r.rule.declarations)
            && r.rule.selectors.iter().any(|s| {
                s.to_ascii_lowercase().contains(":focus-visible") && !only_without_keyboard(s)
            })
    });
    let with_replacement = rules.iter().any(|r| {
        let (selectors, decls) = (&r.rule.selectors, r.rule.declarations);
        (selectors.iter().any(|s| focus_selector(s)) && replaces_frame(decls))
            || (selectors.iter().any(|s| focus_within_selector(s)) && draws_ring(decls))
    });
    if with_focus_visible || with_replacement {
        return;
    }
    // Je betroffenem Selektor die Stelle der Deklaration, die den Rahmen
    // entfernt.
    let removed: Vec<(&str, Option<String>)> = rules
        .iter()
        .filter_map(|r| Some((r, frame_removal(r.rule.declarations)?)))
        .flat_map(|(r, d)| {
            let place = r.place(d);
            r.rule
                .selectors
                .iter()
                .filter(|s| removes_focus(s))
                .map(move |s| (s.as_str(), place.clone()))
        })
        .collect();
    if removed.is_empty() {
        return;
    }
    let examples = removed
        .iter()
        .take(3)
        .map(|(s, _)| *s)
        .collect::<Vec<_>>()
        .join(", ");
    let places = declared_at(removed.iter().take(3).filter_map(|(_, p)| p.clone()));
    // Ein Handler auf `focus`/`focusin` kann den Hinweis per Skript setzen
    // (eine Klasse am Element oder an einem Rahmen darum; ACT oj04fd,
    // bestandene Beispiele). Das sieht kein Stylesheet: offen, nicht
    // verfehlt.
    if elements(doc).any(|n| n.has_attr("onfocus") || n.has_attr("onfocusin")) {
        out.push(
            Finding::review(
                "focus/outline-removed",
                tr!(
                    locale,
                    "A stylesheet removes the focus outline ({examples}) and no rule replaces \
                     it, but the page sets focus handlers (onfocus) that may show another \
                     indicator. Check by hand that focus stays visible.",
                    "Ein Stylesheet entfernt den Fokusrahmen ({examples}), und keine Regel \
                     ersetzt ihn, aber die Seite setzt Fokus-Handler (onfocus), die einen \
                     anderen Hinweis zeigen können. Von Hand prüfen, ob der Fokus sichtbar \
                     bleibt."
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["2.4.7"])
            .with_evidence(places)
            .at(page(doc)),
        );
        return;
    }
    out.push(
        Finding::fail(
            "focus/outline-removed",
            tr!(
                locale,
                "A stylesheet removes the focus outline ({examples}) and no rule replaces it; \
                 keyboard users cannot see where focus is.",
                "Ein Stylesheet entfernt den Fokusrahmen ({examples}), und keine Regel ersetzt \
                 ihn; wer mit der Tastatur bedient, sieht nicht, wo der Fokus steht."
            ),
        )
        .with_severity(Severity::High)
        .with_wcag(["2.4.7"])
        .with_evidence(places)
        .at(page(doc)),
    );
}

// --- motion/reduced-motion-ignored --------------------------------------------

/// Bewegung im Sinne von 2.3.3: Lage, Verschiebung, Drehung, Skalierung.
/// Farbe und Deckkraft gehören nicht dazu.
fn is_motion(p: &str) -> bool {
    let p = p.trim().to_ascii_lowercase();
    matches!(
        p.as_str(),
        "transform"
            | "translate"
            | "rotate"
            | "scale"
            | "top"
            | "left"
            | "right"
            | "bottom"
            | "position"
            | "offset-path"
            | "offset-distance"
    ) || p.starts_with("inset")
        || p.starts_with("margin")
}

const STATE: &[&str] = &[
    ":hover",
    ":focus",
    ":active",
    ":checked",
    ":target",
    ":focus-within",
    ":focus-visible",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Position {
    Normal,
    Reduced,
    Shielded,
}

fn position(media: &[&str]) -> Position {
    let mut l = Position::Normal;
    for m in media {
        let m = m.to_ascii_lowercase();
        if m.contains("prefers-reduced-motion") {
            l = if m.contains("no-preference") || m.split_whitespace().any(|w| w == "not") {
                Position::Shielded
            } else {
                Position::Reduced
            };
        }
    }
    l
}

/// Neutralisiert ab dieser Dauer (ms): die üblichen Resets `0.01ms`/`1ms`.
const NEUTRALISED_UNTIL_MS: f64 = 50.0;

/// Der Selektor ohne ein abschließendes Pseudo-Element: das Element, dessen
/// Pseudo-Element die Regel gestaltet. Ein Pseudo-Element selbst trifft im
/// Dokument kein Element (`style-cascade`).
fn originating_element(s: &str) -> String {
    let t = s.trim();
    match pseudo_element_at(t) {
        Some(i) => {
            let base = t[..i].trim_end();
            if base.is_empty() || base.ends_with(['>', '+', '~']) {
                format!("{base}*")
            } else {
                base.to_string()
            }
        }
        None => t.to_string(),
    }
}

/// Wo in einem Selektor das Pseudo-Element beginnt.
fn pseudo_element_at(s: &str) -> Option<usize> {
    let lower = s.to_ascii_lowercase();
    lower.find("::").or_else(|| {
        [":before", ":after", ":first-line", ":first-letter"]
            .iter()
            .filter_map(|p| lower.rfind(p))
            .min()
    })
}

/// Der Name des Pseudo-Elements (`before`), auf das ein Selektor zielt.
fn pseudo_element(s: &str) -> Option<String> {
    pseudo_element_at(s).map(|i| s[i..].trim_start_matches(':').trim().to_ascii_lowercase())
}

fn selector_parts(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 2.3.3 (AAA): Bewegung durch Animation oder Übergang, die unter
/// `prefers-reduced-motion: reduce` nicht abgeschaltet wird.
///
/// Wie auditmysite (#712): Beleg ist nur Bewegung, die auf dieser Seite
/// laufen kann — der Selector muss ein Element im Dokument treffen
/// ([`style_cascade::selector`]). `transition: all` zählt nur, wenn eine
/// Zustandsregel eine Bewegungs-Eigenschaft setzt.
pub(crate) fn reduced_motion_ignored<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let rules: Vec<Styled<'_>> = styled(sheets).collect();
    let keyframes: Vec<_> = sheets.iter().flat_map(|s| s.keyframes()).collect();
    let moving_keyframes = |name: &str| -> Option<String> {
        keyframes
            .iter()
            .filter(|(k, ctx)| k.name == name && position(&ctx.media) != Position::Shielded)
            .flat_map(|(k, _)| k.frames.iter())
            .flat_map(|f| f.declarations.iter())
            .find(|d| is_motion(&d.name))
            .map(|d| d.name.clone())
    };
    let state_moving = rules.iter().any(|r| {
        position(&r.rule.context.media) == Position::Normal
            && r.rule.selectors.iter().any(|s| {
                let s = s.to_ascii_lowercase();
                STATE.iter().any(|z| s.contains(z))
            })
            && r.rule.declarations.iter().any(|d| is_motion(&d.name))
    });

    // Abschaltungen im Block `prefers-reduced-motion: reduce`.
    let switch_offs: Vec<(Vec<String>, bool, bool)> = rules
        .iter()
        .filter(|r| position(&r.rule.context.media) == Position::Reduced)
        .map(|r| {
            let d = r.rule.declarations;
            // Ein nicht dargestelltes Element bewegt nichts.
            let gone = value(d, "display").is_some_and(|v| v.trim().eq_ignore_ascii_case("none"));
            let animation_off = gone
                || animation_names(d).is_empty()
                    && (value(d, "animation-name")
                        .is_some_and(|v| v.trim().eq_ignore_ascii_case("none"))
                        || value(d, "animation")
                            .is_some_and(|v| v.trim().eq_ignore_ascii_case("none")))
                || animation_duration(d).is_some_and(|ms| ms <= NEUTRALISED_UNTIL_MS)
                || value(d, "animation-play-state")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("paused"));
            let transition_off = gone
                || value(d, "transition-property")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("none"))
                || value(d, "transition").is_some_and(|v| v.trim().eq_ignore_ascii_case("none"))
                || value(d, "transition-duration").is_some_and(|v| {
                    list(v)
                        .into_iter()
                        .filter_map(time_ms)
                        .reduce(f64::max)
                        .is_some_and(|ms| ms <= NEUTRALISED_UNTIL_MS)
                })
                || {
                    let u = transitions(d);
                    !u.is_empty() && u.iter().all(|(_, ms)| *ms <= NEUTRALISED_UNTIL_MS)
                };
            (
                r.rule.selectors.iter().map(|s| selector_parts(s)).collect(),
                animation_off,
                transition_off,
            )
        })
        .collect();
    let switched_off = |selector: &str, animation: bool| {
        let s = selector_parts(selector);
        let guards: Vec<&String> = switch_offs
            .iter()
            .filter(|(_, a, u)| if animation { *a } else { *u })
            .flat_map(|(sel, _, _)| sel)
            .collect();
        // Ein Wächter mit `*` gilt für das, was er trifft: `*` für die ganze
        // Seite, `.footer *` oder `[class*="foot"]` nur für ihren Teil. Einer
        // auf ein Pseudo-Element (`*::before`) schaltet nur dieses ab.
        let pseudo = pseudo_element(selector);
        let (wide, plain): (Vec<&String>, Vec<&String>) =
            guards.into_iter().partition(|g| g.contains('*'));
        let wide: Vec<String> = wide
            .into_iter()
            .filter(|g| pseudo_element(g).is_none_or(|p| Some(p) == pseudo))
            .map(|g| originating_element(g))
            .collect();
        if plain.iter().any(|g| **g == s) || wide.iter().any(|g| g == "*") {
            return true;
        }
        // Ein Wächter, der das Element über eine andere seiner Klassen trifft
        // (`.wave-1` bewegt, `.wave` schaltet ab): je Element entscheiden, nicht
        // nach Selektortext (casoon/astro-post-audit#151). Jedes getroffene
        // Element muss einen Wächter haben, sonst bleibt es bei der Meldung.
        let moving = Selector::parse(&originating_element(selector));
        let guards: Vec<Selector> = wide
            .iter()
            .chain(plain.into_iter().filter(|g| !g.contains(':')))
            .map(|g| Selector::parse(g))
            .collect();
        let guarded = |guards: &[Selector], mode: Mode| {
            let mut any = false;
            for n in elements(doc) {
                if moving.matches(n, mode) != Match::Yes {
                    continue;
                }
                any = true;
                if !guards
                    .iter()
                    .any(|g| g.matches(n, Mode::Resting) == Match::Yes)
                {
                    return false;
                }
            }
            any
        };
        // Bewegung in einem Zustand (`.card:hover`) deckt nur ein Wächter
        // mit `*` ab, der das Element ohnehin trifft.
        guarded(&guards, Mode::Resting) || guarded(&guards[..wide.len()], Mode::Possible)
    };

    let mut evidences: Vec<(String, Option<String>)> = Vec::new();
    for r in rules
        .iter()
        .filter(|r| position(&r.rule.context.media) == Position::Normal)
    {
        let decls = r.rule.declarations;
        // Die Deklaration, die die Animation bzw. den Übergang benennt.
        let place = |longhand: &str, shorthand: &str| {
            declaration(decls, longhand)
                .or_else(|| declaration(decls, shorthand))
                .and_then(|d| r.place(d))
        };
        for selector in &r.rule.selectors {
            let mut evidence = None;
            for name in animation_names(decls) {
                if let Some(p) = moving_keyframes(&name) {
                    if !switched_off(selector, true) {
                        evidence = Some((
                            format!("{selector}: @keyframes {name} ({p})"),
                            place("animation-name", "animation"),
                        ));
                    }
                    break;
                }
            }
            if evidence.is_none() {
                let moving = transitions(decls)
                    .into_iter()
                    .filter(|(_, ms)| *ms > 0.0)
                    .find_map(|(p, _)| {
                        if is_motion(&p) {
                            Some(p)
                        } else if p == "all" && state_moving {
                            Some("all".to_string())
                        } else {
                            None
                        }
                    });
                if let Some(p) = moving
                    && !switched_off(selector, false)
                {
                    evidence = Some((
                        format!("{selector}: transition {p}"),
                        place("transition-property", "transition"),
                    ));
                }
            }
            if let Some(b) = evidence
                && any_match(doc, &originating_element(selector), Mode::Possible) != Match::No
            {
                evidences.push(b);
            }
        }
    }
    if evidences.is_empty() {
        return;
    }
    let count = evidences.len();
    let examples = evidences
        .iter()
        .take(3)
        .map(|(e, _)| e.as_str())
        .collect::<Vec<_>>()
        .join("; ");
    let places = declared_at(evidences.into_iter().take(3).filter_map(|(_, p)| p));
    out.push(
        Finding::review(
            "motion/reduced-motion-ignored",
            tr!(
                locale,
                "{count} style rules move content and are not switched off under \
                 prefers-reduced-motion: reduce ({examples}).",
                "{count} Stilregeln bewegen Inhalt und werden unter \
                 prefers-reduced-motion: reduce nicht abgeschaltet ({examples})."
            ),
        )
        .with_severity(Severity::Medium)
        .with_wcag(["2.3.3"])
        .with_evidence(places)
        .at(page(doc)),
    );
}

// --- orientation/content-hidden ---------------------------------------------

fn whole_content(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "html" | "body" | "main" | ":root" | "*" | "body > *"
    )
}

/// 1.3.4: Unter einer Media Query auf die Ausrichtung wird Inhalt
/// ausgeblendet. Drehen prüft `orientation/locked`.
///
/// `REVIEW` statt auditmysites Verstoß: Meist ist das gewöhnliches Umbauen
/// eines Layouts. Echte Sperren sehen so aus wie auf welt.de (2026-10-03):
/// Ein Dialog blendet im Querformat auf dem Telefon seinen Inhalt aus und
/// zeigt stattdessen „bitte drehen". Ob das Ausgeblendete nur in einer
/// Ausrichtung zu haben ist, entscheidet ein Mensch. Schwere hoch, wenn
/// `html`, `body` oder `main` betroffen sind, sonst mittel.
///
/// Gemeldet wird nur, was ein Element der Seite trifft, und keine
/// Pseudo-Elemente: Breakpoint-Marker wie `body:before { display: none }`
/// unter `(orientation: landscape)` (bundesregierung.de) tragen keinen
/// Inhalt.
pub(crate) fn orientation_content_hidden<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let mut evidences: Vec<(String, String, Option<String>)> = Vec::new();
    let mut whole = false;
    for r in styled(sheets) {
        let Some(media) = r
            .rule
            .context
            .media
            .iter()
            .find(|m| m.to_ascii_lowercase().contains("orientation"))
        else {
            continue;
        };
        let d = r.rule.declarations;
        let is = |name: &str, keyword: &str| {
            declaration(d, name).filter(|d| d.value.trim().eq_ignore_ascii_case(keyword))
        };
        let Some(hiding) = is("display", "none").or_else(|| is("visibility", "hidden")) else {
            continue;
        };
        let place = r.place(hiding);
        for sel in &r.rule.selectors {
            if sel.contains("::")
                || sel.to_ascii_lowercase().contains(":before")
                || sel.to_ascii_lowercase().contains(":after")
                || any_match(doc, sel, Mode::Possible) == Match::No
            {
                continue;
            }
            whole |= whole_content(sel);
            evidences.push((sel.clone(), media.to_string(), place.clone()));
        }
    }
    if evidences.is_empty() {
        return;
    }
    let count = evidences.len();
    let examples = evidences
        .iter()
        .take(3)
        .map(|(s, m, _)| format!("{s} @media {m}"))
        .collect::<Vec<_>>()
        .join("; ");
    let places = declared_at(evidences.into_iter().take(3).filter_map(|(_, _, p)| p));
    out.push(
        Finding::review(
            "orientation/content-hidden",
            tr!(
                locale,
                "{count} style rules hide content depending on the orientation ({examples}). \
                 Check that the content is available in portrait and landscape.",
                "{count} Stilregeln blenden je nach Ausrichtung Inhalt aus ({examples}). \
                 Prüfen, ob der Inhalt hoch- und querformatig erreichbar ist."
            ),
        )
        .with_severity(if whole {
            Severity::High
        } else {
            Severity::Medium
        })
        .with_wcag(["1.3.4"])
        .with_evidence(places)
        .at(page(doc)),
    );
}

// --- orientation/locked -------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orientation {
    Landscape,
    Portrait,
}

/// Unter welcher Ausrichtung eine Stilregel gilt, nach ihren `@media`-Listen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Condition {
    /// Ohne Media Query.
    Always,
    /// Nur in dieser Ausrichtung; `certain` ist falsch, wenn weitere
    /// Bedingungen daneben stehen, deren Wert diese Stufe nicht kennt.
    Only(Orientation, bool),
    /// Nie: ein ungültiger Wert für `orientation` (Media Queries 4 §3.2:
    /// ein unbekannter Wert macht die Abfrage falsch).
    Never,
    /// Eine Media Query ohne Ausrichtung: gehört nicht zu dieser Regel.
    Other,
}

fn condition(media: &[&str]) -> Condition {
    let mut found: Option<(Orientation, bool)> = None;
    for m in media {
        let m = m.to_ascii_lowercase();
        if m.contains(',') || m.split_whitespace().any(|w| w == "not") {
            return Condition::Other;
        }
        let features: Vec<&str> = m
            .split('(')
            .skip(1)
            .filter_map(|f| f.split(')').next())
            .collect();
        let mut here = None;
        let mut others = false;
        for f in features {
            let Some((name, value)) = f.split_once(':') else {
                others = true;
                continue;
            };
            if name.trim() != "orientation" {
                others = true;
                continue;
            }
            here = Some(match value.trim() {
                "landscape" => Orientation::Landscape,
                "portrait" => Orientation::Portrait,
                _ => return Condition::Never,
            });
        }
        let Some(o) = here else {
            return Condition::Other;
        };
        match found {
            Some((f, _)) if f != o => return Condition::Never,
            _ => found = Some((o, !others && found.is_none_or(|(_, c)| c))),
        }
    }
    match found {
        Some((o, certain)) => Condition::Only(o, certain),
        None => Condition::Always,
    }
}

/// Ergebnis beim Auswerten einer Drehung (`transform`/`rotate`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum ParsedAngle {
    /// Gültige, berechnete Drehung um die Z-Achse in Grad.
    Degrees(f64),
    /// Gültiger (oder möglicherweise gültiger) Wert, den diese Stufe nicht
    /// auswertet (z. B. `var(...)`, `calc(...)`, schräge `rotate3d`-Achse).
    Unknown,
    /// Nach CSS-Syntax ungültiger Wert (z. B. `infdeg`, `NaN`, fehlende Einheit),
    /// den Browser verwerfen.
    Invalid,
}

fn parse_css_angle(angle: &str) -> ParsedAngle {
    let angle = angle.trim().to_ascii_lowercase();
    if angle.contains('(') {
        return ParsedAngle::Unknown;
    }
    if let Some(deg) = crate::probes::angle_degrees(&angle) {
        return ParsedAngle::Degrees(deg);
    }
    ParsedAngle::Invalid
}

/// Die Drehung um die Z-Achse, die ein `transform` bewirkt, in Grad.
/// Verschiebung, Skalierung, Neigung und Perspektive drehen nicht.
fn transform_angle(value: &str) -> ParsedAngle {
    let value = value.trim().to_ascii_lowercase();
    if value == "none" {
        return ParsedAngle::Degrees(0.0);
    }
    let mut total = 0.0;
    let mut rest = value.as_str();
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim();
        let Some(rel_close) = rest[open..].find(')') else {
            return ParsedAngle::Invalid;
        };
        let close = open + rel_close;
        let args: Vec<&str> = rest[open + 1..close].split(',').map(str::trim).collect();
        let numbers = || -> Option<Vec<f64>> {
            args.iter()
                .map(|a| a.parse::<f64>().ok().filter(|v| v.is_finite()))
                .collect()
        };
        let delta = match name {
            "rotate" | "rotatez" => match args.as_slice() {
                [arg] => match parse_css_angle(arg) {
                    ParsedAngle::Degrees(d) => d,
                    other => return other,
                },
                _ => return ParsedAngle::Invalid,
            },
            "rotatex" | "rotatey" => 0.0,
            "rotate3d" => {
                let [x, y, z, angle] = args.as_slice() else {
                    return ParsedAngle::Invalid;
                };
                if [x, y, z, angle].iter().any(|a| a.contains('(')) {
                    return ParsedAngle::Unknown;
                }
                let Some(axis) = [x, y, z]
                    .iter()
                    .map(|v| v.parse::<f64>().ok().filter(|f| f.is_finite()))
                    .collect::<Option<Vec<f64>>>()
                else {
                    return ParsedAngle::Invalid;
                };
                let angle = match parse_css_angle(angle) {
                    ParsedAngle::Degrees(d) => d,
                    other => return other,
                };
                if axis[0] == 0.0 && axis[1] == 0.0 && axis[2] != 0.0 {
                    angle * axis[2].signum()
                } else if axis[2] == 0.0 {
                    0.0
                } else {
                    return ParsedAngle::Unknown;
                }
            }
            "matrix" | "matrix3d" => {
                if args.iter().any(|a| a.contains('(')) {
                    return ParsedAngle::Unknown;
                }
                let Some(m) = numbers() else {
                    return ParsedAngle::Invalid;
                };
                if m.len() != if name == "matrix" { 6 } else { 16 } {
                    return ParsedAngle::Invalid;
                }
                m[1].atan2(m[0]).to_degrees()
            }
            n if n.starts_with("translate")
                || n.starts_with("scale")
                || n.starts_with("skew")
                || n == "perspective" =>
            {
                0.0
            }
            _ => return ParsedAngle::Unknown,
        };
        total += delta;
        if !total.is_finite() {
            return ParsedAngle::Invalid;
        }
        rest = &rest[close + 1..];
    }
    if rest.trim().is_empty() {
        ParsedAngle::Degrees(total)
    } else {
        ParsedAngle::Unknown
    }
}

/// Die Drehung um die Z-Achse, die die Eigenschaft `rotate` bewirkt
/// (CSS Transforms 2 §5.2), in Grad.
fn rotate_angle(value: &str) -> ParsedAngle {
    if value.contains('(') {
        return ParsedAngle::Unknown;
    }
    let tokens: Vec<String> = value
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
    match tokens.as_slice() {
        ["none"] => ParsedAngle::Degrees(0.0),
        [angle] | ["z", angle] => parse_css_angle(angle),
        ["x" | "y", angle] => match parse_css_angle(angle) {
            ParsedAngle::Degrees(_) => ParsedAngle::Degrees(0.0),
            other => other,
        },
        [x, y, z, angle] => {
            let Some(axis) = [x, y, z]
                .iter()
                .map(|v| v.parse::<f64>().ok().filter(|f| f.is_finite()))
                .collect::<Option<Vec<f64>>>()
            else {
                return ParsedAngle::Invalid;
            };
            let angle = match parse_css_angle(angle) {
                ParsedAngle::Degrees(d) => d,
                other => return other,
            };
            if axis[0] == 0.0 && axis[1] == 0.0 && axis[2] != 0.0 {
                ParsedAngle::Degrees(angle * axis[2].signum())
            } else if axis[2] == 0.0 {
                ParsedAngle::Degrees(0.0)
            } else {
                ParsedAngle::Unknown
            }
        }
        _ => ParsedAngle::Invalid,
    }
}

/// Ob ein `transform` eine der Funktionen enthält, die drehen können (ACT
/// b33eff, Anwendbarkeit).
fn may_rotate(transform: &str) -> bool {
    let t = transform.to_ascii_lowercase();
    ["rotate(", "rotate3d(", "rotatez(", "matrix(", "matrix3d("]
        .iter()
        .any(|f| t.contains(f))
}

/// Eine Stilregel mit `transform` oder `rotate`, samt Bedingung.
struct Turn {
    selector: Selector,
    condition: Condition,
    transform: Option<Set>,
    rotate: Option<Set>,
}

/// Eine Angabe von `transform` oder `rotate`.
struct Set {
    value: String,
    important: bool,
    /// `None` aus dem `style`-Attribut.
    place: Option<String>,
}

/// Der Wert, der in einer Ausrichtung gilt: `!important` vor allem anderen,
/// sonst das `style`-Attribut, sonst die letzte passende Regel.
fn turn_value<'a, N: Node<'a>>(
    n: N,
    property: &str,
    turns: &[(&Turn, Match)],
    o: Orientation,
    pick: fn(&Turn) -> &Option<Set>,
) -> Option<(String, Option<String>)> {
    let rules = turns
        .iter()
        .filter(|(t, _)| match t.condition {
            Condition::Always => true,
            Condition::Only(w, _) => w == o,
            Condition::Never | Condition::Other => false,
        })
        .filter_map(|(t, _)| pick(t).as_ref());
    let attribute = in_style_attribute(n, property);
    let important = rules.clone().rfind(|s| s.important);
    let from_rule = |s: &Set| (s.value.clone(), s.place.clone());
    match (attribute, important) {
        (Some((v, true)), _) => Some((v, None)),
        (_, Some(s)) => Some(from_rule(s)),
        (Some((v, false)), _) => Some((v, None)),
        (None, None) => rules.clone().next_back().map(from_rule),
    }
}

/// 1.3.4 (ACT b33eff): Ein Element ist im Querformat um eine Vierteldrehung
/// anders gedreht als im Hochformat — es bleibt beim Drehen des Geräts
/// stehen, die Ausrichtung ist gesperrt.
///
/// Anwendbar ist ein gezeichnetes Element, an dem eine Regel unter
/// `@media (orientation: landscape|portrait)` `rotate` oder ein `transform`
/// mit `rotate()`, `rotate3d()`, `rotateZ()`, `matrix()` oder `matrix3d()`
/// setzt. Verglichen wird die Drehung in beiden Ausrichtungen: 90° (modulo
/// 180°) Unterschied ist `FAIL`. Eine Drehung ohne Media Query gilt in beiden
/// und sperrt nichts. `REVIEW`, wo diese Stufe nicht sicher ist: weitere
/// Bedingungen neben der Ausrichtung, ein Selektor, den sie nicht entscheidet,
/// ein Wert, den sie nicht auswertet. Ob eine Ausrichtung wesentlich ist,
/// sieht keine Regel.
pub(crate) fn orientation_locked<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let property = |r: &Styled<'_>, name: &str, valid: fn(&str) -> bool| {
        r.rule
            .declarations
            .iter()
            .filter(|d| d.name == name && valid(&d.value))
            .max_by_key(|d| d.important)
            .map(|d| Set {
                value: d.value.clone(),
                important: d.important,
                place: r.place(d),
            })
    };
    let turns: Vec<Turn> = styled(sheets)
        .filter_map(|r| {
            let condition = condition(&r.rule.context.media);
            let transform = property(&r, "transform", |v| {
                transform_angle(v) != ParsedAngle::Invalid
            });
            let rotate = property(&r, "rotate", |v| rotate_angle(v) != ParsedAngle::Invalid);
            (!matches!(condition, Condition::Never | Condition::Other)
                && (transform.is_some() || rotate.is_some()))
            .then(|| Turn {
                selector: Selector::parse(&r.rule.selectors.join(", ")),
                condition,
                transform,
                rotate,
            })
        })
        .collect();
    if !turns
        .iter()
        .any(|t| matches!(t.condition, Condition::Only(..)))
    {
        return;
    }
    let displays = rules_for(sheets, "display");
    for n in elements(doc) {
        let matching: Vec<(&Turn, Match)> = turns
            .iter()
            .map(|t| (t, t.selector.matches(n, Mode::Possible)))
            .filter(|(_, m)| *m != Match::No)
            .collect();
        let applicable = matching.iter().any(|(t, _)| {
            matches!(t.condition, Condition::Only(..))
                && (t.transform.as_ref().is_some_and(|s| may_rotate(&s.value))
                    || t.rotate.is_some())
        });
        if !applicable || !shown(n, &displays) {
            continue;
        }
        // Die Stellen der Angaben, die in den beiden Ausrichtungen gelten.
        let mut places = Vec::new();
        let mut angle = |o| -> Option<f64> {
            let transform = turn_value(n, "transform", &matching, o, |t| &t.transform);
            let rotate = turn_value(n, "rotate", &matching, o, |t| &t.rotate);
            places.extend(
                [&transform, &rotate]
                    .into_iter()
                    .flatten()
                    .filter_map(|(_, place)| place.clone()),
            );
            let t = match transform {
                None => 0.0,
                Some((v, _)) => match transform_angle(&v) {
                    ParsedAngle::Degrees(d) => d,
                    ParsedAngle::Invalid => 0.0,
                    ParsedAngle::Unknown => return None,
                },
            };
            let r = match rotate {
                None => 0.0,
                Some((v, _)) => match rotate_angle(&v) {
                    ParsedAngle::Degrees(d) => d,
                    ParsedAngle::Invalid => 0.0,
                    ParsedAngle::Unknown => return None,
                },
            };
            Some(t + r)
        };
        let certain = matching
            .iter()
            .all(|(t, m)| *m == Match::Yes && !matches!(t.condition, Condition::Only(_, false)));
        let text = |extra: &str| {
            tr!(
                locale,
                "This element is turned by a quarter turn in one orientation relative to the \
                 other, so it stays in place when the device is rotated (1.3.4){extra}.",
                "Dieses Element ist in einer Ausrichtung um eine Vierteldrehung anders gedreht \
                 als in der anderen und bleibt beim Drehen des Geräts stehen (1.3.4){extra}."
            )
        };
        let finding = match (angle(Orientation::Landscape), angle(Orientation::Portrait)) {
            (Some(l), Some(p)) => {
                let diff = (l - p).rem_euclid(180.0);
                if (diff - 90.0).abs() >= 0.5 {
                    continue;
                }
                if certain {
                    Finding::fail("orientation/locked", text(""))
                } else {
                    Finding::review(
                        "orientation/locked",
                        text(pick!(
                            locale,
                            "; the media query or selector has conditions this check cannot \
                             decide",
                            "; Media Query oder Selektor haben Bedingungen, die diese Prüfung \
                             nicht entscheidet",
                        )),
                    )
                }
            }
            _ => Finding::review(
                "orientation/locked",
                tr!(
                    locale,
                    "This element is rotated depending on the orientation, with a transform \
                     this check cannot evaluate. Check that it does not lock one orientation \
                     (1.3.4).",
                    "Dieses Element wird je nach Ausrichtung mit einer Transformation gedreht, \
                     die diese Prüfung nicht auswertet. Prüfen, dass sie keine Ausrichtung \
                     erzwingt (1.3.4)."
                ),
            ),
        };
        out.push(
            finding
                .with_severity(Severity::High)
                .with_wcag(["1.3.4"])
                .with_evidence(declared_at(places))
                .at(Location::node(n.id().to_string())),
        );
    }
}

// --- text/justified, text/line-height-tight -----------------------------------

/// Trennt ein abschließendes `!important` (auch mit Leerraum wie `! important`) ab.
fn strip_important(v: &str) -> Option<&str> {
    let v = v.trim();
    let split = v.len().checked_sub(9)?;
    if !v.get(split..)?.eq_ignore_ascii_case("important") {
        return None;
    }
    v.get(..split)?
        .trim_end()
        .strip_suffix('!')
        .map(str::trim_end)
}

/// Die Angabe einer Eigenschaft im `style`-Attribut, samt `!important`.
fn in_style_attribute<'a, N: Node<'a>>(n: N, property: &str) -> Option<(String, bool)> {
    n.attr("style")?
        .split(';')
        .rev()
        .filter_map(|d| d.split_once(':'))
        .filter(|(k, _)| k.trim().eq_ignore_ascii_case(property))
        .map(|(_, v)| {
            let v = v.trim();
            match strip_important(v) {
                Some(without) => (without.to_string(), true),
                None => (v.to_string(), false),
            }
        })
        .next()
}

/// Der wirksame Wert einer vererbten Eigenschaft an einem Element: die
/// letzte treffende Angabe am Element selbst, sonst am nächsten Vorfahren.
/// Spezifität bleibt außen vor; `!important` gewinnt. Das `style`-Attribut
/// schlägt jede Regel eines Stylesheets ohne `!important` (CSS Cascade 4,
/// „Cascade Sorting Order": Stilattribut vor Selektoren).
/// Liefert den Wert und, wenn er aus einem Stylesheet kommt, seine Stelle.
fn effective<'a, N: Node<'a>>(
    n: N,
    property: &str,
    rules: &[Applied],
) -> Option<(String, Option<String>)> {
    for e in std::iter::once(n).chain(a11y_dom::ancestors(n)) {
        let fitting = rules
            .iter()
            .filter(|a| a.selector.matches(e, Mode::Possible) == Match::Yes)
            .max_by_key(|a| a.important);
        let attribute = in_style_attribute(e, property);
        let from_rule = |a: &Applied| (a.value.clone(), a.place.clone());
        match (attribute, fitting) {
            (Some((v, true)), _) => return Some((v, None)),
            (_, Some(a)) if a.important => return Some(from_rule(a)),
            (Some((v, false)), _) => return Some((v, None)),
            (None, Some(a)) => return Some(from_rule(a)),
            (None, None) => {}
        }
    }
    None
}

/// Eine Angabe einer Eigenschaft in einer Regel ohne Media Query.
struct Applied {
    selector: Selector,
    value: String,
    important: bool,
    place: Option<String>,
}

fn rules_for(sheets: &[Stylesheet], property: &str) -> Vec<Applied> {
    styled(sheets)
        .filter(|r| r.rule.context.media.is_empty())
        .flat_map(|r| {
            r.rule
                .declarations
                .iter()
                .filter(|d| d.name == property)
                .map(|d| Applied {
                    selector: Selector::parse(&r.rule.selectors.join(", ")),
                    value: d.value.clone(),
                    important: d.important,
                    place: r.place(d),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Zeilenhöhe als Faktor der Schriftgröße, wenn ohne Schriftgröße bestimmbar.
fn line_factor(v: &str) -> Option<f64> {
    let v = v.trim().to_ascii_lowercase();
    let factor = if let Some(p) = v.strip_suffix('%') {
        p.parse::<f64>().ok()? / 100.0
    } else {
        v.strip_suffix("em").unwrap_or(&v).parse::<f64>().ok()?
    };
    (factor.is_finite() && factor >= 0.0).then_some(factor)
}

/// 1.4.8 (AAA): Absätze im Blocksatz oder mit Zeilenhöhe unter 1,5.
///
/// Anders als auditmysite, das jede Regel mit einem Selector ab `body`, `p`,
/// `div`, `section` … las, zählt hier der Wert, der an den `<p>` der Seite
/// tatsächlich ankommt — sonst meldete der Standardwert
/// `html { line-height: 1.15 }` aus normalize.css auf jeder Seite, auch wenn
/// die Absätze 1,6 haben. Ohne Media Query, ohne Spezifität; Zeilenhöhe nur
/// ohne Einheit, in `em` oder `%`.
pub(crate) fn visual_presentation<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let displays = rules_for(sheets, "display");
    let paragraphs: Vec<_> = a11y_dom::elements(doc)
        .filter(|n| n.is_element("p") && a11y_dom::has_text(*n) && shown(*n, &displays))
        .collect();
    if paragraphs.is_empty() {
        return;
    }
    let alignment = rules_for(sheets, "text-align");
    let rows = rules_for(sheets, "line-height");
    let justified: Vec<(String, Option<String>)> = paragraphs
        .iter()
        .filter_map(|p| effective(*p, "text-align", &alignment))
        .filter(|(v, _)| v.trim().eq_ignore_ascii_case("justify"))
        .collect();
    let justified_text = justified.len();
    let eng: Vec<(String, Option<String>)> = paragraphs
        .iter()
        .filter_map(|p| effective(*p, "line-height", &rows))
        .filter(|(v, _)| line_factor(v).is_some_and(|z| z > 0.0 && z < 1.5))
        .collect();
    if justified_text > 0 {
        // Bis zu drei verschiedene Stellen, wie die Beispiele anderer Regeln.
        let mut places: Vec<String> = Vec::new();
        for (_, place) in justified {
            if let Some(place) = place
                && places.len() < 3
                && !places.contains(&place)
            {
                places.push(place);
            }
        }
        out.push(
            Finding::review(
                "text/justified",
                tr!(
                    locale,
                    "{justified_text} paragraphs are set justified; uneven word spacing makes them \
                     harder to read.",
                    "{justified_text} Absätze stehen im Blocksatz; ungleiche Wortabstände erschweren \
                     das Lesen."
                ),
            )
            .with_severity(Severity::Low)
            .with_wcag(["1.4.8"])
            .with_evidence(declared_at(places))
            .at(page(doc)),
        );
    }
    if let Some((lh, place)) = eng.first() {
        let count = eng.len();
        out.push(
            Finding::review(
                "text/line-height-tight",
                tr!(
                    locale,
                    "{count} paragraphs have a line height below 1.5 (for example {lh}).",
                    "{count} Absätze haben eine Zeilenhöhe unter 1,5 (etwa {lh})."
                ),
            )
            .with_severity(Severity::Low)
            .with_wcag(["1.4.8"])
            .with_evidence(declared_at(place.clone()))
            .at(page(doc)),
        );
    }

    let transforms = rules_for(sheets, "text-transform");
    let styles = rules_for(sheets, "font-style");
    let sizes = rules_for(sheets, "font-size");
    for p in &paragraphs {
        let len = a11y_dom::subtree_text(*p).trim().chars().count();
        if len >= 100
            && let Some((v, place)) = effective(*p, "text-transform", &transforms)
            && v.trim().eq_ignore_ascii_case("uppercase")
        {
            out.push(
                Finding::review(
                    "text/all-caps",
                    pick!(
                        locale,
                        "A long passage is styled with text-transform: uppercase, which reduces \
                         readability.",
                        "Ein längerer Absatz ist mit text-transform: uppercase gesetzt, was die \
                         Lesbarkeit erschwert.",
                    ),
                )
                .with_severity(Severity::Low)
                .with_wcag(["1.4.8"])
                .with_evidence(declared_at(place))
                .at(Location::node(p.id().to_string())),
            );
        }
        if len >= 150
            && let Some((v, place)) = effective(*p, "font-style", &styles)
            && matches!(v.trim().to_ascii_lowercase().as_str(), "italic" | "oblique")
        {
            out.push(
                Finding::review(
                    "text/italic-long",
                    pick!(
                        locale,
                        "A long passage is styled in italics, which is harder to read for users \
                         with dyslexia or low vision.",
                        "Ein längerer Absatz ist kursiv gesetzt, was das Lesen bei Legasthenie \
                         oder Sehbehinderung erschwert.",
                    ),
                )
                .with_severity(Severity::Low)
                .with_wcag(["1.4.8"])
                .with_evidence(declared_at(place))
                .at(Location::node(p.id().to_string())),
            );
        }
        if len >= 10
            && let Some((v, place)) = effective(*p, "font-size", &sizes)
            && css_px(&v).is_some_and(|px| px > 0.0 && px < 10.0)
        {
            out.push(
                Finding::review(
                    "text/small-font",
                    tr!(
                        locale,
                        "This text uses a very small font size ({v}); check that it stays \
                         readable.",
                        "Dieser Text nutzt eine sehr kleine Schriftgröße ({v}); prüfen, ob er \
                         lesbar bleibt."
                    ),
                )
                .with_severity(Severity::Low)
                .with_wcag(["1.4.4"])
                .with_evidence(declared_at(place))
                .at(Location::node(p.id().to_string())),
            );
        }
    }
}

fn css_px(v: &str) -> Option<f64> {
    let v = v.trim().to_ascii_lowercase();
    if let Some(n) = v.strip_suffix("px") {
        n.trim().parse::<f64>().ok().filter(|x| x.is_finite())
    } else if let Some(n) = v.strip_suffix("pt") {
        n.trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .map(|pt| pt * 4.0 / 3.0)
    } else {
        None
    }
}

// --- css/generated-content ---------------------------------------------------

/// Extrahiert den Text einer in Anführungszeichen gesetzten CSS-`content`-Angabe
/// und löst einfache Escapes auf (Icon-Font-Escapes wie `\f002` werden nicht
/// als Buchstaben gezählt).
fn quoted_word_content(v: &str) -> Option<String> {
    let t = v.trim();
    // Alternative nach `/` (CSS Content 3: `content: "x" / ""`) abschneiden.
    let main = t.split('/').next().unwrap_or(t).trim();
    let quote = main.as_bytes().first().copied()?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let inner = main
        .strip_prefix(quote as char)?
        .strip_suffix(quote as char)?;
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            // CSS-Hex-Escape überspringen (z. B. Icon-Fonts `\f002` oder `\2022`).
            let mut hex = 0;
            while hex < 6 && chars.peek().is_some_and(char::is_ascii_hexdigit) {
                chars.next();
                hex += 1;
            }
            if hex > 0 && chars.peek().is_some_and(|x| x.is_whitespace()) {
                chars.next();
            } else if hex == 0
                && let Some(esc) = chars.next()
            {
                out.push(esc);
            }
        } else {
            out.push(c);
        }
    }
    // Nur Wörter (mindestens 2 Buchstaben) melden — keine einzelnen Pfeile,
    // Sternchen, Trennzeichen oder Symbole.
    let alpha = out.chars().filter(|c| c.is_alphabetic()).count();
    (alpha >= 2).then_some(out)
}

fn strip_pseudo_element(sel: &str) -> Option<&str> {
    let t = sel.trim();
    let low = t.to_ascii_lowercase();
    for suffix in ["::before", ":before", "::after", ":after"] {
        if low.ends_with(suffix) {
            return Some(t[..t.len() - suffix.len()].trim_end());
        }
    }
    None
}

/// 1.3.1 (F87): Nicht-dekorativer Text, der über `::before`/`::after` und
/// `content: "…"` eingefügt wird, fehlt im DOM und kann für Assistenztechnik
/// oder bei eigenen Stylesheets verloren gehen.
pub(crate) fn css_generated_content<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let displays = rules_for(sheets, "display");
    let mut rules: Vec<(Selector, String, Option<String>)> = Vec::new();
    for r in styled(sheets).filter(|r| r.rule.context.media.is_empty()) {
        let Some(decl) = declaration(r.rule.declarations, "content") else {
            continue;
        };
        let Some(text) = quoted_word_content(&decl.value) else {
            continue;
        };
        let bases: Vec<&str> = r
            .rule
            .selectors
            .iter()
            .filter_map(|s| strip_pseudo_element(s))
            .filter(|s| !s.is_empty())
            .collect();
        if bases.is_empty() {
            continue;
        }
        rules.push((Selector::parse(&bases.join(", ")), text, r.place(decl)));
    }
    if rules.is_empty() {
        return;
    }
    for n in elements(doc) {
        if !shown(n, &displays)
            || std::iter::once(n)
                .chain(a11y_dom::ancestors(n))
                .any(|a| a.attr("aria-hidden") == Some("true"))
        {
            continue;
        }
        for (sel, text, place) in &rules {
            if sel.matches(n, Mode::Possible) == Match::Yes {
                out.push(
                    Finding::review(
                        "css/generated-content",
                        tr!(
                            locale,
                            "CSS inserts text (\"{text}\") via ::before/::after; check that \
                             meaningful content is placed in HTML instead (F87).",
                            "CSS fügt Text (\"{text}\") per ::before/::after ein; prüfen, dass \
                             inhaltlicher Text im HTML steht statt im Stylesheet (F87)."
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .with_wcag(["1.3.1"])
                    .with_evidence(declared_at(place.clone()))
                    .at(Location::node(n.id().to_string())),
                );
                break;
            }
        }
    }
}

// --- text/overflow-clipped ---------------------------------------------------

fn rules_for_any_media(sheets: &[Stylesheet], property: &str) -> Vec<Applied> {
    styled(sheets)
        .flat_map(|r| {
            r.rule
                .declarations
                .iter()
                .filter(|d| d.name == property)
                .map(|d| Applied {
                    selector: Selector::parse(&r.rule.selectors.join(", ")),
                    value: d.value.clone(),
                    important: d.important,
                    place: r.place(d),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn is_fixed_size(v: &str) -> bool {
    let v = v.trim().to_ascii_lowercase();
    !v.is_empty()
        && !matches!(
            v.as_str(),
            "auto"
                | "none"
                | "initial"
                | "unset"
                | "revert"
                | "inherit"
                | "min-content"
                | "max-content"
                | "fit-content"
        )
}

fn is_tiny_px(v: &str) -> bool {
    css_px(v).is_some_and(|px| px <= 1.0)
}

/// 1.4.4 (ACT 59br37): Text in einem Container mit `overflow: hidden` und
/// fester Höhe/Maximalhöhe (oder `white-space: nowrap` mit fester Breite ohne
/// `text-overflow: ellipsis`) wird beim Vergrößern abgeschnitten.
///
/// `FAIL`, wenn eine feste Pixelhöhe (> 1 px, also kein `.sr-only`) kleiner als
/// die eigene Schriftgröße ist; sonst `REVIEW` (ohne Layout ist nicht sicher,
/// ob der Text überläuft).
pub(crate) fn overflow_clipped<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let displays = rules_for(sheets, "display");
    let overflows = rules_for_any_media(sheets, "overflow");
    let overflows_y = rules_for_any_media(sheets, "overflow-y");
    let overflows_x = rules_for_any_media(sheets, "overflow-x");
    let heights = rules_for_any_media(sheets, "height");
    let max_heights = rules_for_any_media(sheets, "max-height");
    let widths = rules_for_any_media(sheets, "width");
    let max_widths = rules_for_any_media(sheets, "max-width");
    let white_spaces = rules_for_any_media(sheets, "white-space");
    let text_overflows = rules_for_any_media(sheets, "text-overflow");
    let font_sizes = rules_for_any_media(sheets, "font-size");

    for n in elements(doc) {
        if a11y_dom::in_svg(n) || !a11y_dom::has_text(n) || !shown(n, &displays) {
            continue;
        }
        if std::iter::once(n)
            .chain(a11y_dom::ancestors(n))
            .any(|a| a.attr("aria-hidden") == Some("true"))
        {
            continue;
        }
        let ov = own(n, "overflow", &overflows);
        let ovy = own(n, "overflow-y", &overflows_y);
        let ovx = own(n, "overflow-x", &overflows_x);
        fn split_ov(v: &str, idx: usize) -> &str {
            let mut it = v.split_whitespace();
            let first = it.next().unwrap_or("");
            if idx == 0 {
                first
            } else {
                it.next().unwrap_or(first)
            }
        }
        let y_hidden = ovy
            .as_deref()
            .map(|v| v.trim().eq_ignore_ascii_case("hidden"))
            .unwrap_or_else(|| {
                ov.as_deref()
                    .is_some_and(|v| split_ov(v, 1).eq_ignore_ascii_case("hidden"))
            });
        let x_hidden = ovx
            .as_deref()
            .map(|v| v.trim().eq_ignore_ascii_case("hidden"))
            .unwrap_or_else(|| {
                ov.as_deref()
                    .is_some_and(|v| split_ov(v, 0).eq_ignore_ascii_case("hidden"))
            });
        if !y_hidden && !x_hidden {
            continue;
        }
        let h = own(n, "height", &heights);
        let mh = own(n, "max-height", &max_heights);
        let w = own(n, "width", &widths);
        let mw = own(n, "max-width", &max_widths);
        // `.sr-only` / `.visually-hidden` (1px × 1px + overflow: hidden) ausnehmen.
        if h.as_deref().is_some_and(is_tiny_px) && w.as_deref().is_some_and(is_tiny_px) {
            continue;
        }
        // Ein inneres Element mit `overflow: auto`/`scroll` macht den Text
        // scrollbar statt ihn abzuschneiden (ACT 59br37, Passed Example 4).
        let scrollable_inner = a11y_dom::descendants(n).any(|d| {
            d.kind() == a11y_dom::NodeKind::Element
                && a11y_dom::has_text(d)
                && [
                    own(d, "overflow", &overflows),
                    own(d, "overflow-y", &overflows_y),
                    own(d, "overflow-x", &overflows_x),
                ]
                .into_iter()
                .flatten()
                .any(|v| {
                    v.split_whitespace()
                        .any(|t| t.eq_ignore_ascii_case("auto") || t.eq_ignore_ascii_case("scroll"))
                })
        });
        if scrollable_inner {
            continue;
        }

        let height_fixed =
            h.as_deref().is_some_and(is_fixed_size) || mh.as_deref().is_some_and(is_fixed_size);
        let nowrap = effective(n, "white-space", &white_spaces)
            .is_some_and(|(v, _)| v.trim().eq_ignore_ascii_case("nowrap"));
        let width_fixed =
            w.as_deref().is_some_and(is_fixed_size) || mw.as_deref().is_some_and(is_fixed_size);
        let ellipsis = own(n, "text-overflow", &text_overflows)
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("ellipsis"));

        if y_hidden && height_fixed {
            let font_px = effective(n, "font-size", &font_sizes)
                .and_then(|(v, _)| css_px(&v))
                .unwrap_or(16.0);
            let h_px = h
                .as_deref()
                .and_then(css_px)
                .or_else(|| mh.as_deref().and_then(css_px));
            let f = if h_px.is_some_and(|px| px > 1.0 && px < font_px) {
                Finding::fail(
                    "text/overflow-clipped",
                    pick!(
                        locale,
                        "This container sets overflow: hidden with a fixed height smaller than \
                         its font size, clipping text.",
                        "Dieser Container setzt overflow: hidden mit einer festen Höhe kleiner \
                         als die Schriftgröße und schneidet Text ab.",
                    ),
                )
                .with_severity(Severity::High)
            } else {
                Finding::review(
                    "text/overflow-clipped",
                    pick!(
                        locale,
                        "This container sets overflow: hidden with a fixed height or max-height; \
                         check that text is not clipped when zoomed to 200%.",
                        "Dieser Container setzt overflow: hidden mit fester Höhe oder Maximalhöhe; \
                         prüfen, ob Text bei 200 % Vergrößerung abgeschnitten wird.",
                    ),
                )
                .with_severity(Severity::Medium)
            };
            out.push(
                f.with_wcag(["1.4.4"])
                    .at(Location::node(n.id().to_string())),
            );
        } else if x_hidden && nowrap && width_fixed && !ellipsis {
            out.push(
                Finding::review(
                    "text/overflow-clipped",
                    pick!(
                        locale,
                        "This container sets overflow-x: hidden with white-space: nowrap and a \
                         fixed width; check that text is not clipped when zoomed.",
                        "Dieser Container setzt overflow-x: hidden mit white-space: nowrap und \
                         fester Breite; prüfen, ob Text beim Zoomen abgeschnitten wird.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.4.4"])
                .at(Location::node(n.id().to_string())),
            );
        }
    }
}

// --- text-spacing/*-important -------------------------------------------------

/// Die drei Abstände aus 1.4.12 mit dem Mindestwert, den ein Nutzer muss
/// einstellen können, als Vielfaches der Schriftgröße.
const SPACING: &[(&str, &str, f64)] = &[
    ("letter-spacing", "text-spacing/letter-important", 0.12),
    ("word-spacing", "text-spacing/word-important", 0.16),
    ("line-height", "text-spacing/line-height-important", 1.5),
];

/// Der wirksame `!important`-Wert einer Eigenschaft im `style`-Attribut: die
/// letzte Angabe mit `!important`; eine spätere ohne ändert nichts.
fn important_in_style<'a, N: Node<'a>>(n: N, property: &str) -> Option<String> {
    n.attr("style")?
        .split(';')
        .rev()
        .filter_map(|d| d.split_once(':'))
        .filter(|(k, _)| k.trim().eq_ignore_ascii_case(property))
        .find_map(|(_, v)| strip_important(v).map(str::to_string))
}

/// Der eigene Wert eines Elements für eine nicht vererbte Eigenschaft.
/// Ob das Element gezeichnet wird: Diese Stufe sieht keine berechneten
/// Stile; `display: none` liest sie selbst, am Element und an seinen
/// Vorfahren.
fn shown<'a, N: Node<'a>>(n: N, displays: &[Applied]) -> bool {
    std::iter::once(n).chain(a11y_dom::ancestors(n)).all(|e| {
        !own(e, "display", displays).is_some_and(|d| d.trim().eq_ignore_ascii_case("none"))
    })
}

fn own<'a, N: Node<'a>>(e: N, property: &str, rules: &[Applied]) -> Option<String> {
    in_style_attribute(e, property).map(|(v, _)| v).or_else(|| {
        rules
            .iter()
            .filter(|a| a.selector.matches(e, Mode::Possible) == Match::Yes)
            .max_by_key(|a| a.important)
            .map(|a| a.value.clone())
    })
}

/// Ergebnis beim Auswerten eines Textabstands.
enum SpacingFactor {
    /// Gültiger Wert mit bestimmtem Vielfachem der Schriftgröße.
    Known(f64),
    /// Gültiger (oder ohne Layout offener) Wert, dessen Faktor sich ohne
    /// Layout nicht bestimmen lässt (z. B. `px` bei unbekannter Schriftgröße,
    /// `vw`, `calc(...)`).
    Unknown,
    /// Nach CSS ungültiger Wert (nicht endliche Zahl wie `-infem` oder negative
    /// `line-height`), den Browser verwerfen.
    Invalid,
}

/// Ein Abstand als Vielfaches der Schriftgröße.
fn spacing_factor(property: &str, v: &str, font_px: Option<f64>) -> SpacingFactor {
    let v = v.trim().to_ascii_lowercase();
    let line = property == "line-height";
    match v.as_str() {
        // `normal` ist bei Zeilenhöhe etwa 1,2, bei Zeichen- und Wortabstand 0.
        "normal" | "initial" => return SpacingFactor::Known(if line { 1.2 } else { 0.0 }),
        "0" => return SpacingFactor::Known(0.0),
        _ => {}
    }
    if line {
        if let Ok(x) = v.parse::<f64>() {
            return if x.is_finite() && x >= 0.0 {
                SpacingFactor::Known(x)
            } else {
                SpacingFactor::Invalid
            };
        }
        if let Some(percent) = v.strip_suffix('%')
            && let Ok(p) = percent.parse::<f64>()
        {
            return if p.is_finite() && p >= 0.0 {
                SpacingFactor::Known(p / 100.0)
            } else {
                SpacingFactor::Invalid
            };
        }
    }
    if let Some(r) = v.strip_suffix("rem")
        && let Ok(r) = r.parse::<f64>()
    {
        if !r.is_finite() || (line && r < 0.0) {
            return SpacingFactor::Invalid;
        }
        return match font_px {
            Some(f) => SpacingFactor::Known(r * 16.0 / f),
            None => SpacingFactor::Unknown,
        };
    }
    if let Some(e) = v.strip_suffix("em")
        && let Ok(e) = e.parse::<f64>()
    {
        return if e.is_finite() && (!line || e >= 0.0) {
            SpacingFactor::Known(e)
        } else {
            SpacingFactor::Invalid
        };
    }
    if let Some(px) = v.strip_suffix("px")
        && let Ok(px) = px.parse::<f64>()
    {
        if !px.is_finite() || (line && px < 0.0) {
            return SpacingFactor::Invalid;
        }
        return match font_px {
            Some(f) => SpacingFactor::Known(px / f),
            None => SpacingFactor::Unknown,
        };
    }
    if let Ok(x) = v.parse::<f64>() {
        // Eine bloße Zahl ohne Einheit (außer `0` und `line-height`) oder
        // nicht endliche Rust-Werte (`inf`, `-inf`, `nan`) sind ungültiges CSS.
        if !x.is_finite() || !line {
            return SpacingFactor::Invalid;
        }
    }
    // Auch andere negative Längen bei `line-height` (z. B. `-1ch`, `-2vw`) sind
    // nach CSS ungültig; `calc(...)` bleibt offen (`Unknown`).
    if line && v.starts_with('-') {
        return SpacingFactor::Invalid;
    }
    SpacingFactor::Unknown
}

/// 1.4.12: Ein Abstand im `style`-Attribut mit `!important` unter dem Wert,
/// den 1.4.12 verlangt. Gegen eine Angabe im `style`-Attribut mit
/// `!important` kommt ein Nutzer-Stylesheet nicht an (CSS Cascade 4: das
/// `!important` des Autors schlägt nur das des Nutzers nicht, und
/// Lesezeichen-Skripte setzen Autorenstile), der Abstand lässt sich also nicht
/// vergrößern.
///
/// `inherit`, `unset` und `revert` übernehmen einen Wert, der nicht fest
/// steht, und zählen nicht. Steht das Element außerhalb des Flusses
/// (`position: absolute`/`fixed`, auch an einem Vorfahren) oder bricht die
/// Zeile in einem waagerecht scrollenden Vorfahren womöglich nie um, ist
/// ohne Layout offen, ob der Text zu sehen ist oder umbricht: `REVIEW`.
/// Schriftgröße ohne Angabe 16 px; nur in `px` angegebene werden gelesen.
/// Beleg: ACT 24afc2, 9e45ec, 78fd32.
pub(crate) fn spacing_important<D: Document>(
    doc: &D,
    sheets: &[Stylesheet],
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    let sizes = rules_for(sheets, "font-size");
    let positions = rules_for(sheets, "position");
    let overflows = rules_for(sheets, "overflow");
    let overflows_x = rules_for(sheets, "overflow-x");
    let displays = rules_for(sheets, "display");
    for n in elements(doc) {
        if n.attr("style").is_none() || !a11y_dom::has_text(n) {
            continue;
        }
        if !shown(n, &displays) {
            continue;
        }
        for &(property, id, minimum) in SPACING {
            let Some(v) = important_in_style(n, property) else {
                continue;
            };
            if matches!(
                v.to_ascii_lowercase().as_str(),
                "inherit" | "unset" | "revert" | "revert-layer"
            ) {
                continue;
            }
            let font_px = match effective(n, "font-size", &sizes) {
                None => Some(16.0),
                Some((f, _)) => f
                    .trim()
                    .strip_suffix("px")
                    .and_then(|p| p.trim().parse::<f64>().ok())
                    .filter(|px| px.is_finite() && *px > 0.0),
            };
            let factor = match spacing_factor(property, &v, font_px) {
                SpacingFactor::Invalid => continue,
                SpacingFactor::Known(f) if f >= minimum => continue,
                SpacingFactor::Known(f) => Some(f),
                SpacingFactor::Unknown => None,
            };
            let lineage = || std::iter::once(n).chain(a11y_dom::ancestors(n));
            let out_of_flow = lineage().any(|e| {
                own(e, "position", &positions).is_some_and(|p| {
                    matches!(p.trim().to_ascii_lowercase().as_str(), "absolute" | "fixed")
                })
            });
            let no_wrap = property == "line-height"
                && a11y_dom::ancestors(n).any(|e| {
                    [
                        own(e, "overflow", &overflows),
                        own(e, "overflow-x", &overflows_x),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|o| o.split_whitespace().any(|o| matches!(o, "scroll" | "auto")))
                });
            let text = tr!(
                locale,
                "{property}: {v} !important in the style attribute is below {minimum} times the \
                 font size; users cannot increase it (1.4.12).",
                "{property}: {v} !important im style-Attribut liegt unter dem {minimum}-Fachen \
                 der Schriftgröße; Nutzer können ihn nicht vergrößern (1.4.12)."
            );
            let f = if factor.is_none() || out_of_flow || no_wrap {
                Finding::review(id, text)
            } else {
                Finding::fail(id, text)
            };
            out.push(
                f.with_severity(Severity::Medium)
                    .with_wcag(["1.4.12"])
                    .at(Location::node(n.id().to_string())),
            );
        }
    }
}

// --- Registrierung ------------------------------------------------------------

use a11y_dom::Tier;

use crate::registry::{Meta, StylesheetRule};
use crate::visibility::Scope;

/// Die Deklarationen, in derselben Reihenfolge wie [`rules`].
pub(crate) const METAS: &[Meta] = &[
    Meta {
        ids: &["focus/outline-removed"],
        tier: Tier::Stylesheets,
        scope: Scope::Markup,
        wcag: &["2.4.7"],
        primary_wcag: Some("2.4.7"),
        severity: Severity::High,
        help: "Keep a visible focus indicator: do not remove the outline on :focus without a \
               replacement, or limit the removal to :focus:not(:focus-visible).",
        help_de: de_text!(
            "Einen sichtbaren Fokushinweis behalten: den Rahmen unter :focus nicht ohne \
                  Ersatz entfernen, oder das Entfernen auf :focus:not(:focus-visible) \
                  beschränken."
        ),
    },
    Meta {
        ids: &["motion/reduced-motion-ignored"],
        tier: Tier::Stylesheets,
        scope: Scope::Rendered,
        wcag: &["2.3.3"],
        primary_wcag: Some("2.3.3"),
        severity: Severity::Medium,
        help: "Switch off movement under @media (prefers-reduced-motion: reduce).",
        help_de: de_text!("Bewegung unter @media (prefers-reduced-motion: reduce) abschalten."),
    },
    Meta {
        ids: &["orientation/content-hidden"],
        tier: Tier::Stylesheets,
        scope: Scope::Rendered,
        wcag: &["1.3.4"],
        primary_wcag: Some("1.3.4"),
        severity: Severity::Medium,
        help: "Content must work in portrait and landscape; do not hide it per orientation.",
        help_de: de_text!(
            "Inhalt muss hoch- und querformatig funktionieren; ihn nicht je nach \
                  Ausrichtung ausblenden."
        ),
    },
    Meta {
        ids: &["orientation/locked"],
        tier: Tier::Stylesheets,
        scope: Scope::Rendered,
        wcag: &["1.3.4"],
        primary_wcag: Some("1.3.4"),
        severity: Severity::High,
        help: "Do not rotate an element by a quarter turn in only one orientation: it then \
               stays in place when the device turns and locks the other orientation (ACT \
               b33eff). Compared: rotate and transform under @media (orientation) against the \
               value in the other orientation.",
        help_de: de_text!(
            "Ein Element nicht nur in einer Ausrichtung um eine Vierteldrehung drehen: Es \
                  bleibt dann beim Drehen des Geräts stehen und sperrt die andere Ausrichtung \
                  (ACT b33eff). Verglichen werden rotate und transform unter @media \
                  (orientation) mit dem Wert in der anderen Ausrichtung."
        ),
    },
    Meta {
        ids: &[
            "text-spacing/letter-important",
            "text-spacing/word-important",
            "text-spacing/line-height-important",
        ],
        tier: Tier::Stylesheets,
        scope: Scope::Rendered,
        wcag: &["1.4.12"],
        primary_wcag: Some("1.4.12"),
        severity: Severity::Medium,
        help: "Do not fix letter spacing, word spacing or line height below the 1.4.12 values \
               with !important in a style attribute.",
        help_de: de_text!(
            "Zeichen-, Wortabstand und Zeilenhöhe nicht mit !important im style-Attribut \
                  unter den Werten aus 1.4.12 festsetzen."
        ),
    },
    Meta {
        ids: &[
            "text/justified",
            "text/line-height-tight",
            "text/all-caps",
            "text/italic-long",
            "text/small-font",
        ],
        tier: Tier::Stylesheets,
        scope: Scope::AccessibilityTree,
        wcag: &["1.4.8", "1.4.4"],
        primary_wcag: Some("1.4.8"),
        severity: Severity::Low,
        help: "Running text: no justified alignment, line height at least 1.5, avoid long \
               all-caps or italic blocks and tiny font sizes.",
        help_de: de_text!(
            "Fließtext: kein Blocksatz, Zeilenhöhe mindestens 1,5, lange Versalien- oder \
                  Kursivblöcke und winzige Schriftgrößen vermeiden."
        ),
    },
    Meta {
        ids: &["css/generated-content"],
        tier: Tier::Stylesheets,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "Do not insert meaningful text with CSS ::before/::after content (F87).",
        help_de: de_text!(
            "Inhaltlichen Text nicht über CSS ::before/::after content einfügen (F87)."
        ),
    },
    Meta {
        ids: &["text/overflow-clipped"],
        tier: Tier::Stylesheets,
        scope: Scope::Rendered,
        wcag: &["1.4.4"],
        primary_wcag: Some("1.4.4"),
        severity: Severity::Medium,
        help: "Do not clip zoomed text with overflow: hidden on fixed-size containers (ACT 59br37).",
        help_de: de_text!(
            "Vergrößerten Text nicht mit overflow: hidden an Containern fester Größe abschneiden (ACT 59br37)."
        ),
    },
];

pub(crate) const RUN_METAS: [crate::registry::RunMeta; 8] = crate::registry::run_metas(METAS);

pub(crate) type StylesheetFn<D> = fn(&D, &[Stylesheet], Locale, &mut Vec<Finding>);

pub(crate) fn functions<D: Document>() -> [StylesheetFn<D>; 8] {
    [
        outline_removed,
        reduced_motion_ignored,
        orientation_content_hidden,
        orientation_locked,
        spacing_important,
        visual_presentation,
        css_generated_content,
        overflow_clipped,
    ]
}

pub(crate) fn rules<D: Document>() -> Vec<StylesheetRule<D>> {
    METAS
        .iter()
        .zip(functions::<D>())
        .map(|(meta, run)| StylesheetRule { meta: *meta, run })
        .collect()
}
