use crate::pixelmatch::build_mask;
use crate::{PixelError, PixelRect, RgbaView};

/// Window edge length in pixels.
const WINDOW: usize = 8;
/// Window stride in pixels.
const STRIDE: usize = 4;
/// `C1 = (0.01 * 255)^2`, stabilises the luminance term.
const C1: f64 = 6.5025;
/// `C2 = (0.03 * 255)^2`, stabilises the contrast/structure term.
const C2: f64 = 58.5225;

/// Luminance (Rec. 601, `0..=255`) of one RGBA8 pixel with alpha blended against white.
#[inline]
fn pixel_luminance(p: &[u8]) -> f64 {
    if p[3] == 255 {
        0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2])
    } else {
        let a = f64::from(p[3]) / 255.0;
        let c = |v: u8| 255.0 + (f64::from(v) - 255.0) * a;
        0.299 * c(p[0]) + 0.587 * c(p[1]) + 0.114 * c(p[2])
    }
}

fn positions(len: usize, win: usize) -> Vec<usize> {
    let last = len - win;
    let mut v: Vec<usize> = (0..=last).step_by(STRIDE).collect();
    if v.last() != Some(&last) {
        v.push(last); // cover the trailing edge
    }
    v
}

/// Structural similarity (mean SSIM) of two images, `0.0..=1.0`.
///
/// Computed on the luminance channel (Rec. 601, alpha blended against white) with
/// `8x8` windows at stride `4`; windows are shifted back to cover the right and
/// bottom edge, and images smaller than 8 pixels use a single window of the full
/// side. Per window:
/// `((2 mx my + C1)(2 cov + C2)) / ((mx^2 + my^2 + C1)(vx + vy + C2))` with
/// `C1 = 6.5025`, `C2 = 58.5225` and population variances. The mean over all
/// windows is clamped to `0.0..=1.0`. Identical images yield exactly `1.0`.
///
/// # Errors
///
/// [`PixelError::DimensionMismatch`] and the validation errors of [`RgbaView::new`].
pub fn ssim(a: RgbaView<'_>, b: RgbaView<'_>) -> Result<f64, PixelError> {
    // Without ignore regions every window counts, so there is always a mean.
    Ok(ssim_ignoring(a, b, &[])?.unwrap_or(1.0))
}

/// [`ssim`] over the pixels outside `ignore_regions`.
///
/// Ignored pixels enter no statistic. A window that lies entirely in ignored
/// pixels is left out of the mean; a window that overlaps them partly counts
/// with its remaining pixels, so no compared pixel is lost. `None` if every
/// pixel is ignored: nothing was compared.
///
/// # Errors
///
/// As [`ssim`].
pub fn ssim_ignoring(
    a: RgbaView<'_>,
    b: RgbaView<'_>,
    ignore_regions: &[PixelRect],
) -> Result<Option<f64>, PixelError> {
    a.validate()?;
    b.validate()?;
    if (a.width, a.height) != (b.width, b.height) {
        return Err(PixelError::DimensionMismatch {
            a: (a.width, a.height),
            b: (b.width, b.height),
        });
    }
    if ignore_regions.is_empty() {
        return Ok(ssim_with_mask(a, b, None, 0));
    }
    let (mask, ignored) = build_mask(ignore_regions, a.width, a.height);
    Ok(ssim_with_mask(a, b, mask.as_deref(), ignored))
}

pub(crate) fn ssim_with_mask(
    a: RgbaView<'_>,
    b: RgbaView<'_>,
    mask: Option<&[bool]>,
    ignored: u64,
) -> Option<f64> {
    if ignored == u64::from(a.width) * u64::from(a.height) {
        return None;
    }
    if a.data == b.data {
        return Some(1.0);
    }
    let (w, h) = (a.width as usize, a.height as usize);
    let (ww, wh) = (WINDOW.min(w), WINDOW.min(h));
    let ys = positions(h, wh);
    let xs = positions(w, ww);

    let (mut sum, mut count) = (0.0_f64, 0_u64);
    match mask {
        None => {
            let n = (ww * wh) as f64;
            let inv_n = 1.0 / n;
            for &y0 in &ys {
                for &x0 in &xs {
                    let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
                    for y in y0..y0 + wh {
                        let row_off = (y * w + x0) * 4;
                        let a_row = &a.data[row_off..row_off + ww * 4];
                        let b_row = &b.data[row_off..row_off + ww * 4];
                        for i in 0..ww {
                            let off = i * 4;
                            let pa = &a_row[off..off + 4];
                            let pb = &b_row[off..off + 4];
                            let p = pixel_luminance(pa);
                            let q = if pa == pb { p } else { pixel_luminance(pb) };
                            sa += p;
                            sb += q;
                            saa += p * p;
                            sbb += q * q;
                            sab += p * q;
                        }
                    }
                    let (ma, mb) = (sa * inv_n, sb * inv_n);
                    let va = (saa * inv_n - ma * ma).max(0.0);
                    let vb = (sbb * inv_n - mb * mb).max(0.0);
                    let cov = sab * inv_n - ma * mb;
                    let s = ((2.0 * ma * mb + C1) * (2.0 * cov + C2))
                        / ((ma * ma + mb * mb + C1) * (va + vb + C2));
                    sum += s;
                    count += 1;
                }
            }
        }
        Some(m) => {
            for &y0 in &ys {
                for &x0 in &xs {
                    let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
                    let mut n = 0.0;
                    for y in y0..y0 + wh {
                        let base = y * w + x0;
                        for dx in 0..ww {
                            let idx = base + dx;
                            if m[idx] {
                                continue;
                            }
                            n += 1.0;
                            let pos = idx * 4;
                            let pa = &a.data[pos..pos + 4];
                            let pb = &b.data[pos..pos + 4];
                            let p = pixel_luminance(pa);
                            let q = if pa == pb { p } else { pixel_luminance(pb) };
                            sa += p;
                            sb += q;
                            saa += p * p;
                            sbb += q * q;
                            sab += p * q;
                        }
                    }
                    if n == 0.0 {
                        continue;
                    }
                    let (ma, mb) = (sa / n, sb / n);
                    let va = (saa / n - ma * ma).max(0.0);
                    let vb = (sbb / n - mb * mb).max(0.0);
                    let cov = sab / n - ma * mb;
                    let s = ((2.0 * ma * mb + C1) * (2.0 * cov + C2))
                        / ((ma * ma + mb * mb + C1) * (va + vb + C2));
                    sum += s;
                    count += 1;
                }
            }
        }
    }
    Some((sum / count as f64).clamp(0.0, 1.0))
}
