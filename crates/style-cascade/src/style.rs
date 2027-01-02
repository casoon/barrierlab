//! Berechnete Stile für das Darstellungs-Tier.
//!
//! Was ohne Layout und Skripte zu bestimmen ist, kommt als `Some`; alles
//! andere als `None` — nie als geratener Wert. Der Kontrast hängt an
//! [`ComputedStyle::background_color`]: ein Hintergrundbild, ein Verlauf, eine
//! Mischung oder ein absolut positioniertes Element machen ihn unbestimmt.

use a11y_dom::{Color, ColorPairs, ComputedStyle, Node, NodeKind, ancestors};

use crate::cascade::{Cascade, Declared, Fehler, Rollback, Specified, ist_revert_layer, uncached};
use crate::color::{parse_color, teile_oberste_ebene};
use crate::pairs::{PaintLayer, compose_color_pairs, gradient_stops, mit_mitten, shadow_tokens};
use crate::value::{font_size_min_px, font_size_px, font_weight, laenge, tokens};

/// SVG-Elemente, deren Inhalt nicht an seiner Stelle gemalt wird
/// (SVG 2 §5.5, „never-rendered elements" und Effektdefinitionen).
const NEVER_PAINTED: &[&str] = &[
    "defs",
    "clippath",
    "mask",
    "pattern",
    "symbol",
    "marker",
    "lineargradient",
    "radialgradient",
    "filter",
];

/// Eine Deckkraft, 0 bis 1 (CSS Color 4 §15.1: Zahl oder Prozent, auf 0 bis 1
/// begrenzt).
fn alpha_value(v: &str) -> Option<f64> {
    let v = v.trim();
    let (zahl, teiler) = match v.strip_suffix('%') {
        Some(z) => (z, 100.0),
        None => (v, 1.0),
    };
    zahl.trim()
        .parse::<f64>()
        .ok()
        .filter(|o| o.is_finite())
        .map(|o| (o / teiler).clamp(0.0, 1.0))
}

/// Wie `background-clip` die Ebenen eines Elements zuschneidet.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Clip {
    No,
    All,
    Mixed,
}

/// Das verwendete Farbschema aus dem Wert von `color-scheme`.
fn used_scheme_is_dark(value: &str, prefers_dark: bool) -> bool {
    let v = value.to_ascii_lowercase();
    let schemes: Vec<bool> = v
        .split_ascii_whitespace()
        .filter_map(|t| match t {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        })
        .collect();
    if schemes.contains(&prefers_dark) {
        prefers_dark
    } else {
        // Das bevorzugte Schema fehlt in der Liste: das erste der Liste,
        // ohne Liste (`normal`) hell.
        schemes.first().copied().unwrap_or(false)
    }
}

/// Ein Versatz (`top` …), der sicher höchstens 0 ist: eine Länge oder ein
/// Prozentwert ≤ 0, oder ein `calc()`-Produkt mit dem Faktor 0, wie
/// Tailwind v4 `inset-0` schreibt (`calc(var(--spacing) * 0)`).
fn versatz_hoechstens_null(v: &str) -> bool {
    let v = v.trim().to_ascii_lowercase();
    if let Some(innen) = v.strip_prefix("calc(").and_then(|r| r.strip_suffix(')')) {
        let faktoren = teile_oberste_ebene(innen, '*');
        return faktoren.len() > 1
            && !faktoren.iter().any(|f| f.contains(['+', '/']))
            && faktoren
                .iter()
                .any(|f| f.trim().parse::<f32>().is_ok_and(|z| z == 0.0));
    }
    laenge(&v, 16.0, 16.0).is_some_and(|l| l <= 0.0)
}

fn element_eltern<'a, N: Node<'a>>(n: N) -> Option<N> {
    n.parent().filter(|p| p.kind() == NodeKind::Element)
}

fn wurzel<'a, N: Node<'a>>(n: N) -> N {
    ancestors(n).last().unwrap_or(n)
}

impl Cascade {
    /// Die Schriftgröße in Pixeln; `None`, wenn sie von `calc()`, `vw` oder
    /// einer unbestimmten Regel abhängt.
    pub fn font_size_px<'a, N: Node<'a>>(&self, n: N) -> Option<f32> {
        self.bind(n);
        if let Some(s) = self.sizes.borrow().get(&n.id()) {
            return *s;
        }
        for e in uncached(n, |id| self.sizes.borrow().contains_key(&id)) {
            let groesse = self.size_below_parent(e);
            self.sizes.borrow_mut().insert(e.id(), groesse);
        }
        self.sizes.borrow()[&n.id()]
    }

    /// [`Cascade::font_size_px`], wenn die Vorfahren schon berechnet sind.
    fn size_below_parent<'a, N: Node<'a>>(&self, n: N) -> Option<f32> {
        let eltern = match element_eltern(n) {
            Some(p) => self.font_size_px(p),
            None => Some(16.0),
        };
        let rem = if element_eltern(n).is_none() {
            Some(16.0)
        } else {
            self.font_size_px(wurzel(n))
        };
        match self.specified(n, "font-size") {
            Specified::Unknown => None,
            Specified::Unset => eltern,
            Specified::Set(v) if v == "inherit" => eltern,
            Specified::Set(v) => match (eltern, rem) {
                (Some(e), Some(r)) => font_size_px(&v, e, r).filter(|x| x.is_finite() && *x >= 0.0),
                _ => None,
            },
        }
    }

    /// Eine sichere Untergrenze der Schriftgröße in Pixeln: die genaue Größe,
    /// wo [`Cascade::font_size_px`] sie kennt, sonst das, was die Größe bei
    /// jedem Viewport mindestens erreicht. `clamp(1.55rem, 2.4vw, 2.25rem)`
    /// ist nie kleiner als `1.55rem`; ein Kind mit `1em`, `150%` oder ohne
    /// eigene Größe erbt die Grenze anteilig. `min()` mit einem
    /// Viewport-Argument, `calc()` und `vw` allein geben keine Grenze (`None`).
    ///
    /// Nur für Entscheidungen, die eine Untergrenze tragen, etwa „großer
    /// Text" (WCAG 1.4.3); `em`-Längen und `line-height` rechnen weiter mit
    /// [`Cascade::font_size_px`].
    pub fn font_size_min_px<'a, N: Node<'a>>(&self, n: N) -> Option<f32> {
        if let Some(px) = self.font_size_px(n) {
            return Some(px);
        }
        if let Some(s) = self.min_sizes.borrow().get(&n.id()) {
            return *s;
        }
        for e in uncached(n, |id| self.min_sizes.borrow().contains_key(&id)) {
            let grenze = match self.font_size_px(e) {
                Some(px) => Some(px),
                None => self.min_size_below_parent(e),
            };
            self.min_sizes.borrow_mut().insert(e.id(), grenze);
        }
        self.min_sizes.borrow()[&n.id()]
    }

    fn min_size_below_parent<'a, N: Node<'a>>(&self, n: N) -> Option<f32> {
        let eltern = match element_eltern(n) {
            Some(p) => self.font_size_min_px(p),
            None => Some(16.0),
        };
        let rem = if element_eltern(n).is_none() {
            Some(16.0)
        } else {
            self.font_size_min_px(wurzel(n))
        };
        match self.specified(n, "font-size") {
            Specified::Unknown => None,
            Specified::Unset => eltern,
            Specified::Set(v) if v == "inherit" => eltern,
            Specified::Set(v) => match (eltern, rem) {
                (Some(e), Some(r)) => font_size_min_px(&v, e, r),
                _ => None,
            },
        }
    }

    /// Das Schriftgewicht, 1 bis 1000.
    pub fn font_weight<'a, N: Node<'a>>(&self, n: N) -> Option<u16> {
        self.bind(n);
        if let Some(s) = self.weights.borrow().get(&n.id()) {
            return *s;
        }
        for e in uncached(n, |id| self.weights.borrow().contains_key(&id)) {
            let eltern = match element_eltern(e) {
                Some(p) => self.font_weight(p),
                None => Some(400),
            };
            let gewicht = match self.specified(e, "font-weight") {
                Specified::Unknown => None,
                Specified::Unset => eltern,
                Specified::Set(v) if v == "inherit" => eltern,
                Specified::Set(v) => eltern.and_then(|p| font_weight(&v, p)),
            };
            self.weights.borrow_mut().insert(e.id(), gewicht);
        }
        self.weights.borrow()[&n.id()]
    }

    /// Die Textfarbe samt Alpha. `None`, wenn sie sich nicht lesen lässt.
    pub fn color<'a, N: Node<'a>>(&self, n: N) -> Option<Color> {
        // `currentcolor` meint die Farbe des Elternelements.
        let mut e = n;
        loop {
            match self.specified(e, "color") {
                Specified::Unknown => return None,
                // Der Anfangswert ist `CanvasText` des Farbschemas des Elements.
                Specified::Unset => return self.parse_at(e, "canvastext"),
                Specified::Set(v) if v.trim().eq_ignore_ascii_case("currentcolor") => {
                    match element_eltern(e) {
                        Some(p) => e = p,
                        None => return self.parse_at(e, "canvastext"),
                    }
                }
                Specified::Set(v) => return self.parse_at(e, &v),
            }
        }
    }

    /// Ob `n` Text in einem `svg` ist (`text`, `tspan`, `textPath`).
    fn ist_svg_text<'a, N: Node<'a>>(n: N) -> bool {
        matches!(
            n.local_name().to_ascii_lowercase().as_str(),
            "text" | "tspan" | "textpath"
        ) && ancestors(n).any(|a| a.local_name().eq_ignore_ascii_case("svg"))
    }

    /// Der angegebene Wert einer vererbten SVG-Malangabe (`fill`,
    /// `fill-opacity`), klein geschrieben. Vom Element aufwärts: erst die
    /// CSS-Angabe an diesem Element, dann sein Präsentationsattribut (das
    /// schwächste, aber näher als jede geerbte Angabe), sonst weiter zum
    /// Elternelement. `Some(None)`: nicht bestimmbar; `None`: Anfangswert.
    fn svg_paint<'a, N: Node<'a>>(&self, n: N, prop: &str) -> Option<Option<String>> {
        'kette: for a in std::iter::once(n)
            .chain(ancestors(n))
            .filter(|a| a.kind() == NodeKind::Element)
        {
            let mut stand = Rollback::default();
            let wert = loop {
                let w = match self.authored_below(a, prop, &mut stand) {
                    Declared::Unknown | Declared::Pending { .. } => return Some(None),
                    Declared::Value(v) if v.to_ascii_lowercase().contains("var(") => {
                        match self.loese_var(a, &v, 0) {
                            Ok(w) => w,
                            // „Ungültig zur Berechnungszeit": wie `unset`.
                            Err(Fehler::Ungueltig) => continue 'kette,
                            Err(Fehler::Unbekannt) => return Some(None),
                        }
                    }
                    Declared::Value(v) => v,
                    Declared::Nothing => match a.attr(prop) {
                        Some(v) => break v.to_string(),
                        None => continue 'kette,
                    },
                };
                // Erst durch `var()` entstanden: eine Ebene tiefer weitersuchen.
                if !ist_revert_layer(&w) {
                    break w;
                }
            };
            match wert.trim().to_ascii_lowercase().as_str() {
                // Präsentationsattribute gehören zur Autorenherkunft: `revert`
                // geht dahinter zurück, also zum geerbten Wert.
                "inherit" | "unset" | "revert" => {}
                "initial" => return None,
                // Nur noch aus dem Präsentationsattribut selbst.
                "revert-layer" => return Some(None),
                v => return Some(Some(v.to_string())),
            }
        }
        None
    }

    /// Die Farbe, mit der der Text von `n` gemalt wird. Gewöhnlicher Text:
    /// `color`. SVG-Text (`text`, `tspan`, `textPath` in einem `svg`): `fill`
    /// (Anfangswert schwarz, `currentColor` ist `color`, `none` malt nichts,
    /// ein Verweis `url(…)` ist nicht bestimmbar) mit `fill-opacity` im Alpha.
    pub fn text_color<'a, N: Node<'a>>(&self, n: N) -> Option<Color> {
        if !Self::ist_svg_text(n) {
            return self.color(n);
        }
        let farbe = match self.svg_paint(n, "fill") {
            Some(None) => None,
            None => self.parse_at(n, "black"),
            Some(Some(v)) => match v.as_str() {
                "currentcolor" => self.color(n),
                "none" => self.parse_at(n, "transparent"),
                _ => self.parse_at(n, &v),
            },
        }?;
        let deckung = match self.svg_paint(n, "fill-opacity") {
            None => 1.0,
            Some(v) => alpha_value(&v?)?,
        };
        Some(Color {
            a: (f64::from(farbe.a) * deckung).round() as u8,
            ..farbe
        })
    }

    /// Ob unter dem Text `n` in einem `svg` etwas Gemaltes liegen kann: eine
    /// Form mit anderem `fill` als `none`, ein `image`, `use` oder
    /// `foreignObject`, das davor steht. Das gilt für SVG-Text und für
    /// HTML-Text in einem `foreignObject` ohne eigene deckende Fläche. Wo die
    /// Form liegt, weiß eine Kaskade ohne Geometrie nicht; der Hintergrund des
    /// Textes ist dann nicht der des HTML-Vorfahren.
    pub fn svg_text_ueber_formen<'a, N: Node<'a>>(&self, n: N) -> bool {
        let Some(svg) = ancestors(n)
            .filter(|a| a.local_name().eq_ignore_ascii_case("svg"))
            .last()
        else {
            return false;
        };
        if !Self::ist_svg_text(n) && !self.in_bare_foreign_object(n) {
            return false;
        }
        let mut offen: Vec<N> = vec![svg];
        while let Some(e) = offen.pop() {
            if e.id() == n.id() {
                return false;
            }
            let name = e.local_name().to_ascii_lowercase();
            if e.kind() != NodeKind::Element
                || NEVER_PAINTED.contains(&name.as_str())
                || self.not_displayed(e)
            {
                continue;
            }
            match name.as_str() {
                // Ihr Inhalt malt unabhängig vom `fill` an diesem Element.
                "image" | "use" => return true,
                "foreignobject" if ancestors(n).all(|a| a.id() != e.id()) => return true,
                "rect" | "circle" | "ellipse" | "path" | "polygon" | "polyline" if !matches!(self.svg_paint(e, "fill"), Some(Some(v)) if v == "none") =>
                {
                    return true;
                }
                _ => {}
            }
            let start = offen.len();
            offen.extend(e.children());
            offen[start..].reverse();
        }
        false
    }

    /// HTML-Inhalt eines `foreignObject`, der bis dorthin keine deckende
    /// Farbfläche hat.
    fn in_bare_foreign_object<'a, N: Node<'a>>(&self, n: N) -> bool {
        for a in std::iter::once(n).chain(ancestors(n)) {
            if a.local_name().eq_ignore_ascii_case("foreignobject") {
                return true;
            }
            if matches!(
                self.specified(a, "background-color"),
                Specified::Set(v) if self.parse_at(a, &v).is_some_and(|c| c.a == 255)
            ) {
                return false;
            }
        }
        false
    }

    /// `display: none` als CSS-Angabe oder, darunter, als Attribut.
    fn not_displayed<'a, N: Node<'a>>(&self, n: N) -> bool {
        let wert = match self.authored(n, "display") {
            Declared::Value(v) => Some(v),
            Declared::Nothing => n.attr("display").map(str::to_string),
            _ => None,
        };
        wert.is_some_and(|v| v.trim().eq_ignore_ascii_case("none"))
    }

    /// Das verwendete Farbschema am Element, `Some(true)` für dunkel (CSS
    /// Color Adjustment 1 §2.1 und §2.2): `color-scheme` erbt; `normal`
    /// (der Anfangswert) ist hell; steht die bevorzugte Seite der Umgebung in
    /// der Liste, gilt sie, sonst das erste Schema der Liste. `None`, wenn
    /// `color-scheme` unbestimmt ist.
    pub fn is_dark<'a, N: Node<'a>>(&self, n: N) -> Option<bool> {
        match self.specified(n, "color-scheme") {
            Specified::Unknown => None,
            Specified::Unset => Some(false),
            Specified::Set(v) => Some(used_scheme_is_dark(&v, self.environment().dark)),
        }
    }

    /// Liest eine Farbe am Element `n`: `light-dark()` und die Systemfarben
    /// (`canvastext`, `linktext` …) folgen dem Farbschema von `n`.
    fn parse_at<'a, N: Node<'a>>(&self, n: N, v: &str) -> Option<Color> {
        // Hängt der Wert nicht vom Schema ab (die meisten), braucht es dessen
        // Bestimmung nicht: eine unbestimmte `color-scheme`-Angabe macht dann
        // keine feste Farbe unbestimmt.
        let (hell, dunkel) = (parse_color(v, false), parse_color(v, true));
        if hell == dunkel {
            return hell;
        }
        parse_color(v, self.is_dark(n)?)
    }

    /// Die Leinwand hinter allem: `Canvas` im Farbschema des Wurzelelements
    /// (CSS Color Adjustment 1 §2.2).
    fn canvas<'a, N: Node<'a>>(&self, n: N) -> Option<Color> {
        self.parse_at(wurzel(n), "canvas")
    }

    /// Verändern Deckkraft, Filter oder ein Mischmodus an diesem Element oder
    /// einem Vorfahren die Farben, die die DOM-Kette ergibt? Das gilt für Text
    /// und Hintergrund.
    fn darstellung_unsicher<'a, N: Node<'a>>(&self, n: N) -> bool {
        self.mischt_farben(n)
            || std::iter::once(n)
                .chain(ancestors(n))
                .filter(|a| a.kind() == NodeKind::Element)
                .any(|a| self.opazitaet(a).is_none_or(|o| o < 1.0))
    }

    /// Filter oder Mischmodus am Element oder einem Vorfahren: Die Farben der
    /// DOM-Kette sind nicht die gezeichneten.
    fn mischt_farben<'a, N: Node<'a>>(&self, n: N) -> bool {
        std::iter::once(n).chain(ancestors(n)).any(|a| {
            a.kind() == NodeKind::Element
                && (self.ungleich(a, "filter", &["none"])
                    || self.ungleich(a, "mix-blend-mode", &["normal"])
                    || self.ungleich(a, "background-blend-mode", &["normal"]))
        })
    }

    /// Wie `background-clip` die Hintergrundebenen des Elements zuschneidet
    /// (CSS Backgrounds 3 §2.6: die Liste wiederholt sich auf die Zahl der
    /// Bildebenen). `None`, wenn eine Angabe nicht bestimmbar ist. `-webkit-background-clip`
    /// ist derselbe Eigenschaftsname (siehe `ist_eigenschaft`).
    fn clip_mode<'a, N: Node<'a>>(&self, a: N) -> Option<Clip> {
        let ebenen = match self.specified(a, "background-image") {
            Specified::Unknown => return None,
            Specified::Set(v) => teile_oberste_ebene(&v, ',').len().max(1),
            Specified::Unset => 1,
        };
        let mode = match self.specified(a, "background-clip") {
            Specified::Unknown => return None,
            Specified::Unset => Clip::No,
            Specified::Set(v) => {
                let teile = teile_oberste_ebene(&v, ',');
                let text = |k: usize| {
                    tokens(teile[k % teile.len()])
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case("text"))
                };
                match (0..ebenen).filter(|k| text(*k)).count() {
                    0 => Clip::No,
                    k if k == ebenen => Clip::All,
                    _ => Clip::Mixed,
                }
            }
        };
        Some(mode)
    }

    /// `opacity` am Element, 0 bis 1 (CSS Color 4 §15.1: Zahl oder Prozent,
    /// auf 0 bis 1 begrenzt). `None`, wenn unbestimmt oder nicht lesbar.
    fn opazitaet<'a, N: Node<'a>>(&self, a: N) -> Option<f64> {
        match self.specified(a, "opacity") {
            Specified::Unset => Some(1.0),
            Specified::Unknown => None,
            Specified::Set(v) => alpha_value(&v),
        }
    }

    /// Die Farben des `text-shadow` (erbt; CSS Text Decoration 3 §4): leer
    /// ohne Schatten, `None`, wenn ein Schatten keine lesbare Farbe hat. Ohne
    /// Farbangabe gilt `currentcolor`.
    fn schattenfarben<'a, N: Node<'a>>(&self, n: N) -> Option<Vec<Color>> {
        let wert = match self.specified(n, "text-shadow") {
            Specified::Unset => return Some(Vec::new()),
            Specified::Unknown => return None,
            Specified::Set(v) => v,
        };
        shadow_tokens(&wert)
            .into_iter()
            .map(|t| match t {
                Some(t) => self.parse_at(n, t),
                None => self.color(n),
            })
            .collect()
    }

    /// `backdrop-filter` mit mehr als Weichzeichnen: ein Weichzeichner mittelt
    /// nur, was dahinter liegt; Sättigung oder Helligkeit verschieben es.
    fn verschiebt_farben<'a, N: Node<'a>>(&self, a: N) -> bool {
        match self.specified(a, "backdrop-filter") {
            Specified::Unset => false,
            Specified::Unknown => true,
            Specified::Set(v) => {
                let v = v.trim().to_ascii_lowercase();
                v != "none" && !tokens(&v).iter().all(|t| t.starts_with("blur("))
            }
        }
    }

    fn ungleich<'a, N: Node<'a>>(&self, a: N, prop: &str, harmlos: &[&str]) -> bool {
        match self.specified(a, prop) {
            Specified::Unset => false,
            Specified::Unknown => true,
            Specified::Set(v) => !harmlos.contains(&v.trim().to_ascii_lowercase().as_str()),
        }
    }

    /// Steht das Element so, dass der Hintergrund der DOM-Kette nicht der
    /// ist, der hinter ihm liegt? Aus dem Fluss genommene Kästen
    /// (`position: absolute|fixed`) und `backdrop-filter` zählen — aber nur
    /// bis zur ersten deckenden Fläche; die gehört dem Element selbst und
    /// verdeckt, was dahinter liegt.
    ///
    /// Dazu zählt eine Hinterlegung neben der Kette (siehe
    /// [`Self::hinterlegung_unter`]): ein Geschwister des Elements oder eines
    /// Vorfahren bis zur deckenden Fläche, das den Text überdeckt und unter ihm
    /// gemalt wird.
    fn lage_unsicher<'a, N: Node<'a>>(&self, n: N) -> bool {
        // Das Kind der Kette unter `a` und die Ebene des äußersten
        // positionierten Elements darunter: `None` für Text im Fluss.
        let mut unten: Option<N> = None;
        let mut zweig: Option<Option<i32>> = None;
        for a in std::iter::once(n).chain(ancestors(n)) {
            if a.kind() != NodeKind::Element {
                continue;
            }
            if self.hinterlegung_unter(a, unten, zweig) {
                return true;
            }
            if self.ungleich(a, "position", &["static"]) {
                zweig = Some(self.z_ebene(a));
            }
            unten = Some(a);
            let ohne_bild = match self.specified(a, "background-image") {
                Specified::Unset => true,
                Specified::Set(v) => v.trim().eq_ignore_ascii_case("none"),
                Specified::Unknown => false,
            };
            let deckend = ohne_bild
                && matches!(
                    self.specified(a, "background-color"),
                    Specified::Set(v)
                        if self.parse_at(a, &v).is_some_and(|c| c.a == 255)
                );
            if deckend {
                return false;
            }
            if self.ungleich(a, "position", &["static", "relative", "sticky"])
                || self.verschiebt_farben(a)
            {
                return true;
            }
        }
        false
    }

    /// Liegt unter einem Kind von `a` außer `unten` (dem Kind auf dem Weg
    /// zum Text) eine Hinterlegung, die den Text überdeckt? Ohne Layout
    /// erkannt am Muster `position: absolute|fixed` mit allen vier Versätzen
    /// höchstens 0 (`inset: 0`): Der Kasten füllt seinen Containing Block,
    /// und der enthält `a` und damit den Text. Zählt nur mit eigenem
    /// Hintergrund (Farbe, Bild, Verlauf) oder als Bild, Video, Canvas, SVG.
    ///
    /// Malreihenfolge nach CSS 2.1 Anhang E: Text im Fluss (`zweig` ist
    /// `None`) liegt nur über negativem `z-index`; ein positionierter Zweig
    /// über kleinerer Ebene und über gleicher, wenn die Hinterlegung im Baum
    /// vor ihm steht. Was darüber liegt, bleibt unberücksichtigt.
    fn hinterlegung_unter<'a, N: Node<'a>>(
        &self,
        a: N,
        unten: Option<N>,
        zweig: Option<Option<i32>>,
    ) -> bool {
        let mut davor = true;
        for s in a.children() {
            if s.kind() != NodeKind::Element {
                continue;
            }
            if unten.is_some_and(|u| u.id() == s.id()) {
                davor = false;
                continue;
            }
            if !matches!(
                self.specified(s, "position"),
                Specified::Set(p) if matches!(p.trim().to_ascii_lowercase().as_str(), "absolute" | "fixed")
            ) || matches!(self.specified(s, "display"), Specified::Set(d) if d.trim().eq_ignore_ascii_case("none"))
            {
                continue;
            }
            let deckt = ["top", "right", "bottom", "left"].iter().all(|p| {
                matches!(self.specified(s, p), Specified::Set(v) if versatz_hoechstens_null(&v))
            });
            if !deckt || !self.hat_hintergrund(s) {
                continue;
            }
            let darunter = match (self.z_ebene(s), zweig) {
                (None, _) | (_, Some(None)) => true,
                (Some(z), None) => z < 0,
                (Some(z), Some(Some(t))) => z < t || (z == t && davor),
            };
            if darunter {
                return true;
            }
        }
        false
    }

    /// Ein eigener Hintergrund, der nicht ganz durchsichtig ist, oder ein
    /// ersetztes Element mit Bildinhalt. Unbestimmtes zählt als Hintergrund.
    fn hat_hintergrund<'a, N: Node<'a>>(&self, s: N) -> bool {
        if matches!(
            s.local_name(),
            "img" | "picture" | "video" | "canvas" | "svg" | "iframe" | "object" | "embed"
        ) {
            return true;
        }
        let bild = match self.specified(s, "background-image") {
            Specified::Unset => false,
            Specified::Unknown => true,
            Specified::Set(v) => !v.trim().eq_ignore_ascii_case("none"),
        };
        bild || match self.specified(s, "background-color") {
            Specified::Unset => false,
            Specified::Unknown => true,
            Specified::Set(v) if v.trim().eq_ignore_ascii_case("currentcolor") => {
                self.color(s).is_none_or(|c| c.a > 0)
            }
            Specified::Set(v) => self.parse_at(s, &v).is_none_or(|c| c.a > 0),
        }
    }

    /// `z-index` als Ebene; `auto` gilt als 0. `None`, wenn unbestimmt.
    fn z_ebene<'a, N: Node<'a>>(&self, a: N) -> Option<i32> {
        match self.specified(a, "z-index") {
            Specified::Unset => Some(0),
            Specified::Unknown => None,
            Specified::Set(v) => {
                let v = v.trim();
                if v.eq_ignore_ascii_case("auto") {
                    Some(0)
                } else {
                    v.parse().ok()
                }
            }
        }
    }

    /// Der Hintergrund hinter dem Text des Elements: Farben von innen nach
    /// außen übereinandergelegt bis zur ersten deckenden, darunter Weiß.
    /// `None` bei Bild, Verlauf, Mischung, SVG-Formen darunter oder
    /// unbestimmter Regel.
    pub fn effective_background<'a, N: Node<'a>>(&self, n: N) -> Option<Color> {
        if self.darstellung_unsicher(n) || self.lage_unsicher(n) || self.svg_text_ueber_formen(n) {
            return None;
        }
        let grund = self.canvas(n)?;
        let mut schichten = Vec::new();
        for a in std::iter::once(n).chain(ancestors(n)) {
            if a.kind() != NodeKind::Element {
                continue;
            }
            match self.specified(a, "background-image") {
                Specified::Unknown => return None,
                Specified::Set(v) if !v.trim().eq_ignore_ascii_case("none") => return None,
                _ => {}
            }
            match self.specified(a, "background-color") {
                Specified::Unknown => return None,
                Specified::Unset => {}
                Specified::Set(v) => {
                    let c = if v.trim().eq_ignore_ascii_case("currentcolor") {
                        self.color(a)?
                    } else {
                        self.parse_at(a, &v)?
                    };
                    schichten.push(c);
                    if c.a == 255 {
                        break;
                    }
                }
            }
        }
        Some(
            schichten
                .into_iter()
                .rev()
                .fold(grund, |unten, c| c.composite_over(unten)),
        )
    }

    /// Abgetasteter Hintergrund hinter dem Text, wenn dort ein Verlauf liegt:
    /// die Leuchtdichte jeder Farbstufe und der Mitte zwischen je zwei Stufen,
    /// über den Untergrund gelegt. Das sind die Ränder des Verlaufs, nicht jeder
    /// seiner Pixel.
    ///
    /// `None`, wenn der Hintergrund nicht aus Verläufen besteht (ein Bild,
    /// eine unlesbare Stufe, `var()` ohne Wert), schon eine Farbe feststeht
    /// oder die Kette unsicher ist (Deckkraft, Filter, absolute Lage).
    pub fn backdrop_luminances<'a, N: Node<'a>>(&self, n: N) -> Option<Vec<f64>> {
        if self.darstellung_unsicher(n) || self.lage_unsicher(n) || self.svg_text_ueber_formen(n) {
            return None;
        }
        // Von innen nach außen bis zum Element mit dem Bild. Was davor
        // liegt, muss unsichtbar sein, sonst liegt es vor dem Verlauf.
        let mut chain = std::iter::once(n)
            .chain(ancestors(n))
            .filter(|a| a.kind() == NodeKind::Element);
        let mut bild = None;
        // Halbdurchsichtige Farbflächen vor dem Verlauf, von innen nach außen.
        let mut vorn: Vec<Color> = Vec::new();
        for a in chain.by_ref() {
            let hat_bild = match self.specified(a, "background-image") {
                Specified::Unknown => return None,
                Specified::Set(v) if !v.trim().eq_ignore_ascii_case("none") => Some(v),
                _ => None,
            };
            let farbe = match self.specified(a, "background-color") {
                Specified::Unknown => return None,
                Specified::Unset => None,
                Specified::Set(v) if v.trim().eq_ignore_ascii_case("currentcolor") => self.color(a),
                Specified::Set(v) => Some(self.parse_at(a, &v)?),
            };
            if let Some(v) = hat_bild {
                bild = Some((a, v, farbe));
                break;
            }
            if let Some(c) = farbe.filter(|c| c.a > 0) {
                vorn.push(c);
            }
        }
        let (element, wert, eigene_farbe) = bild?;
        let stufen = gradient_stops(&wert, self.is_dark(element)?)?;
        // Untergrund: die eigene Farbe des Elements, dann die Vorfahren.
        let mut unten = vec![];
        if let Some(c) = eigene_farbe {
            unten.push(c);
        }
        if eigene_farbe.is_none_or(|c| c.a < 255) {
            for a in ancestors(element).filter(|a| a.kind() == NodeKind::Element) {
                match self.specified(a, "background-image") {
                    Specified::Unknown => return None,
                    Specified::Set(v) if !v.trim().eq_ignore_ascii_case("none") => return None,
                    _ => {}
                }
                match self.specified(a, "background-color") {
                    Specified::Unknown => return None,
                    Specified::Unset => {}
                    Specified::Set(v) => {
                        let c = if v.trim().eq_ignore_ascii_case("currentcolor") {
                            self.color(a)?
                        } else {
                            self.parse_at(a, &v)?
                        };
                        unten.push(c);
                        if c.a == 255 {
                            break;
                        }
                    }
                }
            }
        }
        let leinwand = self.canvas(n)?;
        let grund = unten
            .into_iter()
            .rev()
            .fold(leinwand, |u, c| c.composite_over(u));
        let farben: Vec<Color> = stufen
            .iter()
            .map(|c| {
                vorn.iter()
                    .rev()
                    .fold(c.composite_over(grund), |u, v| v.composite_over(u))
            })
            .collect();
        Some(
            mit_mitten(farben)
                .iter()
                .map(|c| c.relative_luminance())
                .collect(),
        )
    }

    /// Die Farbpaare (Text, Hintergrund) hinter dem Text des Elements, wenn
    /// eine einzelne Farbe ihn nicht beschreibt, aber jede Stelle genau
    /// bekannt ist: ein Verlauf (je Stufe und Mitte zwischen zwei Stufen ein
    /// Paar), `opacity` an Element oder Vorfahr, ein `text-shadow` (als Halo).
    ///
    /// `opacity` legt die fertig gezeichnete Gruppe mit diesem Anteil über
    /// das, was dahinter liegt (CSS Color 4 §15.1, Compositing 1 §3.3); für
    /// den normalen Mischmodus ist das eine lineare Mischung zwischen beidem,
    /// für Text und Hintergrund gleichermaßen.
    ///
    /// `None`, wenn nichts davon im Spiel ist (dann gelten
    /// [`ComputedStyle::color`] und [`ComputedStyle::background_color`]) oder
    /// die Kette ohnehin unbestimmt ist (Bild, Filter, Mischmodus, absolute
    /// Lage, unbestimmte Regel). Leere Paare: nötig, aber nicht bestimmbar.
    pub fn color_pairs<'a, N: Node<'a>>(&self, n: N) -> Option<ColorPairs> {
        if self.mischt_farben(n) || self.lage_unsicher(n) {
            return None;
        }
        if self.svg_text_ueber_formen(n) {
            // Nötig, aber nicht bestimmbar: die Form hinter dem Text ist unbekannt.
            return Some(ColorPairs::default());
        }
        let kette: Vec<N> = std::iter::once(n)
            .chain(ancestors(n))
            .filter(|a| a.kind() == NodeKind::Element)
            .collect();
        let opaz: Vec<f64> = kette
            .iter()
            .map(|a| self.opazitaet(*a))
            .collect::<Option<_>>()?;
        // `background-clip: text`: Der Hintergrund ist die Füllung des Texts,
        // nicht das, was dahinter liegt. Am Element des Texts selbst ist die
        // Füllung der Vordergrund, gemessen gegen den Grund der Vorfahren.
        // An einem Vorfahren liegt der Text auf dessen Füllung: nötig, aber
        // nicht bestimmbar.
        let modus = self.clip_mode(n)?;
        if modus == Clip::Mixed {
            // Ebenen teils auf den Text, teils auf den Kasten: beides liegt
            // hinter den Glyphen.
            return Some(ColorPairs::default());
        }
        // Der Text liegt auf der Füllung genau eines Vorfahren, wenn dessen
        // Ebenen auf den Text beschnitten sind und dazwischen nichts
        // dazwischenmalt oder den Text aus dem Fluss nimmt.
        let mut quelle: Option<usize> = None;
        for (i, a) in kette.iter().enumerate().skip(1) {
            match self.clip_mode(*a)? {
                Clip::No => {}
                Clip::Mixed => return Some(ColorPairs::default()),
                Clip::All => {
                    if modus != Clip::No || quelle.is_some() {
                        return Some(ColorPairs::default());
                    }
                    quelle = Some(i);
                }
            }
        }
        if let Some(k) = quelle {
            for a in &kette[..k] {
                if self.ungleich(*a, "float", &["none"])
                    || self.ungleich(*a, "transform", &["none"])
                    || self.ungleich(*a, "overflow", &["visible"])
                {
                    return Some(ColorPairs::default());
                }
            }
        }
        let geklippt = modus == Clip::All;
        let mut fuellung: Option<Vec<Color>> = None;
        // Schichten von innen nach außen, bis zur ersten deckenden Farbe,
        // hinter der keine Deckkraft mehr mischt; was dahinter liegt, liest
        // die Kaskade gar nicht erst.
        let mut schichten = Vec::new();
        for (i, a) in kette.iter().enumerate() {
            let gradient = match self.specified(*a, "background-image") {
                Specified::Unknown => return None,
                Specified::Set(v) if !v.trim().eq_ignore_ascii_case("none") => {
                    Some(gradient_stops(&v, self.is_dark(*a)?)?)
                }
                _ => None,
            };
            let background_color = match self.specified(*a, "background-color") {
                Specified::Unknown => return None,
                Specified::Unset => None,
                Specified::Set(v) if v.trim().eq_ignore_ascii_case("currentcolor") => {
                    Some(self.color(*a)?)
                }
                Specified::Set(v) => Some(self.parse_at(*a, &v)?),
            };
            if quelle.is_some_and(|k| i < k) && (gradient.is_some() || background_color.is_some()) {
                // Ein Zwischenelement malt eine eigene Fläche über die Füllung.
                return Some(ColorPairs::default());
            }
            if quelle == Some(i) {
                fuellung = match self.text_fuellung(n, background_color, gradient) {
                    Some(f) => Some(f),
                    None => return Some(ColorPairs::default()),
                };
                schichten.push(PaintLayer {
                    background_color: None,
                    gradient: None,
                    opacity: opaz[i],
                });
                continue;
            }
            if i == 0 && geklippt {
                fuellung = match self.text_fuellung(n, background_color, gradient) {
                    Some(f) => Some(f),
                    None => return Some(ColorPairs::default()),
                };
                schichten.push(PaintLayer {
                    background_color: None,
                    gradient: None,
                    opacity: opaz[0],
                });
                continue;
            }
            let deckend = gradient.is_none() && background_color.is_some_and(|c| c.a == 255);
            schichten.push(PaintLayer {
                background_color,
                gradient,
                opacity: opaz[i],
            });
            if deckend && opaz[i..].iter().all(|o| *o >= 1.0) {
                break;
            }
        }
        let Some(fuellung) = fuellung else {
            return compose_color_pairs(
                self.text_color(n),
                &schichten,
                self.canvas(n),
                self.schattenfarben(n),
            );
        };
        let (canvas, halo) = (self.canvas(n), self.schattenfarben(n));
        let mut alle = ColorPairs::default();
        for (k, f) in fuellung.into_iter().enumerate() {
            let p = match compose_color_pairs(Some(f), &schichten, canvas, halo.clone()) {
                Some(p) => p,
                // Nichts im Spiel außer der Füllung: Grund aus den Schichten.
                None => {
                    let mut grund = canvas?;
                    for l in schichten.iter().rev() {
                        if let Some(c) = l.background_color {
                            grund = c.composite_over(grund);
                        }
                    }
                    ColorPairs {
                        pairs: vec![(f.composite_over(grund), grund)],
                        halo: halo.clone().unwrap_or_default(),
                        opacity: None,
                    }
                }
            };
            if p.pairs.is_empty() {
                return Some(ColorPairs::default());
            }
            if k == 0 {
                alle.halo = p.halo;
                alle.opacity = p.opacity;
            }
            alle.pairs.extend(p.pairs);
        }
        Some(alle)
    }

    /// Die Farben, mit denen der Text eines Elements mit
    /// `background-clip: text` gefüllt ist: bei durchsichtiger Füllung
    /// (`-webkit-text-fill-color: transparent`) die Stufen und Mitten des
    /// eigenen Verlaufs, sonst die Textfarbe. `None`, wenn das nicht
    /// bestimmbar ist.
    fn text_fuellung<'a, N: Node<'a>>(
        &self,
        n: N,
        background_color: Option<Color>,
        gradient: Option<Vec<Color>>,
    ) -> Option<Vec<Color>> {
        let farbe = match self.specified(n, "-webkit-text-fill-color") {
            Specified::Unknown => return None,
            Specified::Unset => self.color(n)?,
            Specified::Set(v) if v.trim().eq_ignore_ascii_case("currentcolor") => self.color(n)?,
            Specified::Set(v) => self.parse_at(n, &v)?,
        };
        if farbe.a == 255 {
            return Some(vec![farbe]);
        }
        if farbe.a != 0 {
            return None;
        }
        let unten = background_color;
        match gradient {
            Some(stufen) => {
                // Ein Verlauf füllt die ganze Fläche; die Farbe darunter
                // scheint nur durch durchsichtige Stufen durch, die nicht
                // gelesen sind.
                if stufen.iter().any(|c| c.a != 255) {
                    return None;
                }
                Some(mit_mitten(stufen))
            }
            None => unten.filter(|c| c.a == 255).map(|c| vec![c]),
        }
    }

    /// Die berechneten Werte, die Regeln des Darstellungs-Tiers lesen.
    ///
    /// Jedes Feld ist einzeln `None`, wenn es nicht bestimmbar ist; die
    /// Kontrastregel meldet das als „nicht bestimmbar", nicht als bestanden.
    pub fn computed_style<'a, N: Node<'a>>(&self, n: N) -> ComputedStyle {
        let eigen = |prop: &str, vorgabe: &str| -> Option<String> {
            match self.specified(n, prop) {
                Specified::Unknown => None,
                Specified::Unset => Some(vorgabe.to_string()),
                Specified::Set(v) => Some(v.trim().to_ascii_lowercase()),
            }
        };
        let unsicher = self.darstellung_unsicher(n);
        let bg = self.effective_background(n);
        let farbe = if unsicher || self.svg_text_ueber_formen(n) {
            None
        } else {
            self.text_color(n).and_then(|c| match (c.a, bg) {
                (255, _) => Some(c),
                (_, Some(b)) => Some(c.composite_over(b)),
                _ => None,
            })
        };
        let em = self.font_size_px(n);
        let stil_oben = eigen("border-top-style", "none");
        let breite_oben = match (&stil_oben, self.specified(n, "border-top-width")) {
            (Some(s), _) if s == "none" || s == "hidden" => Some(0.0),
            (Some(_), Specified::Unset) => Some(3.0),
            (Some(_), Specified::Set(v)) => match v.trim().to_ascii_lowercase().as_str() {
                "thin" => Some(1.0),
                "medium" => Some(3.0),
                "thick" => Some(5.0),
                w if w.ends_with('%') => None,
                w => {
                    let px = if w.ends_with("rem") {
                        self.font_size_px(wurzel(n))
                            .and_then(|r| laenge(w, 16.0, r))
                    } else if w.ends_with("em") {
                        em.and_then(|e| laenge(w, e, 16.0))
                    } else {
                        laenge(w, 16.0, 16.0)
                    };
                    px.filter(|x| x.is_finite() && *x >= 0.0)
                }
            },
            _ => None,
        };
        let farbwert = |prop: &str, vorgabe: Option<Color>| -> Option<Color> {
            match self.specified(n, prop) {
                Specified::Unknown => None,
                Specified::Unset => vorgabe,
                Specified::Set(v) if v.trim().eq_ignore_ascii_case("currentcolor") => self.color(n),
                Specified::Set(v) => self.parse_at(n, &v),
            }
        };
        ComputedStyle {
            color: farbe,
            background_color: bg,
            font_size_px: em,
            font_weight: self.font_weight(n),
            display: eigen("display", "inline"),
            visibility: eigen("visibility", "visible"),
            list_style_type: eigen("list-style-type", "disc"),
            text_decoration_line: eigen("text-decoration-line", "none"),
            font_style: eigen("font-style", "normal"),
            font_family: eigen("font-family", "serif"),
            border_bottom_style: eigen("border-bottom-style", "none"),
            appearance: eigen("appearance", "auto")
                .filter(|a| a != "auto")
                .or_else(|| eigen("-webkit-appearance", "auto")),
            border_top_style: stil_oben,
            border_top_width_px: breite_oben,
            border_top_color: farbwert("border-top-color", self.color(n)),
            own_background_color: farbwert(
                "background-color",
                Some(Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                }),
            ),
        }
    }
}
