//! Geometrie: die zentrale CSS→Gerätepixel-Umrechnung, Rechteckhilfen,
//! Eltern-Kind-Beziehungen und der Sweep über die x-Achse.

use std::collections::HashMap;
use std::ops::ControlFlow;

use a11y_dom::Rect;
use pixel_diff::PixelRect;

use crate::model::VisualBox;

/// Toleranz in Gerätepixeln gegen Gleitkommarauschen (`f32` → `f64`):
/// `10.0 * 1.5` bleibt 15, nicht 14,999….
const EPS: f64 = 1e-4;

/// Vernünftige Obergrenze für CSS-Koordinaten und -Maße (`10^9` CSS-px), damit
/// `x + width` in `f32`/`f64` und Flächenberechnungen nie überlaufen.
const MAX_COORD: f32 = 1.0e9;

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

/// Endliche, beschränkte Maße und positive Fläche.
pub(crate) fn rect_ok(r: &Rect) -> bool {
    [r.x, r.y, r.width, r.height]
        .iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_COORD)
        && r.width > 0.0
        && r.height > 0.0
}

pub(crate) fn right_f64(r: &Rect) -> f64 {
    f64::from(r.x) + f64::from(r.width)
}

pub(crate) fn bottom_f64(r: &Rect) -> f64 {
    f64::from(r.y) + f64::from(r.height)
}

pub(crate) fn area(r: &Rect) -> f64 {
    f64::from(r.width) * f64::from(r.height)
}

/// Fläche der Schnittmenge, 0 ohne Überlappung.
pub(crate) fn intersection_area(a: &Rect, b: &Rect) -> f64 {
    let w = right_f64(a).min(right_f64(b)) - f64::from(a.x).max(f64::from(b.x));
    let h = bottom_f64(a).min(bottom_f64(b)) - f64::from(a.y).max(f64::from(b.y));
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

pub(crate) fn rect_str(r: &Rect) -> String {
    format!("{:.1},{:.1},{:.1}x{:.1}", r.x, r.y, r.width, r.height)
}

/// Eltern-Kind-Beziehungen über `parent_id`, mit `O(1)`-Vorfahrentest über
/// DFS-Zeitstempel (`tin`, `tout`) und vorberechnetem `visible_share`.
pub(crate) struct Tree {
    parent: Vec<Option<usize>>,
    tin: Vec<u32>,
    tout: Vec<u32>,
    has_cycles: bool,
    shares: Vec<f64>,
}

impl Tree {
    pub(crate) fn new(boxes: &[VisualBox]) -> Tree {
        let n = boxes.len();
        let mut index: HashMap<&str, usize> = HashMap::with_capacity(n);
        for (i, b) in boxes.iter().enumerate() {
            index.entry(b.node_id.as_str()).or_insert(i);
        }
        let parent: Vec<Option<usize>> = boxes
            .iter()
            .map(|b| b.parent_id.as_deref().and_then(|p| index.get(p).copied()))
            .collect();

        // Zykluserkennung in O(n) (0 = unbesucht, 1 = aktiv, 2 = fertig).
        let mut state = vec![0_u8; n];
        let mut has_cycles = false;
        for start in 0..n {
            if state[start] != 0 {
                continue;
            }
            let mut cur = Some(start);
            while let Some(u) = cur {
                if state[u] == 1 {
                    has_cycles = true;
                    break;
                }
                if state[u] == 2 {
                    break;
                }
                state[u] = 1;
                cur = parent[u];
            }
            let mut cur = Some(start);
            while let Some(u) = cur {
                if state[u] == 2 {
                    break;
                }
                state[u] = 2;
                cur = parent[u];
            }
        }

        let mut tin = vec![0_u32; n];
        let mut tout = vec![0_u32; n];
        let mut shares = vec![0.0_f64; n];

        if !has_cycles {
            const NONE: u32 = u32::MAX;
            let mut first_child = vec![NONE; n];
            let mut next_sibling = vec![NONE; n];
            for i in (0..n).rev() {
                if let Some(p) = parent[i] {
                    next_sibling[i] = first_child[p];
                    first_child[p] = i as u32;
                }
            }

            let unclipped = (
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::INFINITY,
            );
            let mut timer = 0_u32;
            // (Knoten, betreten?, geerbtes Clip-Rechteck (x0, y0, x1, y1))
            let mut stack = Vec::new();
            for root in (0..n).rev() {
                if parent[root].is_none() {
                    stack.push((root, false, unclipped));
                }
            }
            while let Some((u, exiting, clip)) = stack.pop() {
                if exiting {
                    tout[u] = timer;
                    continue;
                }
                timer += 1;
                tin[u] = timer;
                stack.push((u, true, clip));

                let r = &boxes[u].rect;
                let ok = rect_ok(r);
                if ok {
                    let (rx0, ry0) = (f64::from(r.x), f64::from(r.y));
                    let (rx1, ry1) = (right_f64(r), bottom_f64(r));
                    let ix0 = rx0.max(clip.0);
                    let iy0 = ry0.max(clip.1);
                    let ix1 = rx1.min(clip.2);
                    let iy1 = ry1.min(clip.3);
                    if ix1 > ix0 && iy1 > iy0 {
                        let a = area(r);
                        if a > 0.0 {
                            shares[u] = ((ix1 - ix0) * (iy1 - iy0)) / a;
                        }
                    }
                }

                let child_clip = if boxes[u].overflow_clips && ok {
                    (
                        clip.0.max(f64::from(r.x)),
                        clip.1.max(f64::from(r.y)),
                        clip.2.min(right_f64(r)),
                        clip.3.min(bottom_f64(r)),
                    )
                } else {
                    clip
                };

                // Kinder umgekehrt auf den Stack, damit Dokumentordnung erhalten bleibt.
                let mut kids = Vec::new();
                let mut c = first_child[u];
                while c != NONE {
                    kids.push(c as usize);
                    c = next_sibling[c as usize];
                }
                for &k in kids.iter().rev() {
                    stack.push((k, false, child_clip));
                }
            }
        } else {
            let tmp = Tree {
                parent,
                tin,
                tout,
                has_cycles: true,
                shares: Vec::new(),
            };
            for (i, b) in boxes.iter().enumerate() {
                if !rect_ok(&b.rect) {
                    continue;
                }
                let r = &b.rect;
                let (mut x0, mut y0) = (f64::from(r.x), f64::from(r.y));
                let (mut x1, mut y1) = (right_f64(r), bottom_f64(r));
                for a in tmp.ancestors(i) {
                    let c = &boxes[a];
                    if c.overflow_clips && rect_ok(&c.rect) {
                        x0 = x0.max(f64::from(c.rect.x));
                        y0 = y0.max(f64::from(c.rect.y));
                        x1 = x1.min(right_f64(&c.rect));
                        y1 = y1.min(bottom_f64(&c.rect));
                    }
                }
                if x1 > x0 && y1 > y0 {
                    let a = area(r);
                    if a > 0.0 {
                        shares[i] = ((x1 - x0) * (y1 - y0)) / a;
                    }
                }
            }
            return Tree { shares, ..tmp };
        }

        Tree {
            parent,
            tin,
            tout,
            has_cycles,
            shares,
        }
    }

    /// Die Vorfahren von `i`, nächster zuerst. Zyklen enden nach `n` Schritten.
    pub(crate) fn ancestors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parent[i], |&p| self.parent[p]).take(self.parent.len())
    }

    /// Ist `anc` ein echter Vorfahre von `desc`?
    #[inline]
    pub(crate) fn is_ancestor(&self, anc: usize, desc: usize) -> bool {
        if !self.has_cycles {
            anc != desc && self.tin[anc] <= self.tin[desc] && self.tout[desc] <= self.tout[anc]
        } else {
            self.ancestors(desc).any(|x| x == anc)
        }
    }

    /// Ist `anc == desc` oder `anc` ein Vorfahre von `desc`?
    #[inline]
    pub(crate) fn is_ancestor_or_self(&self, anc: usize, desc: usize) -> bool {
        anc == desc || self.is_ancestor(anc, desc)
    }

    /// Ist einer der beiden Vorfahre des anderen?
    #[inline]
    pub(crate) fn related(&self, a: usize, b: usize) -> bool {
        self.is_ancestor(a, b) || self.is_ancestor(b, a)
    }

    /// Anteil der Fläche der Box `i`, den alle beschneidenden Vorfahren zeigen.
    #[inline]
    pub(crate) fn visible_share(&self, i: usize) -> f64 {
        self.shares[i]
    }
}

/// Sweep-Line über x, ruft `visit(i, j)` (`i < j`) für jedes überlappende
/// Rechteckpaar auf, ohne alle Paare vorab zu sammeln. `ControlFlow::Break`
/// bricht sofort ab.
pub(crate) fn sweep_overlapping_pairs(
    rects: &[Rect],
    mut visit: impl FnMut(usize, usize) -> ControlFlow<()>,
) -> ControlFlow<()> {
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by(|&a, &b| rects[a].x.total_cmp(&rects[b].x).then(a.cmp(&b)));
    let mut active: Vec<usize> = Vec::new();
    for &k in &order {
        let r = &rects[k];
        let rx = f64::from(r.x);
        let ry = f64::from(r.y);
        let rb = bottom_f64(r);
        active.retain(|&a| right_f64(&rects[a]) > rx);
        for &a in &active {
            if f64::from(rects[a].y) < rb && ry < bottom_f64(&rects[a]) {
                visit(a.min(k), a.max(k))?;
            }
        }
        active.push(k);
    }
    ControlFlow::Continue(())
}

/// Alle Paare `(i, j)`, `i < j`, deren Rechtecke sich überlappen (echte
/// Schnittfläche; bloßes Berühren zählt nicht).
///
/// Die Ausgabe ist aufsteigend nach `(i, j)` sortiert, damit der Bericht
/// deterministisch bleibt.
#[cfg(test)]
pub(crate) fn overlapping_pairs(rects: &[Rect]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let _ = sweep_overlapping_pairs(rects, |i, j| {
        out.push((i, j));
        ControlFlow::Continue(())
    });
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
        assert!(!rect_ok(&r(0.0, 0.0, 2.0e20, 2.0e20)));
        assert!(!rect_ok(&r(f32::MAX, 0.0, 10.0, 10.0)));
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

    #[test]
    fn tree_timestamps_decide_ancestry_in_o1() {
        let b = |id: &str, p: Option<&str>| {
            let mut v = VisualBox::new(id, r(0.0, 0.0, 10.0, 10.0));
            v.parent_id = p.map(str::to_string);
            v
        };
        let boxes = [
            b("root", None),
            b("a", Some("root")),
            b("a1", Some("a")),
            b("b", Some("root")),
        ];
        let t = Tree::new(&boxes);
        assert!(t.is_ancestor(0, 1));
        assert!(t.is_ancestor(0, 2));
        assert!(t.is_ancestor(1, 2));
        assert!(!t.is_ancestor(2, 1));
        assert!(!t.is_ancestor(1, 3));
        assert!(t.is_ancestor_or_self(1, 1));
        assert!(!t.related(1, 1));
    }
}
