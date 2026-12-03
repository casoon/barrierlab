//! Geometrie: die zentrale CSS→Gerätepixel-Umrechnung, Rechteckhilfen,
//! Eltern-Kind-Beziehungen und der Sweep über die x-Achse.

use std::collections::BTreeMap;

use a11y_dom::Rect;
use pixel_diff::PixelRect;

use crate::model::VisualBox;

/// Toleranz in Gerätepixeln gegen Gleitkommarauschen (`f32` → `f64`):
/// `10.0 * 1.5` bleibt 15, nicht 14,999….
const EPS: f64 = 1e-4;

/// Rechnet ein CSS-Rechteck in ein Gerätepixel-Rechteck um.
///
/// Die **einzige** Stelle dieses Crates, die CSS- in Gerätepixel verwandelt.
/// Das Rechteck liegt im Koordinatensystem des Bilds (Ursprung links oben,
/// CSS-Pixel). Rundung so, dass das Ergebnis die Fläche *umschließt*:
/// Anfang abgerundet (`floor`), Ende aufgerundet (`ceil`), danach auf die
/// Bildgrenzen begrenzt. Eine Toleranz von 1e-4 Gerätepixeln fängt
/// Gleitkommarauschen ab.
///
/// `None`, wenn `device_pixel_ratio` nicht endlich und positiv ist, das
/// Rechteck nicht endlich oder leer ist oder nach dem Begrenzen nichts
/// übrig bleibt (ganz außerhalb des Bilds).
///
/// ```
/// use a11y_dom::Rect;
/// use visual_audit::css_to_device_rect;
///
/// let r = Rect { x: 10.3, y: 0.0, width: 10.0, height: 10.0 };
/// let p = css_to_device_rect(r, 2.0, 200, 200).unwrap();
/// assert_eq!((p.x, p.width), (20, 21)); // 20.6 → 20, Ende 41.2 → 42
/// ```
pub fn css_to_device_rect(
    css: Rect,
    device_pixel_ratio: f32,
    image_width: u32,
    image_height: u32,
) -> Option<PixelRect> {
    let s = f64::from(device_pixel_ratio);
    if !(s.is_finite() && s > 0.0) || image_width == 0 || image_height == 0 {
        return None;
    }
    let (x, y) = (f64::from(css.x), f64::from(css.y));
    let (w, h) = (f64::from(css.width), f64::from(css.height));
    if ![x, y, w, h].iter().all(|v| v.is_finite()) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (iw, ih) = (f64::from(image_width), f64::from(image_height));
    let x0 = (x * s + EPS).floor().clamp(0.0, iw);
    let y0 = (y * s + EPS).floor().clamp(0.0, ih);
    let x1 = ((x + w) * s - EPS).ceil().clamp(0.0, iw);
    let y1 = ((y + h) * s - EPS).ceil().clamp(0.0, ih);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(PixelRect::new(
        x0 as u32,
        y0 as u32,
        (x1 - x0) as u32,
        (y1 - y0) as u32,
    ))
}

/// Endliche Maße und positive Fläche.
pub(crate) fn rect_ok(r: &Rect) -> bool {
    [r.x, r.y, r.width, r.height].iter().all(|v| v.is_finite()) && r.width > 0.0 && r.height > 0.0
}

pub(crate) fn right(r: &Rect) -> f32 {
    r.x + r.width
}

pub(crate) fn bottom(r: &Rect) -> f32 {
    r.y + r.height
}

pub(crate) fn centre(r: &Rect) -> (f32, f32) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

pub(crate) fn area(r: &Rect) -> f64 {
    f64::from(r.width) * f64::from(r.height)
}

/// Fläche der Schnittmenge, 0 ohne Überlappung.
pub(crate) fn intersection_area(a: &Rect, b: &Rect) -> f64 {
    let w = f64::from(right(a).min(right(b))) - f64::from(a.x.max(b.x));
    let h = f64::from(bottom(a).min(bottom(b))) - f64::from(a.y.max(b.y));
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

/// Abstand eines Punkts zum Rechteck, 0 darin.
pub(crate) fn gap(p: (f32, f32), r: &Rect) -> f32 {
    let dx = (r.x - p.0).max(p.0 - right(r)).max(0.0);
    let dy = (r.y - p.1).max(p.1 - bottom(r)).max(0.0);
    dx.hypot(dy)
}

pub(crate) fn rect_str(r: &Rect) -> String {
    format!("{:.1},{:.1},{:.1}x{:.1}", r.x, r.y, r.width, r.height)
}

/// Eltern-Kind-Beziehungen über `parent_id`.
pub(crate) struct Tree {
    parent: Vec<Option<usize>>,
}

impl Tree {
    pub(crate) fn new(boxes: &[VisualBox]) -> Tree {
        let mut index: BTreeMap<&str, usize> = BTreeMap::new();
        for (i, b) in boxes.iter().enumerate() {
            index.entry(b.node_id.as_str()).or_insert(i);
        }
        let parent = boxes
            .iter()
            .map(|b| b.parent_id.as_deref().and_then(|p| index.get(p).copied()))
            .collect();
        Tree { parent }
    }

    pub(crate) fn parent(&self, i: usize) -> Option<usize> {
        self.parent[i]
    }

    /// Die Vorfahren von `i`, nächster zuerst. Zyklen enden nach `n` Schritten.
    pub(crate) fn ancestors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parent[i], |&p| self.parent[p]).take(self.parent.len())
    }

    /// Ist einer der beiden Vorfahre des anderen?
    pub(crate) fn related(&self, a: usize, b: usize) -> bool {
        self.ancestors(a).any(|x| x == b) || self.ancestors(b).any(|x| x == a)
    }
}

/// Alle Paare `(i, j)`, `i < j`, deren Rechtecke sich überlappen (echte
/// Schnittfläche; bloßes Berühren zählt nicht).
///
/// Sweep-Line über x: Die Rechtecke werden nach linker Kante sortiert, eine
/// aktive Liste hält die, deren rechte Kante noch hinter der aktuellen linken
/// liegt; nur diese werden auf y geprüft. Die Ausgabe ist aufsteigend nach
/// `(i, j)` sortiert, damit der Bericht deterministisch bleibt.
pub(crate) fn overlapping_pairs(rects: &[Rect]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by(|&a, &b| rects[a].x.total_cmp(&rects[b].x).then(a.cmp(&b)));
    let mut active: Vec<usize> = Vec::new();
    let mut out = Vec::new();
    for &k in &order {
        let r = &rects[k];
        active.retain(|&a| right(&rects[a]) > r.x);
        for &a in &active {
            if rects[a].y < bottom(r) && r.y < bottom(&rects[a]) {
                out.push((a.min(k), a.max(k)));
            }
        }
        active.push(k);
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn dpr_1_0_is_identity() {
        let p = css_to_device_rect(r(10.0, 20.0, 30.0, 40.0), 1.0, 100, 100).unwrap();
        assert_eq!(p, PixelRect::new(10, 20, 30, 40));
    }

    #[test]
    fn dpr_1_5_floors_start_and_ceils_end() {
        // x: 3 * 1.5 = 4.5 → 4; Ende (3 + 5) * 1.5 = 12 → 12
        let p = css_to_device_rect(r(3.0, 3.0, 5.0, 5.0), 1.5, 100, 100).unwrap();
        assert_eq!(p, PixelRect::new(4, 4, 8, 8));
        // Ende 2.1 * 1.5 = 3.15 → 4
        let p = css_to_device_rect(r(0.0, 0.0, 2.1, 2.1), 1.5, 100, 100).unwrap();
        assert_eq!((p.width, p.height), (4, 4));
    }

    #[test]
    fn dpr_2_0_doubles_and_rounds_outwards() {
        let p = css_to_device_rect(r(10.0, 5.0, 4.0, 3.0), 2.0, 100, 100).unwrap();
        assert_eq!(p, PixelRect::new(20, 10, 8, 6));
        let p = css_to_device_rect(r(10.3, 0.0, 10.0, 10.0), 2.0, 200, 200).unwrap();
        assert_eq!((p.x, p.width), (20, 21));
    }

    #[test]
    fn float_noise_does_not_widen_the_rect() {
        // 0.1 + 0.2 in f32 liegt knapp über 0.3; 0.3 * 10 darf nicht zu 4 werden.
        let p = css_to_device_rect(r(0.1 + 0.2, 0.0, 0.7, 1.0), 10.0, 100, 100).unwrap();
        assert_eq!((p.x, p.width), (3, 7));
    }

    #[test]
    fn clamps_to_the_image() {
        let p = css_to_device_rect(r(-5.0, 90.0, 20.0, 50.0), 1.0, 100, 100).unwrap();
        assert_eq!(p, PixelRect::new(0, 90, 15, 10));
        assert!(css_to_device_rect(r(200.0, 0.0, 10.0, 10.0), 1.0, 100, 100).is_none());
        assert!(css_to_device_rect(r(-50.0, 0.0, 10.0, 10.0), 1.0, 100, 100).is_none());
    }

    #[test]
    fn rejects_bad_input() {
        let ok = r(0.0, 0.0, 10.0, 10.0);
        assert!(css_to_device_rect(ok, 0.0, 10, 10).is_none());
        assert!(css_to_device_rect(ok, f32::NAN, 10, 10).is_none());
        assert!(css_to_device_rect(ok, -1.0, 10, 10).is_none());
        assert!(css_to_device_rect(r(0.0, 0.0, 0.0, 5.0), 1.0, 10, 10).is_none());
        assert!(css_to_device_rect(r(f32::INFINITY, 0.0, 5.0, 5.0), 1.0, 10, 10).is_none());
        assert!(css_to_device_rect(ok, 1.0, 0, 10).is_none());
    }

    #[test]
    fn sweep_finds_exactly_the_overlapping_pairs() {
        let rects = [
            r(0.0, 0.0, 10.0, 10.0),
            r(5.0, 5.0, 10.0, 10.0),  // overlaps 0
            r(10.0, 0.0, 5.0, 6.0),   // touches 0 at x=10 only; overlaps 1
            r(100.0, 0.0, 5.0, 5.0),  // far away
            r(7.0, 20.0, 10.0, 10.0), // x overlaps 0/1, y does not
        ];
        assert_eq!(overlapping_pairs(&rects), vec![(0, 1), (1, 2)]);
    }

    #[test]
    fn sweep_matches_brute_force() {
        let mut rects = Vec::new();
        let mut seed = 12345u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as f32 / 65535.0
        };
        for _ in 0..200 {
            rects.push(r(
                next() * 500.0,
                next() * 500.0,
                5.0 + next() * 60.0,
                5.0 + next() * 60.0,
            ));
        }
        let mut brute = Vec::new();
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                if intersection_area(&rects[i], &rects[j]) > 0.0 {
                    brute.push((i, j));
                }
            }
        }
        assert_eq!(overlapping_pairs(&rects), brute);
    }

    #[test]
    fn tree_handles_cycles_and_unknown_parents() {
        let b = |id: &str, p: Option<&str>| {
            let mut v = VisualBox::new(id, r(0.0, 0.0, 1.0, 1.0));
            v.parent_id = p.map(str::to_string);
            v
        };
        let boxes = [
            b("a", Some("b")),
            b("b", Some("a")),
            b("c", Some("zzz")),
            b("d", Some("d")),
        ];
        let t = Tree::new(&boxes);
        assert!(t.related(0, 1));
        assert!(!t.related(0, 2));
        assert_eq!(t.ancestors(3).count(), 4); // endet trotz Selbstbezug
    }
}
