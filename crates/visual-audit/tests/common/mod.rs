#![allow(dead_code)]

use a11y_dom::{Color, Rect};
use pixel_diff::RgbaView;
use visual_audit::{VisualBox, VisualSnapshot};

pub const WHITE: [u8; 4] = [255, 255, 255, 255];
pub const BLACK: [u8; 4] = [0, 0, 0, 255];

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

pub fn color(rgba: [u8; 4]) -> Color {
    Color {
        r: rgba[0],
        g: rgba[1],
        b: rgba[2],
        a: rgba[3],
    }
}

/// Ein beschreibbarer RGBA-Puffer.
pub struct Canvas {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

impl Canvas {
    pub fn new(w: u32, h: u32, fill: [u8; 4]) -> Canvas {
        let data = fill
            .iter()
            .copied()
            .cycle()
            .take(w as usize * h as usize * 4)
            .collect();
        Canvas { w, h, data }
    }

    pub fn set(&mut self, x: u32, y: u32, c: [u8; 4]) {
        let i = (y as usize * self.w as usize + x as usize) * 4;
        self.data[i..i + 4].copy_from_slice(&c);
    }

    pub fn fill(&mut self, x: u32, y: u32, w: u32, h: u32, c: [u8; 4]) {
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                self.set(xx, yy, c);
            }
        }
    }

    pub fn view(&self) -> RgbaView<'_> {
        RgbaView::new(self.w, self.h, &self.data).unwrap()
    }
}

pub fn snapshot<'a>(
    viewport_width: f32,
    viewport_height: f32,
    canvas: Option<&'a Canvas>,
    boxes: Vec<VisualBox>,
) -> VisualSnapshot<'a> {
    VisualSnapshot {
        viewport: rect(0.0, 0.0, viewport_width, viewport_height),
        device_pixel_ratio: 1.0,
        screenshot: canvas.map(Canvas::view),
        boxes,
    }
}

pub fn text(id: &str, r: Rect) -> VisualBox {
    VisualBox::new(id, r).text()
}

pub fn button(id: &str, r: Rect) -> VisualBox {
    VisualBox::new(id, r).interactive()
}
