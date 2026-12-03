//! Abtasten des Hintergrunds aus einem Screenshot.
//!
//! Füllt [`a11y_dom::Backdrop`] für `a11y-rules`: Dort urteilt die
//! Kontrastregel über Median und 40. Perzentil der Verhältnisse zwischen
//! Textfarbe und diesen Leuchtdichten. Dieses Crate liefert nur die Proben;
//! es urteilt nicht selbst über Kontrast (das bliebe sonst eine zweite
//! Fassung derselben Regel).

use a11y_dom::{Backdrop, Color, Rect};
use pixel_diff::RgbaView;

use crate::geometry::css_to_device_rect;
use crate::pixels::{pixel, stride, view_is_valid};

/// Einstellungen für [`sample_backdrop_with`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleOptions {
    /// Rand in **Gerätepixeln**, der auf jeder Seite ausgespart wird, damit
    /// Rahmenlinien nicht in die Stichprobe geraten. Bleibt von der Box
    /// dadurch nichts übrig, gilt die ganze Box.
    pub inset: u32,
    /// Obergrenze der Proben je Box; größere Boxen werden mit festem
    /// Gitterabstand abgetastet (konstante Laufzeit).
    pub max_samples: usize,
}

impl Default for SampleOptions {
    fn default() -> Self {
        SampleOptions {
            inset: 1,
            max_samples: 4096,
        }
    }
}

/// Tastet den Hintergrund einer Box aus einem Screenshot ab, mit den
/// Vorgaben von [`SampleOptions`].
///
/// `css_rect` liegt im Koordinatensystem des Screenshots (Ursprung links oben,
/// CSS-Pixel); wer Dokumentkoordinaten hat, zieht den Ursprung des
/// Ausschnitts vorher ab. `canvas` ist die Farbe, gegen die teildurchsichtige
/// Pixel verrechnet werden (meist Weiß); sie gilt als deckend.
///
/// Rückgabe: je Probe die relative Leuchtdichte nach WCAG, zeilenweise von
/// links oben. `None`, wenn die Box leer ist, ganz außerhalb des Bilds liegt,
/// `device_pixel_ratio` ungültig oder der Puffer in sich nicht stimmig ist —
/// dann gibt es nichts abzutasten und `a11y-rules` meldet „nicht bestimmbar“,
/// kein geratenes Ergebnis.
///
/// ```
/// use a11y_dom::{Color, Rect};
/// use pixel_diff::RgbaView;
/// use visual_audit::sample_backdrop;
///
/// let white = vec![255u8; 8 * 8 * 4];
/// let view = RgbaView::new(8, 8, &white).unwrap();
/// let rect = Rect { x: 0.0, y: 0.0, width: 8.0, height: 8.0 };
/// let canvas = Color { r: 255, g: 255, b: 255, a: 255 };
/// let b = sample_backdrop(view, rect, 1.0, canvas).unwrap();
/// assert!(b.luminance.iter().all(|l| (*l - 1.0).abs() < 1e-12));
/// ```
pub fn sample_backdrop(
    screenshot: RgbaView<'_>,
    css_rect: Rect,
    device_pixel_ratio: f32,
    canvas: Color,
) -> Option<Backdrop> {
    sample_backdrop_with(
        screenshot,
        css_rect,
        device_pixel_ratio,
        canvas,
        &SampleOptions::default(),
    )
}

/// Wie [`sample_backdrop`], mit eigenen [`SampleOptions`].
pub fn sample_backdrop_with(
    screenshot: RgbaView<'_>,
    css_rect: Rect,
    device_pixel_ratio: f32,
    canvas: Color,
    options: &SampleOptions,
) -> Option<Backdrop> {
    if !view_is_valid(&screenshot) {
        return None;
    }
    let region = css_to_device_rect(
        css_rect,
        device_pixel_ratio,
        screenshot.width,
        screenshot.height,
    )?;
    let canvas = Color { a: 255, ..canvas };
    let inset = options.inset;
    let (x0, y0, w, h) = if region.width > 2 * inset && region.height > 2 * inset {
        (
            region.x + inset,
            region.y + inset,
            region.width - 2 * inset,
            region.height - 2 * inset,
        )
    } else {
        (region.x, region.y, region.width, region.height)
    };
    let step = stride(
        u64::from(w) * u64::from(h),
        options.max_samples.max(1) as u64,
    );
    let mut luminance = Vec::new();
    let mut y = y0;
    while y < y0 + h {
        let mut x = x0;
        while x < x0 + w {
            luminance.push(pixel(&screenshot, x, y, canvas).relative_luminance());
            x += step;
        }
        y += step;
    }
    Some(Backdrop { luminance })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Color = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    /// Hilfsfunktion nach `a11y-rules` (`rendering::span`): Median und
    /// 40. Perzentil der Kontrastverhältnisse, Index `floor(n * q)`.
    fn span(front: Color, sample: &[f64]) -> (f64, f64) {
        let front = front.composite_over(WHITE).relative_luminance();
        let mut v: Vec<f64> = sample
            .iter()
            .map(|l| {
                let (a, b) = (front, l.clamp(0.0, 1.0));
                let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
                (hi + 0.05) / (lo + 0.05)
            })
            .collect();
        v.sort_by(f64::total_cmp);
        let q = |q: f64| v[((v.len() as f64 * q) as usize).min(v.len() - 1)];
        (q(0.5), q(0.4))
    }

    #[test]
    fn solid_colour_gives_the_exact_wcag_luminance() {
        let c = Color {
            r: 119,
            g: 119,
            b: 119,
            a: 255,
        }; // #777
        let data = crate::pixels::testing::solid(20, 20, [119, 119, 119, 255]);
        let view = RgbaView::new(20, 20, &data).unwrap();
        let b = sample_backdrop(view, rect(2.0, 2.0, 10.0, 10.0), 1.0, WHITE).unwrap();
        assert!(!b.luminance.is_empty());
        for l in &b.luminance {
            assert_eq!(*l, c.relative_luminance());
        }
        // #777 auf Weiß: das bekannte Verhältnis 4,48:1.
        let ratio = c.contrast_ratio(WHITE);
        assert!((ratio - 4.48).abs() < 0.01);
    }

    #[test]
    fn alpha_is_composited_over_the_canvas() {
        let data = crate::pixels::testing::solid(4, 4, [0, 0, 0, 128]);
        let view = RgbaView::new(4, 4, &data).unwrap();
        let on_white = sample_backdrop(view, rect(0.0, 0.0, 4.0, 4.0), 1.0, WHITE).unwrap();
        let black = Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        };
        let on_black = sample_backdrop(view, rect(0.0, 0.0, 4.0, 4.0), 1.0, black).unwrap();
        let grey = Color {
            r: 0,
            g: 0,
            b: 0,
            a: 128,
        }
        .composite_over(WHITE);
        assert_eq!(on_white.luminance[0], grey.relative_luminance());
        assert_eq!(on_black.luminance[0], 0.0);
    }

    /// Schachbrett aus 2×2-CSS-Feldern bei dpr 2 (4×4 Gerätepixel je Feld):
    /// weiß/schwarz, die Box deckt genau 2×2 Felder ab.
    #[test]
    fn checkerboard_at_dpr_2_reads_the_right_pixels() {
        let (w, h) = (32u32, 32u32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let white = ((x / 4) + (y / 4)) % 2 == 0;
                let v = if white { 255 } else { 0 };
                let i = ((y * w + x) * 4) as usize;
                data[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let view = RgbaView::new(w, h, &data).unwrap();
        let opts = SampleOptions {
            inset: 0,
            max_samples: 1 << 20,
        };
        // CSS 0..4 x 0..4 = Geräte 0..8 x 0..8: zwei mal zwei Felder, halb weiß.
        let b = sample_backdrop_with(view, rect(0.0, 0.0, 4.0, 4.0), 2.0, WHITE, &opts).unwrap();
        assert_eq!(b.luminance.len(), 64);
        let whites = b.luminance.iter().filter(|l| **l == 1.0).count();
        assert_eq!(whites, 32);
        // CSS 2..4 x 0..2 = Geräte 4..8 x 0..4: genau ein schwarzes Feld.
        let b = sample_backdrop_with(view, rect(2.0, 0.0, 2.0, 2.0), 2.0, WHITE, &opts).unwrap();
        assert_eq!(b.luminance.len(), 16);
        assert!(b.luminance.iter().all(|l| *l == 0.0));
    }

    #[test]
    fn median_and_p40_agree_with_the_a11y_rules_method() {
        // Verlauf von Schwarz nach Weiß, 64 Spalten, dpr 1.
        let (w, h) = (64u32, 4u32);
        let mut data = Vec::new();
        for _y in 0..h {
            for x in 0..w {
                let v = (x * 255 / (w - 1)) as u8;
                data.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let view = RgbaView::new(w, h, &data).unwrap();
        let opts = SampleOptions {
            inset: 0,
            max_samples: 1 << 20,
        };
        let b = sample_backdrop_with(view, rect(0.0, 0.0, 64.0, 4.0), 1.0, WHITE, &opts).unwrap();
        let text = Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        };
        let (median, p40) = span(text, &b.luminance);
        // Schwarzer Text: hellere Teile → hoher Kontrast; p40 ≤ median.
        assert!(median > p40);
        // Unabhängig nachgerechnet aus den Pixelwerten über Color::contrast_ratio.
        let mut direct: Vec<f64> = (0..w)
            .flat_map(|x| {
                let v = (x * 255 / (w - 1)) as u8;
                let bg = Color {
                    r: v,
                    g: v,
                    b: v,
                    a: 255,
                };
                std::iter::repeat_n(text.contrast_ratio(bg), h as usize)
            })
            .collect();
        direct.sort_by(f64::total_cmp);
        let q = |q: f64| direct[((direct.len() as f64 * q) as usize).min(direct.len() - 1)];
        assert!((median - q(0.5)).abs() < 1e-9);
        assert!((p40 - q(0.4)).abs() < 1e-9);
    }

    #[test]
    fn inset_skips_the_border_but_keeps_tiny_boxes() {
        // 10×10 weiß mit 1-px-Rahmen schwarz.
        let mut data = crate::pixels::testing::solid(10, 10, [255, 255, 255, 255]);
        for i in 0..10usize {
            for (x, y) in [(i, 0), (i, 9), (0, i), (9, i)] {
                let p = (y * 10 + x) * 4;
                data[p..p + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        let view = RgbaView::new(10, 10, &data).unwrap();
        let full = SampleOptions {
            inset: 0,
            max_samples: 1 << 20,
        };
        let with_border =
            sample_backdrop_with(view, rect(0.0, 0.0, 10.0, 10.0), 1.0, WHITE, &full).unwrap();
        assert!(with_border.luminance.contains(&0.0));
        let inner = sample_backdrop(view, rect(0.0, 0.0, 10.0, 10.0), 1.0, WHITE).unwrap();
        assert_eq!(inner.luminance.len(), 64);
        assert!(inner.luminance.iter().all(|l| *l == 1.0));
        // 2×2: ein Inset von 1 ließe nichts übrig → ganze Box.
        let tiny = sample_backdrop(view, rect(4.0, 4.0, 2.0, 2.0), 1.0, WHITE).unwrap();
        assert_eq!(tiny.luminance.len(), 4);
    }

    #[test]
    fn large_boxes_are_strided() {
        let data = crate::pixels::testing::solid(400, 400, [10, 10, 10, 255]);
        let view = RgbaView::new(400, 400, &data).unwrap();
        let b = sample_backdrop(view, rect(0.0, 0.0, 400.0, 400.0), 1.0, WHITE).unwrap();
        assert!(!b.luminance.is_empty() && b.luminance.len() <= 4096);
    }

    #[test]
    fn nothing_to_sample_gives_none() {
        let data = crate::pixels::testing::solid(8, 8, [0, 0, 0, 255]);
        let view = RgbaView::new(8, 8, &data).unwrap();
        assert!(sample_backdrop(view, rect(20.0, 20.0, 4.0, 4.0), 1.0, WHITE).is_none());
        assert!(sample_backdrop(view, rect(0.0, 0.0, 4.0, 4.0), 0.0, WHITE).is_none());
        let broken = RgbaView {
            width: 8,
            height: 8,
            data: &data[..10],
        };
        assert!(sample_backdrop(broken, rect(0.0, 0.0, 4.0, 4.0), 1.0, WHITE).is_none());
    }
}
