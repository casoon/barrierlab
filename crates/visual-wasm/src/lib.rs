//! Die WASM-Grenze der visuellen Audit-Suite.
//!
//! Dieses Crate enthält **keine eigene Prüfung**. Es übersetzt flache
//! Spalten und rohe RGBA-Bytes aus dem Browser in die Typen von
//! `visual-audit`, `pixel-diff` und `visual-evidence` und gibt deren Ergebnis
//! zurück — Berichte im gemeinsamen Befundmodell (`a11y-report`). Eine Regel
//! gehört nach `visual-audit`.
//!
//! Der Browser liefert den Screenshot als `ImageData.data` (RGBA8). Deshalb
//! hängt das Bundle weder an einem PNG-Codec noch an SHA-256
//! (`visual-evidence` ohne `hash`/`png`, `pixel-diff` ohne `png`).
//!
//! Die Logik steckt in einfachen Funktionen und in [`Capture`]; die
//! `wasm_bindgen`-Hüllen darunter übersetzen nur Fehler und Rückgabewerte.
//! Spalten, die einander widersprechen, ergeben einen `Error` in JavaScript,
//! nie einen Panic.
//!
//! # Flag-Bits
//!
//! `flags` hat je Box ein `u16`. Unbekannte Bits sind ein Fehler.
//!
//! | Bit | Wert | Feld in `VisualBox` |
//! |---|---|---|
//! | 0 | `0x001` | `is_text` |
//! | 1 | `0x002` | `is_interactive` |
//! | 2 | `0x004` | `is_image` |
//! | 3 | `0x008` | `is_fixed_or_sticky` |
//! | 4 | `0x010` | `overflow_clips` |
//! | 5 | `0x020` | `two_dimensional` |
//!
//! `in_running_text`, `inline_level`, `native_control`, `essential` und
//! `destination` fehlen absichtlich: keine Regel von `visual-audit` liest sie.
//!
//! # Paint-Reihenfolge (`top_nodes`)
//!
//! `top_node_counts` hat je Box einen `i32`: `-1` heißt „kein Treffertest für
//! diese Box“ (`top_nodes: None`), `n >= 0` heißt, dass `n` Einträge aus
//! `top_node_idx` zu dieser Box gehören. `top_node_idx` ist die Verkettung
//! dieser Einträge in Boxreihenfolge, jeder ein Index in `node_ids`. Beide leer:
//! keine Box trägt die Angabe, `visual/fixed-obscures-content` läuft nicht
//! (`capability_missing`).

#![forbid(unsafe_code)]

use a11y_dom::{Color, Rect};
use a11y_report::Report;
use pixel_diff::{PixelRect, RgbaView};
use serde::{Deserialize, Serialize};
use visual_audit::{
    BaselinePolicy, BaselineVerdict, IgnoreRegion, Locale, SampleOptions, VisualBox,
    VisualSnapshot, baseline_report_in, compare_baseline, css_to_device_rect, run_in,
    sample_backdrop_with,
};
use visual_evidence::{Annotation, RgbaColor, RgbaImage, draw_annotations};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const _REPORT_TS: &str = include_str!("report.d.ts");

/// Bit-Belegung von `flags`. Siehe die Tabelle in der Moduldokumentation.
pub mod flag {
    pub const IS_TEXT: u16 = 1 << 0;
    pub const IS_INTERACTIVE: u16 = 1 << 1;
    pub const IS_IMAGE: u16 = 1 << 2;
    pub const IS_FIXED_OR_STICKY: u16 = 1 << 3;
    pub const OVERFLOW_CLIPS: u16 = 1 << 4;
    pub const TWO_DIMENSIONAL: u16 = 1 << 5;
    /// Alle belegten Bits.
    pub const ALL: u16 = (1 << 6) - 1;
}

/// Die Spalten einer Box-Liste, wie der Collector sie liefert.
///
/// `node_ids` gibt die Länge vor. `text_colors` ist optional: leer heißt „für
/// keine Box bekannt“, sonst je Box ein Eintrag. `top_node_counts` und
/// `top_node_idx` kodieren `VisualBox::top_nodes`, siehe Moduldokumentation.
#[derive(Debug, Clone, Copy, Default)]
pub struct Columns<'a> {
    pub node_ids: &'a [String],
    /// Index des Elternknotens in `node_ids`, `-1` ohne Eltern.
    pub parent_idx: &'a [i32],
    /// Vier Werte je Box: x, y, Breite, Höhe in CSS-Pixeln.
    pub rects_xywh: &'a [f32],
    pub flags: &'a [u16],
    /// Textfarbe als `0xRRGGBB`, `-1` für unbekannt.
    pub text_colors: &'a [i32],
    /// Je Box Anzahl der Einträge in `top_node_idx`, `-1` ohne Treffertest.
    pub top_node_counts: &'a [i32],
    /// Zuoberst liegende Knoten je Box, als Indizes in `node_ids`.
    pub top_node_idx: &'a [i32],
}

/// Der Screenshot samt Auflösung. Alles, was Pixel braucht, hängt daran.
#[derive(Debug, Clone)]
pub struct Capture {
    width: u32,
    height: u32,
    dpr: f32,
    rgba: Vec<u8>,
}

/// Ergebnis von [`Capture::diff_against`].
#[derive(Debug, Clone, Serialize)]
pub struct BaselineResult {
    pub outcome: BaselineVerdict,
    pub report: Report,
}

/// Die Sprache aus dem Text des Aufrufers. Ohne Angabe Englisch; `"de"` nur
/// mit dem Feature `de`, sonst ein Fehler statt stillem Englisch.
pub fn parse_locale(locale: Option<&str>) -> Result<Locale, String> {
    match locale {
        None | Some("en") => Ok(Locale::En),
        #[cfg(feature = "de")]
        Some("de") => Ok(Locale::De),
        #[cfg(not(feature = "de"))]
        Some("de") => Err("locale \"de\" is not compiled in (feature `de`)".to_string()),
        Some(other) => Err(format!(
            "unknown locale {other:?} (expected \"en\" or \"de\")"
        )),
    }
}

fn viewport_rect(v: [f32; 4]) -> Result<Rect, String> {
    if !v.iter().all(|n| n.is_finite()) {
        return Err("the viewport must consist of finite numbers".to_string());
    }
    if v[2] <= 0.0 || v[3] <= 0.0 {
        return Err("the viewport width and height must be positive".to_string());
    }
    Ok(Rect {
        x: v[0],
        y: v[1],
        width: v[2],
        height: v[3],
    })
}

/// Baut die Boxen aus den Spalten. Prüft Längen, Indizes, Bits und Zahlen.
pub fn build_boxes(c: &Columns<'_>) -> Result<Vec<VisualBox>, String> {
    let n = c.node_ids.len();
    let same = |name: &str, len: usize, want: usize| {
        if len == want {
            Ok(())
        } else {
            Err(format!(
                "column `{name}` has {len} entries, expected {want} (node_ids has {n})"
            ))
        }
    };
    same("parent_idx", c.parent_idx.len(), n)?;
    same("rects_xywh", c.rects_xywh.len(), n * 4)?;
    same("flags", c.flags.len(), n)?;
    if !c.text_colors.is_empty() {
        same("text_colors", c.text_colors.len(), n)?;
    }
    if c.top_node_counts.is_empty() {
        if !c.top_node_idx.is_empty() {
            return Err("top_node_idx is set but top_node_counts is empty".to_string());
        }
    } else {
        same("top_node_counts", c.top_node_counts.len(), n)?;
        let mut total = 0usize;
        for (i, &k) in c.top_node_counts.iter().enumerate() {
            if k < -1 {
                return Err(format!("box {i}: top node count {k} is below -1"));
            }
            total = total
                .checked_add(k.max(0) as usize)
                .ok_or_else(|| "top node counts overflow".to_string())?;
        }
        if total != c.top_node_idx.len() {
            return Err(format!(
                "top_node_idx has {} entries, top_node_counts add up to {total}",
                c.top_node_idx.len()
            ));
        }
        if let Some(&bad) = c.top_node_idx.iter().find(|&&t| t < 0 || t as usize >= n) {
            return Err(format!("top node index {bad} is out of range"));
        }
    }

    let mut boxes = Vec::with_capacity(n);
    let mut next_top = 0usize;
    for i in 0..n {
        let r = &c.rects_xywh[i * 4..i * 4 + 4];
        if !r.iter().all(|v| v.is_finite()) {
            return Err(format!("box {i}: the rectangle is not finite"));
        }
        let mut b = VisualBox::new(
            c.node_ids[i].clone(),
            Rect {
                x: r[0],
                y: r[1],
                width: r[2],
                height: r[3],
            },
        );
        let p = c.parent_idx[i];
        if p != -1 {
            if p < 0 || p as usize >= n || p as usize == i {
                return Err(format!("box {i}: parent index {p} is out of range"));
            }
            b.parent_id = Some(c.node_ids[p as usize].clone());
        }
        let f = c.flags[i];
        if f & !flag::ALL != 0 {
            return Err(format!(
                "box {i}: unknown flag bits {:#06x}",
                f & !flag::ALL
            ));
        }
        let on = |bit: u16| f & bit != 0;
        b.is_text = on(flag::IS_TEXT);
        b.is_interactive = on(flag::IS_INTERACTIVE);
        b.is_image = on(flag::IS_IMAGE);
        b.is_fixed_or_sticky = on(flag::IS_FIXED_OR_STICKY);
        b.overflow_clips = on(flag::OVERFLOW_CLIPS);
        b.two_dimensional = on(flag::TWO_DIMENSIONAL);
        if let Some(&t) = c.text_colors.get(i)
            && t != -1
        {
            if !(0..=0xFF_FFFF).contains(&t) {
                return Err(format!("box {i}: text color {t} is not -1 or 0xRRGGBB"));
            }
            b.text_color = Some(color_from_rgb(t as u32));
        }
        if let Some(&k) = c.top_node_counts.get(i)
            && k >= 0
        {
            let k = k as usize;
            b.top_nodes = Some(
                c.top_node_idx[next_top..next_top + k]
                    .iter()
                    .map(|&t| c.node_ids[t as usize].clone())
                    .collect(),
            );
            next_top += k;
        }
        boxes.push(b);
    }
    Ok(boxes)
}

/// Wie [`build_boxes`], dazu `VisualBox::font_size_px`: je Box die Schriftgröße
/// in CSS-Pixeln, `0` für unbekannt; leer heißt „für keine Box bekannt“.
fn boxes_with_font_sizes(c: &Columns<'_>, font_sizes: &[f32]) -> Result<Vec<VisualBox>, String> {
    let mut boxes = build_boxes(c)?;
    if font_sizes.is_empty() {
        return Ok(boxes);
    }
    if font_sizes.len() != boxes.len() {
        return Err(format!(
            "column `font_sizes` has {} entries, expected {}",
            font_sizes.len(),
            boxes.len()
        ));
    }
    for (i, (b, &px)) in boxes.iter_mut().zip(font_sizes).enumerate() {
        if !(px.is_finite() && px >= 0.0) {
            return Err(format!(
                "box {i}: font size {px} is not 0 or a positive number"
            ));
        }
        b.font_size_px = Some(px).filter(|px| *px > 0.0);
    }
    Ok(boxes)
}

fn color_from_rgb(rgb: u32) -> Color {
    Color {
        r: (rgb >> 16) as u8,
        g: (rgb >> 8) as u8,
        b: rgb as u8,
        a: 255,
    }
}

/// Die Geometrieregeln ohne Screenshot.
///
/// Die pixelbasierten Regeln stehen im Bericht mit
/// `not_run: "capability_missing"` und Grund — nie als bestanden. Das ist der
/// Weg, wenn der Browser keinen Screenshot liefert (etwa ein „tainted“
/// Canvas). `viewport` ist `[x, y, Breite, Höhe]` in CSS-Pixeln.
pub fn run_audit_geometry(
    viewport: [f32; 4],
    columns: &Columns<'_>,
    locale: Option<&str>,
) -> Result<Report, String> {
    run_audit_geometry_with_font_sizes(viewport, columns, &[], locale)
}

/// [`run_audit_geometry`] mit den Schriftgrößen je Box (`0` für unbekannt, leer
/// für „keine`).
pub fn run_audit_geometry_with_font_sizes(
    viewport: [f32; 4],
    columns: &Columns<'_>,
    font_sizes: &[f32],
    locale: Option<&str>,
) -> Result<Report, String> {
    let snapshot = VisualSnapshot {
        viewport: viewport_rect(viewport)?,
        device_pixel_ratio: 1.0,
        screenshot: None,
        boxes: boxes_with_font_sizes(columns, font_sizes)?,
    };
    Ok(run_in(&snapshot, parse_locale(locale)?))
}

impl Capture {
    /// Nimmt `ImageData.data` entgegen. Fehler bei falscher Pufferlänge,
    /// Nullgröße oder einem `dpr`, das nicht endlich und positiv ist.
    pub fn new(width: u32, height: u32, dpr: f32, rgba: Vec<u8>) -> Result<Capture, String> {
        RgbaView::new(width, height, &rgba).map_err(|e| e.to_string())?;
        if !(dpr.is_finite() && dpr > 0.0) {
            return Err(format!("device pixel ratio {dpr} is not a positive number"));
        }
        Ok(Capture {
            width,
            height,
            dpr,
            rgba,
        })
    }

    fn view(&self) -> RgbaView<'_> {
        RgbaView {
            width: self.width,
            height: self.height,
            data: &self.rgba,
        }
    }

    /// Je Rechteck die Leuchtdichten der Hintergrundproben, oder `None`, wenn
    /// sich nichts abtasten lässt (leer, außerhalb des Bilds, nicht endlich).
    ///
    /// Rechtecke: vier Werte je Box in CSS-Pixeln im Koordinatensystem des
    /// Screenshots. `canvas` ist `0xRRGGBB`, Vorgabe Weiß.
    pub fn sample_backdrops(
        &self,
        rects_xywh: &[f32],
        canvas: Option<u32>,
    ) -> Result<Vec<Option<Vec<f64>>>, String> {
        if !rects_xywh.len().is_multiple_of(4) {
            return Err(format!(
                "rects_xywh has {} entries, expected a multiple of 4",
                rects_xywh.len()
            ));
        }
        let canvas = color_from_rgb(canvas.unwrap_or(0xFF_FFFF).min(0xFF_FFFF));
        Ok(rects_xywh
            .as_chunks::<4>()
            .0
            .iter()
            .map(|r| {
                let rect = Rect {
                    x: r[0],
                    y: r[1],
                    width: r[2],
                    height: r[3],
                };
                sample_backdrop_with(
                    self.view(),
                    rect,
                    self.dpr,
                    canvas,
                    &SampleOptions::default(),
                )
                .map(|b| b.luminance)
            })
            .collect())
    }

    /// Alle Regeln von `visual_audit::run_in` mit Screenshot.
    ///
    /// `viewport` ist `[x, y, Breite, Höhe]` in CSS-Pixeln: der sichtbare
    /// Ausschnitt im Koordinatensystem der Boxen; Pixel `(0, 0)` des
    /// Screenshots liegt bei `x, y`.
    pub fn run_audit(
        &self,
        viewport: [f32; 4],
        columns: &Columns<'_>,
        locale: Option<&str>,
    ) -> Result<Report, String> {
        self.run_audit_with_font_sizes(viewport, columns, &[], locale)
    }

    /// [`Capture::run_audit`] mit den Schriftgrößen je Box (`0` für unbekannt,
    /// leer für „keine“).
    pub fn run_audit_with_font_sizes(
        &self,
        viewport: [f32; 4],
        columns: &Columns<'_>,
        font_sizes: &[f32],
        locale: Option<&str>,
    ) -> Result<Report, String> {
        let snapshot = VisualSnapshot {
            viewport: viewport_rect(viewport)?,
            device_pixel_ratio: self.dpr,
            screenshot: Some(self.view()),
            boxes: boxes_with_font_sizes(columns, font_sizes)?,
        };
        Ok(run_in(&snapshot, parse_locale(locale)?))
    }

    /// Vergleicht mit einer Baseline. Eine leere Baseline (0 Bytes, Maße 0)
    /// ist „keine Baseline“: `missing_baseline`, im Bericht `not_run`.
    ///
    /// `ignore_rects_xywh`: vier Werte je Bereich in CSS-Pixeln im
    /// Koordinatensystem des Screenshots; ein Bereich außerhalb des Bilds wird
    /// ausgelassen. Übrige Toleranzen sind die Vorgaben von `BaselinePolicy`.
    pub fn diff_against(
        &self,
        baseline_rgba: &[u8],
        baseline_width: u32,
        baseline_height: u32,
        threshold: f64,
        ignore_rects_xywh: &[f32],
        locale: Option<&str>,
    ) -> Result<BaselineResult, String> {
        if !ignore_rects_xywh.len().is_multiple_of(4) {
            return Err(format!(
                "ignore_rects_xywh has {} entries, expected a multiple of 4",
                ignore_rects_xywh.len()
            ));
        }
        let locale = parse_locale(locale)?;
        let baseline = if baseline_rgba.is_empty() && baseline_width == 0 && baseline_height == 0 {
            None
        } else {
            Some(
                RgbaView::new(baseline_width, baseline_height, baseline_rgba)
                    .map_err(|e| format!("baseline: {e}"))?,
            )
        };
        let ignore_regions = ignore_rects_xywh
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let rect = Rect {
                    x: r[0],
                    y: r[1],
                    width: r[2],
                    height: r[3],
                };
                css_to_device_rect(rect, self.dpr, self.width, self.height).map(|rect| {
                    IgnoreRegion {
                        name: format!("ignore-{i}"),
                        rect,
                    }
                })
            })
            .collect();
        let policy = BaselinePolicy {
            threshold,
            ignore_regions,
            ..BaselinePolicy::default()
        };
        let outcome =
            compare_baseline(baseline, self.view(), &policy).map_err(|e| e.to_string())?;
        let report = baseline_report_in(&outcome, locale);
        Ok(BaselineResult { outcome, report })
    }

    /// Eine Kopie des Screenshots mit den Markierungen (`on_screenshot`)
    /// oder eine durchsichtige Ebene gleicher Größe, rohes RGBA.
    ///
    /// `annotations_json` ist ein JSON-Array von Objekten
    /// `{ x, y, width, height, stroke?, stroke_width?, fill?, badge? }`
    /// (Rechteck in CSS-Pixeln des Screenshots). Eine Markierung, die ganz
    /// außerhalb des Bilds liegt, wird ausgelassen.
    pub fn render_overlay(
        &self,
        annotations_json: &str,
        on_screenshot: bool,
    ) -> Result<Vec<u8>, String> {
        let dtos: Vec<AnnotationDto> =
            serde_json::from_str(annotations_json).map_err(|e| format!("annotations: {e}"))?;
        let annotations: Vec<Annotation> = dtos
            .iter()
            .filter_map(|a| {
                let rect = css_to_device_rect(
                    Rect {
                        x: a.x,
                        y: a.y,
                        width: a.width,
                        height: a.height,
                    },
                    self.dpr,
                    self.width,
                    self.height,
                )?;
                Some(Annotation {
                    rect: PixelRect::new(rect.x, rect.y, rect.width, rect.height),
                    stroke: a.stroke.map_or(RgbaColor::rgb(255, 0, 0), rgba),
                    stroke_width: a.stroke_width.unwrap_or(2),
                    fill: a.fill.map(rgba),
                    badge_index: a.badge,
                })
            })
            .collect();
        let mut image = if on_screenshot {
            RgbaImage::new(self.width, self.height, self.rgba.clone())
        } else {
            RgbaImage::transparent(self.width, self.height)
        }
        .map_err(|e| e.to_string())?;
        draw_annotations(&mut image, &annotations);
        Ok(image.data)
    }
}

fn rgba(c: [u8; 4]) -> RgbaColor {
    RgbaColor::new(c[0], c[1], c[2], c[3])
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnnotationDto {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    stroke: Option<[u8; 4]>,
    stroke_width: Option<u32>,
    fill: Option<[u8; 4]>,
    badge: Option<u32>,
}

// ---------------------------------------------------------------------------
// wasm-bindgen-Hüllen: übersetzen nur Fehler und Rückgabewerte.
// ---------------------------------------------------------------------------

fn js_err(message: String) -> JsValue {
    JsError::new(&message).into()
}

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::new().serialize_missing_as_null(true))
        .map_err(JsValue::from)
}

fn viewport(x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    [x, y, w, h]
}

/// Läuft nur die Geometrieregeln, ohne Screenshot: siehe [`run_audit_geometry`].
#[wasm_bindgen(js_name = runAuditGeometry, unchecked_return_type = "Report")]
#[allow(clippy::too_many_arguments)]
pub fn run_audit_geometry_js(
    viewport_x: f32,
    viewport_y: f32,
    viewport_w: f32,
    viewport_h: f32,
    node_ids: Vec<String>,
    parent_idx: Vec<i32>,
    rects_xywh: Vec<f32>,
    flags: Vec<u16>,
    text_colors: Vec<i32>,
    top_node_counts: Vec<i32>,
    top_node_idx: Vec<i32>,
    locale: Option<String>,
    font_sizes: Option<Vec<f32>>,
) -> Result<JsValue, JsValue> {
    let columns = Columns {
        node_ids: &node_ids,
        parent_idx: &parent_idx,
        rects_xywh: &rects_xywh,
        flags: &flags,
        text_colors: &text_colors,
        top_node_counts: &top_node_counts,
        top_node_idx: &top_node_idx,
    };
    let report = run_audit_geometry_with_font_sizes(
        viewport(viewport_x, viewport_y, viewport_w, viewport_h),
        &columns,
        &font_sizes.unwrap_or_default(),
        locale.as_deref(),
    )
    .map_err(js_err)?;
    to_js(&report)
}

/// Ein Screenshot (RGBA8 vom Canvas) und alles, was Pixel braucht.
#[wasm_bindgen]
pub struct VisualScan {
    inner: Capture,
}

#[wasm_bindgen]
impl VisualScan {
    /// Nimmt `ImageData.data` entgegen; wirft, wenn die Länge nicht
    /// `width × height × 4` ist oder `dpr` nicht positiv.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32, dpr: f32, rgba: Vec<u8>) -> Result<VisualScan, JsValue> {
        Capture::new(width, height, dpr, rgba)
            .map(|inner| VisualScan { inner })
            .map_err(js_err)
    }

    /// Siehe [`Capture::sample_backdrops`].
    #[wasm_bindgen(js_name = sampleBackdrops, unchecked_return_type = "(number[] | null)[]")]
    pub fn sample_backdrops(
        &self,
        rects_xywh: Vec<f32>,
        canvas: Option<u32>,
    ) -> Result<JsValue, JsValue> {
        let samples = self
            .inner
            .sample_backdrops(&rects_xywh, canvas)
            .map_err(js_err)?;
        to_js(&samples)
    }

    /// Siehe [`Capture::run_audit`].
    #[wasm_bindgen(js_name = runAudit, unchecked_return_type = "Report")]
    #[allow(clippy::too_many_arguments)]
    pub fn run_audit(
        &self,
        viewport_x: f32,
        viewport_y: f32,
        viewport_w: f32,
        viewport_h: f32,
        node_ids: Vec<String>,
        parent_idx: Vec<i32>,
        rects_xywh: Vec<f32>,
        flags: Vec<u16>,
        text_colors: Vec<i32>,
        top_node_counts: Vec<i32>,
        top_node_idx: Vec<i32>,
        locale: Option<String>,
        font_sizes: Option<Vec<f32>>,
    ) -> Result<JsValue, JsValue> {
        let columns = Columns {
            node_ids: &node_ids,
            parent_idx: &parent_idx,
            rects_xywh: &rects_xywh,
            flags: &flags,
            text_colors: &text_colors,
            top_node_counts: &top_node_counts,
            top_node_idx: &top_node_idx,
        };
        let report = self
            .inner
            .run_audit_with_font_sizes(
                viewport(viewport_x, viewport_y, viewport_w, viewport_h),
                &columns,
                &font_sizes.unwrap_or_default(),
                locale.as_deref(),
            )
            .map_err(js_err)?;
        to_js(&report)
    }

    /// Siehe [`Capture::diff_against`].
    #[wasm_bindgen(js_name = diffAgainst, unchecked_return_type = "BaselineResult")]
    pub fn diff_against(
        &self,
        baseline_rgba: Vec<u8>,
        baseline_width: u32,
        baseline_height: u32,
        threshold: f64,
        ignore_rects_xywh: Vec<f32>,
        locale: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let result = self
            .inner
            .diff_against(
                &baseline_rgba,
                baseline_width,
                baseline_height,
                threshold,
                &ignore_rects_xywh,
                locale.as_deref(),
            )
            .map_err(js_err)?;
        to_js(&result)
    }

    /// Siehe [`Capture::render_overlay`]: Screenshot mit Markierungen.
    #[wasm_bindgen(js_name = renderOverlay)]
    pub fn render_overlay(&self, annotations_json: &str) -> Result<Vec<u8>, JsValue> {
        self.inner
            .render_overlay(annotations_json, true)
            .map_err(js_err)
    }

    /// Siehe [`Capture::render_overlay`]: nur die Markierungen auf einer
    /// durchsichtigen Ebene.
    #[wasm_bindgen(js_name = renderOverlayLayer)]
    pub fn render_overlay_layer(&self, annotations_json: &str) -> Result<Vec<u8>, JsValue> {
        self.inner
            .render_overlay(annotations_json, false)
            .map_err(js_err)
    }
}
