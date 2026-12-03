//! Eingabemodell: Screenshot plus Layout-Boxen.

use a11y_dom::{Color, Rect};
use pixel_diff::RgbaView;

/// Eine Momentaufnahme der Seite.
///
/// **Koordinaten:** Alle `Rect` sind CSS-Pixel in *einem* Koordinatensystem
/// (Dokument oder Viewport, je nach Host), und `viewport` ist der sichtbare
/// Ausschnitt darin. Der Screenshot zeigt genau diesen Ausschnitt: Pixel
/// `(0, 0)` des Bilds liegt bei `viewport.x / viewport.y`, die Auflösung ist
/// `device_pixel_ratio` Gerätepixel je CSS-Pixel. Bei einem
/// Ganzseiten-Screenshot ist `viewport` die ganze Seite.
///
/// `boxes` enthält nur Boxen, die dargestellt und sichtbar sind; wer `inert`,
/// `display: none`, `pointer-events: none` oder aus dem Bild geschobene Ziele
/// herausfiltert, bekommt keine Scheinbefunde — die Regeln prüfen das nicht
/// nach.
#[derive(Debug, Clone)]
pub struct VisualSnapshot<'a> {
    pub viewport: Rect,
    pub device_pixel_ratio: f32,
    /// RGBA8. Fehlt er, laufen pixelbasierte Regeln nicht (`NotRun`).
    pub screenshot: Option<RgbaView<'a>>,
    /// Layout-Boxen. Leer: geometriebasierte Regeln laufen nicht (`NotRun`).
    pub boxes: Vec<VisualBox>,
}

/// Eine Box der Seite. Alle Flags sind `false` bzw. `None`, solange der Host
/// nichts anderes meldet ([`VisualBox::new`]).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct VisualBox {
    pub node_id: String,
    /// Elternknoten; verschachtelte Boxen überlappen sich regulär und werden
    /// bei Überlappungsprüfungen nicht verglichen.
    pub parent_id: Option<String>,
    pub rect: Rect,
    pub is_text: bool,
    pub is_interactive: bool,
    pub is_image: bool,
    pub is_fixed_or_sticky: bool,
    /// `overflow: hidden` oder `clip` — nicht `auto`/`scroll`. Bei einer Box,
    /// die ihren Inhalt beschneidet, ist `rect` die Beschneidungskante
    /// (Padding-Box), nicht der Rand.
    pub overflow_clips: bool,
    pub text_color: Option<Color>,
    pub font_size_px: Option<f32>,
    pub font_weight: Option<u16>,
    /// Ziel steht im Fließtext oder seine Größe wird von der Zeilenhöhe
    /// fremden Textes bestimmt (WCAG 2.5.8, Ausnahme „Inline“). Ausgenommen.
    pub in_running_text: bool,
    /// Das Ziel ist inline-artig (`display: inline*`), der Host konnte aber
    /// nicht entscheiden, ob es in einem Satz steht. Ein zu kleines Ziel wird
    /// dann `Review` statt `Fail`.
    pub inline_level: bool,
    /// Vom Browser gesteuertes Bedienelement, ohne Autorenstil (Ausnahme
    /// „User agent control“). Ausgenommen.
    pub native_control: bool,
    /// Die Darstellung ist wesentlich (Ausnahme „Essential“). Ausgenommen.
    pub essential: bool,
    /// Ziel eines Links (`href`), aufgelöst; Grundlage der Ausnahme
    /// „Equivalent“. `None` für alles, was kein Link ist, und für Verweise,
    /// deren Fragment die ganze Funktion ist (`#`, `#abschnitt`).
    pub destination: Option<String>,
}

impl VisualBox {
    pub fn new(node_id: impl Into<String>, rect: Rect) -> Self {
        VisualBox {
            node_id: node_id.into(),
            parent_id: None,
            rect,
            is_text: false,
            is_interactive: false,
            is_image: false,
            is_fixed_or_sticky: false,
            overflow_clips: false,
            text_color: None,
            font_size_px: None,
            font_weight: None,
            in_running_text: false,
            inline_level: false,
            native_control: false,
            essential: false,
            destination: None,
        }
    }

    pub fn with_parent(mut self, parent_id: impl Into<String>) -> Self {
        self.parent_id = Some(parent_id.into());
        self
    }

    pub fn text(mut self) -> Self {
        self.is_text = true;
        self
    }

    pub fn interactive(mut self) -> Self {
        self.is_interactive = true;
        self
    }

    pub fn image(mut self) -> Self {
        self.is_image = true;
        self
    }

    pub fn fixed(mut self) -> Self {
        self.is_fixed_or_sticky = true;
        self
    }

    pub fn clipping(mut self) -> Self {
        self.overflow_clips = true;
        self
    }

    pub fn with_text_color(mut self, c: Color) -> Self {
        self.text_color = Some(c);
        self
    }

    pub fn with_destination(mut self, d: impl Into<String>) -> Self {
        self.destination = Some(d.into());
        self
    }
}
