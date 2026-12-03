//! Pixelzugriff auf einen Screenshot.

use a11y_dom::{Color, Rect};
use pixel_diff::{PixelRect, RgbaView};

use crate::geometry::{area, css_to_device_rect, intersection_area};

pub(crate) const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};

/// Stimmt die Länge des Puffers mit `breite × höhe × 4` überein? Die Felder
/// von `RgbaView` sind öffentlich; ein von Hand gebautes Bild darf nicht zu
/// einem Index außerhalb führen.
pub(crate) fn view_is_valid(v: &RgbaView<'_>) -> bool {
    (v.width as usize)
        .checked_mul(v.height as usize)
        .and_then(|n| n.checked_mul(4))
        .is_some_and(|n| n > 0 && n == v.data.len())
}

/// Das Pixel `(x, y)`, Alpha gegen `back` verrechnet (deckend).
pub(crate) fn pixel(v: &RgbaView<'_>, x: u32, y: u32, back: Color) -> Color {
    let i = (y as usize * v.width as usize + x as usize) * 4;
    Color {
        r: v.data[i],
        g: v.data[i + 1],
        b: v.data[i + 2],
        a: v.data[i + 3],
    }
    .composite_over(back)
}

/// Schrittweite, damit ein Gitter über `count` Pixel höchstens etwa `max`
/// Proben liefert (konstante Laufzeit je Box).
pub(crate) fn stride(count: u64, max: u64) -> u32 {
    if count <= max {
        return 1;
    }
    ((count as f64 / max as f64).sqrt().ceil() as u32).max(1)
}

/// Quadrierter RGB-Abstand.
pub(crate) fn dist2(a: Color, b: Color) -> u32 {
    let d = |p: u8, q: u8| u32::from(p.abs_diff(q)).pow(2);
    d(a.r, b.r) + d(a.g, b.g) + d(a.b, b.b)
}

pub(crate) fn max_channel_diff(a: Color, b: Color) -> u8 {
    a.r.abs_diff(b.r)
        .max(a.g.abs_diff(b.g))
        .max(a.b.abs_diff(b.b))
}

/// Ein gültiger Screenshot samt Abbildung von CSS-Rechtecken auf seine Pixel.
pub(crate) struct Pixels<'a> {
    pub view: RgbaView<'a>,
    pub dpr: f32,
    /// CSS-Position des Bildursprungs (`viewport.x`, `viewport.y`).
    pub origin: (f32, f32),
}

impl Pixels<'_> {
    fn local(&self, css: Rect) -> Rect {
        Rect {
            x: css.x - self.origin.0,
            y: css.y - self.origin.1,
            ..css
        }
    }

    /// Der Pixelbereich einer Box (begrenzt auf das Bild), `None` außerhalb.
    pub(crate) fn region(&self, css: Rect) -> Option<PixelRect> {
        css_to_device_rect(self.local(css), self.dpr, self.view.width, self.view.height)
    }

    /// Anteil der Box (0 bis 1), der im Bild liegt.
    pub(crate) fn visible_fraction(&self, css: Rect) -> f64 {
        let l = self.local(css);
        let dpr = f64::from(self.dpr);
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            width: (f64::from(self.view.width) / dpr) as f32,
            height: (f64::from(self.view.height) / dpr) as f32,
        };
        let total = area(&l);
        if total <= 0.0 {
            0.0
        } else {
            intersection_area(&l, &frame) / total
        }
    }

    pub(crate) fn at(&self, x: u32, y: u32) -> Color {
        pixel(&self.view, x, y, WHITE)
    }
}

#[cfg(test)]
pub(crate) mod testing {
    /// Ein einfarbiges RGBA-Bild.
    pub fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        std::iter::repeat_n(rgba, w as usize * h as usize)
            .flatten()
            .collect()
    }
}
