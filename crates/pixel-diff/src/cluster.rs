//! Grid-based clustering of changed pixels (iterative, deterministic).

use crate::PixelRect;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Bounds {
    x0: u32,
    y0: u32,
    x1: u32, // inclusive
    y1: u32, // inclusive
}

impl Bounds {
    fn point(x: u32, y: u32) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x,
            y1: y,
        }
    }

    fn include(&mut self, o: Bounds) {
        self.x0 = self.x0.min(o.x0);
        self.y0 = self.y0.min(o.y0);
        self.x1 = self.x1.max(o.x1);
        self.y1 = self.y1.max(o.y1);
    }
}

/// Collects changed pixels into grid cells of size `max(distance, 1)` with exact
/// bounds per cell; [`Clusterer::finish`] merges cells that touch (including
/// diagonally) with union-find and returns the exact bounding boxes.
pub(crate) struct Clusterer {
    cell: u32,
    cells: BTreeMap<(u32, u32), Bounds>,
}

impl Clusterer {
    pub(crate) fn new(distance: u32) -> Self {
        Self {
            cell: distance.max(1),
            cells: BTreeMap::new(),
        }
    }

    pub(crate) fn add(&mut self, x: u32, y: u32) {
        let key = (y / self.cell, x / self.cell);
        self.cells
            .entry(key)
            .and_modify(|b| b.include(Bounds::point(x, y)))
            .or_insert_with(|| Bounds::point(x, y));
    }

    pub(crate) fn finish(self) -> Vec<PixelRect> {
        let keys: Vec<(u32, u32)> = self.cells.keys().copied().collect();
        let index: BTreeMap<(u32, u32), usize> =
            keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let mut parent: Vec<usize> = (0..keys.len()).collect();

        fn find(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }

        for (i, &(cy, cx)) in keys.iter().enumerate() {
            // Only look "forward" (right, and the row below); the rest is covered
            // from the other side.
            let mut neighbours = [(cy, cx.wrapping_add(1)); 4];
            neighbours[1] = (cy.wrapping_add(1), cx.wrapping_sub(1));
            neighbours[2] = (cy.wrapping_add(1), cx);
            neighbours[3] = (cy.wrapping_add(1), cx.wrapping_add(1));
            for n in neighbours {
                if let Some(&j) = index.get(&n) {
                    let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                    if ri != rj {
                        parent[rj.max(ri)] = rj.min(ri);
                    }
                }
            }
        }

        let mut merged: BTreeMap<usize, Bounds> = BTreeMap::new();
        for (i, key) in keys.iter().enumerate() {
            let root = find(&mut parent, i);
            let b = self.cells[key];
            merged.entry(root).and_modify(|m| m.include(b)).or_insert(b);
        }

        let mut rects: Vec<PixelRect> = merged
            .into_values()
            .map(|b| PixelRect {
                x: b.x0,
                y: b.y0,
                width: b.x1 - b.x0 + 1,
                height: b.y1 - b.y0 + 1,
            })
            .collect();
        rects.sort_by_key(|r| (r.y, r.x, r.height, r.width));
        rects
    }
}
