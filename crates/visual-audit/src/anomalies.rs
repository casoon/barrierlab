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
use crate::pixels::{Pixels, max_channel_diff, stride};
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
    let mut coarse: BTreeMap<[u8; 3], u32> = BTreeMap::new();
    let mut total = 0u32;
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let c = p.at(x, y);
            *histogram.entry([c.r, c.g, c.b]).or_insert(0) += 1;
            *coarse.entry([c.r >> 2, c.g >> 2, c.b >> 2]).or_insert(0) += 1;
            total += 1;
        }
    }
    // Referenzfarbton aus drei Kandidaten wählen: häufigste exakte Farbe,
    // häufigste Farbe in der dichtesten groben Nachbarschaft (`c >> 2`) sowie
    // deren gewichtetes Mittel über benachbarte Grobbins (±1). So überstimmt
    // ein kleiner einfarbiger Spinner keinen geditherten Hintergrund, und
    // Bin-Grenzen zerreißen keinen nahezu einfarbigen Verlauf.
    let mut exact_mode = [255u8, 255, 255];
    let mut exact_best = 0u32;
    for (c, n) in &histogram {
        if *n > exact_best {
            exact_best = *n;
            exact_mode = *c;
        }
    }
    let mut best_bin = [63u8, 63, 63];
    let mut best_bin_count = 0u32;
    for (bin, n) in &coarse {
        if *n > best_bin_count {
            best_bin_count = *n;
            best_bin = *bin;
        }
    }
    let mut coarse_mode = [255u8, 255, 255];
    let mut coarse_best = 0u32;
    let mut mean_sum = [0u64; 3];
    let mut mean_weight = 0u64;
    for (c, n) in &histogram {
        let bin = [c[0] >> 2, c[1] >> 2, c[2] >> 2];
        if bin == best_bin && *n > coarse_best {
            coarse_best = *n;
            coarse_mode = *c;
        }
        if bin[0].abs_diff(best_bin[0]) <= 1
            && bin[1].abs_diff(best_bin[1]) <= 1
            && bin[2].abs_diff(best_bin[2]) <= 1
        {
            let w = u64::from(*n);
            mean_sum[0] += u64::from(c[0]) * w;
            mean_sum[1] += u64::from(c[1]) * w;
            mean_sum[2] += u64::from(c[2]) * w;
            mean_weight += w;
        }
    }
    let neighborhood_mean = match std::num::NonZeroU64::new(mean_weight) {
        Some(w) => {
            let half = w.get() / 2;
            [
                ((mean_sum[0] + half) / w) as u8,
                ((mean_sum[1] + half) / w) as u8,
                ((mean_sum[2] + half) / w) as u8,
            ]
        }
        None => exact_mode,
    };

    let mut candidates = Vec::with_capacity(3);
    for c in [exact_mode, coarse_mode, neighborhood_mean] {
        if !candidates.contains(&c) {
            candidates.push(c);
        }
    }

    let mut best_ref = exact_mode;
    let mut best_same = 0u32;
    let mut best_exact = 0u32;
    for cand in candidates {
        let ref_col = Color {
            r: cand[0],
            g: cand[1],
            b: cand[2],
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
                max_channel_diff(col, ref_col) <= SAME_TOLERANCE
            })
            .map(|(_, n)| *n)
            .sum();
        let exact = histogram.get(&cand).copied().unwrap_or(0);
        let better = same > best_same
            || (same == best_same
                && (exact > best_exact || (exact == best_exact && cand < best_ref)));
        if better {
            best_same = same;
            best_exact = exact;
            best_ref = cand;
        }
    }
    let reference = Color {
        r: best_ref[0],
        g: best_ref[1],
        b: best_ref[2],
        a: 255,
    };
    let ratio = f64::from(best_same) / f64::from(total);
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
        .with_severity(Severity::Low)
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
            .with_severity(Severity::Low)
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
