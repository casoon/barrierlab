use pixel_diff::{PixelRect, RgbaImage, RgbaView};

/// Non-premultiplied RGBA8 colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Opaque colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

/// One highlighted finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    pub rect: PixelRect,
    /// Frame colour (also the badge background).
    pub stroke: RgbaColor,
    /// Frame width in pixels, drawn inside `rect`; 0 draws no frame. A width
    /// of at least half the shorter side fills the whole rectangle.
    pub stroke_width: u32,
    /// Translucent fill of the area inside the frame.
    pub fill: Option<RgbaColor>,
    /// Running number, drawn as a badge at the top-left corner of `rect`.
    pub badge_index: Option<u32>,
}

const DIGITS_5X7: [[u8; 7]; 10] = [
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ],
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
    ],
    [
        0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
    ],
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ],
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ],
    [
        0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
    ],
];

/// Pixel scale of the badge digits and padding inside the badge box.
const BADGE_SCALE: u32 = 2;
const BADGE_PAD: u32 = 2;

/// Draws `annotations` onto a copy of `src`. Frames and fills are drawn in
/// order; all badges follow, so no frame covers a badge. A malformed `src`
/// (wrong buffer length) is copied unchanged instead of panicking.
pub fn render_overlay(src: RgbaView<'_>, annotations: &[Annotation]) -> RgbaImage {
    let mut img = RgbaImage {
        width: src.width,
        height: src.height,
        data: src.data.to_vec(),
    };
    draw_annotations(&mut img, annotations);
    img
}

/// Draws `annotations` directly into `img`. Parts outside the image are
/// clipped; an image with an inconsistent buffer length is left untouched.
pub fn draw_annotations(img: &mut RgbaImage, annotations: &[Annotation]) {
    if !consistent(img) {
        return;
    }
    for a in annotations {
        draw_frame_and_fill(img, a);
    }
    for a in annotations {
        if let Some(n) = a.badge_index
            && a.rect.width > 0
            && a.rect.height > 0
        {
            draw_badge(img, a.rect.x, a.rect.y, n, a.stroke);
        }
    }
}

/// Darkens everything outside the `keep` rectangles by compositing `dim` over
/// it (a "spotlight" on the findings).
pub fn dim_outside(img: &mut RgbaImage, keep: &[PixelRect], dim: RgbaColor) {
    if !consistent(img) || dim.a == 0 || img.width == 0 || img.height == 0 {
        return;
    }
    let (w, h) = (img.width, img.height);
    let clamped: Vec<(usize, usize, u32, u32)> = keep
        .iter()
        .filter_map(|r| {
            let x0 = r.x.min(w);
            let y0 = r.y.min(h);
            let x1 = (u64::from(r.x) + u64::from(r.width)).min(u64::from(w)) as u32;
            let y1 = (u64::from(r.y) + u64::from(r.height)).min(u64::from(h)) as u32;
            (x0 < x1 && y0 < y1).then_some((x0 as usize, x1 as usize, y0, y1))
        })
        .collect();

    let mut row_kept = vec![false; w as usize];
    for y in 0..h {
        row_kept.fill(false);
        for &(x0, x1, y0, y1) in &clamped {
            if y >= y0 && y < y1 {
                row_kept[x0..x1].fill(true);
            }
        }
        for (x, &is_kept) in row_kept.iter().enumerate() {
            if !is_kept {
                blend(img, x as u32, y, dim);
            }
        }
    }
}

fn consistent(img: &RgbaImage) -> bool {
    (img.width as u64)
        .checked_mul(img.height as u64)
        .and_then(|n| n.checked_mul(4))
        == Some(img.data.len() as u64)
}

fn draw_frame_and_fill(img: &mut RgbaImage, a: &Annotation) {
    let r = a.rect;
    if r.width == 0 || r.height == 0 || r.x >= img.width || r.y >= img.height {
        return;
    }
    let sw = u64::from(a.stroke_width);
    let (rx0, ry0) = (u64::from(r.x), u64::from(r.y));
    let (rx1, ry1) = (rx0 + u64::from(r.width), ry0 + u64::from(r.height));
    let x_end = rx1.min(u64::from(img.width)) as u32;
    let y_end = ry1.min(u64::from(img.height)) as u32;
    for y in r.y..y_end {
        for x in r.x..x_end {
            let (px, py) = (u64::from(x), u64::from(y));
            let in_stroke = sw > 0
                && (px < rx0 + sw
                    || px >= rx1.saturating_sub(sw)
                    || py < ry0 + sw
                    || py >= ry1.saturating_sub(sw));
            if in_stroke {
                blend(img, x, y, a.stroke);
            } else if let Some(fill) = a.fill {
                blend(img, x, y, fill);
            }
        }
    }
}

fn draw_badge(img: &mut RgbaImage, x: u32, y: u32, n: u32, bg: RgbaColor) {
    let mut digits = [0u8; 10];
    let mut len = 0;
    let mut v = n;
    loop {
        digits[len] = (v % 10) as u8;
        len += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    digits[..len].reverse();

    let s = BADGE_SCALE;
    let text_w = len as u32 * 5 * s + (len as u32 - 1) * s;
    let (box_w, box_h) = (text_w + 2 * BADGE_PAD, 7 * s + 2 * BADGE_PAD);
    let bg = RgbaColor { a: 255, ..bg };
    let lum = (299 * u32::from(bg.r) + 587 * u32::from(bg.g) + 114 * u32::from(bg.b)) / 1000;
    let fg = if lum > 140 {
        RgbaColor::rgb(0, 0, 0)
    } else {
        RgbaColor::rgb(255, 255, 255)
    };

    for dy in 0..box_h {
        for dx in 0..box_w {
            put(img, x.saturating_add(dx), y.saturating_add(dy), bg);
        }
    }
    for (i, d) in digits[..len].iter().enumerate() {
        let ox = BADGE_PAD + i as u32 * 6 * s;
        for (row, bits) in DIGITS_5X7[*d as usize].iter().enumerate() {
            for col in 0..5u32 {
                if bits >> (4 - col) & 1 == 1 {
                    for sy in 0..s {
                        for sx in 0..s {
                            put(
                                img,
                                x.saturating_add(ox + col * s + sx),
                                y.saturating_add(BADGE_PAD + row as u32 * s + sy),
                                fg,
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Opaque write, clipped.
fn put(img: &mut RgbaImage, x: u32, y: u32, c: RgbaColor) {
    if x < img.width && y < img.height {
        let i = (y as usize * img.width as usize + x as usize) * 4;
        img.data[i..i + 4].copy_from_slice(&[c.r, c.g, c.b, c.a]);
    }
}

/// Source-over blend of `c` onto pixel `(x, y)`; see the crate docs.
fn blend(img: &mut RgbaImage, x: u32, y: u32, c: RgbaColor) {
    if c.a == 0 || x >= img.width || y >= img.height {
        return;
    }
    let i = (y as usize * img.width as usize + x as usize) * 4;
    let px = &mut img.data[i..i + 4];
    if c.a == 255 {
        px.copy_from_slice(&[c.r, c.g, c.b, 255]);
        return;
    }
    let s = u32::from(c.a);
    let d = u32::from(px[3]);
    let o = 255 * s + d * (255 - s);
    // o > 0 because s > 0.
    let ch = |sc: u8, dc: u8| -> u8 {
        ((u32::from(sc) * s * 255 + u32::from(dc) * d * (255 - s) + o / 2) / o) as u8
    };
    let out = [
        ch(c.r, px[0]),
        ch(c.g, px[1]),
        ch(c.b, px[2]),
        ((o + 127) / 255) as u8,
    ];
    px.copy_from_slice(&out);
}
