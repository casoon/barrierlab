//! Geometrieregeln auf den Layout-Boxen: reine Rechnung, kein Screenshot.

use std::collections::BTreeSet;

use a11y_dom::Rect;
use a11y_report::{Evidence, Finding, Location, Severity};

use crate::geometry::{
    Tree, area, bottom, centre, gap, intersection_area, overlapping_pairs, rect_ok, rect_str, right,
};
use crate::locale::{Locale, tr};
use crate::model::{VisualBox, VisualSnapshot};
use crate::run::Applic;

/// Ab diesem Anteil der kleineren Box gilt eine Überlappung als wesentlich.
const OVERLAP_RATIO: f64 = 0.15;
/// Breite, auf die WCAG 1.4.10 eine Seite umbrechen lässt.
const REFLOW_WIDTH: f32 = 320.0;
/// Toleranz in CSS-Pixeln gegen Rundung der Boxen.
const TOLERANCE: f32 = 1.0;
/// Mindestgröße eines Ziels (WCAG 2.5.8).
const TARGET_MIN: f32 = 24.0;
const TARGET_RADIUS: f32 = TARGET_MIN / 2.0;

fn at(b: &VisualBox) -> Location {
    Location::node(b.node_id.clone())
}

fn not_applicable(reason: String) -> Applic {
    Applic::NotApplicable(reason)
}

/// `visual/text-overlap`: zwei nicht verschachtelte Textboxen überlappen sich
/// über 15 % der kleineren Fläche. Immer `Review`: Die Box ist ein
/// Rechteck, der Text darin füllt es nicht aus (Zeilenumbrüche, Einzug).
pub(crate) fn text_overlap(
    s: &VisualSnapshot<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let ids: Vec<usize> = (0..s.boxes.len())
        .filter(|&i| {
            let b = &s.boxes[i];
            b.is_text && !b.is_fixed_or_sticky && rect_ok(&b.rect)
        })
        .collect();
    if ids.len() < 2 {
        return not_applicable(tr!(
            locale,
            "fewer than two text boxes",
            "weniger als zwei Textboxen"
        ));
    }
    let rects: Vec<Rect> = ids.iter().map(|&i| s.boxes[i].rect).collect();
    let tree = Tree::new(&s.boxes);
    for (p, q) in overlapping_pairs(&rects) {
        let (i, j) = (ids[p], ids[q]);
        if tree.related(i, j) {
            continue;
        }
        let (a, b) = (&s.boxes[i], &s.boxes[j]);
        let smaller = area(&a.rect).min(area(&b.rect));
        let ratio = intersection_area(&a.rect, &b.rect) / smaller;
        if ratio <= OVERLAP_RATIO {
            continue;
        }
        let severity = if ratio >= 0.5 {
            Severity::High
        } else {
            Severity::Medium
        };
        out.push(
            Finding::review(
                "visual/text-overlap",
                tr!(
                    locale,
                    "The text boxes {} and {} overlap by {:.0}% of the smaller one.",
                    "Die Textboxen {} und {} überlappen sich zu {:.0} % der kleineren.",
                    a.node_id,
                    b.node_id,
                    ratio * 100.0
                ),
            )
            .with_severity(severity)
            .at(at(a))
            .with_evidence([
                Evidence::computed("node_a", a.node_id.clone()),
                Evidence::computed("node_b", b.node_id.clone()),
                Evidence::computed("overlap_ratio", format!("{ratio:.2}")),
                Evidence::computed("rect_a", rect_str(&a.rect)),
                Evidence::computed("rect_b", rect_str(&b.rect)),
            ]),
        );
    }
    Applic::Ran
}

/// `visual/viewport-overflow`: eine Box ragt rechts über den Viewport hinaus.
///
/// `Fail` nur dort, wo 1.4.10 es hart verlangt: bei höchstens 320 CSS-px
/// Viewportbreite. Bilder können zweidimensionaler Inhalt sein, für den die
/// Norm waagerechtes Scrollen erlaubt — dann `Review`, ebenso bei breiterem
/// Viewport, wo die Norm kein Scrollen verbietet. Nicht gemeldet wird, was
/// in einem beschneidenden Container liegt, der selbst im Viewport endet,
/// und Boxen unterhalb eines schon gemeldeten Elters.
pub(crate) fn viewport_overflow(
    s: &VisualSnapshot<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    if !rect_ok(&s.viewport) {
        return Applic::Errored(tr!(
            locale,
            "the viewport has no usable size",
            "der Viewport hat keine verwertbare Größe"
        ));
    }
    let limit = s.viewport.x + s.viewport.width + TOLERANCE;
    let at_reflow_width = s.viewport.width <= REFLOW_WIDTH + 0.5;
    let tree = Tree::new(&s.boxes);
    let over: Vec<bool> = s
        .boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            rect_ok(&b.rect)
                && !b.is_fixed_or_sticky
                && right(&b.rect) > limit
                && !tree.ancestors(i).any(|a| {
                    let c = &s.boxes[a];
                    c.overflow_clips && rect_ok(&c.rect) && right(&c.rect) <= limit
                })
        })
        .collect();
    for (i, b) in s.boxes.iter().enumerate() {
        if !over[i] || tree.parent(i).is_some_and(|p| over[p]) {
            continue;
        }
        let excess = right(&b.rect) - (s.viewport.x + s.viewport.width);
        let finding = if at_reflow_width && !b.is_image {
            Finding::fail(
                "visual/viewport-overflow",
                tr!(
                    locale,
                    "{} extends {:.0}px beyond the {:.0}px viewport; the page scrolls \
                     horizontally at this width.",
                    "{} ragt {:.0}px über den {:.0}px breiten Viewport hinaus; die Seite \
                     scrollt bei dieser Breite waagerecht.",
                    b.node_id,
                    excess,
                    s.viewport.width
                ),
            )
            .with_severity(Severity::High)
        } else if at_reflow_width {
            Finding::review(
                "visual/viewport-overflow",
                tr!(
                    locale,
                    "The image {} extends {:.0}px beyond the {:.0}px viewport; images may \
                     count as two-dimensional content, which is exempt.",
                    "Das Bild {} ragt {:.0}px über den {:.0}px breiten Viewport hinaus; \
                     Bilder können zweidimensionaler Inhalt sein, der ausgenommen ist.",
                    b.node_id,
                    excess,
                    s.viewport.width
                ),
            )
            .with_severity(Severity::Medium)
        } else {
            Finding::review(
                "visual/viewport-overflow",
                tr!(
                    locale,
                    "{} extends {:.0}px beyond the {:.0}px viewport; check the page at \
                     320 CSS pixels, where 1.4.10 forbids horizontal scrolling.",
                    "{} ragt {:.0}px über den {:.0}px breiten Viewport hinaus; bei 320 \
                     CSS-Pixeln, wo 1.4.10 waagerechtes Scrollen verbietet, prüfen.",
                    b.node_id,
                    excess,
                    s.viewport.width
                ),
            )
            .with_severity(Severity::Medium)
        };
        out.push(finding.at(at(b)).with_evidence([
            Evidence::computed("node", b.node_id.clone()),
            Evidence::computed("overflow_px", format!("{excess:.1}")),
            Evidence::computed("viewport_width", format!("{:.1}", s.viewport.width)),
            Evidence::computed("rect", rect_str(&b.rect)),
        ]));
    }
    Applic::Ran
}

/// `visual/container-clipped`: eine Textbox ragt über den nächsten
/// beschneidenden Vorfahren hinaus. Immer `Review`: Der Text kann absichtlich
/// gekürzt sein (Auslassungspunkte, Karussell).
pub(crate) fn container_clipped(
    s: &VisualSnapshot<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let tree = Tree::new(&s.boxes);
    let mut candidates = 0usize;
    for (i, b) in s.boxes.iter().enumerate() {
        if !b.is_text || !rect_ok(&b.rect) {
            continue;
        }
        let Some(c) = tree
            .ancestors(i)
            .map(|a| &s.boxes[a])
            .find(|c| c.overflow_clips && rect_ok(&c.rect))
        else {
            continue;
        };
        candidates += 1;
        let (t, k) = (&b.rect, &c.rect);
        let excess = (k.x - t.x)
            .max(k.y - t.y)
            .max(right(t) - right(k))
            .max(bottom(t) - bottom(k));
        if excess <= TOLERANCE {
            continue;
        }
        out.push(
            Finding::review(
                "visual/container-clipped",
                tr!(
                    locale,
                    "The text {} extends {:.0}px beyond {}, which clips its overflow.",
                    "Der Text {} ragt {:.0}px über {} hinaus, der Überlauf abschneidet.",
                    b.node_id,
                    excess,
                    c.node_id
                ),
            )
            .with_severity(Severity::Medium)
            .at(at(b))
            .with_evidence([
                Evidence::computed("node", b.node_id.clone()),
                Evidence::computed("container", c.node_id.clone()),
                Evidence::computed("overflow_px", format!("{excess:.1}")),
                Evidence::computed("text_rect", rect_str(t)),
                Evidence::computed("container_rect", rect_str(k)),
            ]),
        );
    }
    if candidates == 0 {
        return not_applicable(tr!(
            locale,
            "no text inside a clipping container",
            "kein Text in einem beschneidenden Container"
        ));
    }
    Applic::Ran
}

fn undersized(r: &Rect) -> bool {
    r.width < TARGET_MIN || r.height < TARGET_MIN
}

/// Das Dokument eines Link-Ziels ohne Fragment; `None` bei Verweisen, deren
/// Fragment die ganze Funktion ist.
fn document_of(destination: &str) -> Option<&str> {
    let doc = destination.trim().split('#').next().unwrap_or("");
    (!doc.is_empty()).then_some(doc)
}

/// Berührt der 24-px-Kreis um die Mitte von `a` das Ziel `b`, oder — wenn `b`
/// ebenfalls zu klein ist — dessen Kreis? Berühren ohne Schnittfläche zählt
/// nicht (wie in `a11y-rules`).
fn circle_crowds(a: &Rect, b: &Rect) -> bool {
    let ca = centre(a);
    gap(ca, b) < TARGET_RADIUS
        || (undersized(b) && {
            let cb = centre(b);
            (ca.0 - cb.0).hypot(ca.1 - cb.1) < 2.0 * TARGET_RADIUS
        })
}

/// Das Rechteck, in dem ein Ziel andere beeinflussen kann: bei zu kleinen
/// Zielen die Vereinigung aus Box und Kreis, sonst die Box.
fn reach(r: &Rect) -> Rect {
    if !undersized(r) {
        return *r;
    }
    let (cx, cy) = centre(r);
    let x0 = r.x.min(cx - TARGET_RADIUS);
    let y0 = r.y.min(cy - TARGET_RADIUS);
    let x1 = right(r).max(cx + TARGET_RADIUS);
    let y1 = bottom(r).max(cy + TARGET_RADIUS);
    Rect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    }
}

/// `visual/target-size-minimum` (WCAG 2.5.8): ein Ziel unter 24 × 24 CSS-px,
/// dessen 24-px-Kreis um die Mitte ein anderes Ziel oder den Kreis eines
/// anderen zu kleinen Ziels berührt.
///
/// Ausnahmen laut Understanding: *Inline* (`in_running_text`), *User agent
/// control* (`native_control`), *Essential* (`essential`) — vom Host gesetzt —
/// und *Equivalent* (ein anderes Ziel mit gleichem Dokument-Ziel hat die
/// Größe; aus `destination` berechnet). Ist ein Ziel inline-artig
/// (`inline_level`), ohne dass der Host „im Satz“ bestätigt hat, bleibt die
/// Ausnahme offen und der Befund ist `Review` statt `Fail`.
pub(crate) fn target_size_minimum(
    s: &VisualSnapshot<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let ids: Vec<usize> = (0..s.boxes.len())
        .filter(|&i| s.boxes[i].is_interactive && rect_ok(&s.boxes[i].rect))
        .collect();
    if ids.is_empty() {
        return not_applicable(tr!(
            locale,
            "no interactive boxes",
            "keine interaktiven Boxen"
        ));
    }
    let tree = Tree::new(&s.boxes);
    let reaches: Vec<Rect> = ids.iter().map(|&i| reach(&s.boxes[i].rect)).collect();
    let mut neighbour: Vec<Option<usize>> = vec![None; s.boxes.len()];
    for (p, q) in overlapping_pairs(&reaches) {
        let (i, j) = (ids[p], ids[q]);
        if tree.related(i, j) {
            continue;
        }
        for (a, b) in [(i, j), (j, i)] {
            let (ra, rb) = (&s.boxes[a].rect, &s.boxes[b].rect);
            if undersized(ra) && neighbour[a].is_none() && circle_crowds(ra, rb) {
                neighbour[a] = Some(b);
            }
        }
    }
    let large_destinations: BTreeSet<&str> = ids
        .iter()
        .map(|&i| &s.boxes[i])
        .filter(|b| !undersized(&b.rect))
        .filter_map(|b| b.destination.as_deref().and_then(document_of))
        .collect();

    for &i in &ids {
        let b = &s.boxes[i];
        let Some(n) = neighbour[i] else { continue };
        if b.in_running_text || b.native_control || b.essential {
            continue;
        }
        if b.destination
            .as_deref()
            .and_then(document_of)
            .is_some_and(|d| large_destinations.contains(d))
        {
            continue;
        }
        let other = &s.boxes[n];
        let message = tr!(
            locale,
            "The target {} is {:.0} × {:.0}px, under 24 × 24px, and its 24px circle touches \
             {}.",
            "Das Ziel {} misst {:.0} × {:.0}px, unter 24 × 24px, und sein 24-px-Kreis \
             berührt {}.",
            b.node_id,
            b.rect.width,
            b.rect.height,
            other.node_id
        );
        let finding = if b.inline_level {
            Finding::review("visual/target-size-minimum", message)
        } else {
            Finding::fail("visual/target-size-minimum", message)
        };
        out.push(
            finding
                .with_severity(Severity::Medium)
                .at(at(b))
                .with_evidence([
                    Evidence::computed("node", b.node_id.clone()),
                    Evidence::computed("size", format!("{:.1}x{:.1}", b.rect.width, b.rect.height)),
                    Evidence::computed("neighbour", other.node_id.clone()),
                    Evidence::computed("rect", rect_str(&b.rect)),
                    Evidence::computed("neighbour_rect", rect_str(&other.rect)),
                ]),
        );
    }
    Applic::Ran
}

/// `visual/fixed-obscures-content`: eine fixierte oder klebende Box überdeckt
/// interaktiven Inhalt (2.4.11 ganz, 2.4.12 teilweise) oder zur Hälfte Text
/// (Empfehlung ohne Erfolgskriterium). Immer `Review`: Die Momentaufnahme
/// zeigt einen Scrollstand; ob der Inhalt beim Fokussieren sichtbar gescrollt
/// wird, sieht nur ein Fokuslauf.
pub(crate) fn fixed_obscures_content(
    s: &VisualSnapshot<'_>,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let ids: Vec<usize> = (0..s.boxes.len())
        .filter(|&i| {
            let b = &s.boxes[i];
            rect_ok(&b.rect) && (b.is_fixed_or_sticky || b.is_interactive || b.is_text)
        })
        .collect();
    if !ids.iter().any(|&i| s.boxes[i].is_fixed_or_sticky) {
        return not_applicable(tr!(
            locale,
            "no fixed or sticky box",
            "keine fixierte oder klebende Box"
        ));
    }
    let rects: Vec<Rect> = ids.iter().map(|&i| s.boxes[i].rect).collect();
    let tree = Tree::new(&s.boxes);
    for (p, q) in overlapping_pairs(&rects) {
        let (i, j) = (ids[p], ids[q]);
        let (f, c) = match (s.boxes[i].is_fixed_or_sticky, s.boxes[j].is_fixed_or_sticky) {
            (true, false) => (i, j),
            (false, true) => (j, i),
            _ => continue,
        };
        if tree.related(f, c) {
            continue;
        }
        let (fb, cb) = (&s.boxes[f], &s.boxes[c]);
        let inter = intersection_area(&fb.rect, &cb.rect);
        let covered = inter / area(&cb.rect);
        let evidence = [
            Evidence::computed("node", cb.node_id.clone()),
            Evidence::computed("covered_by", fb.node_id.clone()),
            Evidence::computed("covered_fraction", format!("{covered:.2}")),
            Evidence::computed("rect", rect_str(&cb.rect)),
            Evidence::computed("covering_rect", rect_str(&fb.rect)),
        ];
        if cb.is_interactive && covered >= 0.999 {
            out.push(
                Finding::review(
                    "visual/fixed-obscures-content",
                    tr!(
                        locale,
                        "{} is entirely covered by the fixed element {} at this scroll position.",
                        "{} wird bei diesem Scrollstand vom fixierten Element {} ganz verdeckt.",
                        cb.node_id,
                        fb.node_id
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["2.4.11"])
                .at(at(cb))
                .with_evidence(evidence),
            );
        } else if cb.is_interactive && covered >= 0.05 && inter >= 4.0 {
            out.push(
                Finding::review(
                    "visual/fixed-obscures-content",
                    tr!(
                        locale,
                        "{} is {:.0}% covered by the fixed element {} at this scroll position.",
                        "{} wird bei diesem Scrollstand zu {:.0} % vom fixierten Element {} \
                         verdeckt.",
                        cb.node_id,
                        covered * 100.0,
                        fb.node_id
                    ),
                )
                .with_severity(Severity::Medium)
                .with_wcag(["2.4.12"])
                .at(at(cb))
                .with_evidence(evidence),
            );
        } else if !cb.is_interactive && covered >= 0.5 {
            out.push(
                Finding::best_practice(
                    "visual/fixed-obscures-content",
                    tr!(
                        locale,
                        "The text {} is {:.0}% covered by the fixed element {} at this scroll \
                         position.",
                        "Der Text {} wird bei diesem Scrollstand zu {:.0} % vom fixierten \
                         Element {} verdeckt.",
                        cb.node_id,
                        covered * 100.0,
                        fb.node_id
                    ),
                )
                .with_severity(Severity::Medium)
                .at(at(cb))
                .with_evidence(evidence),
            );
        }
    }
    Applic::Ran
}
