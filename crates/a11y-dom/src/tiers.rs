//! Fähigkeits-Tiers.
//!
//! Die drei Oberflächen unterscheiden sich nicht darin, wie sie dieselben Daten
//! darstellen, sondern darin, **welche Daten es überhaupt gibt**:
//!
//! | | statisches HTML | Chrome via CDP | In-Page WASM |
//! |---|---|---|---|
//! | Struktur ([`Document`]) | ✓ | ✓ | ✓ |
//! | [`Semantics`] | berechnet | nativ | berechnet |
//! | [`Rendering`] | — | ✓ | ✓ |
//! | [`Interaction`] (veraltet) | — | — | — |
//!
//! Ein einziges flaches Trait dafür wäre voller `Option`, die je nach Host
//! `None` liefern — Regeln würden stillschweigend nicht laufen. Stattdessen
//! deklariert jede Regel ihren Tier, jeder Host implementiert die Tiers, die er
//! bedienen kann, und ein nicht erfüllter Tier wird zu `UNTESTED` statt zu
//! Schweigen.
//!
//! [`Document`]: crate::Document

use crate::tree::{Document, NodeId};

/// Welche Datenschicht eine Regel braucht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// Tags, Attribute, Text, Hierarchie. Immer verfügbar.
    Structure,
    /// Rolle und Accessible Name.
    Semantics,
    /// Berechnete Stile und Geometrie.
    Rendering,
    /// Fokus, Ereignisse, veränderlicher DOM.
    ///
    /// **Veraltet:** kein Host füllt diese Schicht, keine Regel nutzt sie. Neue
    /// Messungen kommen als Vorgabemethode auf [`Rendering`]. Wird mit dem
    /// nächsten Breaking-Release entfernt.
    #[deprecated(
        since = "0.31.6",
        note = "kein Host und keine Regel nutzt Tier 4; neue Messungen als Vorgabemethode auf `Rendering`; Entfernung im nächsten Breaking-Release"
    )]
    Interaction,
    /// Die Stylesheets der Seite als geparste Regeln. Unabhängig von den
    /// übrigen Schichten: Ein statischer Host hat sie aus seinen Dateien, ein
    /// Browser aus `document.styleSheets`.
    Stylesheets,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::Structure => "structure",
            Tier::Semantics => "semantics",
            Tier::Rendering => "rendering",
            #[allow(deprecated)] // veraltetes Tier bleibt bis zur Entfernung abbildbar
            Tier::Interaction => "interaction",
            Tier::Stylesheets => "stylesheets",
        }
    }
}

/// Was ein Host liefern kann. [`Tier::Structure`] ist immer dabei — ohne
/// Baum gäbe es nichts zu prüfen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Caps {
    pub semantics: bool,
    pub rendering: bool,
    /// **Veraltet:** siehe [`Tier::Interaction`].
    #[deprecated(
        since = "0.31.6",
        note = "Tier 4 (`Interaction`) wird im nächsten Breaking-Release entfernt"
    )]
    pub interaction: bool,
    pub stylesheets: bool,
}

impl Caps {
    /// Nur Struktur — der statische Fall.
    pub const STRUCTURE_ONLY: Caps = Caps {
        semantics: false,
        rendering: false,
        #[allow(deprecated)] // Initialisierung des veralteten Felds
        interaction: false,
        stylesheets: false,
    };

    pub fn has(self, tier: Tier) -> bool {
        match tier {
            Tier::Structure => true,
            Tier::Semantics => self.semantics,
            Tier::Rendering => self.rendering,
            #[allow(deprecated)] // veraltetes Tier bleibt bis zur Entfernung abfragbar
            Tier::Interaction => self.interaction,
            Tier::Stylesheets => self.stylesheets,
        }
    }

    pub fn with_semantics(mut self) -> Self {
        self.semantics = true;
        self
    }

    pub fn with_rendering(mut self) -> Self {
        self.rendering = true;
        self
    }

    /// **Veraltet:** siehe [`Tier::Interaction`].
    #[deprecated(
        since = "0.31.6",
        note = "Tier 4 (`Interaction`) wird im nächsten Breaking-Release entfernt"
    )]
    pub fn with_interaction(mut self) -> Self {
        #[allow(deprecated)] // setzt das veraltete Feld
        {
            self.interaction = true;
        }
        self
    }

    pub fn with_stylesheets(mut self) -> Self {
        self.stylesheets = true;
        self
    }
}

/// Woher ein Accessible Name stammt. Nur der native Accessibility-Tree kennt
/// das; berechnende Hosts lassen es bei `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameSource {
    AriaLabel,
    AriaLabelledBy,
    Label,
    Title,
    Alt,
    Placeholder,
    Contents,
    Value,
}

/// **Tier 2** — Rolle und Accessible Name.
///
/// auditmysite liefert beides nativ aus dem Accessibility-Tree des Browsers,
/// inklusive [`NameSource`] und `is_ignored`. astro-post-audit und LiveAudit
/// berechnen es über das `accname`-Crate; dort bleibt `name_source` `None`.
/// Die Lebenszeit des Knotens ist an die Ausleihe des Dokuments gekoppelt
/// (`&'n self`, `Self::N<'n>`). Ohne diese Kopplung könnte ein Host, der seinen
/// Baum nur *ausleiht* und daneben abgeleitete Daten hält — etwa einen
/// vorberechneten ID-Index —, das Trait gar nicht erfüllen: `Self: 'n` wäre
/// nicht herleitbar.
pub trait Semantics: Document {
    fn role<'n>(&'n self, node: Self::N<'n>) -> Option<String>;

    fn accessible_name<'n>(&'n self, node: Self::N<'n>) -> Option<String>;

    fn name_source<'n>(&'n self, _node: Self::N<'n>) -> Option<NameSource> {
        None
    }

    /// Die Accessible Description (accname 1.2: `aria-describedby`, `title`
    /// als Rückfall). `None`, wenn es keine gibt oder der Host sie nicht
    /// liefert.
    fn accessible_description<'n>(&'n self, _node: Self::N<'n>) -> Option<String> {
        None
    }

    /// Ob der Accessibility-Tree diesen Knoten auslässt — etwa wegen
    /// `aria-hidden`, `display: none` oder weil er rein präsentational ist.
    fn is_ignored<'n>(&'n self, _node: Self::N<'n>) -> bool {
        false
    }
}

/// Ein Rechteck in CSS-Pixeln, Ursprung links oben im Dokument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn area(&self) -> f32 {
        self.width * self.height
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// sRGB mit Alpha, Kanäle 0–255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Relative Leuchtdichte nach WCAG 2.1/2.2, Definition „relative
    /// luminance", 0,0 bis 1,0. Schwelle der sRGB-Linearisierung 0,03928 wie
    /// im Normtext. Alpha bleibt unberücksichtigt: erst über einen Untergrund
    /// legen ([`Color::composite_over`]).
    pub fn relative_luminance(self) -> f64 {
        fn channel(v: u8) -> f64 {
            let s = f64::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// Kontrastverhältnis nach WCAG 2.x, 1,0 bis 21,0, symmetrisch.
    pub fn contrast_ratio(self, other: Color) -> f64 {
        let (a, b) = (self.relative_luminance(), other.relative_luminance());
        let (light, dark) = if a >= b { (a, b) } else { (b, a) };
        (light + 0.05) / (dark + 0.05)
    }

    /// Legt diese, ggf. teildurchsichtige Farbe über `back` (Porter-Duff
    /// „source-over"). `back` gilt als deckend; das Ergebnis ist deckend.
    pub fn composite_over(self, back: Color) -> Color {
        if self.a == 255 {
            return self;
        }
        let a = f64::from(self.a) / 255.0;
        let mix = |v: u8, h: u8| (f64::from(v) * a + f64::from(h) * (1.0 - a)).round() as u8;
        Color {
            r: mix(self.r, back.r),
            g: mix(self.g, back.g),
            b: mix(self.b, back.b),
            a: 255,
        }
    }
}

/// Eine Stichprobe des tatsächlich gezeichneten Hintergrunds hinter einem
/// Text — für die Fälle, in denen keine einzelne Farbe gilt: Verlauf,
/// Hintergrundbild, halbdurchsichtige Überlagerung.
///
/// Der Host tastet die Pixel im Kasten des Elements ab (etwa aus einem
/// Screenshot), verrechnet Transparenz gegen Weiß und gibt ihre relative
/// Leuchtdichte nach WCAG an, 0,0 bis 1,0, in beliebiger Reihenfolge. Die
/// Glyphen selbst dürfen darin sein; die Regel urteilt über Median und
/// 40. Perzentil, nicht über den ungünstigsten Pixel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Backdrop {
    pub luminance: Vec<f64>,
}

/// Die Farben hinter einem Text, wenn keine einzelne Hintergrundfarbe gilt,
/// der Host sie aber genau kennt: die Stufen eines Verlaufs und die Mitten
/// dazwischen, Text unter `opacity`, Text mit Schatten. Anders als
/// [`Backdrop`] keine Pixel des Kastens samt Glyphen: Der Text liegt über
/// *einem* Teil davon, welchem, weiß der Host nicht.
///
/// Die Regel urteilt deshalb nur, wenn alle Paare dasselbe sagen: Bestehen
/// alle, besteht der Text; verfehlen alle, verfehlt er; sonst prüft ein Mensch
/// (ACT afw4f7: „highest possible contrast" zwischen zwei Mengen von Farben).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColorPairs {
    /// Je Stelle des Hintergrunds: (Textfarbe, Hintergrundfarbe), beide
    /// deckend, Transparenz und `opacity` aufgelöst. Leer heißt: nicht
    /// bestimmbar.
    pub pairs: Vec<(Color, Color)>,
    /// Farben eines Textschattens (`text-shadow`), mit Alpha. Ein Schatten
    /// kann als Halo selbst der Hintergrund der Glyphen sein (Understanding
    /// 1.4.3); ob er dafür reicht, sieht nur ein Mensch.
    pub halo: Vec<Color>,
    /// Die aufsummierte `opacity` über die Kette vom Text nach außen, 0 bis 1.
    /// `None`, wenn der Host sie nicht angibt.
    pub opacity: Option<f64>,
}

/// Die berechneten Stilwerte, die Accessibility-Regeln tatsächlich brauchen.
/// Bewusst keine vollständige CSSOM-Abbildung.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComputedStyle {
    pub color: Option<Color>,
    /// Die *effektive* Hintergrundfarbe — der Host löst Transparenz über die
    /// Vorfahren auf. Eine reine `background-color`-Ablesung pro Knoten wäre
    /// für Kontrastprüfungen unbrauchbar.
    pub background_color: Option<Color>,
    pub font_size_px: Option<f32>,
    pub font_weight: Option<u16>,
    pub display: Option<String>,
    pub visibility: Option<String>,
    /// Berechnetes `list-style-type`. An `<ul>`/`<ol>` mit `role="list"`
    /// entscheidet es, ob die Rolle überflüssig ist: Bei `none` nimmt
    /// WebKit der Liste ihre Semantik, die Rolle stellt sie wieder her.
    pub list_style_type: Option<String>,
    /// Berechnetes `text-decoration-line`, etwa `underline` oder `none`.
    pub text_decoration_line: Option<String>,
    /// Berechnetes `font-style`.
    pub font_style: Option<String>,
    /// Berechnetes `font-family`, als Zeichenkette zum Vergleich mit dem
    /// Elternelement — nicht zum Auflösen von Schriften.
    pub font_family: Option<String>,
    /// Berechnetes `border-bottom-style`.
    pub border_bottom_style: Option<String>,
    /// Berechnetes `appearance`. `none` heißt: Der Autor zeichnet das
    /// Bedienelement selbst, sein Kontrast liegt nicht beim Browser.
    pub appearance: Option<String>,
    /// Berechnetes `border-top-style`.
    pub border_top_style: Option<String>,
    /// Berechnetes `border-top-width` in CSS-Pixeln.
    pub border_top_width_px: Option<f32>,
    /// Berechnetes `border-top-color`, mit Alpha.
    pub border_top_color: Option<Color>,
    /// Das eigene `background-color` des Elements, mit Alpha und *nicht*
    /// über die Vorfahren aufgelöst — anders als [`Self::background_color`].
    /// Die Fläche eines selbst gezeichneten Bedienelements.
    pub own_background_color: Option<Color>,
}

/// Layout-Angaben für heuristische Prüfungen — was eine Regel braucht, um eine
/// Barriere zu *vermuten*, nicht um sie zu belegen. Die Regeln darauf melden
/// deshalb `REVIEW`, nie `FAIL`.
///
/// Jedes Feld ist einzeln optional: `None` heißt „nicht gemessen", nicht
/// „nein". So kann ein Host liefern, was er erhebt, ohne dass die Regeln auf
/// den übrigen Feldern mit Vorgabewerten laufen. Eine Regel, deren Feld an
/// keinem Element gemessen ist, meldet das als `UNTESTED`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// Ein Flex-Container mit `flex-direction: row-reverse` oder
    /// `column-reverse`: Die Leserichtung weicht von der Quellreihenfolge ab.
    pub flex_reversed: Option<bool>,
    /// Berechnetes `order`. Ungleich 0 verschiebt das Element gegenüber der
    /// Quellreihenfolge.
    pub order: Option<i32>,
    /// Berechnetes `min-width` in CSS-Pixeln, `0` ohne Angabe.
    pub min_width_px: Option<f32>,
    /// Berechnetes `cursor: pointer` — das Element sieht anklickbar aus.
    pub cursor_pointer: Option<bool>,
    /// Auf dem Element läuft eine Animation mit unendlich vielen Wiederholungen.
    pub infinite_animation: Option<bool>,
    /// Das Element liegt im sichtbaren Bereich, aber seine Mitte wird von
    /// einem fixierten oder klebenden fremden Element überdeckt — etwa einem
    /// Cookie-Banner. Die Kontrastregel meldet überdeckten Text als nicht
    /// bestimmbar.
    pub obscured: Option<bool>,
    /// Ein fixiertes oder klebendes Element am oberen Rand, das tiefer reicht
    /// als `scroll-padding-top`: Was beim Rückwärts-Tabben oben ausgerichtet
    /// wird, kann ganz darunter verschwinden.
    pub hides_focus: Option<bool>,
    /// Ob der Fokus sichtbar wird: `Some(true)`, wenn sich beim Fokussieren
    /// ein Stil ändert, der als Indikator taugt; `None`, wenn nicht gemessen —
    /// Fokussieren ändert den Zustand der Seite und ist deshalb ein eigener,
    /// ausdrücklicher Durchgang.
    pub focus_visible: Option<bool>,
    /// Der Autor hat den Fokusrahmen entfernt, und nichts, was als Hinweis
    /// taugt, tritt an seine Stelle (F78). Nur ein Host setzt es, der die
    /// Kaskade für den fokussierten Zustand rechnet; ein Host, der den Fokus
    /// im Browser bewegt, lässt es `None`. Mit `focus_visible: Some(false)`
    /// ist das ein Verstoß statt eines Prüfhinweises.
    pub focus_outline_removed: Option<bool>,
    /// Berechnetes `pointer-events: none`: Ein Klick geht durch das Element
    /// hindurch, es ist kein Ziel.
    pub pointer_events_none: Option<bool>,
    /// Auf dem Element oder einem Vorfahren läuft beim Messen eine *endliche*
    /// Animation — seine Größe ist noch nicht die endgültige. Endlose
    /// Animationen zählen nicht; sie kommen nie zur Ruhe.
    pub animating: Option<bool>,
}

/// Berechnete Transformation eines Elements, als Zeichenketten so, wie
/// der Browser sie serialisiert: `transform` als `none` oder
/// `matrix(…)`/`matrix3d(…)`, `rotate` als `none` oder Winkel (`90deg`).
///
/// Jedes Feld ist einzeln optional, `None` heißt „nicht gemessen". Ein Host
/// baut den Wert mit `BoxTransform { transform: …, ..Default::default() }`,
/// damit künftige Felder keine Quelltextänderung erzwingen.
///
/// Eine eigene Methode ([`Rendering::box_transform`]) statt zweier Felder an
/// [`ComputedStyle`]: neue Felder an dem Struct ohne `non_exhaustive` wären
/// für jeden Host, der es als Struct-Literal baut, ein Bruch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxTransform {
    pub transform: Option<String>,
    pub rotate: Option<String>,
}

/// Wiedergabezustand eines `<audio>` oder `<video>`, gemessen nach dem Laden
/// der Seite, kein Urteil. Der Host lässt Autoplay mit Ton zu (in Chrome
/// `--autoplay-policy=no-user-gesture-required`), sonst stünde jedes Medium
/// still, das eine Besucherin hört.
///
/// Jedes Feld ist einzeln optional, `None` heißt „nicht bestimmbar". Ein
/// Host baut den Wert mit `MediaPlayback { paused: …, ..Default::default() }`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MediaPlayback {
    /// `paused` des Elements: `false` heißt, es spielt.
    pub paused: Option<bool>,
    /// `muted` des Elements (Attribut oder per Skript gesetzt).
    pub muted: Option<bool>,
    /// `duration` in Sekunden; `f64::INFINITY` für einen Datenstrom.
    pub duration_s: Option<f64>,
    /// Ob die Quelle eine Tonspur hat.
    pub has_audio: Option<bool>,
}

/// Rohe Beobachtungen einer Einfüge-Probe an einem Passwort- oder
/// Code-Feld, kein Urteil. Der Host schickt ein synthetisches, abbrechbares
/// `paste`-Ereignis mit einem Probetext, stellt den Wert des Feldes danach
/// wieder her und unterdrückt `alert`/`confirm`/`prompt`.
///
/// Das Ereignis ist synthetisch (`isTrusted` ist falsch): Ein Handler, der nur
/// auf vertrauenswürdige Ereignisse oder Tastendrücke reagiert, bleibt
/// unsichtbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasteProbe {
    /// `dispatchEvent` lieferte `false`: ein Handler hat das Ereignis
    /// abgebrochen.
    pub cancelled: bool,
    /// Der Probetext stand danach im Wert des Feldes.
    pub inserted: bool,
}

/// Messung nach dem Fokussieren eines Bedienelements: wie viel von seinem
/// Kasten ein fixiertes oder klebendes fremdes Element überdeckt.
///
/// Der Host fokussiert das Element, lässt den Browser es so in den
/// sichtbaren Bereich scrollen, wie ein Tastaturnutzer es sähe, tastet ein
/// festes Raster im Kasten ab (etwa 3 mal 3, 1 px eingerückt, alle Punkte im
/// Viewport) und fragt je Punkt die Malreihenfolge ab (`elementsFromPoint`).
/// Er hält fest, **wie** er gescrollt hat (etwa `scrollIntoView({block:
/// 'nearest'})`), und stellt Scrollposition und Fokus danach wieder her.
/// Statische Geometrie ohne Fokuslauf ist keine solche Messung und darf nicht
/// als eine geliefert werden: Der Fall, um den es dem Kriterium geht — ein
/// Element, das unter eine klebende Kopfzeile scrollt —, entsteht erst beim
/// Fokussieren.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusCover {
    /// Anzahl der Abtastpunkte im Kasten des Elements.
    pub points: u32,
    /// Wie viele davon ein Element überdeckt, das weder Vorfahr noch Nachfahr
    /// des Bedienelements ist und `position: fixed` oder `sticky` hat und
    /// darüber gemalt wird. Eine Überlagerung unter dem Element zählt nicht.
    pub covered: u32,
    /// Das oberste solche Element.
    pub blocker: Option<NodeId>,
}

/// Zwei Aufnahmen derselben Tatsache an einem Element, vor und nach dem
/// Überschreiben des Textabstands (WCAG 1.4.12): ob das Element seinen eigenen
/// Text durch `overflow: hidden` abschneidet.
///
/// Der Host rechnet je Element `clipped = (overflow-x hidden und scrollWidth >
/// clientWidth + 2) oder (overflow-y hidden und scrollHeight > clientHeight +
/// 2)` und verlangt nichtleeren Text und einen Kasten über 2 px in beiden
/// Richtungen (das übliche „nur für Screenreader" ist ein dauerhaftes 1-px-Clip
/// und kein Befund). Elemente mit `backface-visibility: hidden` an sich oder
/// bis zu fünf Vorfahren bleiben aus (Wendekarten). Überschrieben werden
/// Zeilenhöhe mindestens das 1,5fache der Schriftgröße, Absatzabstand das
/// 2fache, Zeichenabstand 0,12 und Wortabstand 0,16 der Schriftgröße; der Host
/// spritzt das ein, misst, entfernt es wieder und meldet, ob das Einspritzen
/// gelang. Ein Deckel auf die Zahl der Elemente ist Sache des Hosts und soll
/// gemeldet werden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpacingClip {
    /// Abgeschnitten, bevor der Host den Textabstand überschrieben hat.
    pub before: bool,
    /// Abgeschnitten mit überschriebenem Textabstand.
    pub after: bool,
}

/// Woher ein Bild kommt, das nicht im Markup steht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratedImageSource {
    /// `content: url(…)` auf `::before`.
    Before,
    /// `content: url(…)` auf `::after`.
    After,
    /// `background-image: url(…)` am Element selbst.
    Background,
}

/// Ein Bild, das das Stylesheet einfügt (`content: url(…)`,
/// `background-image: url(…)`). Es hat keinen Textersatz-Mechanismus; trägt es
/// Information, scheitert es an 1.1.1 (F3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedImage {
    pub source: GeneratedImageSource,
    /// Die Adresse, wie im Stylesheet geschrieben.
    pub url: String,
}

/// Das Pseudo-Element, dessen Text [`Rendering::generated_text`] erfragt.
/// `::marker` gehört noch nicht dazu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PseudoElement {
    Before,
    After,
}

/// Berechnetes `text-transform`, soweit `accname` es unterscheidet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextTransform {
    None,
    Uppercase,
    Lowercase,
    /// Jeder andere Wert (`capitalize`, `full-width`, Kombinationen): Der
    /// Text wird umgewandelt, das Ergebnis berechnet `accname` nicht.
    Other,
}

/// Der Text, den `content` an einem Pseudo-Element erzeugt.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GeneratedText {
    /// Gemessen: kein Text. Kein Pseudo-Element, ein verstecktes, ein leerer
    /// Text oder nur Bilder (`url(…)`) ohne Alternativtext.
    Absent,
    /// Das Pseudo-Element ist da, sein Text aber nicht ermittelbar, etwa bei
    /// `counter()` oder einem unbekannten Wert.
    Undetermined,
    Text {
        /// Der Alternativtext (`content: … / "…"`), wenn es einen gibt, sonst
        /// der sichtbare Text. Escapes und `attr()` aufgelöst, vor
        /// `text-transform`, Leerraum unverändert.
        text: String,
        /// `text-transform` des Pseudo-Elements; `None` für Alternativtext,
        /// der nicht dargestellt wird.
        transform: TextTransform,
        /// Das Pseudo-Element ist nicht `inline` (oder `contents`), sein Text
        /// wird im Namen durch Leerzeichen abgesetzt.
        set_apart: bool,
    },
}

/// **Tier 3** — berechnete Stile und Geometrie.
///
/// Statische HTML-Analyse kann das nicht; Kontrast-, Target-Size- und
/// Reflow-Regeln melden dort `UNTESTED`.
pub trait Rendering: Document {
    fn computed_style<'n>(&'n self, node: Self::N<'n>) -> Option<ComputedStyle>;

    fn bounds<'n>(&'n self, node: Self::N<'n>) -> Option<Rect>;

    /// Ob der Knoten tatsächlich sichtbar gerendert wird — nicht dasselbe wie
    /// „steht im Markup".
    fn is_rendered<'n>(&'n self, node: Self::N<'n>) -> bool {
        self.bounds(node).is_some_and(|b| !b.is_empty())
    }

    /// Layout-Angaben für die heuristischen Regeln. Vorgabe `None`: Ein Host,
    /// der sie nicht erhebt, bekommt diese Regeln nicht.
    fn layout<'n>(&'n self, _node: Self::N<'n>) -> Option<Layout> {
        None
    }

    /// Um wie viele CSS-Pixel der Inhalt über den Kasten hinausreicht, wenn
    /// `overflow` auf der Achse `auto` oder `scroll` ist — das Größere von
    /// `scrollHeight − clientHeight` und `scrollWidth − clientWidth`; `0`,
    /// wenn nichts zu scrollen ist oder `overflow` es nicht zulässt.
    ///
    /// Eine eigene Methode, nicht Teil von [`Layout`]: Ein Host, der nur den
    /// Überhang misst, müsste sonst ein ganzes `Layout` liefern, und die
    /// Heuristiken darauf liefen mit Vorgabewerten statt gar nicht.
    /// Vorgabe `None`: nicht gemessen.
    fn scroll_overflow_px<'n>(&'n self, _node: Self::N<'n>) -> Option<f32> {
        None
    }

    /// Ob der Text des Knotens optisch verborgen ist, obwohl `display` und
    /// `visibility` ihn darstellen: abgeschnitten (`clip`, `clip-path`), aus
    /// dem Kasten geschoben (`text-indent` weit ins Negative) oder in einem
    /// Kasten von höchstens 1 px mit `overflow: hidden` — die üblichen
    /// „nur für Screenreader"-Muster. Solcher Text hat keinen sichtbaren
    /// Kontrast. Vorgabe `None`: nicht gemessen.
    fn visually_hidden<'n>(&'n self, _node: Self::N<'n>) -> Option<bool> {
        None
    }

    /// Abgetasteter Hintergrund hinter dem Text des Knotens. Die
    /// Kontrastregel greift darauf nur zurück, wenn
    /// [`ComputedStyle::background_color`] fehlt. Vorgabe `None`: nicht
    /// abgetastet — dann bleibt der Kontrast nicht bestimmbar.
    fn sampled_backdrop<'n>(&'n self, _node: Self::N<'n>) -> Option<Backdrop> {
        None
    }

    /// Die genau bekannten Farbpaare hinter dem Text des Knotens, wenn eine
    /// einzelne Farbe ihn nicht beschreibt (siehe [`ColorPairs`]). Die
    /// Kontrastregel nimmt sie vor [`ComputedStyle::color`] und
    /// [`ComputedStyle::background_color`]. Vorgabe `None`: keine solchen
    /// Paare, es gelten die berechneten Farben.
    fn color_pairs<'n>(&'n self, _node: Self::N<'n>) -> Option<ColorPairs> {
        None
    }

    /// Eine sichere Untergrenze der Schriftgröße in CSS-Pixeln, für Hosts, die
    /// [`ComputedStyle::font_size_px`] nicht kennen, weil die Größe vom
    /// Viewport abhängt: `clamp(1.55rem, 2.4vw, 2.25rem)` ist bei jeder Breite
    /// mindestens `1.55rem`. Die Kontrastregel nimmt sie nur, wenn
    /// `font_size_px` fehlt, und nur in die sichere Richtung: Reicht schon die
    /// Untergrenze für großen Text, gilt 3:1. Vorgabe `None`: keine Grenze
    /// bekannt.
    fn font_size_min_px<'n>(&'n self, _node: Self::N<'n>) -> Option<f32> {
        None
    }

    /// Die Bilder, die das Stylesheet an diesem Element einfügt: `content: url(…)`
    /// auf `::before` und `::after`, `background-image: url(…)` am Element.
    /// Eine leere Liste heißt: gemessen, keine. Vorgabe `None`: Der Host kennt
    /// die Stylesheets nicht — dann bleibt die Prüfung ungelaufen.
    fn generated_images<'n>(&'n self, _node: Self::N<'n>) -> Option<Vec<GeneratedImage>> {
        None
    }

    /// Der Text, den das Stylesheet über `content` an `::before` oder `::after`
    /// des Elements einfügt (siehe [`GeneratedText`]). Nur an dargestellten
    /// Elementen: Unter `display: none` gibt es keine Pseudo-Elemente, der Host
    /// liefert dort `None`. Dasselbe gilt für Elemente, an denen der Browser
    /// keine darstellt (`<img>`, `<input>` und andere ersetzte Elemente), auch
    /// wenn `getComputedStyle` dort ein `content` nennt. Vorgabe `None`: nicht
    /// gemessen.
    fn generated_text<'n>(
        &'n self,
        _node: Self::N<'n>,
        _pseudo: PseudoElement,
    ) -> Option<GeneratedText> {
        None
    }

    /// Berechnetes `text-transform` des Elements; es gilt für seine eigenen
    /// Textknoten. Unter `display: none` wird nichts umgewandelt, der Host
    /// liefert dort `None`. Vorgabe `None`: nicht gemessen.
    fn text_transform<'n>(&'n self, _node: Self::N<'n>) -> Option<TextTransform> {
        None
    }

    /// Ob das Dokument eines `<iframe>`/`<frame>` lesbar ist — die Messung des
    /// Hosts je Rahmen, einschließlich Rahmen in offenen Shadow Roots.
    ///
    /// - `Some(true)`: lesbar, der Rahmen wird geprüft oder lässt sich prüfen.
    /// - `Some(false)`: nicht lesbar — fremder Ursprung, oder die Navigation
    ///   läuft noch; ein Host in der Seite kann beides nicht unterscheiden.
    /// - `None`: der Host sieht sich Rahmen nicht an. Vorgabe.
    ///
    /// Ob der Rahmen dargestellt wird, leitet die Regel aus `display`,
    /// `visibility` und `bounds` ab.
    fn frame_reachable<'n>(&'n self, _node: Self::N<'n>) -> Option<bool> {
        None
    }

    /// Ob das eingebettete Dokument eines `<iframe>` mindestens ein per Tab
    /// erreichbares Element enthält (ACT akn7bn). Vorgabe `None`: nicht
    /// geprüft.
    fn frame_has_focusable<'n>(&'n self, _node: Self::N<'n>) -> Option<bool> {
        None
    }

    /// Berechnetes `transform` und `rotate` des Knotens, mindestens für
    /// `html` und `body`. Ein Quarterdreh der Wurzel ist der Fehler, den
    /// `orientation/root-rotated` sieht. Vorgabe `None`: nicht gemessen.
    fn box_transform<'n>(&'n self, _node: Self::N<'n>) -> Option<BoxTransform> {
        None
    }

    /// Gesamte aktive Dauer in Sekunden der längsten *endlichen* Animation,
    /// die auf dem Element von selbst anläuft: Dauer mal Wiederholungen ohne
    /// `animation-delay` (`getComputedTiming().activeDuration`). `Some(0.0)`
    /// heißt gemessen, keine. Endlose Animationen stehen in
    /// [`Layout::infinite_animation`]; Übergänge und was erst `:hover` oder
    /// `:focus` auslösen, zählen nicht. Vorgabe `None`: nicht gemessen.
    ///
    /// Eine eigene Methode statt eines Felds an [`Layout`]: Das Struct ist
    /// nicht `non_exhaustive` und wird als Literal gebaut.
    fn finite_animation_s<'n>(&'n self, _node: Self::N<'n>) -> Option<f64> {
        None
    }

    /// Wiedergabezustand eines `<audio>` oder `<video>` (siehe
    /// [`MediaPlayback`]). Vorgabe `None`: nicht gemessen.
    fn media_playback<'n>(&'n self, _node: Self::N<'n>) -> Option<MediaPlayback> {
        None
    }

    /// Ergebnis der Einfüge-Probe an einem Passwort- oder Einmalcode-Feld
    /// (`input[type=password]`, `autocomplete` mit `one-time-code` oder
    /// `current-password`). Die Probe führt Seiten-Handler aus und schreibt
    /// `value`; sie ist deshalb ein eigener, ausdrücklicher Durchgang des
    /// Hosts. Vorgabe `None`: nicht untersucht.
    fn paste_probe<'n>(&'n self, _node: Self::N<'n>) -> Option<PasteProbe> {
        None
    }

    /// Abdeckung eines fokussierten Bedienelements durch fixierte oder
    /// klebende Elemente, nach einem Fokuslauf des Hosts (siehe
    /// [`FocusCover`]). Der Lauf ändert Fokus und Scrollposition und ist
    /// deshalb ein eigener, ausdrücklicher Durchgang; ein Deckel auf die Zahl
    /// der Bedienelemente ist Sache des Hosts und soll gemeldet werden.
    /// Vorgabe `None`: nicht untersucht.
    fn focus_cover<'n>(&'n self, _node: Self::N<'n>) -> Option<FocusCover> {
        None
    }

    /// Vorher/Nachher-Paar der Textabstands-Messung (siehe [`SpacingClip`]).
    /// Das Einspritzen verändert die Seite für die Dauer der Messung und ist
    /// ein eigener, ausdrücklicher Durchgang des Hosts. Vorgabe `None`:
    /// nicht gemessen — auch wenn das Einspritzen blockiert war (etwa durch
    /// eine CSP `style-src`) oder nicht stattfand.
    fn text_spacing_clip<'n>(&'n self, _node: Self::N<'n>) -> Option<SpacingClip> {
        None
    }
}

/// **Tier 4** — Fokus, Ereignisse, veränderlicher DOM.
///
/// In-Page ist das billig und genau, weil der Prüfer *in* der Seite sitzt und
/// Ereignisse real auslösen kann. Über CDP geht es auch, kostet aber einen
/// Roundtrip je Schritt.
///
/// **Veraltet:** kein Host implementiert das Trait, keine Regel nutzt es. Fokus-
/// und weitere Messungen kommen als Vorgabemethoden auf [`Rendering`] (etwa
/// `focus_cover`). Das Trait wird mit [`Tier::Interaction`] und
/// `Caps::interaction` im nächsten Breaking-Release der a11y-Crates entfernt.
#[deprecated(
    since = "0.31.6",
    note = "kein Host und keine Regel nutzt Tier 4; neue Messungen als Vorgabemethode auf `Rendering`; Entfernung im nächsten Breaking-Release"
)]
pub trait Interaction: Document {
    /// Die tatsächliche Tabreihenfolge, in der Reihenfolge des Durchlaufs.
    fn tab_order(&self) -> Vec<crate::NodeId>;

    /// Ob der Knoten bei Fokus einen sichtbaren Indikator zeigt.
    fn has_visible_focus<'n>(&'n self, _node: Self::N<'n>) -> Option<bool> {
        None
    }
}
