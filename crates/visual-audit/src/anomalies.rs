//! Deterministische visuelle Anomalien auf dem Screenshot.
//!
//! Alles hier ist Heuristik ohne harte Normverletzung und meldet deshalb
//! ausnahmslos `Outcome::Review`.

use std::collections::BTreeMap;

use a11y_dom::Color;
use a11y_report::{Evidence, Finding, Location, Severity};

use crate::geometry::{rect_ok, rect_str};
use crate::locale::{Locale, tr};
use crate::model::VisualSnapshot;
use crate::pixels::{Pixels, WHITE, dist2, max_channel_diff, stride};
use crate::run::Applic;

/// Obergrenze der Proben je Bild bzw. Box.
const MAX_SAMPLES: u64 = 65_536;
const BOX_SAMPLES: u64 = 4_096;
/// Größter Kanalunterschied, der noch als „dieselbe Farbe“ gilt (Rauschen,
/// verlustbehaftete Kompression, Farbverwaltung).
const SAME_TOLERANCE: u8 = 3;
/// Anteil gleichfarbiger Proben, ab dem der Viewport als leer gilt.
const BLANK_RATIO: f64 = 0.98;
/// Kleinste Seitenlänge (CSS-px), ab der eine Bildbox beurteilt wird.
const MIN_IMAGE_SIDE: f32 = 32.0;
/// Spannweite je Kanal, bis zu der ein Bild als einfarbig gilt.
const MONOCHROME_SPREAD: u8 = 2;
/// Anteil der Box im Bild, ab dem sie beurteilt wird.
const MIN_VISIBLE: f64 = 0.5;

fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn rgb(c: Color) -> Color {
    Color { a: 255, ..c }
}

/// `visual/blank-viewport`: über 98 % des Bilds in nahezu derselben Farbe —
/// und in keiner Text- oder Bildbox etwas anderes. Die zweite Bedingung
/// schützt eine schlichte, aber richtige Seite (eine Überschrift auf weißem
/// Grund), deren Inhalt wenig Fläche belegt.
pub(crate) fn blank_viewport(
    s: &VisualSnapshot<'_>,
    p: &Pixels<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let (w, h) = (p.view.width, p.view.height);
    let step = stride(u64::from(w) * u64::from(h), MAX_SAMPLES);
    let mut histogram: BTreeMap<[u8; 3], u32> = BTreeMap::new();
    let mut total = 0u32;
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let c = p.at(x, y);
            *histogram.entry([c.r, c.g, c.b]).or_insert(0) += 1;
            total += 1;
        }
    }
    // Häufigste Farbe; bei Gleichstand die kleinste (BTreeMap-Reihenfolge).
    let mut reference = [255u8, 255, 255];
    let mut best = 0u32;
    for (c, n) in &histogram {
        if *n > best {
            best = *n;
            reference = *c;
        }
    }
    let reference = Color {
        r: reference[0],
        g: reference[1],
        b: reference[2],
        a: 255,
    };
    let same: u32 = histogram
        .iter()
        .filter(|(c, _)| {
            let col = Color {
                r: c[0],
                g: c[1],
                b: c[2],
                a: 255,
            };
            max_channel_diff(col, reference) <= SAME_TOLERANCE
        })
        .map(|(_, n)| *n)
        .sum();
    let ratio = f64::from(same) / f64::from(total);
    if ratio <= BLANK_RATIO {
        return Applic::Ran;
    }

    let mut content_boxes = 0usize;
    for b in s
        .boxes
        .iter()
        .filter(|b| (b.is_text || b.is_image) && rect_ok(&b.rect))
    {
        let Some(r) = p.region(b.rect) else { continue };
        content_boxes += 1;
        let st = stride(u64::from(r.width) * u64::from(r.height), BOX_SAMPLES);
        for y in (r.y..r.y + r.height).step_by(st as usize) {
            for x in (r.x..r.x + r.width).step_by(st as usize) {
                if max_channel_diff(p.at(x, y), reference) > SAME_TOLERANCE {
                    return Applic::Ran; // dort ist etwas gezeichnet
                }
            }
        }
    }

    out.push(
        Finding::best_practice(
            "visual/blank-viewport",
            tr!(
                locale,
                "{:.1}% of the viewport is one colour ({}); the page may not have rendered.",
                "{:.1} % des Viewports haben eine einzige Farbe ({}); die Seite ist \
                 womöglich nicht gerendert.",
                ratio * 100.0,
                hex(reference)
            ),
        )
        .with_severity(Severity::Medium)
        .with_evidence([
            Evidence::computed("dominant_color", hex(reference)),
            Evidence::computed("uniform_ratio", format!("{ratio:.3}")),
            Evidence::computed("content_boxes_checked", content_boxes.to_string()),
        ]),
    );
    Applic::Ran
}

/// `visual/broken-image-box`: eine Bildbox ab 32 × 32 CSS-px, deren Pixel
/// (Alpha gegen Weiß) in jedem Kanal höchstens 2 Stufen auseinanderliegen.
/// Echte einfarbige Bilder (Platzhalter) lösen das ebenfalls aus; daher
/// `Review`. Boxen, die weniger als zur Hälfte im Bild liegen, werden nicht
/// beurteilt.
pub(crate) fn broken_image_box(
    s: &VisualSnapshot<'_>,
    p: &Pixels<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let images: Vec<_> = s
        .boxes
        .iter()
        .filter(|b| b.is_image && rect_ok(&b.rect))
        .collect();
    if images.is_empty() {
        return Applic::NotApplicable(tr!(locale, "no image boxes", "keine Bildboxen"));
    }
    for b in images {
        if b.rect.width < MIN_IMAGE_SIDE
            || b.rect.height < MIN_IMAGE_SIDE
            || p.visible_fraction(b.rect) < MIN_VISIBLE
        {
            continue;
        }
        let Some(r) = p.region(b.rect) else { continue };
        let st = stride(u64::from(r.width) * u64::from(r.height), BOX_SAMPLES);
        let (mut lo, mut hi) = ([255u8; 3], [0u8; 3]);
        for y in (r.y..r.y + r.height).step_by(st as usize) {
            for x in (r.x..r.x + r.width).step_by(st as usize) {
                let c = p.at(x, y);
                for (k, v) in [c.r, c.g, c.b].into_iter().enumerate() {
                    lo[k] = lo[k].min(v);
                    hi[k] = hi[k].max(v);
                }
            }
        }
        let spread = (0..3).map(|k| hi[k] - lo[k]).max().unwrap_or(0);
        if spread > MONOCHROME_SPREAD {
            continue;
        }
        let colour = Color {
            r: lo[0],
            g: lo[1],
            b: lo[2],
            a: 255,
        };
        out.push(
            Finding::best_practice(
                "visual/broken-image-box",
                tr!(
                    locale,
                    "The image {} ({:.0} × {:.0}px) rendered as one flat colour ({}); it may be \
                     broken or empty.",
                    "Das Bild {} ({:.0} × {:.0}px) wurde in einer einzigen Farbe gerendert \
                     ({}); es ist womöglich defekt oder leer.",
                    b.node_id,
                    b.rect.width,
                    b.rect.height,
                    hex(colour)
                ),
            )
            .with_severity(Severity::Medium)
            .at(Location::node(b.node_id.clone()))
            .with_evidence([
                Evidence::computed("node", b.node_id.clone()),
                Evidence::computed("color", hex(colour)),
                Evidence::computed("channel_spread", spread.to_string()),
                Evidence::computed("rect", rect_str(&b.rect)),
            ]),
        );
    }
    Applic::Ran
}

/// Zeilen oder Spalten, die an einer Kante der Textbox liegen.
struct Edge {
    name: &'static str,
    /// Pixel an der Kante, `(x, y)`.
    pixels: Vec<(u32, u32)>,
}

/// `visual/text-edge-clip`: Eine Textbox, die ihren Überlauf beschneidet
/// (`overflow_clips`), hat unmittelbar an der rechten oder unteren Kante noch
/// Glyphenpixel — der Text läuft dort weiter und wird abgeschnitten.
///
/// Ein Pixel zählt als Tinte, wenn es mehr als halb so weit vom Untergrund
/// (häufigste Farbe im Inneren) entfernt ist wie die Textfarbe. Der Streifen
/// ist `round(dpr)` Gerätepixel breit. Liegt Tinte auf mindestens 3 % und
/// unter 90 % des Streifens, gilt die Kante als angeschnitten; eine
/// durchgehende Linie (90 % und mehr) ist ein Rand oder eine Linie, kein
/// Glyphenanschnitt. Nur linke/obere Kanten bleiben ungeprüft: Dort beginnt
/// Text regulär am Rand. Ohne `text_color`, bei weniger als 8 Gerätepixeln
/// Kantenlänge oder wenn die Box nicht ganz im Bild liegt, wird nicht beurteilt.
pub(crate) fn text_edge_clip(
    s: &VisualSnapshot<'_>,
    p: &Pixels<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let candidates: Vec<_> = s
        .boxes
        .iter()
        .filter(|b| b.is_text && b.overflow_clips && rect_ok(&b.rect))
        .collect();
    if candidates.is_empty() {
        return Applic::NotApplicable(tr!(
            locale,
            "no text box clips its overflow",
            "keine Textbox beschneidet ihren Überlauf"
        ));
    }
    let strip = (p.dpr.round() as u32).max(1);
    for b in candidates {
        let Some(text) = b.text_color.map(|c| rgb(c.composite_over(WHITE))) else {
            continue;
        };
        if p.visible_fraction(b.rect) < 0.999 {
            continue;
        }
        let Some(r) = p.region(b.rect) else { continue };
        if r.width < 8 || r.height < 8 {
            continue;
        }
        // Untergrund: häufigste Farbe im Inneren, ohne Kantenstreifen.
        let inset = 2 * strip;
        if r.width <= 2 * inset || r.height <= 2 * inset {
            continue;
        }
        let (ix, iy) = (r.x + inset, r.y + inset);
        let (iw, ih) = (r.width - 2 * inset, r.height - 2 * inset);
        let st = stride(u64::from(iw) * u64::from(ih), BOX_SAMPLES);
        let mut histogram: BTreeMap<[u8; 3], u32> = BTreeMap::new();
        for y in (iy..iy + ih).step_by(st as usize) {
            for x in (ix..ix + iw).step_by(st as usize) {
                let c = p.at(x, y);
                *histogram.entry([c.r, c.g, c.b]).or_insert(0) += 1;
            }
        }
        let mut bg = [255u8; 3];
        let mut best = 0u32;
        for (c, n) in &histogram {
            if *n > best {
                best = *n;
                bg = *c;
            }
        }
        let bg = Color {
            r: bg[0],
            g: bg[1],
            b: bg[2],
            a: 255,
        };
        let span = dist2(text, bg);
        if span < 60 * 60 {
            continue; // Text und Untergrund zu ähnlich, um Tinte zu erkennen
        }
        let edges = [
            Edge {
                name: "right",
                pixels: (r.y..r.y + r.height)
                    .flat_map(|y| (r.x + r.width - strip..r.x + r.width).map(move |x| (x, y)))
                    .collect(),
            },
            Edge {
                name: "bottom",
                pixels: (r.y + r.height - strip..r.y + r.height)
                    .flat_map(|y| (r.x..r.x + r.width).map(move |x| (x, y)))
                    .collect(),
            },
        ];
        for edge in edges {
            let total = edge.pixels.len();
            let ink = edge
                .pixels
                .iter()
                .filter(|(x, y)| dist2(p.at(*x, *y), bg) * 4 > span)
                .count();
            let fraction = ink as f64 / total as f64;
            if ink < 2 || !(0.03..0.9).contains(&fraction) {
                continue;
            }
            out.push(
                Finding::review(
                    "visual/text-edge-clip",
                    tr!(
                        locale,
                        "The text {} has glyph pixels at its {} clip edge; it may be cut off.",
                        "Der Text {} hat Glyphenpixel an der {} Beschneidungskante; er ist \
                         womöglich abgeschnitten.",
                        b.node_id,
                        match edge.name {
                            "right" => tr!(locale, "right", "rechten"),
                            _ => tr!(locale, "bottom", "unteren"),
                        }
                    ),
                )
                .with_severity(Severity::Medium)
                .at(Location::node(b.node_id.clone()))
                .with_evidence([
                    Evidence::computed("node", b.node_id.clone()),
                    Evidence::computed("edge", edge.name),
                    Evidence::computed("ink_fraction", format!("{fraction:.2}")),
                    Evidence::computed("background", hex(bg)),
                    Evidence::computed("rect", rect_str(&b.rect)),
                ]),
            );
        }
    }
    Applic::Ran
}
