//! Dokument: Sprache, Titel und Viewport.

use a11y_dom::{Document, Node, ancestors, elements, subtree_text};
use a11y_report::{Finding, Severity};

use crate::locale::{Locale, pick, tr};

use super::at;

pub(super) fn lang<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let root = doc.root();
    if !root.is_element("html") {
        return;
    }
    // Ein leeres oder nur aus Leerraum bestehendes `lang` nennt keine Sprache:
    // ACT b5c3f8 verlangt einen nicht leeren Wert, ACT bf051a (gültiger Wert)
    // gilt erst für nicht leere. Deshalb `lang-missing`, nicht `lang-invalid`.
    match root.attr("lang").filter(|l| !l.trim().is_empty()) {
        None => out.push(
            Finding::fail(
                "document/lang-missing",
                pick!(
                    locale,
                    "The <html> element has no lang attribute.",
                    "Das <html>-Element hat kein lang-Attribut.",
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["3.1.1"])
            .at(at(root.id())),
        ),
        Some(l) if !is_plausible_lang(l) => out.push(
            Finding::fail(
                "document/lang-invalid",
                tr!(
                    locale,
                    "The language code \"{l}\" is not a valid BCP-47 tag.",
                    "Der Sprachcode \"{l}\" ist kein gültiges BCP-47-Kürzel."
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["3.1.1"])
            .at(at(root.id())),
        ),
        _ => {}
    }
}

/// Die zweibuchstabigen Primärsubtags der IANA Language Subtag Registry: alle
/// Kennungen aus ISO 639-1 und die veralteten, aber registrierten `in`, `iw`,
/// `ji`, `jw`, `mo`. ISO 639-1 ist abgeschlossen; die Liste ändert sich nicht.
pub(super) const ISO_639_1: &[&str] = &[
    "aa", "ab", "ae", "af", "ak", "am", "an", "ar", "as", "av", "ay", "az", "ba", "be", "bg", "bh",
    "bi", "bm", "bn", "bo", "br", "bs", "ca", "ce", "ch", "co", "cr", "cs", "cu", "cv", "cy", "da",
    "de", "dv", "dz", "ee", "el", "en", "eo", "es", "et", "eu", "fa", "ff", "fi", "fj", "fo", "fr",
    "fy", "ga", "gd", "gl", "gn", "gu", "gv", "ha", "he", "hi", "ho", "hr", "ht", "hu", "hy", "hz",
    "ia", "id", "ie", "ig", "ii", "ik", "in", "io", "is", "it", "iu", "iw", "ja", "ji", "jv", "jw",
    "ka", "kg", "ki", "kj", "kk", "kl", "km", "kn", "ko", "kr", "ks", "ku", "kv", "kw", "ky", "la",
    "lb", "lg", "li", "ln", "lo", "lt", "lu", "lv", "mg", "mh", "mi", "mk", "ml", "mn", "mo", "mr",
    "ms", "mt", "my", "na", "nb", "nd", "ne", "ng", "nl", "nn", "no", "nr", "nv", "ny", "oc", "oj",
    "om", "or", "os", "pa", "pi", "pl", "ps", "pt", "qu", "rm", "rn", "ro", "ru", "rw", "sa", "sc",
    "sd", "se", "sg", "sh", "si", "sk", "sl", "sm", "sn", "so", "sq", "sr", "ss", "st", "su", "sv",
    "sw", "ta", "te", "tg", "th", "ti", "tk", "tl", "tn", "to", "tr", "ts", "tt", "tw", "ty", "ug",
    "uk", "ur", "uz", "ve", "vi", "vo", "wa", "wo", "xh", "yi", "yo", "za", "zh", "zu",
];

/// Dreibuchstabige Kennungen (ISO 639-2/T und /B) der Sprachen, die eine
/// Kennung aus ISO 639-1 haben. RFC 5646 2.2.1: Hat eine Sprache beide, steht
/// nur die zweibuchstabige in der Registry — `eng` ist kein gültiges
/// Primärsubtag, `en` ist es (ACT bf051a, Failed Example „eng").
pub(super) const ISO_639_2_WITH_639_1: &[&str] = &[
    "aar", "abk", "afr", "aka", "alb", "amh", "ara", "arg", "arm", "asm", "ava", "ave", "aym",
    "aze", "bak", "bam", "baq", "bel", "ben", "bih", "bis", "bod", "bos", "bre", "bul", "bur",
    "cat", "ces", "cha", "che", "chi", "chu", "chv", "cor", "cos", "cre", "cym", "cze", "dan",
    "deu", "div", "dut", "dzo", "ell", "eng", "epo", "est", "eus", "ewe", "fao", "fas", "fij",
    "fin", "fra", "fre", "fry", "ful", "geo", "ger", "gla", "gle", "glg", "glv", "gre", "grn",
    "guj", "hat", "hau", "heb", "her", "hin", "hmo", "hrv", "hun", "hye", "ibo", "ice", "ido",
    "iii", "iku", "ile", "ina", "ind", "ipk", "isl", "ita", "jav", "jpn", "kal", "kan", "kas",
    "kat", "kau", "kaz", "khm", "kik", "kin", "kir", "kom", "kon", "kor", "kua", "kur", "lao",
    "lat", "lav", "lim", "lin", "lit", "ltz", "lub", "lug", "mac", "mah", "mal", "mao", "mar",
    "may", "mkd", "mlg", "mlt", "mon", "mri", "msa", "mya", "nau", "nav", "nbl", "nde", "ndo",
    "nep", "nld", "nno", "nob", "nor", "nya", "oci", "oji", "ori", "orm", "oss", "pan", "per",
    "pli", "pol", "por", "pus", "que", "roh", "ron", "rum", "run", "rus", "sag", "san", "sin",
    "slk", "slo", "slv", "sme", "smo", "sna", "snd", "som", "sot", "spa", "sqi", "srd", "srp",
    "ssw", "sun", "swa", "swe", "tah", "tam", "tat", "tel", "tgk", "tgl", "tha", "tib", "tir",
    "ton", "tsn", "tso", "tuk", "tur", "twi", "uig", "ukr", "urd", "uzb", "ven", "vie", "vol",
    "wel", "wln", "wol", "xho", "yid", "yor", "zha", "zho", "zul",
];

/// Prüfung auf BCP 47: Primärkennung aus zwei oder drei Buchstaben, danach nur
/// alphanumerische Untertags. Ein zweibuchstabiges Primärsubtag muss in der
/// Registry stehen ([`ISO_639_1`]; ACT bf051a, „em-US"); ein dreibuchstabiges
/// darf nicht das einer Sprache mit zweibuchstabiger Kennung sein
/// ([`ISO_639_2_WITH_639_1`]). Andere dreibuchstabige gelten ungeprüft als
/// gültig — die gut 7 000 Kennungen aus ISO 639-3 trägt dieses Crate nicht.
pub(crate) fn is_plausible_lang(l: &str) -> bool {
    let l = l.trim();
    let mut parts = l.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    if !(2..=3).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    let primary = primary.to_ascii_lowercase();
    let known = if primary.len() == 2 {
        ISO_639_1.contains(&primary.as_str())
    } else {
        !ISO_639_2_WITH_639_1.contains(&primary.as_str())
    };
    if !known {
        return false;
    }
    // BCP 47 (RFC 5646, 2.1): jedes weitere Untertag hat 1 bis 8 Zeichen.
    parts.all(|p| (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

pub(super) fn title<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    // Nur ein HTML-Dokument braucht einen `<title>` (ACT 2779a5: „html
    // element"); ein SVG- oder anderes Fremddokument nicht.
    if !doc.root().is_element("html") {
        return;
    }
    // Nur der HTML-`<title>` zählt (ACT 2779a5), nicht der eines eingebetteten
    // SVG: Der benennt die Grafik, nicht die Seite.
    let html_title = elements(doc)
        .find(|n| n.is_element("title") && !ancestors(*n).any(|a| a.is_element("svg")));
    match html_title {
        None => out.push(
            Finding::fail(
                "document/title-missing",
                pick!(
                    locale,
                    "The document has no <title> element.",
                    "Das Dokument hat kein <title>-Element.",
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["2.4.2"]),
        ),
        Some(t) if subtree_text(t).trim().is_empty() => out.push(
            Finding::fail(
                "document/title-empty",
                pick!(
                    locale,
                    "The <title> element is empty.",
                    "Das <title>-Element ist leer.",
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["2.4.2"])
            .at(at(t.id())),
        ),
        _ => {}
    }
}

/// Der Wert zu `key` im `content` einer Viewport-Angabe.
///
/// Trenner sind nach CSS Viewport („parsing the content attribute") Komma,
/// Semikolon und Leerraum; Leerraum um `=` gehört zum Paar.
/// `width=device-width; maximum-scale=1` ist verbreitet, und Browser werten
/// es aus — wer nur an Kommas trennt, übersieht die Sperre.
pub(super) fn viewport_value<'c>(content: &'c str, key: &str) -> Option<&'c str> {
    let mut rest = content;
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|c: char| c == ',' || c == ';' || c.is_whitespace());
        let name_end = rest
            .find(|c: char| c == '=' || c == ',' || c == ';' || c.is_whitespace())
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        rest = rest[name_end..].trim_start();
        let Some(after_eq) = rest.strip_prefix('=') else {
            continue;
        };
        rest = after_eq.trim_start();
        let value_end = rest
            .find(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .unwrap_or(rest.len());
        let value = &rest[..value_end];
        rest = &rest[value_end..];
        if name == key {
            return Some(value);
        }
    }
    None
}

/// Der Zahlenwert einer Skalierung (`maximum-scale`) nach CSS Device
/// Adaptation („translate a single value"): `yes` ist 1, `no` 0,1,
/// `device-width` und `device-height` 10, sonst die Zahl. Ein negativer oder
/// nicht lesbarer Wert wird verworfen, als stünde er nicht da (ACT b4f0c3:
/// `maximum-scale=-1` begrenzt nichts, `maximum-scale=yes` begrenzt auf 1).
pub(super) fn scale_value(v: &str) -> Option<f64> {
    match v {
        "yes" => Some(1.0),
        "no" => Some(0.1),
        "device-width" | "device-height" => Some(10.0),
        _ => v.parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 0.0),
    }
}

pub(super) fn viewport<D: Document>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    // Die Viewport-Angabe ist ein HTML-`<meta>`; ein Fremddokument hat keine.
    if !doc.root().is_element("html") {
        return;
    }
    let mut found = false;
    for n in elements(doc).filter(|n| n.is_element("meta")) {
        if !n
            .attr("name")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("viewport"))
        {
            continue;
        }
        found = true;
        let Some(content) = n.attr("content") else {
            continue;
        };
        // Kleinschreiben vor dem Vergleich: HTML-Attributwerte sind nicht
        // normiert, und `user-scalable=NO` sperrt den Zoom genauso.
        let c = content.to_ascii_lowercase();
        let locked = matches!(viewport_value(&c, "user-scalable"), Some("no" | "0"));
        let max = viewport_value(&c, "maximum-scale").and_then(scale_value);

        // Unter 200 %: verletzt 1.4.4 unmittelbar.
        if locked || max.is_some_and(|v| v < 2.0) {
            out.push(
                Finding::fail(
                    "zoom/viewport-locked",
                    pick!(
                        locale,
                        "The viewport prevents or limits zooming.",
                        "Der Viewport verhindert oder begrenzt das Zoomen.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["1.4.4"])
                .at(at(n.id())),
            );
            continue;
        }

        // Zwischen 200 % und 500 %: 1.4.4 ist erfüllt, aber die Begrenzung
        // trifft alle, die stärker vergrößern müssen. Eigene Kennung statt
        // derselben, weil der eine Fall ein Verstoß ist und der andere nicht —
        // und deshalb ohne 1.4.4, als Best Practice. Mit 1.4.4 zählten Hosts
        // ihn als WCAG-Verstoß (auditmysite, inros-lackner.de mit
        // `maximum-scale=2`).
        if max.is_some_and(|v| v < 5.0) {
            out.push(
                Finding::best_practice(
                    "zoom/viewport-scale-limited",
                    pick!(
                        locale,
                        "The viewport limits scaling to less than 500%.",
                        "Der Viewport begrenzt die Vergrößerung auf weniger als 500 %.",
                    ),
                )
                .with_severity(Severity::Low)
                .at(at(n.id())),
            );
        }
    }

    // Ohne Viewport-Angabe legen mobile Browser eine Desktop-Breite zugrunde
    // und verkleinern die Seite. Ein Verstoß ist das nicht: Zoomen bleibt
    // erlaubt (1.4.4), und 1.4.10 wird über die Vergrößerung im Browser
    // geprüft, die die Angabe nicht berührt. Best Practice ohne Kriterium
    // (auditmysite#779).
    if !found {
        out.push(
            Finding::best_practice(
                "zoom/viewport-missing",
                pick!(
                    locale,
                    "The document has no viewport declaration.",
                    "Das Dokument hat keine Viewport-Angabe.",
                ),
            )
            .with_severity(Severity::High)
            .at(at(doc.root().id())),
        );
    }
}
