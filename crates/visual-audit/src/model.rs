//! Eingabemodell: Screenshot plus Layout-Boxen.

use a11y_dom::{Color, Rect};
use pixel_diff::RgbaView;
use serde::Deserialize;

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
    /// fremden Textes bestimmt (WCAG 2.5.8, Ausnahme „Inline“). Wie
    /// `text_color`, `font_weight`, `inline_level`, `native_control`,
    /// `essential` und `destination` wertet keine Regel dieses Crates das Feld
    /// aus.
    pub in_running_text: bool,
    /// Das Ziel ist inline-artig (`display: inline*`), der Host konnte aber
    /// nicht entscheiden, ob es in einem Satz steht.
    pub inline_level: bool,
    /// Vom Browser gesteuertes Bedienelement, ohne Autorenstil (Ausnahme
    /// „User agent control“).
    pub native_control: bool,
    /// Die Darstellung ist wesentlich (WCAG 2.5.8, Ausnahme „Essential“).
    pub essential: bool,
    /// Ziel eines Links (`href`), aufgelöst (WCAG 2.5.8, Ausnahme
    /// „Equivalent“). `None` für alles, was kein Link ist, und für Verweise,
    /// deren Fragment die ganze Funktion ist (`#`, `#abschnitt`).
    pub destination: Option<String>,
    /// Die Box gehört zu zweidimensionalem Inhalt (Datentabelle, Karte,
    /// Diagramm, Video), für den 1.4.10 waagerechtes Scrollen erlaubt. Ein
    /// Überlauf bei 320 CSS-px ist dann `Review` statt `Fail`.
    pub two_dimensional: bool,
    /// Paint-Reihenfolge: die Kennungen der Boxen, die an den Probepunkten
    /// dieser Box (Mitte und vier eingerückte Ecken im sichtbaren Bereich)
    /// zuoberst gezeichnet werden — das Ergebnis eines Treffertests
    /// (`elementsFromPoint`). Enthält die eigene Kennung, wo die Box selbst
    /// oben liegt. `None`: unbekannt; `visual/fixed-obscures-content` urteilt
    /// dann nicht, weil die Geometrie allein nicht sagt, ob eine fixierte Box
    /// über oder unter dem Inhalt liegt (`z-index`, Stapelkontexte).
    pub top_nodes: Option<Vec<String>>,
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
            two_dimensional: false,
            top_nodes: None,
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

    pub fn with_top_nodes<I, S>(mut self, ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.top_nodes = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    pub fn with_destination(mut self, d: impl Into<String>) -> Self {
        self.destination = Some(d.into());
        self
    }
}

/// Die Messung einer Seite, wie sie ein Host als JSON ablegt: Viewport,
/// Pixeldichte und Boxen. Der Screenshot kommt getrennt (PNG) dazu.
///
/// Das JSON-Format ist das von `xtask/collect.mjs`: `viewport` als
/// `{x, y, width, height}`, Rechtecke ebenso, `text_color` als
/// `{r, g, b, a}`; Felder einer Box, die fehlen, haben die Vorgabe von
/// [`VisualBox::new`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VisualCapture {
    pub viewport: RectData,
    pub device_pixel_ratio: f32,
    pub boxes: Vec<VisualBox>,
}

impl VisualCapture {
    /// Fügt den Screenshot hinzu und liefert die Eingabe für [`run`](crate::run).
    pub fn snapshot<'a>(&self, screenshot: Option<RgbaView<'a>>) -> VisualSnapshot<'a> {
        VisualSnapshot {
            viewport: self.viewport.into(),
            device_pixel_ratio: self.device_pixel_ratio,
            screenshot,
            boxes: self.boxes.clone(),
        }
    }
}

/// Ein Rechteck in CSS-Pixeln, serde-fähig (`a11y_dom::Rect` ist es nicht).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct RectData {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl From<RectData> for Rect {
    fn from(r: RectData) -> Rect {
        Rect {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

#[derive(Deserialize)]
struct ColorData {
    r: u8,
    g: u8,
    b: u8,
    #[serde(default = "opaque")]
    a: u8,
}

fn opaque() -> u8 {
    255
}

#[derive(Deserialize)]
struct BoxData {
    node_id: String,
    #[serde(default)]
    parent_id: Option<String>,
    rect: RectData,
    #[serde(default)]
    is_text: bool,
    #[serde(default)]
    is_interactive: bool,
    #[serde(default)]
    is_image: bool,
    #[serde(default)]
    is_fixed_or_sticky: bool,
    #[serde(default)]
    overflow_clips: bool,
    #[serde(default)]
    text_color: Option<ColorData>,
    #[serde(default)]
    font_size_px: Option<f32>,
    #[serde(default)]
    font_weight: Option<u16>,
    #[serde(default)]
    in_running_text: bool,
    #[serde(default)]
    inline_level: bool,
    #[serde(default)]
    native_control: bool,
    #[serde(default)]
    essential: bool,
    #[serde(default)]
    destination: Option<String>,
    #[serde(default)]
    two_dimensional: bool,
    #[serde(default)]
    top_nodes: Option<Vec<String>>,
}

impl<'de> Deserialize<'de> for VisualBox {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let b = BoxData::deserialize(d)?;
        let mut out = VisualBox::new(b.node_id, b.rect.into());
        out.parent_id = b.parent_id;
        out.is_text = b.is_text;
        out.is_interactive = b.is_interactive;
        out.is_image = b.is_image;
        out.is_fixed_or_sticky = b.is_fixed_or_sticky;
        out.overflow_clips = b.overflow_clips;
        out.text_color = b.text_color.map(|c| Color {
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
        });
        out.font_size_px = b.font_size_px;
        out.font_weight = b.font_weight;
        out.in_running_text = b.in_running_text;
        out.inline_level = b.inline_level;
        out.native_control = b.native_control;
        out.essential = b.essential;
        out.destination = b.destination;
        out.two_dimensional = b.two_dimensional;
        out.top_nodes = b.top_nodes;
        Ok(out)
    }
}
