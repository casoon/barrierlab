//! Geometrieregeln auf den Layout-Boxen: reine Rechnung, kein Screenshot.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::ControlFlow;

use a11y_dom::Rect;
use a11y_report::{Evidence, Finding, Location, Severity};

use crate::geometry::{
    Tree, area, bottom_f64, intersection_area, rect_ok, rect_str, right_f64,
    sweep_overlapping_pairs,
};
use crate::locale::{Locale, tr};
use crate::model::{VisualBox, VisualSnapshot};
use crate::run::Applic;

/// Ab diesem Anteil der kleineren Box gilt eine Überlappung als wesentlich.
/// Kalibriert (Korpus `observations.json`): eng gesetzte Zeilen (line-height
/// unter 1,2) lassen die Glyphenboxen benachbarter Zeilen 17–24 % überlappen,
/// Hoch- und Tiefgestelltes ebenso; 15 % meldete 806 Funde auf 14 Seiten.
const OVERLAP_RATIO: f64 = 0.30;
/// Eine Textbox, die niedriger als die Hälfte ihrer Schriftgröße ist, ist nur
/// der Rest eines beschnittenen Textes (Kalibrierung bild.de: 4 px hohe
/// Kicker-Reste); sie überlappt nichts Lesbares.
const MIN_TEXT_HEIGHT_EM: f32 = 0.5;
/// Breite, auf die WCAG 1.4.10 eine Seite umbrechen lässt.
const REFLOW_WIDTH: f32 = 320.0;
/// Toleranz in CSS-Pixeln gegen Rundung der Boxen.
const TOLERANCE: f64 = 1.0;
/// Ab wie vielen CSS-Pixeln Überstand Text über einen beschneidenden Container
/// als abgeschnitten gilt. Kalibriert: 92 von 93 Funden auf heise.de ragten
/// weniger als 2,5 px hinaus (Unterlängen, Zeilenhöhe), nicht lesbar abgeschnitten.
const CLIP_TOLERANCE: f64 = 3.0;
/// Unter einem Drittel der Textfläche, den der beschneidende Container zeigt,
/// ist der Text absichtlich verborgen (visuell verstecktes Duplikat, zugeklappter
/// Bereich) und nicht „abgeschnitten“. Geprüft am Screenshot (Kalibrierung
/// bild.de: Überschrift in einem 16 px hohen Container, in der Fläche kein
/// Pixel Text); echte Abschnitte zeigen den größten Teil (books.toscrape.com
/// „Add to basket“ 90 %, spiegel.de Kicker 95 %).
const MIN_VISIBLE_SHARE: f64 = 1.0 / 3.0;

fn at(b: &VisualBox) -> Location {
    Location::node(b.node_id.clone())
}

fn not_applicable(reason: String) -> Applic {
    Applic::NotApplicable(reason)
}

#[inline]
fn text_key(id: &str) -> &str {
    id.split("::text").next().unwrap_or(id)
}

/// Liegt die Box ganz außerhalb eines beschneidenden Vorfahren? Dann wird sie
/// nicht gezeichnet und kann nichts überlappen (der Verlust ist Sache von
/// `visual/container-clipped`).
fn clipped_away(s: &VisualSnapshot<'_>, tree: &Tree, i: usize) -> bool {
    let r = &s.boxes[i].rect;
    tree.ancestors(i).any(|a| {
        let c = &s.boxes[a];
        c.overflow_clips && rect_ok(&c.rect) && intersection_area(r, &c.rect) <= 0.0
    })
}

/// Obergrenze für gemeldete Textüberlappungs-Paare je Lauf (Schutz gegen
/// $O(N^2)$-Befundexplosion bei hunderten deckungsgleichen Boxen).
const MAX_TEXT_OVERLAP_FINDINGS: usize = 1_000;
/// Obergrenze für geprüfte überlappende Kandidatenpaare in `text_overlap`.
const MAX_TEXT_OVERLAP_CANDIDATES: usize = 100_000;

/// `visual/text-overlap`: zwei nicht verschachtelte Textboxen überlappen sich
/// über 30 % der kleineren Fläche. Immer `Review`: Die Box ist ein
/// Rechteck, der Text darin füllt es nicht aus (Zeilenumbrüche, Einzug).
pub(crate) fn text_overlap(
    s: &VisualSnapshot<'_>,
    tree: &Tree,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let ids: Vec<usize> = (0..s.boxes.len())
        .filter(|&i| {
            let b = &s.boxes[i];
            b.is_text
                && !b.is_fixed_or_sticky
                && rect_ok(&b.rect)
                && tree.visible_share(i) >= MIN_VISIBLE_SHARE
                && !clipped_away(s, tree, i)
                && b.font_size_px.is_none_or(|f| {
                    f64::from(b.rect.height) >= f64::from(f) * f64::from(MIN_TEXT_HEIGHT_EM)
                })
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
    let mut matches: Vec<(usize, usize, f64)> = Vec::new();
    let mut candidates = 0usize;
    let mut aborted = false;
    let _ = sweep_overlapping_pairs(&rects, |p, q| {
        candidates += 1;
        if candidates > MAX_TEXT_OVERLAP_CANDIDATES {
            aborted = true;
            return ControlFlow::Break(());
        }
        let (i, j) = (ids[p], ids[q]);
        if tree.related(i, j) {
            return ControlFlow::Continue(());
        }
        let (a, b) = (&s.boxes[i], &s.boxes[j]);
        let smaller = area(&a.rect).min(area(&b.rect));
        let ratio = intersection_area(&a.rect, &b.rect) / smaller;
        if ratio <= OVERLAP_RATIO {
            return ControlFlow::Continue(());
        }
        if matches.len() >= MAX_TEXT_OVERLAP_FINDINGS {
            aborted = true;
            return ControlFlow::Break(());
        }
        matches.push((i.min(j), i.max(j), ratio));
        ControlFlow::Continue(())
    });
    if aborted {
        return Applic::Errored(tr!(
            locale,
            "too many overlapping text boxes (limit of {} pairs exceeded); rule aborted",
            "zu viele überlappende Textboxen (Limit von {} Paaren überschritten); Regel abgebrochen",
            MAX_TEXT_OVERLAP_FINDINGS
        ));
    }
    matches.sort_unstable_by_key(|&(i, j, _)| (i, j));
    for (i, j, ratio) in matches {
        let (a, b) = (&s.boxes[i], &s.boxes[j]);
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
/// und Boxen unterhalb eines schon gemeldeten Vorfahren.
pub(crate) fn viewport_overflow(
    s: &VisualSnapshot<'_>,
    tree: &Tree,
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
    let vp_right = right_f64(&s.viewport);
    let limit = vp_right + TOLERANCE;
    let at_reflow_width = s.viewport.width <= REFLOW_WIDTH + 0.5;
    let over: Vec<bool> = s
        .boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            rect_ok(&b.rect)
                && !b.is_fixed_or_sticky
                && right_f64(&b.rect) > limit
                && !tree.ancestors(i).any(|a| {
                    let c = &s.boxes[a];
                    c.overflow_clips && rect_ok(&c.rect) && right_f64(&c.rect) <= limit
                })
        })
        .collect();
    for (i, b) in s.boxes.iter().enumerate() {
        if !over[i] || tree.ancestors(i).any(|a| over[a]) {
            continue;
        }
        let excess = right_f64(&b.rect) - vp_right;
        let two_d = b.is_image
            || b.two_dimensional
            || tree.ancestors(i).any(|a| s.boxes[a].two_dimensional);
        let finding = if at_reflow_width && !two_d {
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
                    "{} extends {:.0}px beyond the {:.0}px viewport; images, data tables \
                     and the like may count as two-dimensional content, which is exempt.",
                    "{} ragt {:.0}px über den {:.0}px breiten Viewport hinaus; Bilder, \
                     Datentabellen und Ähnliches können zweidimensionaler Inhalt sein, \
                     der ausgenommen ist.",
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

/// `visual/container-clipped`: eine Textbox ragt über einen beschneidenden
/// Vorfahren hinaus; gemeldet wird der nächste, der sie beschneidet. Immer `Review`: Der Text kann absichtlich
/// gekürzt sein (Auslassungspunkte, Karussell).
pub(crate) fn container_clipped(
    s: &VisualSnapshot<'_>,
    tree: &Tree,
    locale: Locale,
    out: &mut Vec<Finding>,
) -> Applic {
    let shown_keys: HashSet<&str> = s
        .boxes
        .iter()
        .enumerate()
        .filter(|&(j, b)| b.is_text && tree.visible_share(j) >= MIN_VISIBLE_SHARE)
        .map(|(_, b)| text_key(&b.node_id))
        .collect();

    let mut candidates = 0usize;
    for (i, b) in s.boxes.iter().enumerate() {
        if !b.is_text || !rect_ok(&b.rect) {
            continue;
        }
        let t = &b.rect;
        let mut clippers = tree
            .ancestors(i)
            .map(|a| &s.boxes[a])
            .filter(|c| c.overflow_clips && rect_ok(&c.rect))
            .peekable();
        if clippers.peek().is_none() {
            continue;
        }
        candidates += 1;
        let Some((c, excess)) = clippers.find_map(|c| {
            let k = &c.rect;
            let excess = (f64::from(k.x) - f64::from(t.x))
                .max(f64::from(k.y) - f64::from(t.y))
                .max(right_f64(t) - right_f64(k))
                .max(bottom_f64(t) - bottom_f64(k));
            (excess > CLIP_TOLERANCE).then_some((c, excess))
        }) else {
            continue;
        };
        if !shown_keys.contains(text_key(&b.node_id)) {
            continue;
        }
        let k = &c.rect;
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

/// `visual/fixed-obscures-content`: eine fixierte oder klebende Box überdeckt
/// interaktiven Inhalt (2.4.11 ganz, 2.4.12 teilweise) oder zur Hälfte Text
/// (Empfehlung ohne Erfolgskriterium) — aber nur, wenn der Treffertest
/// (`top_nodes`) die fixierte Box an einem Probepunkt zuoberst zeigt; ohne
/// diese Angabe läuft die Regel nicht. Immer `Review`: Die Momentaufnahme
/// zeigt einen Scrollstand; ob der Inhalt beim Fokussieren sichtbar gescrollt
/// wird, sieht nur ein Fokuslauf.
pub(crate) fn fixed_obscures_content(
    s: &VisualSnapshot<'_>,
    tree: &Tree,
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
    // Ohne Treffertest ist die Paint-Reihenfolge unbekannt; Geometrie allein
    // sagt nicht, ob die fixierte Box über oder unter dem Inhalt liegt.
    if !ids
        .iter()
        .any(|&i| !s.boxes[i].is_fixed_or_sticky && s.boxes[i].top_nodes.is_some())
    {
        return Applic::Missing(tr!(
            locale,
            "no paint-order data (top_nodes) supplied",
            "keine Paint-Reihenfolge (top_nodes) übergeben"
        ));
    }
    let rects: Vec<Rect> = ids.iter().map(|&i| s.boxes[i].rect).collect();
    let index: HashMap<&str, usize> = s
        .boxes
        .iter()
        .enumerate()
        .rev()
        .map(|(i, b)| (b.node_id.as_str(), i))
        .collect();
    // Je verdeckter Box zählt nur der stärkste Verdecker; sonst melden ein
    // fixierter Kopf und sein Textkind dasselbe doppelt.
    let mut strongest: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
    let _ = sweep_overlapping_pairs(&rects, |p, q| {
        let (i, j) = (ids[p], ids[q]);
        let (f, c) = match (s.boxes[i].is_fixed_or_sticky, s.boxes[j].is_fixed_or_sticky) {
            (true, false) => (i, j),
            (false, true) => (j, i),
            _ => return ControlFlow::Continue(()),
        };
        if tree.related(f, c) {
            return ControlFlow::Continue(());
        }
        // Nur wenn die fixierte Box (oder ein Nachfahre davon) an einem Probepunkt
        // wirklich oben liegt — nicht ein Vorfahre wie `<body>`/`#app`!
        let paints_above = s.boxes[c].top_nodes.as_ref().is_some_and(|tops| {
            tops.iter()
                .filter_map(|t| index.get(t.as_str()).copied())
                .any(|t| tree.is_ancestor_or_self(f, t))
        });
        if !paints_above {
            return ControlFlow::Continue(());
        }
        // Text in einem Link: der Link trägt den Befund.
        if !s.boxes[c].is_interactive && tree.ancestors(c).any(|a| s.boxes[a].is_interactive) {
            return ControlFlow::Continue(());
        }
        let covered =
            intersection_area(&s.boxes[f].rect, &s.boxes[c].rect) / area(&s.boxes[c].rect);
        let better = strongest.get(&c).is_none_or(|&(best, _)| covered > best);
        if better {
            strongest.insert(c, (covered, f));
        }
        ControlFlow::Continue(())
    });
    for (c, (_, f)) in strongest {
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
