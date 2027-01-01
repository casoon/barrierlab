//! Bilder.

use a11y_dom::{Document, Node, elements};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, pick, tr};

use super::{at, presentational};

/// Ob dieses Element ausdrücklich aus dem Accessibility-Tree genommen wurde.
///
/// Ein Bild mit `role="presentation"` oder `aria-hidden="true"` ist erklärt
/// dekorativ. Ihm ein `alt` abzuverlangen hieße, eine bewusste Angabe des
/// Autors zu ignorieren und einen Befund zu melden, den niemand beheben kann,
/// ohne die Angabe zurückzunehmen.
///
/// Die Rolle wirkt nur, wenn der Browser sie nicht verwirft
/// ([`presentational`]): Ein fokussierbares Bild bleibt ein Bild.
pub(super) fn explicitly_decorative<'a, N: Node<'a>>(n: N) -> bool {
    n.attr("aria-hidden") == Some("true") || presentational(n)
}

/// Ob ein `<img>` ohne `alt` seine Textalternative anders bekommt:
/// `aria-label`, `aria-labelledby` oder `title` sind nach ARIA6, ARIA10 und
/// H67 hinreichende Techniken, und die Namensberechnung zieht sie heran.
pub(super) fn alternative_without_alt<'a, N: Node<'a>>(n: N) -> bool {
    ["aria-label", "aria-labelledby", "title"]
        .iter()
        .any(|a| n.attr(a).is_some_and(|v| !v.trim().is_empty()))
}

pub(super) fn images<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc).filter(|n| n.is_element("img")) {
        if explicitly_decorative(n) {
            if presentational(n) && n.attr("alt").is_some_and(|a| !a.trim().is_empty()) {
                crate::emit(
                    out,
                    true,
                    "images/presentation-with-alt",
                    pick!(
                        locale,
                        "Image has role=\"presentation\"/\"none\" with non-empty alt; remove the role or set alt=\"\".",
                        "Bild hat role=\"presentation\"/\"none\" mit nicht leerem alt; Rolle entfernen oder alt=\"\" setzen.",
                    ),
                    Severity::Medium,
                    &["1.1.1"],
                    n.id(),
                );
            }
            continue;
        }
        if n.attr("alt").is_none() && alternative_without_alt(n) {
            continue;
        }
        match n.attr("alt") {
            None => out.push(
                Finding::fail(
                    "images/alt-missing",
                    pick!(
                        locale,
                        "The image has no alt attribute.",
                        "Das Bild hat kein alt-Attribut.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["1.1.1"])
                .at(at(n.id())),
            ),
            // Nur das leere `alt=""` macht ein Bild dekorativ (HTML-AAM: Rolle
            // `presentation`). `alt=" "` lässt die Rolle `img` stehen, und der
            // Name ist nach dem Kürzen leer (accname 1.2, ACT 23a2a8).
            Some(alt)
                if !alt.is_empty() && alt.trim().is_empty() && !alternative_without_alt(n) =>
            {
                out.push(
                    Finding::fail(
                        "images/alt-missing",
                        pick!(
                            locale,
                            "The image's alt attribute contains only whitespace, so the image \
                             has no accessible name; decorative images take alt=\"\".",
                            "Das alt-Attribut des Bildes enthält nur Leerraum, das Bild hat also \
                             keinen zugänglichen Namen; dekorative Bilder bekommen alt=\"\".",
                        ),
                    )
                    .with_severity(Severity::High)
                    .with_wcag(["1.1.1"])
                    .at(at(n.id())),
                )
            }
            // `alt=""` nimmt das Bild aus dem Baum, der `title` zählt dabei nicht
            // (HTML-AAM 1.0, „img Element Accessible Name Computation"). Wer
            // zeigt, bekommt den Text, die Assistenztechnik nicht. H67 verlangt
            // ausdrücklich ein leeres oder fehlendes `title`-Attribut.
            Some(alt)
                if alt.trim().is_empty()
                    && n.attr("title").is_some_and(|v| !v.trim().is_empty())
                    && !["aria-label", "aria-labelledby"]
                        .iter()
                        .any(|a| n.attr(a).is_some_and(|v| !v.trim().is_empty())) =>
            {
                out.push(
                    Finding::fail(
                        "images/alt-empty-with-title",
                        pick!(
                            locale,
                            "The image is marked decorative with an empty alt but carries a title: \
                             assistive technology skips it, a mouse user gets the text.",
                            "Das Bild ist mit leerem alt als dekorativ ausgezeichnet, trägt aber \
                             einen title: Assistenztechnik übergeht es, mit der Maus erscheint \
                             der Text.",
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .with_wcag(["1.1.1"])
                    .at(at(n.id())),
                )
            }
            Some(alt) if suspicious_alt(alt) => {
                // Reiner Bilddateiname (z. B. `photo.jpg`) ist nach WCAG 1.1.1
                // F30 sicher keine Textalternative (`Fail`); allgemeine
                // Füllwörter bleiben heuristisch (`Review`).
                let is_file = is_image_filename(alt);
                crate::emit(
                    out,
                    is_file,
                    "images/alt-suspicious",
                    &tr!(
                        locale,
                        "The alt text \"{alt}\" probably does not describe the image.",
                        "Der Alt-Text \"{alt}\" beschreibt das Bild vermutlich nicht."
                    ),
                    Severity::Medium,
                    &["1.1.1"],
                    n.id(),
                );
            }
            Some(alt)
                if !alt.trim().is_empty()
                    && n.attr("title").is_some_and(|t| {
                        let t = t.trim();
                        !t.is_empty() && crate::names::lower(alt.trim()) != crate::names::lower(t)
                    }) =>
            {
                crate::emit(
                    out,
                    false,
                    "images/alt-title-mismatch",
                    pick!(
                        locale,
                        "Image alt and title differ; ensure alt contains all essential information.",
                        "alt und title des Bildes weichen ab; sicherstellen, dass alt alle wesentlichen Infos enthält.",
                    ),
                    Severity::Low,
                    &["1.1.1"],
                    n.id(),
                );
            }
            _ => {}
        }
    }
}

const IMAGE_EXTS: &[&str] = &[
    ".jpg", ".jpeg", ".png", ".gif", ".webp", ".svg", ".avif", ".bmp",
];

fn is_image_filename(alt: &str) -> bool {
    let a = alt.trim().to_ascii_lowercase();
    !a.chars().any(char::is_whitespace)
        && IMAGE_EXTS
            .iter()
            .any(|e| a.ends_with(e) && a.len() > e.len())
}

pub(super) fn suspicious_alt(alt: &str) -> bool {
    let a = alt.trim().to_ascii_lowercase();
    if a.is_empty() {
        // Leeres alt ist die korrekte Auszeichnung für dekorative Bilder.
        return false;
    }
    // Ein oder zwei Zeichen beschreiben kein Bild. Der Befund ist ohnehin
    // REVIEW — wenn `alt="5"` am Bild einer Fünf steht, bestätigt das der
    // Mensch in einem Schritt.
    if a.chars().count() < 3 {
        return true;
    }
    const FILLERS: &[&str] = &[
        "bild",
        "image",
        "img",
        "foto",
        "photo",
        "grafik",
        "graphic",
        "icon",
        "logo",
        "picture",
        "spacer",
        "platzhalter",
        "placeholder",
    ];
    IMAGE_EXTS.iter().any(|e| a.ends_with(e)) || FILLERS.contains(&a.as_str())
}
