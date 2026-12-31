//! Grid-based clustering of changed pixels (iterative, deterministic).

use crate::PixelRect;
use std::collections::BTreeMap;

/// Maximum grid cells for the flat `Vec<u32>` lookup table (`524_288 * 4` = 2 MiB).
/// Covers 4K (`3840x2160`) at `cluster_distance >= 4` (`960 * 540 = 518_400`)
/// and 1080p (`1920x1080`) at `cluster_distance >= 2` (`960 * 540 = 518_400`).
const MAX_FLAT_CELLS: u64 = 524_288;

const EMPTY: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Bounds {
    x0: u32,
    y0: u32,
    x1: u32, // inclusive
    y1: u32, // inclusive
}

impl Bounds {
    #[inline]
    fn point(x: u32, y: u32) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x,
            y1: y,
        }
    }

    #[inline]
    fn include_point(&mut self, x: u32, y: u32) {
        self.x0 = self.x0.min(x);
        self.y0 = self.y0.min(y);
        self.x1 = self.x1.max(x);
        self.y1 = self.y1.max(y);
    }

    #[inline]
    fn include(&mut self, o: Bounds) {
        self.x0 = self.x0.min(o.x0);
        self.y0 = self.y0.min(o.y0);
        self.x1 = self.x1.max(o.x1);
        self.y1 = self.y1.max(o.y1);
    }
}

enum Storage {
    Flat {
        cols: usize,
        rows: usize,
        /// Maps `cy * cols + cx` to index in `bounds`/`coords`, or `EMPTY`.
        cell_idx: Vec<u32>,
        coords: Vec<(u32, u32)>,
        bounds: Vec<Bounds>,
    },
    Sparse {
        cells: BTreeMap<(u32, u32), Bounds>,
    },
}

/// Collects changed pixels into grid cells of size `max(distance, 1)` with exact
/// bounds per cell; [`Clusterer::finish`] merges cells that touch (including
/// diagonally) with union-find and returns the exact bounding boxes.
pub(crate) struct Clusterer {
    cell: u32,
    storage: Storage,
}

#[inline]
fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        let p = parent[i as usize];
        parent[i as usize] = parent[p as usize];
        i = parent[i as usize];
    }
    i
}

#[inline]
fn union(parent: &mut [u32], a: u32, b: u32) {
    let (ra, rb) = (find(parent, a), find(parent, b));
    if ra != rb {
        parent[ra.max(rb) as usize] = ra.min(rb);
    }
}

fn finish_bounds(mut parent: Vec<u32>, mut bounds: Vec<Bounds>) -> Vec<PixelRect> {
    let n = bounds.len();
    for i in 0..n {
        let root = find(&mut parent, i as u32) as usize;
        if root != i {
            let b = bounds[i];
            bounds[root].include(b);
        }
    }
    let mut rects: Vec<PixelRect> = (0..n)
        .filter(|&i| parent[i] == i as u32)
        .map(|i| {
            let b = bounds[i];
            PixelRect {
                x: b.x0,
                y: b.y0,
                width: b.x1 - b.x0 + 1,
                height: b.y1 - b.y0 + 1,
            }
        })
        .collect();
    rects.sort_by_key(|r| (r.y, r.x, r.height, r.width));
    rects
}

impl Clusterer {
    pub(crate) fn new(width: u32, height: u32, distance: u32) -> Self {
        let cell = distance.max(1);
        let cols = (u64::from(width) + u64::from(cell) - 1) / u64::from(cell);
        let rows = (u64::from(height) + u64::from(cell) - 1) / u64::from(cell);
        let total = cols.saturating_mul(rows);
        let storage = if total <= MAX_FLAT_CELLS {
            Storage::Flat {
                cols: cols as usize,
                rows: rows as usize,
                cell_idx: vec![EMPTY; total as usize],
                coords: Vec::new(),
                bounds: Vec::new(),
            }
        } else {
            Storage::Sparse {
                cells: BTreeMap::new(),
            }
        };
        Self { cell, storage }
    }

    #[inline]
    pub(crate) fn add(&mut self, x: u32, y: u32) {
        let (cx, cy) = (x / self.cell, y / self.cell);
        match &mut self.storage {
            Storage::Flat {
                cols,
                cell_idx,
                coords,
                bounds,
                ..
            } => {
                let slot = cy as usize * *cols + cx as usize;
                let idx = cell_idx[slot];
                if idx == EMPTY {
                    let new_idx = bounds.len() as u32;
                    cell_idx[slot] = new_idx;
                    coords.push((cy, cx));
                    bounds.push(Bounds::point(x, y));
                } else {
                    bounds[idx as usize].include_point(x, y);
                }
            }
            Storage::Sparse { cells } => {
                cells
                    .entry((cy, cx))
                    .and_modify(|b| b.include_point(x, y))
                    .or_insert_with(|| Bounds::point(x, y));
            }
        }
    }

    pub(crate) fn finish(self) -> Vec<PixelRect> {
        match self.storage {
            Storage::Flat {
                cols,
                rows,
                cell_idx,
                coords,
                bounds,
            } => {
                if bounds.is_empty() {
                    return Vec::new();
                }
                let mut parent: Vec<u32> = (0..bounds.len() as u32).collect();
                for (i, &(cy, cx)) in coords.iter().enumerate() {
                    let i = i as u32;
                    let (cy_u, cx_u) = (cy as usize, cx as usize);
                    if cx_u + 1 < cols {
                        let j = cell_idx[cy_u * cols + cx_u + 1];
                        if j != EMPTY {
                            union(&mut parent, i, j);
                        }
                    }
                    if cy_u + 1 < rows {
                        let next_row = (cy_u + 1) * cols;
                        if cx_u > 0 {
                            let j = cell_idx[next_row + cx_u - 1];
                            if j != EMPTY {
                                union(&mut parent, i, j);
                            }
                        }
                        let j = cell_idx[next_row + cx_u];
                        if j != EMPTY {
                            union(&mut parent, i, j);
                        }
                        if cx_u + 1 < cols {
                            let j = cell_idx[next_row + cx_u + 1];
                            if j != EMPTY {
                                union(&mut parent, i, j);
                            }
                        }
                    }
                }
                finish_bounds(parent, bounds)
            }
            Storage::Sparse { cells } => {
                if cells.is_empty() {
                    return Vec::new();
                }
                let mut keys = Vec::with_capacity(cells.len());
                let mut bounds = Vec::with_capacity(cells.len());
                for (k, b) in cells {
                    keys.push(k);
                    bounds.push(b);
                }
                let mut parent: Vec<u32> = (0..keys.len() as u32).collect();
                for (i, &(cy, cx)) in keys.iter().enumerate() {
                    let mut neighbours = [(cy, cx.wrapping_add(1)); 4];
                    neighbours[1] = (cy.wrapping_add(1), cx.wrapping_sub(1));
                    neighbours[2] = (cy.wrapping_add(1), cx);
                    neighbours[3] = (cy.wrapping_add(1), cx.wrapping_add(1));
                    for n in neighbours {
                        if let Ok(j) = keys.binary_search(&n) {
                            union(&mut parent, i as u32, j as u32);
                        }
                    }
                }
                finish_bounds(parent, bounds)
            }
        }
    }
}
