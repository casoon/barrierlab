//! Tier-3-Regeln: brauchen berechnete Stile und Geometrie.
//!
//! Warum das strukturell nicht geht: Die Vordergrundfarbe eines Textes steht
//! fast nie an dem Element, das den Text trägt, und die Hintergrundfarbe fast
//! nie am selben Element wie die Vordergrundfarbe. Beides entsteht erst aus
//! Kaskade, Vererbung und Transparenz — ein statischer Parser kann es nicht
//! rekonstruieren, auch nicht näherungsweise.
//!
//! Hosts ohne [`Rendering`] vermerken diese Regeln als `NotRun::CapabilityMissing` — siehe
//! [`crate::run`].
//!
//! # Was der Host liefern muss
//!
//! [`ComputedStyle::background_color`] ist die **effektive** Farbe: Der Host
//! löst Transparenz über die Vorfahren auf. Kann er das nicht — weil ein
//! Hintergrundbild, ein Verlauf oder ein `background-blend-mode` im Spiel ist
//! —, liefert er `None`. Die Regel meldet dann `UNTESTED` und nicht etwa eine
//! Prüfung gegen Weiß. Eine geratene Hintergrundfarbe wäre schlimmer als keine
//! Aussage: Sie erzeugt ein `PASS`, auf das sich jemand verlässt.
//!
//! [`Rendering`]: a11y_dom::Rendering
//! [`ComputedStyle::background_color`]: a11y_dom::ComputedStyle::background_color

use a11y_dom::{
    Color, ComputedStyle, Node, NodeId, NodeKind, Rendering, Tier, ancestors, elements, scoped_id,
};
use std::collections::{HashMap, HashSet};

use a11y_report::{Evidence, Finding, Location, Severity};

use crate::heuristics;
use crate::locale::{Locale, de_text, pick, tr};
use crate::not_run;
use crate::presentation;
use crate::probes;
use crate::registry::{Meta, RenderingRule};
use crate::visibility::Scope;

fn at(id: NodeId) -> Location {
    crate::node_loc(id)
}

/// Großer Text im Sinne von WCAG 1.4.3: ab 18 pt, oder ab 14 pt bei fett.
///
/// Gerechnet wird in CSS-Pixeln, weil der berechnete Stil sie liefert:
/// 18 pt sind 24 px, 14 pt sind 18,66 px. Fehlt die genaue Größe, reicht eine
/// sichere Untergrenze (`min_px`, siehe [`Rendering::font_size_min_px`]):
/// Erreicht schon sie die Schwelle, ist der Text bei jedem Viewport groß
/// (casoon/barrierlab#302). Ohne beides bleibt er normaler Text.
fn is_large_text(style: &ComputedStyle, min_px: Option<f32>) -> bool {
    let Some(px) = style.font_size_px.or(min_px) else {
        return false;
    };
    let bold = style.font_weight.is_some_and(|w| w >= 700);
    px >= 24.0 || (bold && px >= 18.66)
}

/// Ob dieses Element selbst Text trägt — nicht, ob irgendwo darunter Text
/// steht. Der Kontrast gehört an das Element, dessen Farbe gilt.
fn carries_text<'a, N: Node<'a>>(n: N) -> bool {
    n.children()
        .any(|k| k.kind() == NodeKind::Text && !k.text().trim().is_empty())
}

/// Reine Dekoration im Sinne von WCAG 1.4.3 und 1.4.6 („pure decoration"):
/// Der Autor hat den Teilbaum mit `aria-hidden="true"` aus dem
/// Accessibility-Tree genommen, und der eigene Text besteht nur aus
/// Satzzeichen und Symbolen, etwa `·`, `|`, `→`, `•`, `›` (casoon/barrierlab#221).
/// Ein Buchstabe oder eine Ziffer macht daraus Inhalt, der gemessen wird.
/// Ohne `aria-hidden` bleibt das Zeichen gemessen: Dort hat der Autor es nicht als
/// Dekoration ausgewiesen; verfehlt es die Schwelle, ist es offen, nicht
/// verfehlt (siehe [`symbols_only`]). Nähe der Prüfung: kein Buchstabe, keine Ziffer; die
/// Unicode-Kategorien P* und S* selbst kennt die Standardbibliothek nicht.
fn pure_decoration<'a, N: Node<'a>>(n: N) -> bool {
    let hidden = std::iter::once(n)
        .chain(ancestors(n))
        .any(|a| a.attr("aria-hidden").is_some_and(|v| v.trim() == "true"));
    hidden
        && n.children()
            .filter(|k| k.kind() == NodeKind::Text)
            .all(|k| {
                k.text()
                    .chars()
                    .all(|c| c.is_whitespace() || !c.is_alphanumeric())
            })
}

/// Ob das Element überhaupt dargestellt wird. `display: none` und
/// `visibility: hidden` sind kein Kontrastproblem.
fn is_rendered(style: &ComputedStyle) -> bool {
    style.display.as_deref() != Some("none") && style.visibility.as_deref() != Some("hidden")
}

/// Teil eines inaktiven Bedienelements: `disabled` an einem Formularelement
/// oder einem `fieldset` darüber, oder `aria-disabled="true"`. WCAG 1.4.3,
/// 1.4.6 und 1.4.11 nehmen inaktive Bedienelemente ausdrücklich aus (ACT
/// afw4f7: „not part of a disabled widget").
fn inactive<'a, N: Node<'a>>(n: N) -> bool {
    std::iter::once(n).chain(ancestors(n)).any(|a| {
        a.attr("aria-disabled")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
            || (a.has_attr("disabled")
                && matches!(
                    a.local_name(),
                    "button" | "input" | "select" | "textarea" | "option" | "optgroup" | "fieldset"
                ))
    })
}

/// Ob das Bedienelement selbst inaktiv ist: ein Formularelement oder ein
/// Element mit Rolle, für das [`inactive`] gilt.
fn disabled_widget<'a, N: Node<'a>>(n: N) -> bool {
    (matches!(
        n.local_name(),
        "button" | "input" | "select" | "textarea" | "meter" | "progress"
    ) || n.has_attr("role"))
        && inactive(n)
}

/// Die Elemente, die ein inaktives Bedienelement benennen: per
/// `aria-labelledby`, per `<label for>` oder als umschließendes `<label>`.
/// ACT afw4f7 nimmt sie aus („disabled label": used in the accessible name of
/// a disabled widget); WCAG 1.4.3 nimmt Text aus, der Teil eines inaktiven
/// Bedienelements ist, und die Beschriftung gehört dazu.
fn disabled_labels<D: Rendering>(doc: &D) -> HashSet<NodeId> {
    let all: Vec<_> = elements(doc).collect();
    let mut ids = HashMap::new();
    for n in &all {
        if let Some(id) = n.attr("id") {
            ids.entry(scoped_id(*n, id)).or_insert(*n);
        }
    }
    let mut out = HashSet::new();
    for n in &all {
        if disabled_widget(*n) {
            let referenced = n.attr("aria-labelledby").unwrap_or_default();
            out.extend(
                referenced
                    .split_whitespace()
                    .filter_map(|r| ids.get(&scoped_id(*n, r)).map(|t| t.id())),
            );
            out.extend(
                ancestors(*n)
                    .find(|a| a.is_element("label"))
                    .map(|l| l.id()),
            );
        }
        if n.is_element("label")
            && n.attr("for")
                .and_then(|f| ids.get(&scoped_id(*n, f)))
                .is_some_and(|c| disabled_widget(*c))
        {
            out.insert(n.id());
        }
    }
    out
}

/// Der eigene Text besteht nur aus Satzzeichen und Symbolen, ohne Buchstaben
/// oder Ziffer. ACT afw4f7 nimmt Text aus, der „does not express anything in
/// human language"; ob eine Zeichenfolge etwas sagt (eine Sternbewertung)
/// oder nichts (`----====`), sieht nur ein Mensch.
fn symbols_only<'a, N: Node<'a>>(n: N) -> bool {
    n.children()
        .filter(|k| k.kind() == NodeKind::Text)
        .all(|k| {
            k.text()
                .chars()
                .all(|c| c.is_whitespace() || !c.is_alphanumeric())
        })
}

/// Was eine Messung am Element ergibt.
enum Measurement {
    /// Eine Hintergrundfarbe gilt: Verhältnis und ob der Text groß ist.
    Value(f64, bool),
    /// Genau bekannte Farbpaare (Verlauf, `opacity`, Schatten), sichtbare
    /// nur, mit den Farben eines Schattens und ob der Text groß ist.
    Pairs {
        pairs: Vec<(Color, Color)>,
        halo: Vec<Color>,
        large: bool,
        opacity: Option<f64>,
    },
    /// Abgetasteter Hintergrund: Median und 40. Perzentil der Verhältnisse
    /// über die Stichprobe, und ob der Text groß ist.
    Span { median: f64, p40: f64, large: bool },
    /// Nicht bestimmbar, mit Grund.
    Undetermined(Reason),
}

enum Reason {
    /// Vorder- oder Hintergrundfarbe fehlt, und keine Abtastung hilft.
    Color,
    /// Ein fixiertes oder klebendes fremdes Element überdeckt die Mitte.
    Covered,
}

fn ratio_lum(a: f64, b: f64) -> f64 {
    let (light, dark) = if a >= b { (a, b) } else { (b, a) };
    (light + 0.05) / (dark + 0.05)
}

/// Median und 40. Perzentil der Verhältnisse zwischen Textfarbe und den
/// abgetasteten Pixeln — wie auditmysite vor der Umstellung: Die Glyphen
/// selbst liegen in der Stichprobe und ziehen die unteren Werte nach unten,
/// deshalb nicht das Minimum.
fn span(front: Color, sample: &[f64]) -> Option<(f64, f64)> {
    if sample.is_empty() {
        return None;
    }
    // Halbdurchsichtige Schrift wird gegen Weiß verrechnet; der genaue
    // Untergrund ist hier gerade unbekannt.
    let front = front
        .composite_over(Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        })
        .relative_luminance();
    let mut v: Vec<f64> = sample
        .iter()
        .map(|l| ratio_lum(front, l.clamp(0.0, 1.0)))
        .collect();
    sort_f64(&mut v);
    let quantile = |q: f64| v[((v.len() as f64 * q) as usize).min(v.len() - 1)];
    Some((quantile(0.5), quantile(0.4)))
}

fn sort_f64(slice: &mut [f64]) {
    let len = slice.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    let mut end = len;
    while end > 1 {
        if start > 0 {
            start -= 1;
        } else {
            end -= 1;
            slice.swap(end, 0);
        }
        let mut root = start;
        loop {
            let mut child = root * 2 + 1;
            if child >= end {
                break;
            }
            if child + 1 < end && slice[child].total_cmp(&slice[child + 1]).is_lt() {
                child += 1;
            }
            if slice[root].total_cmp(&slice[child]).is_lt() {
                slice.swap(root, child);
                root = child;
            } else {
                break;
            }
        }
    }
}

/// Misst den Kontrast eines Elements, das selbst Text trägt. `None`, wenn es
/// nichts zu messen gibt: kein eigener Text, nicht dargestellt oder optisch
/// verborgen (`Rendering::visually_hidden`).
///
/// Text unter `aria-hidden` wird gemessen: WCAG 1.4.3 gilt für sichtbaren
/// Text, unabhängig vom Accessibility-Tree. auditmysite nahm ihn aus (#395).
/// Ausgenommen ist reine Dekoration (siehe [`pure_decoration`]).
///
/// Text in der Farbe seines Hintergrunds ist nicht sichtbar (ACT afw4f7,
/// „visible": transparent gemacht, änderte er kein Pixel) und wird nicht
/// gemessen; ebenso die Beschriftung eines inaktiven Bedienelements.
fn measure<'d, D: Rendering>(
    doc: &'d D,
    n: D::N<'d>,
    disabled_labels: &HashSet<NodeId>,
) -> Option<Measurement> {
    if !carries_text(n) || inactive(n) || pure_decoration(n) {
        return None;
    }
    if std::iter::once(n)
        .chain(ancestors(n))
        .any(|a| disabled_labels.contains(&a.id()))
    {
        return None;
    }
    let style = doc.computed_style(n)?;
    if !is_rendered(&style) || doc.visually_hidden(n) == Some(true) {
        return None;
    }
    if doc.layout(n).and_then(|l| l.obscured) == Some(true) {
        return Some(Measurement::Undetermined(Reason::Covered));
    }
    let large = is_large_text(&style, doc.font_size_min_px(n));
    if let Some(p) = doc.color_pairs(n) {
        if p.pairs.is_empty() {
            return Some(Measurement::Undetermined(Reason::Color));
        }
        let pairs: Vec<_> = p.pairs.into_iter().filter(|(t, b)| t != b).collect();
        if pairs.is_empty() {
            return None;
        }
        return Some(Measurement::Pairs {
            pairs,
            halo: p.halo,
            large,
            opacity: p.opacity,
        });
    }
    Some(match (style.color, style.background_color) {
        (Some(front), Some(back)) if front.composite_over(back) == back => return None,
        (Some(front), Some(back)) => {
            Measurement::Value(front.composite_over(back).contrast_ratio(back), large)
        }
        (Some(front), None) => match doc
            .sampled_backdrop(n)
            .and_then(|b| span(front, &b.luminance))
        {
            Some((median, p40)) => Measurement::Span { median, p40, large },
            None => Measurement::Undetermined(Reason::Color),
        },
        _ => Measurement::Undetermined(Reason::Color),
    })
}

/// A number for the running text of a message: with a comma in German. The
/// evidence (`Evidence`) stays language-independent with a point.
fn number(locale: Locale, value: f64, decimals: usize) -> String {
    let point = format!("{value:.decimals$}");
    pick!(locale, point, point.replace('.', ","))
}

fn text_kind(locale: Locale, large: bool) -> &'static str {
    if large {
        pick!(locale, "large text", "großen Text")
    } else {
        pick!(locale, "normal text", "normalen Text")
    }
}

fn evidences(value: f64, threshold: f64) -> [Evidence; 2] {
    [
        Evidence::computed("contrast_ratio", format!("{value:.2}")),
        Evidence::computed("required_ratio", format!("{threshold:.1}")),
    ]
}

/// Unter `opacity` < 1 gemessen: die Deckkraft und die verrechnete Textfarbe
/// des Paares mit dem höchsten Verhältnis (casoon/barrierlab#261).
fn opacity_of(m: &Measurement) -> Option<(f64, Color)> {
    let Measurement::Pairs {
        pairs,
        opacity: Some(o),
        ..
    } = m
    else {
        return None;
    };
    let best = pairs
        .iter()
        .max_by(|a, b| a.0.contrast_ratio(a.1).total_cmp(&b.0.contrast_ratio(b.1)))?;
    (*o < 1.0).then_some((*o, best.0))
}

fn opacity_evidence(m: &Measurement) -> Vec<Evidence> {
    opacity_of(m).map_or_else(Vec::new, |(o, c)| {
        vec![
            Evidence::computed("opacity", format!("{o:.2}")),
            Evidence::computed(
                "effective_foreground",
                format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b),
            ),
            Evidence::computed("state_dependent", "true"),
        ]
    })
}

fn opacity_note(locale: Locale, m: &Measurement) -> String {
    opacity_of(m).map_or_else(String::new, |(o, _)| {
        let o = number(locale, o, 2);
        tr!(
            locale,
            " The contrast was measured with the element at opacity {o}; if the opacity \
             belongs to a transient state (inactive, fading), the ratio applies to that state.",
            " Der Kontrast wurde mit dem Element bei Deckkraft {o} gemessen; gehört die \
             Deckkraft zu einem vorübergehenden Zustand (inaktiv, einblendend), gilt das \
             Verhältnis für diesen Zustand."
        )
    })
}

/// Eine Prüfung gegen eine Schwelle — für 1.4.3 und 1.4.6 dieselbe.
enum Verdict {
    Passes,
    Fails(f64),
    /// Abgetastet: Median besteht, das 40. Perzentil nicht.
    Borderline {
        median: f64,
        p40: f64,
    },
    /// Genau bekannte Farbpaare sagen nicht dasselbe, oder ein Schatten
    /// könnte die verfehlenden retten: niedrigstes und höchstes Verhältnis.
    Mixed {
        min: f64,
        max: f64,
    },
}

fn verdicts(
    m: &Measurement,
    threshold_small: f64,
    threshold_large: f64,
) -> Option<(Verdict, f64, bool)> {
    // Ohne Toleranz: Understanding 1.4.3 verlangt, das Verhältnis nicht zu
    // runden — 4,499:1 erreicht 4,5:1 nicht.
    let narrowly = |w: f64, s: f64| w < s;
    match *m {
        Measurement::Pairs {
            ref pairs,
            ref halo,
            large,
            ..
        } => {
            let s = if large {
                threshold_large
            } else {
                threshold_small
            };
            let values: Vec<f64> = pairs.iter().map(|(t, b)| t.contrast_ratio(*b)).collect();
            let min = values.iter().copied().fold(f64::INFINITY, f64::min);
            let max = values.iter().copied().fold(0.0, f64::max);
            // Ein Schatten in einer Farbe, gegen die der Text die Schwelle
            // erreicht, kann als Halo der Hintergrund der Glyphen sein.
            let rescued = pairs.iter().any(|(t, b)| {
                !narrowly(t.contrast_ratio(*b), s)
                    || halo
                        .iter()
                        .any(|h| !narrowly(t.contrast_ratio(h.composite_over(*b)), s))
            });
            let u = if !narrowly(min, s) {
                Verdict::Passes
            } else if !rescued {
                Verdict::Fails(max)
            } else {
                Verdict::Mixed { min, max }
            };
            Some((u, s, large))
        }
        Measurement::Value(w, large) => {
            let s = if large {
                threshold_large
            } else {
                threshold_small
            };
            Some((
                if narrowly(w, s) {
                    Verdict::Fails(w)
                } else {
                    Verdict::Passes
                },
                s,
                large,
            ))
        }
        Measurement::Span { median, p40, large } => {
            let s = if large {
                threshold_large
            } else {
                threshold_small
            };
            let u = if narrowly(median, s) {
                Verdict::Fails(median)
            } else if narrowly(p40, s) {
                Verdict::Borderline { median, p40 }
            } else {
                Verdict::Passes
            };
            Some((u, s, large))
        }
        Measurement::Undetermined(_) => None,
    }
}

fn borderline(
    id: &str,
    median: f64,
    p40: f64,
    threshold: f64,
    wcag: &str,
    locale: Locale,
    n: NodeId,
) -> Finding {
    let (median_s, p40_s, threshold_s) = (
        number(locale, median, 2),
        number(locale, p40, 2),
        number(locale, threshold, 1),
    );
    Finding::review(
        id,
        tr!(
            locale,
            "The text lies over an image or gradient. Over most of its box the contrast \
             reaches {median_s}:1, in darker or lighter parts only {p40_s}:1 \
             ({threshold_s}:1 required). Check it by hand.",
            "Der Text liegt über einem Bild oder Verlauf. Über den größten Teil seines Kastens \
             erreicht der Kontrast {median_s}:1, in helleren oder dunkleren Teilen nur \
             {p40_s}:1 (gefordert {threshold_s}:1). Von Hand prüfen."
        ),
    )
    .with_severity(Severity::Medium)
    .with_wcag([wcag])
    .with_evidence([
        Evidence::computed("contrast_ratio", format!("{median:.2}")),
        Evidence::computed("contrast_ratio_p40", format!("{p40:.2}")),
        Evidence::computed("required_ratio", format!("{threshold:.1}")),
    ])
    .at(at(n))
}

fn mixed(
    id: &str,
    (min, max): (f64, f64),
    threshold: f64,
    wcag: &str,
    locale: Locale,
    m: &Measurement,
    n: NodeId,
) -> Finding {
    let (min_s, max_s, threshold_s) = (
        number(locale, min, 2),
        number(locale, max, 2),
        number(locale, threshold, 1),
    );
    Finding::review(
        id,
        tr!(
            locale,
            "The text lies over a gradient, under partial opacity or has a text shadow. \
             Against the colours behind it the contrast ranges from {min_s}:1 to {max_s}:1 \
             ({threshold_s}:1 required). Check by hand where the text lies and whether a \
             shadow sets it off.{}",
            "Der Text liegt über einem Verlauf, unter teilweiser Deckkraft oder hat einen \
             Schatten. Gegen die Farben dahinter reicht der Kontrast von {min_s}:1 bis \
             {max_s}:1 (gefordert {threshold_s}:1). Von Hand prüfen, wo der Text liegt und \
             ob ein Schatten ihn abhebt.{}",
            opacity_note(locale, m)
        ),
    )
    .with_severity(Severity::Medium)
    .with_wcag([wcag])
    .with_evidence(
        [
            Evidence::computed("contrast_ratio_min", format!("{min:.2}")),
            Evidence::computed("contrast_ratio", format!("{max:.2}")),
            Evidence::computed("required_ratio", format!("{threshold:.1}")),
        ]
        .into_iter()
        .chain(opacity_evidence(m)),
    )
    .at(at(n))
}

fn symbols(id: &str, value: f64, threshold: f64, wcag: &str, locale: Locale, n: NodeId) -> Finding {
    let (value_s, threshold_s) = (number(locale, value, 2), number(locale, threshold, 1));
    Finding::review(
        id,
        tr!(
            locale,
            "The text consists only of punctuation and symbols and reaches {value_s}:1 \
             ({threshold_s}:1 required). If it expresses nothing in human language (a \
             separator, a decorative line), it is exempt; if it carries meaning (a rating, \
             an arrow that labels a control), it needs the contrast. Check by hand.",
            "Der Text besteht nur aus Satzzeichen und Symbolen und erreicht {value_s}:1 \
             (gefordert {threshold_s}:1). Sagt er nichts in menschlicher Sprache (ein \
             Trennzeichen, eine Zierlinie), ist er ausgenommen; trägt er Bedeutung (eine \
             Bewertung, ein Pfeil als Beschriftung), braucht er den Kontrast. Von Hand prüfen."
        ),
    )
    .with_severity(Severity::Medium)
    .with_wcag([wcag])
    .with_evidence(evidences(value, threshold))
    .at(at(n))
}

/// Der Text steht in einer Illustration: Das nächste Element mit
/// `aria-hidden="true"` ist ein `<svg>` oder liegt in einem (casoon/barrierlab#262).
/// Ob die Schrift dort reine Dekoration ist, zeigt der Baum nicht.
fn in_hidden_svg<'a, N: Node<'a>>(n: N) -> bool {
    std::iter::once(n)
        .chain(ancestors(n))
        .find(|a| a.attr("aria-hidden").is_some_and(|v| v.trim() == "true"))
        .is_some_and(|h| {
            std::iter::once(h)
                .chain(ancestors(h))
                .any(|a| a.local_name() == "svg")
        })
}

fn illustration(value: f64, threshold: f64, locale: Locale, m: &Measurement, n: NodeId) -> Finding {
    let (value_s, threshold_s) = (number(locale, value, 2), number(locale, threshold, 1));
    Finding::review(
        "contrast/text-undetermined",
        tr!(
            locale,
            "The text lies inside an aria-hidden illustration (svg) and reaches {value_s}:1 \
             ({threshold_s}:1 required). If it is purely decorative, it is exempt; if it \
             carries information, it needs the contrast. Check by hand.{}",
            "Der Text liegt in einer aria-hidden-Illustration (svg) und erreicht {value_s}:1 \
             (gefordert {threshold_s}:1). Ist er reine Dekoration, ist er ausgenommen; trägt \
             er Information, braucht er den Kontrast. Von Hand prüfen.{}",
            opacity_note(locale, m)
        ),
    )
    .with_severity(Severity::Medium)
    .with_wcag(["1.4.3"])
    .with_evidence(
        evidences(value, threshold)
            .into_iter()
            .chain(opacity_evidence(m)),
    )
    .at(at(n))
}

/// Ob am Text oder einem Vorfahren beim Messen noch eine endliche Animation
/// lief: Farben und Deckkraft sind dann nicht die endgültigen (auditmysite#706).
fn animating<'d, D: Rendering>(doc: &'d D, n: D::N<'d>) -> bool {
    doc.layout(n).and_then(|l| l.animating) == Some(true)
}

/// Die Deckkraft eines Textes unter `aria-hidden="true"`, wenn sie unter 1
/// liegt, etwa eine abgedunkelte Karussellfolie (casoon/barrierlab#363). Der
/// gemessene Zustand ist dann womöglich nicht der, in dem der Text gezeigt
/// wird. Eine Ausnahme von 1.4.3 ist das nicht: ohne eines von beidem wird
/// geurteilt.
fn dimmed_while_hidden<'a, N: Node<'a>>(n: N, m: &Measurement) -> Option<f64> {
    let (opacity, _) = opacity_of(m)?;
    let hidden = std::iter::once(n)
        .chain(ancestors(n))
        .any(|a| a.attr("aria-hidden").is_some_and(|v| v.trim() == "true"));
    (hidden && opacity < 1.0).then_some(opacity)
}

fn dimmed(
    id: &str,
    value: f64,
    threshold: f64,
    opacity: f64,
    wcag: &str,
    locale: Locale,
    n: NodeId,
) -> Finding {
    let (value_s, threshold_s) = (number(locale, value, 2), number(locale, threshold, 1));
    let opacity_s = number(locale, opacity, 2);
    Finding::untested(
        id,
        tr!(
            locale,
            "The text is inside an aria-hidden subtree and was measured at opacity \
             {opacity_s}: {value_s}:1 ({threshold_s}:1 required). This may be an inactive or \
             transient state, such as a dimmed carousel slide; its contrast was not judged. \
             Check it by hand in the state in which it is presented.",
            "Der Text liegt in einem aria-hidden-Teilbaum und wurde bei Deckkraft \
             {opacity_s} gemessen: {value_s}:1 (gefordert {threshold_s}:1). Das kann ein \
             inaktiver oder vorübergehender Zustand sein, etwa eine abgedunkelte \
             Karussellfolie; sein Kontrast wurde nicht beurteilt. Von Hand in dem Zustand \
             prüfen, in dem er gezeigt wird."
        ),
    )
    .with_severity(Severity::Medium)
    .with_wcag([wcag])
    .with_evidence(
        evidences(value, threshold)
            .into_iter()
            .chain([Evidence::computed("opacity", format!("{opacity:.2}"))]),
    )
    .at(at(n))
}

/// 1.4.3 (AA): 4,5:1, bei großem Text 3:1.
///
/// Ein Text, der beim Messen noch animiert, bleibt ungemessen und wird als
/// Prüfhinweis gemeldet: Ein Bild mitten in einer Blende ist nicht der
/// Zustand, den der Nutzer danach sieht.
fn text_contrast<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let labels = disabled_labels(doc);
    let mut coverage = Coverage::default();
    for n in elements(doc) {
        let Some(measurement) = measure(doc, n, &labels) else {
            continue;
        };
        coverage.add(&measurement);
        if animating(doc, n) {
            out.push(
                Finding::untested(
                    "contrast/text-undetermined",
                    pick!(
                        locale,
                        "The text was still animating when measured; its contrast was not \
                         judged. Check it by hand once the animation is over.",
                        "Der Text war beim Messen noch in Bewegung; sein Kontrast wurde nicht \
                         beurteilt. Nach dem Ende der Animation von Hand prüfen.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.4.3"])
                .at(at(n.id())),
            );
            continue;
        }
        if let Measurement::Undetermined(reason) = measurement {
            // Rule 3: Nicht prüfbar ist nicht bestanden.
            out.push(
                Finding::untested(
                    "contrast/text-undetermined",
                    match reason {
                        Reason::Color => pick!(
                            locale,
                            "The contrast cannot be determined automatically — the host could \
                             not resolve the foreground or background colour. Check it by hand.",
                            "Der Kontrast ist automatisiert nicht bestimmbar — der Host konnte \
                             Vorder- oder Hintergrundfarbe nicht auflösen. Von Hand prüfen.",
                        ),
                        Reason::Covered => pick!(
                            locale,
                            "A fixed or sticky element covers this text, so its contrast cannot \
                             be determined. Check it by hand with the overlay closed.",
                            "Ein fixiertes oder klebendes Element überdeckt diesen Text, sein \
                             Kontrast ist so nicht bestimmbar. Mit geschlossener Überlagerung von \
                             Hand prüfen.",
                        ),
                    },
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.4.3"])
                .at(at(n.id())),
            );
            continue;
        }
        let Some((verdict, threshold, large)) = verdicts(&measurement, 4.5, 3.0) else {
            continue;
        };
        match verdict {
            Verdict::Passes => {}
            Verdict::Fails(value) if symbols_only(n) => out.push(symbols(
                "contrast/text-undetermined",
                value,
                threshold,
                "1.4.3",
                locale,
                n.id(),
            )),
            Verdict::Fails(value) if in_hidden_svg(n) => {
                out.push(illustration(value, threshold, locale, &measurement, n.id()));
            }
            Verdict::Fails(value) => out.push(match dimmed_while_hidden(n, &measurement) {
                Some(opacity) => dimmed(
                    "contrast/text-undetermined",
                    value,
                    threshold,
                    opacity,
                    "1.4.3",
                    locale,
                    n.id(),
                ),
                None => Finding::fail(
                    "contrast/text-insufficient",
                    tr!(
                        locale,
                        "The text reaches a contrast ratio of {}:1; \
                         {}:1 is required for {}.{}",
                        "Der Text erreicht ein Kontrastverhältnis von {}:1, \
                         gefordert sind {}:1 für {}.{}",
                        number(locale, value, 2),
                        number(locale, threshold, 1),
                        text_kind(locale, large),
                        opacity_note(locale, &measurement)
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["1.4.3"])
                .with_evidence(
                    evidences(value, threshold)
                        .into_iter()
                        .chain(opacity_evidence(&measurement)),
                )
                .at(at(n.id())),
            }),
            Verdict::Borderline { median, p40 } => out.push(borderline(
                "contrast/text-undetermined",
                median,
                p40,
                threshold,
                "1.4.3",
                locale,
                n.id(),
            )),
            Verdict::Mixed { min, max } => out.push(mixed(
                "contrast/text-undetermined",
                (min, max),
                threshold,
                "1.4.3",
                locale,
                &measurement,
                n.id(),
            )),
        }
    }
    coverage.note("contrast/text-insufficient", locale, out);
}

/// Ob es Text zu beurteilen gab und ob wenigstens ein Farbpaar bestimmbar war.
#[derive(Default)]
struct Coverage {
    text: bool,
    judged: bool,
}

impl Coverage {
    fn add(&mut self, measurement: &Measurement) {
        self.text = true;
        self.judged |= !matches!(measurement, Measurement::Undetermined(_));
    }

    /// Text da, aber kein einziges Paar bestimmbar (etwa ohne Stylesheets):
    /// nicht gelaufen, nicht „ohne Befund".
    fn note(&self, id: &str, locale: Locale, out: &mut Vec<Finding>) {
        if self.text && !self.judged {
            out.push(not_run::note(
                id,
                pick!(
                    locale,
                    "The contrast of no text could be determined; text contrast was not checked.",
                    "Der Kontrast keines Textes war bestimmbar; der Textkontrast wurde nicht \
                     geprüft.",
                ),
            ));
        }
    }
}

/// 1.4.6 (AAA): 7:1, bei großem Text 4,5:1. Gemeldet wird nur, was AA
/// besteht — was schon 1.4.3 verfehlt oder dort offen ist, steht dort und
/// nicht doppelt. Ein noch animierender Text ist unter 1.4.3 offen.
fn text_contrast_enhanced<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let labels = disabled_labels(doc);
    let mut coverage = Coverage::default();
    for n in elements(doc) {
        let Some(measurement) = measure(doc, n, &labels) else {
            continue;
        };
        coverage.add(&measurement);
        if animating(doc, n) {
            continue;
        }
        let Some((verdict, aaa, large)) = verdicts(&measurement, 7.0, 4.5) else {
            continue;
        };
        // Offen unter AA, aber jedes Paar verfehlt AAA: Das ist eine eigene,
        // sichere Aussage.
        let aa_open_aaa_fails = matches!(
            (verdicts(&measurement, 4.5, 3.0), &verdict),
            (Some((Verdict::Mixed { .. }, _, _)), Verdict::Fails(_))
        );
        if !aa_open_aaa_fails
            && !matches!(
                verdicts(&measurement, 4.5, 3.0),
                Some((Verdict::Passes, _, _))
            )
        {
            continue;
        }
        match verdict {
            Verdict::Passes => {}
            Verdict::Fails(value) if symbols_only(n) => out.push(symbols(
                "contrast/text-enhanced",
                value,
                aaa,
                "1.4.6",
                locale,
                n.id(),
            )),
            Verdict::Fails(value) => out.push(match dimmed_while_hidden(n, &measurement) {
                Some(opacity) => dimmed(
                    "contrast/text-enhanced",
                    value,
                    aaa,
                    opacity,
                    "1.4.6",
                    locale,
                    n.id(),
                ),
                None => Finding::fail(
                    "contrast/text-enhanced",
                    tr!(
                        locale,
                        "The text reaches {}:1; enhanced contrast (AAA) requires \
                         {}:1 for {}.",
                        "Der Text erreicht {}:1; erhöhter Kontrast (AAA) verlangt \
                         {}:1 für {}.",
                        number(locale, value, 2),
                        number(locale, aaa, 1),
                        text_kind(locale, large)
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.4.6"])
                .with_evidence(evidences(value, aaa))
                .at(at(n.id())),
            }),
            Verdict::Borderline { median, p40 } => out.push(borderline(
                "contrast/text-enhanced",
                median,
                p40,
                aaa,
                "1.4.6",
                locale,
                n.id(),
            )),
            Verdict::Mixed { min, max } => out.push(mixed(
                "contrast/text-enhanced",
                (min, max),
                aaa,
                "1.4.6",
                locale,
                &measurement,
                n.id(),
            )),
        }
    }
    coverage.note("contrast/text-enhanced", locale, out);
}

/// Ob das Element ein Kontrollkästchen, Optionsfeld, Schalter oder
/// Schieberegler ist — die Bedienelemente, deren Grenze 1.4.11 betrifft und
/// die Autoren mit `appearance: none` gern selbst zeichnen.
fn is_select_element<'a, N: Node<'a>>(n: N) -> bool {
    let ty = n
        .attr("type")
        .map(|t| t.trim().to_ascii_lowercase())
        .unwrap_or_default();
    (n.is_element("input") && matches!(ty.as_str(), "checkbox" | "radio" | "range"))
        || matches!(n.attr("role"), Some("checkbox" | "radio" | "switch"))
}

/// 1.4.11: Die Grenze eines selbst gezeichneten Bedienelements braucht 3:1
/// gegenüber dem Hintergrund, auf dem es steht.
///
/// Nur `appearance: none`: Ein natives Element zeichnet der Browser, sein
/// Kontrast steht in keinem berechneten Stil. Die Grenze ist der obere
/// Rahmen, wenn er gezeichnet wird, sonst die eigene Fläche. Ist beides
/// durchsichtig, gibt es keine Grenze zu messen. Kein Hintergrund am
/// Elternelement heißt `UNTESTED`, nicht ein Vergleich gegen Weiß.
fn control_contrast<D: Rendering>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    // Ohne berechnetes `appearance` weiß die Regel auf keiner Seite, welches
    // Bedienelement der Autor selbst zeichnet: nicht gelaufen, nicht
    // „gelaufen ohne Befund" (casoon/barrierlab#291).
    let has_appearance = elements(doc).any(|n| {
        doc.computed_style(n)
            .is_some_and(|s| s.appearance.is_some())
    });
    if !has_appearance {
        let reason = pick!(
            locale,
            "The host provides no computed appearance; whether custom-drawn controls reach \
             3:1 against their background was not checked.",
            "Der Host liefert kein berechnetes appearance; ob selbst gezeichnete \
             Bedienelemente 3:1 gegenüber ihrem Hintergrund erreichen, wurde nicht geprüft.",
        );
        for id in [
            "contrast/control-insufficient",
            "contrast/control-undetermined",
        ] {
            out.push(not_run::note(id, reason));
        }
        return;
    }
    for n in elements(doc) {
        if !is_select_element(n) || inactive(n) || doc.bounds(n).is_some_and(|b| b.is_empty()) {
            continue;
        }
        let Some(style) = doc.computed_style(n) else {
            continue;
        };
        if !is_rendered(&style) || style.appearance.as_deref() != Some("none") {
            continue;
        }
        // `opacity: 0` (auch von einem Vorfahren): Das Bedienelement malt
        // nichts, sichtbar ist sein Stellvertreter, etwa das Label daneben.
        if doc
            .color_pairs(n)
            .and_then(|p| p.opacity)
            .is_some_and(|o| o <= 0.0)
        {
            continue;
        }
        let frame = style.border_top_width_px.is_some_and(|w| w > 0.0)
            && !matches!(style.border_top_style.as_deref(), Some("none" | "hidden"));
        let limit = if frame {
            style.border_top_color
        } else {
            style.own_background_color
        };
        // Durchsichtig heißt: keine Grenze zu messen. Unbekannt heißt: offen.
        if limit.is_some_and(|c| c.a == 0) {
            continue;
        }
        let back = n
            .parent()
            .and_then(|p| doc.computed_style(p))
            .and_then(|s| s.background_color);
        let (Some(limit), Some(back)) = (limit, back) else {
            out.push(
                Finding::untested(
                    "contrast/control-undetermined",
                    pick!(
                        locale,
                        "The contrast of this custom control cannot be determined — the host \
                         could not resolve its boundary or the background behind it. Check it \
                         by hand.",
                        "Der Kontrast dieses selbst gezeichneten Bedienelements ist nicht \
                         bestimmbar — der Host konnte seine Grenze oder den Hintergrund dahinter \
                         nicht auflösen. Von Hand prüfen.",
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["1.4.11"])
                .at(at(n.id())),
            );
            continue;
        };
        let value = limit.composite_over(back).contrast_ratio(back);
        if value >= 3.0 {
            continue;
        }
        out.push(
            Finding::fail(
                "contrast/control-insufficient",
                tr!(
                    locale,
                    "The boundary of this custom control reaches {}:1 against its \
                     background; 3:1 is required.",
                    "Die Grenze dieses selbst gezeichneten Bedienelements erreicht {}:1 \
                     gegenüber ihrem Hintergrund, gefordert sind 3:1.",
                    number(locale, value, 2),
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["1.4.11"])
            .with_evidence(evidences(value, 3.0))
            .at(at(n.id())),
        );
    }
}

const CONTRAST_CONTROL: Meta = Meta {
    ids: &[
        "contrast/control-insufficient",
        "contrast/control-undetermined",
    ],
    tier: Tier::Rendering,
    scope: Scope::Rendered,
    wcag: &["1.4.11"],
    primary_wcag: Some("1.4.11"),
    severity: Severity::Medium,
    help: "A custom-drawn checkbox, radio button, switch or slider (appearance: none) needs \
           a boundary with a contrast ratio of at least 3:1 against its background.",
    help_de: de_text!(
        "Ein selbst gezeichnetes Kontrollkästchen, Optionsfeld, Schalter oder \
              Schieberegler (appearance: none) braucht eine Grenze mit mindestens 3:1 \
              gegenüber seinem Hintergrund."
    ),
};

const CONTRAST: Meta = Meta {
    ids: &["contrast/text-insufficient", "contrast/text-undetermined"],
    tier: Tier::Rendering,
    scope: Scope::Rendered,
    wcag: &["1.4.3"],
    primary_wcag: Some("1.4.3"),
    severity: Severity::High,
    help: "Text needs a contrast ratio against its background of at least 4.5:1, \
           or 3:1 for large text. Large text starts at 18 pt, or 14 pt when bold.",
    help_de: de_text!(
        "Text braucht gegenüber seinem Hintergrund ein Kontrastverhältnis von \
              mindestens 4,5:1, bei großem Text 3:1. Großer Text ist ab 18 pt, bei \
              fettem Schnitt ab 14 pt."
    ),
};

const CONTRAST_ENHANCED: Meta = Meta {
    ids: &["contrast/text-enhanced"],
    tier: Tier::Rendering,
    scope: Scope::Rendered,
    wcag: &["1.4.6"],
    primary_wcag: Some("1.4.6"),
    severity: Severity::Medium,
    help: "Enhanced contrast (AAA): at least 7:1, or 4.5:1 for large text.",
    help_de: de_text!("Erhöhter Kontrast (AAA): mindestens 7:1, bei großem Text 4,5:1."),
};

pub(crate) const METAS: &[Meta] = &[
    CONTRAST,
    CONTRAST_ENHANCED,
    CONTRAST_CONTROL,
    heuristics::METAS[0],
    heuristics::METAS[1],
    heuristics::METAS[2],
    heuristics::METAS[3],
    heuristics::METAS[4],
    heuristics::METAS[5],
    heuristics::METAS[6],
    heuristics::METAS[7],
    heuristics::METAS[8],
    presentation::METAS[0],
    presentation::METAS[1],
    presentation::METAS[2],
    presentation::METAS[3],
    probes::METAS[0],
    probes::METAS[1],
    probes::METAS[2],
    probes::METAS[3],
    probes::METAS[4],
    probes::METAS[5],
    probes::METAS[6],
    probes::METAS[7],
];

/// Drei eigene Regeln, dazu die Heuristiken, die Darstellungsregeln und die
/// Regeln über Messungen des Hosts.
const _: () = assert!(
    METAS.len() == 3 + heuristics::METAS.len() + presentation::METAS.len() + probes::METAS.len()
);

pub(crate) const RUN_METAS: [crate::registry::RunMeta; 24] = crate::registry::run_metas(METAS);

pub(crate) fn functions<D: Rendering>() -> impl Iterator<Item = fn(&D, Locale, &mut Vec<Finding>)> {
    [
        text_contrast as fn(&D, Locale, &mut Vec<Finding>),
        text_contrast_enhanced,
        control_contrast,
    ]
    .into_iter()
    .chain(heuristics::functions::<D>())
    .chain(presentation::functions::<D>())
    .chain(probes::functions::<D>())
}

pub(crate) fn rules<D: Rendering>() -> Vec<RenderingRule<D>> {
    METAS
        .iter()
        .zip(functions::<D>())
        .map(|(meta, run)| RenderingRule { meta: *meta, run })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: Color = Color {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    const WHITE: Color = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    #[test]
    fn ratio_black_on_white_is_21() {
        assert!((BLACK.contrast_ratio(WHITE) - 21.0).abs() < 0.01);
    }

    #[test]
    fn ratio_is_symmetric() {
        assert!((BLACK.contrast_ratio(WHITE) - WHITE.contrast_ratio(BLACK)).abs() < 1e-9);
    }

    #[test]
    fn same_color_yields_one() {
        assert!((WHITE.contrast_ratio(WHITE) - 1.0).abs() < 1e-9);
    }

    /// Die Referenzwerte stammen aus WCAG 1.4.3: #767676 ist die dunkelste
    /// Graustufe, die auf Weiß noch 4,5:1 erreicht.
    #[test]
    fn edge_case_767676_on_white_passes_narrowly() {
        let gray = Color {
            r: 0x76,
            g: 0x76,
            b: 0x76,
            a: 255,
        };
        let v = gray.contrast_ratio(WHITE);
        assert!(v >= 4.5, "{v} sollte 4,5 erreichen");
        assert!(v < 4.6, "{v} sollte knapp darüber liegen");
    }

    #[test]
    fn semi_transparent_black_on_white_becomes_gray() {
        let half = Color {
            r: 0,
            g: 0,
            b: 0,
            a: 128,
        };
        let mixed = half.composite_over(WHITE);
        assert_eq!(mixed.a, 255);
        assert_eq!(mixed.r, 127);
    }

    #[test]
    fn large_text_from_24px_or_bold_from_18_66px() {
        let style = |px: f32, w: u16| ComputedStyle {
            color: None,
            background_color: None,
            font_size_px: Some(px),
            font_weight: Some(w),
            display: None,
            visibility: None,
            ..Default::default()
        };
        assert!(is_large_text(&style(24.0, 400), None));
        assert!(!is_large_text(&style(23.0, 400), None));
        assert!(is_large_text(&style(19.0, 700), None));
        assert!(!is_large_text(&style(19.0, 400), None));
    }

    #[test]
    fn lower_bound_decides_only_without_exact_size() {
        let style = |px: Option<f32>, w: u16| ComputedStyle {
            font_size_px: px,
            font_weight: Some(w),
            ..Default::default()
        };
        assert!(is_large_text(&style(None, 600), Some(26.35)));
        assert!(is_large_text(&style(None, 700), Some(19.0)));
        assert!(!is_large_text(&style(None, 400), Some(19.0)));
        assert!(!is_large_text(&style(None, 400), None));
        // The exact size wins over a bound.
        assert!(!is_large_text(&style(Some(20.0), 400), Some(30.0)));
    }
}
