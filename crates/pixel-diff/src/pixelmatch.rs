//! YIQ colour comparison with anti-aliasing detection.
//!
//! This is an independent implementation of the algorithm described by the
//! `pixelmatch` project (Mapbox, ISC): pixels are blended against white, compared
//! as perceptual YIQ distance, and pixels that look like anti-aliased edges are
//! separated from real differences using a 3x3 neighbourhood analysis.

use crate::cluster::Clusterer;
use crate::image::expected_len;
use crate::{DiffOptions, DiffResult, PixelError, PixelRect, RgbaImage, RgbaView};

/// Maximum possible YIQ delta (`0.5053 * 255^2 + 0.299 * 255^2 + 0.1957 * 255^2`,
/// rounded as in the reference): `35215`. A pixel differs when its delta exceeds
/// `MAX_YIQ_DELTA * threshold^2`.
pub(crate) const MAX_YIQ_DELTA: f64 = 35215.0;

/// Blends a channel with the given alpha (`0.0..=1.0`) against white.
fn blend(c: u8, alpha: f64) -> f64 {
    255.0 + (f64::from(c) - 255.0) * alpha
}

fn rgb_to_y(r: f64, g: f64, b: f64) -> f64 {
    r * 0.298_895_31 + g * 0.586_622_47 + b * 0.114_482_23
}

fn rgb_to_i(r: f64, g: f64, b: f64) -> f64 {
    r * 0.595_977_99 - g * 0.274_176_1 - b * 0.321_801_89
}

fn rgb_to_q(r: f64, g: f64, b: f64) -> f64 {
    r * 0.211_470_17 - g * 0.522_617_11 + b * 0.311_146_94
}

fn blended_rgb(px: &[u8]) -> (f64, f64, f64) {
    if px[3] == 255 {
        (f64::from(px[0]), f64::from(px[1]), f64::from(px[2]))
    } else {
        let a = f64::from(px[3]) / 255.0;
        (blend(px[0], a), blend(px[1], a), blend(px[2], a))
    }
}

/// Perceptual distance between two pixels at byte offsets `pa` / `pb`.
/// With `y_only` the signed brightness difference is returned instead
/// (positive when `a` is brighter), used by the anti-aliasing analysis.
fn color_delta(a: &[u8], b: &[u8], pa: usize, pb: usize, y_only: bool) -> f64 {
    let (pa, pb) = (&a[pa..pa + 4], &b[pb..pb + 4]);
    if pa == pb {
        return 0.0;
    }
    let (r1, g1, b1) = blended_rgb(pa);
    let (r2, g2, b2) = blended_rgb(pb);
    let dy = rgb_to_y(r1, g1, b1) - rgb_to_y(r2, g2, b2);
    if y_only {
        return dy;
    }
    let di = rgb_to_i(r1, g1, b1) - rgb_to_i(r2, g2, b2);
    let dq = rgb_to_q(r1, g1, b1) - rgb_to_q(r2, g2, b2);
    0.5053 * dy * dy + 0.299 * di * di + 0.1957 * dq * dq
}

/// Whether the pixel `(x, y)` has more than two identical neighbours in `img`.
fn has_many_siblings(img: &[u8], x: usize, y: usize, w: usize, h: usize) -> bool {
    let x0 = x.saturating_sub(1);
    let y0 = y.saturating_sub(1);
    let x2 = (x + 1).min(w - 1);
    let y2 = (y + 1).min(h - 1);
    let pos = (y * w + x) * 4;
    let mut same = u32::from(x == x0 || x == x2 || y == y0 || y == y2);
    for ny in y0..=y2 {
        for nx in x0..=x2 {
            if nx == x && ny == y {
                continue;
            }
            let np = (ny * w + nx) * 4;
            if img[pos..pos + 4] == img[np..np + 4] {
                same += 1;
            }
            if same > 2 {
                return true;
            }
        }
    }
    false
}

/// Whether `(x, y)` in `img` looks like an anti-aliased edge pixel; `other` is the
/// second image, used to confirm the extreme neighbours are flat there.
fn is_antialiased(img: &[u8], x: usize, y: usize, w: usize, h: usize, other: &[u8]) -> bool {
    let x0 = x.saturating_sub(1);
    let y0 = y.saturating_sub(1);
    let x2 = (x + 1).min(w - 1);
    let y2 = (y + 1).min(h - 1);
    let pos = (y * w + x) * 4;

    // Border pixels start with one "virtual" equal neighbour.
    let mut zeroes = u32::from(x == x0 || x == x2 || y == y0 || y == y2);
    let (mut min, mut max) = (0.0_f64, 0.0_f64);
    let (mut min_at, mut max_at) = ((0, 0), (0, 0));

    for ny in y0..=y2 {
        for nx in x0..=x2 {
            if nx == x && ny == y {
                continue;
            }
            let delta = color_delta(img, img, pos, (ny * w + nx) * 4, true);
            if delta == 0.0 {
                zeroes += 1;
                if zeroes > 2 {
                    return false; // flat area, not an edge
                }
            } else if delta < min {
                min = delta;
                min_at = (nx, ny);
            } else if delta > max {
                max = delta;
                max_at = (nx, ny);
            }
        }
    }

    // An edge needs both a darker and a brighter neighbour.
    if min == 0.0 || max == 0.0 {
        return false;
    }
    (has_many_siblings(img, min_at.0, min_at.1, w, h)
        && has_many_siblings(other, min_at.0, min_at.1, w, h))
        || (has_many_siblings(img, max_at.0, max_at.1, w, h)
            && has_many_siblings(other, max_at.0, max_at.1, w, h))
}

/// Marks ignored pixels; `None` if there are no (effective) regions.
pub(crate) fn build_mask(regions: &[PixelRect], w: u32, h: u32) -> (Option<Vec<bool>>, u64) {
    let mut mask: Option<Vec<bool>> = None;
    let mut count = 0_u64;
    for r in regions {
        let x1 = r.x.min(w);
        let y1 = r.y.min(h);
        let x2 =
            u32::try_from((u64::from(r.x) + u64::from(r.width)).min(u64::from(w))).unwrap_or(w);
        let y2 =
            u32::try_from((u64::from(r.y) + u64::from(r.height)).min(u64::from(h))).unwrap_or(h);
        if x1 >= x2 || y1 >= y2 {
            continue;
        }
        let m = mask.get_or_insert_with(|| vec![false; w as usize * h as usize]);
        for y in y1..y2 {
            for x in x1..x2 {
                let i = y as usize * w as usize + x as usize;
                if !m[i] {
                    m[i] = true;
                    count += 1;
                }
            }
        }
    }
    (mask, count)
}

fn gray_pixel(px: &[u8], bg_alpha: f64) -> [u8; 4] {
    let (r, g, b) = (f64::from(px[0]), f64::from(px[1]), f64::from(px[2]));
    let y = rgb_to_y(r, g, b);
    let a = bg_alpha * f64::from(px[3]) / 255.0;
    let v = blend_f(y, a).round().clamp(0.0, 255.0) as u8;
    [v, v, v, 255]
}

fn blend_f(c: f64, alpha: f64) -> f64 {
    255.0 + (c - 255.0) * alpha
}

/// Compares two images pixel by pixel.
///
/// Both images must have the same size. Returns counts, ratio, optional SSIM,
/// clusters and diff image as requested in `opts`.
///
/// # Errors
///
/// [`PixelError::InvalidThreshold`], [`PixelError::DimensionMismatch`] and the
/// validation errors of [`RgbaView::new`].
pub fn diff(
    a: RgbaView<'_>,
    b: RgbaView<'_>,
    opts: &DiffOptions,
) -> Result<DiffResult, PixelError> {
    opts.validate()?;
    a.validate()?;
    b.validate()?;
    if (a.width, a.height) != (b.width, b.height) {
        return Err(PixelError::DimensionMismatch {
            a: (a.width, a.height),
            b: (b.width, b.height),
        });
    }
    let (w, h) = (a.width as usize, a.height as usize);
    let total_pixels = w as u64 * h as u64;

    if !opts.emit_diff_image && a.data == b.data {
        let ignored_pixels = if opts.ignore_regions.is_empty() {
            0
        } else {
            build_mask(&opts.ignore_regions, a.width, a.height).1
        };
        let ssim = if opts.compute_ssim && ignored_pixels < total_pixels {
            Some(1.0)
        } else {
            None
        };
        return Ok(DiffResult {
            width: a.width,
            height: a.height,
            total_pixels,
            ignored_pixels,
            diff_pixels: 0,
            aa_pixels: 0,
            diff_ratio: 0.0,
            ssim,
            clusters: Vec::new(),
            diff_image: None,
        });
    }

    let max_delta = MAX_YIQ_DELTA * opts.threshold * opts.threshold;
    let (mask, ignored_pixels) = if opts.ignore_regions.is_empty() {
        (None, 0)
    } else {
        build_mask(&opts.ignore_regions, a.width, a.height)
    };

    let mut out = if opts.emit_diff_image {
        Some(vec![0_u8; expected_len(a.width, a.height)?])
    } else {
        None
    };
    let mut clusterer = opts
        .cluster_distance
        .map(|d| Clusterer::new(a.width, a.height, d));
    let (mut diff_pixels, mut aa_pixels) = (0_u64, 0_u64);

    for y in 0..h {
        let row_start = y * w * 4;
        let row_end = row_start + w * 4;
        let a_row = &a.data[row_start..row_end];
        let b_row = &b.data[row_start..row_end];
        if !opts.emit_diff_image && mask.is_none() && a_row == b_row {
            continue;
        }
        for x in 0..w {
            let idx = y * w + x;
            let pos = idx * 4;
            if mask.as_ref().is_some_and(|m| m[idx]) {
                if let Some(o) = out.as_mut() {
                    o[pos..pos + 4].copy_from_slice(&opts.mask_color);
                }
                continue;
            }
            if !opts.emit_diff_image && a.data[pos..pos + 4] == b.data[pos..pos + 4] {
                continue;
            }
            let delta = color_delta(a.data, b.data, pos, pos, false);
            if delta.abs() > max_delta {
                let aa = !opts.include_aa
                    && (is_antialiased(a.data, x, y, w, h, b.data)
                        || is_antialiased(b.data, x, y, w, h, a.data));
                if aa {
                    aa_pixels += 1;
                    if let Some(o) = out.as_mut() {
                        o[pos..pos + 4].copy_from_slice(&opts.aa_color);
                    }
                } else {
                    diff_pixels += 1;
                    if let Some(c) = clusterer.as_mut() {
                        c.add(x as u32, y as u32);
                    }
                    if let Some(o) = out.as_mut() {
                        o[pos..pos + 4].copy_from_slice(&opts.diff_color);
                    }
                }
            } else if let Some(o) = out.as_mut() {
                o[pos..pos + 4]
                    .copy_from_slice(&gray_pixel(&a.data[pos..pos + 4], opts.background_alpha));
            }
        }
    }

    let compared = total_pixels - ignored_pixels;
    let diff_ratio = if compared == 0 {
        0.0
    } else {
        diff_pixels as f64 / compared as f64
    };
    let ssim = if opts.compute_ssim {
        crate::ssim::ssim_with_mask(a, b, mask.as_deref(), ignored_pixels)
    } else {
        None
    };

    Ok(DiffResult {
        width: a.width,
        height: a.height,
        total_pixels,
        ignored_pixels,
        diff_pixels,
        aa_pixels,
        diff_ratio,
        ssim,
        clusters: clusterer.map(Clusterer::finish).unwrap_or_default(),
        diff_image: out.map(|data| RgbaImage {
            width: a.width,
            height: a.height,
            data,
        }),
    })
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Every pixel of every image up to 3 × 3 only looks at pixels of the image.
    #[kani::proof]
    #[kani::unwind(5)]
    fn has_many_siblings_stays_inside_the_image() {
        let w = kani::any_where(|w| (1..=3).contains(w));
        let h = kani::any_where(|h| (1..=3).contains(h));
        let x = kani::any_where(|x| *x < w);
        let y = kani::any_where(|y| *y < h);
        let img: [u8; 36] = kani::any();
        let _ = has_many_siblings(&img[..w * h * 4], x, y, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference constant `35215` is the largest YIQ delta between two opaque
    /// colours; verify it against the corners of the RGB cube, which carry the
    /// extremes of the (convex) distance.
    #[test]
    fn max_yiq_delta_matches_reference_constant() {
        let corners: Vec<[u8; 4]> = (0..8_u8)
            .map(|i| {
                [
                    if i & 1 != 0 { 255 } else { 0 },
                    if i & 2 != 0 { 255 } else { 0 },
                    if i & 4 != 0 { 255 } else { 0 },
                    255,
                ]
            })
            .collect();
        let mut max = 0.0_f64;
        for a in &corners {
            for b in &corners {
                max = max.max(color_delta(a, b, 0, 0, false));
            }
        }
        assert!((max - MAX_YIQ_DELTA).abs() < 1.0, "max delta {max}");
    }
}
