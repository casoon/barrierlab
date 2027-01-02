//! Die Kaskade: welche Angabe an welchem Element gewinnt, mit Vererbung.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use a11y_dom::{GeneratedImage, GeneratedImageSource, Node, NodeId, NodeKind};
use stylesheet_parse::{Context, Rule as CssRule, Stylesheet, parse_stylesheet};

use crate::generated::{hat_textersatz, urls_in};
use crate::layers::{LayerTree, gruppe};
use crate::media::{Environment, eval};
use crate::selector::{Key, Match, Mode, Selector, Specificity};
use crate::shorthand::{Expanded, expand};
use crate::ua;

/// Der angegebene Wert einer Eigenschaft an einem Element, nach Kaskade,
/// Vererbung und `var()`, aber vor der Berechnung zu Pixeln und Farben.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Specified {
    /// Der Wert, wie er im Stylesheet steht (`var()` aufgelöst).
    Set(String),
    /// Es gilt der Anfangswert der Eigenschaft.
    Unset,
    /// Nicht bestimmbar: eine Regel mit unbekanntem Selektor oder unbekannter
    /// Bedingung hätte gewinnen können, oder der Wert ist nicht lesbar.
    Unknown,
}

#[derive(Debug, Clone)]
struct Decl {
    prop: String,
    value: Expanded,
    important: bool,
    order: u32,
}

/// Die Regeln, die ein Element treffen oder treffen könnten, nach Index.
type Matches = Rc<Vec<(usize, Match)>>;

/// Eine Regel auf `::before` oder `::after`, nur ihre `content`-Angaben. Der
/// Selektor ist der ohne das Pseudo-Element.
struct PseudoRegel {
    quelle: GeneratedImageSource,
    selector: Selector,
    spec: Specificity,
    layer: Option<u32>,
    layer_unsure: bool,
    cond: Match,
    /// Wert, Wichtigkeit, Reihenfolge.
    content: Vec<(Expanded, bool, u32)>,
}

struct Rule {
    selector: Selector,
    spec: Specificity,
    /// `spec` ist nur eine Untergrenze (unlesbarer Selektor): Die Regel kann
    /// gegen keine Spezifität sicher verlieren.
    spec_unsure: bool,
    layer: Option<u32>,
    /// Die Stelle der Ebene in der Reihenfolge ist nicht sicher (siehe
    /// `layers`): für Vergleiche kann sie überall stehen.
    layer_unsure: bool,
    /// `Yes` oder `Unknown`; `No` kommt gar nicht erst hinein.
    cond: Match,
    /// Geteilt von allen Selektoren derselben Stilregel.
    decls: Arc<[Decl]>,
}

/// Rangfolge zweier Angaben (CSS Cascade 5 §6.1, §6.5): Wichtigkeit,
/// Autorenherkunft (Darstellungsattribute liegen darunter), `style`-Attribut
/// (steht über allen Ebenen), Ebene, Spezifität, Reihenfolge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Weight {
    important: bool,
    author: bool,
    inline: bool,
    layer: u32,
    spec: Specificity,
    order: u32,
}

fn weight(
    important: bool,
    author: bool,
    layer: Option<u32>,
    inline: bool,
    spec: Specificity,
    order: u32,
) -> Weight {
    // Normal: Unlayered schlägt jede Ebene, spätere Ebenen schlagen frühere.
    // Wichtig: umgekehrt.
    let layer = match (important, layer) {
        (false, None) => u32::MAX,
        (false, Some(r)) => r,
        (true, None) => 0,
        (true, Some(r)) => u32::MAX - r,
    };
    Weight {
        important,
        author,
        inline,
        layer,
        spec,
        order,
    }
}

/// Was `revert-layer` aus der Kaskade eines Elements schon entfernt hat (CSS
/// Cascade 5 §7.3.5). Anfangs nichts; jeder Schritt entfernt mehr.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Rollback {
    /// Das `style`-Attribut zählt nicht mehr.
    ohne_inline: bool,
    /// Von den Regeln zählen nur noch normale Angaben in Ebenen unter dieser
    /// (`u32::MAX`: unter den Regeln ohne Ebene).
    unter: Option<u32>,
    /// Auch das Darstellungsattribut ist verbraucht.
    am_ende: bool,
}

impl Rollback {
    /// Entfernt die Ebene des Gewinners `w`. Höhere Angaben gibt es nicht,
    /// sonst hätte er nicht gewonnen.
    fn hinter(&mut self, w: Weight) {
        if !w.author {
            self.am_ende = true;
            return;
        }
        // Ein `style`-Attribut nimmt nur sich selbst zurück, auch mit
        // `!important`: wichtige Regeln bleiben. Eine Regel nimmt alles von
        // ihrer wichtigen bis zu ihrer normalen Stufe mit, also auch das
        // normale `style`-Attribut und die Ebenen dazwischen.
        self.ohne_inline = true;
        if !w.inline {
            // `weight` kehrt den Rang für `!important` um; hier zurück.
            self.unter = Some(if w.important {
                u32::MAX - w.layer
            } else {
                w.layer
            });
        }
    }

    /// Zählt die Angabe einer Regel noch? Eine Ebene ohne sichere Stelle kann
    /// unter der Grenze liegen und bleibt deshalb (als unsicher) dabei.
    fn zaehlt(&self, w: &Weight, layer_unsure: bool) -> bool {
        self.unter
            .is_none_or(|g| layer_unsure || (!w.important && w.layer < g))
    }
}

pub(crate) fn ist_revert_layer(v: &str) -> bool {
    v.trim().eq_ignore_ascii_case("revert-layer")
}

pub(crate) enum Declared {
    Value(String),
    /// Kurzschreibweise mit `var()`, erst am Element zerlegbar.
    Pending {
        shorthand: String,
        raw: String,
    },
    Nothing,
    Unknown,
}

const VERERBT: &[&str] = &[
    "color",
    "color-scheme",
    "font-style",
    "font-family",
    "line-height",
    "visibility",
    "list-style-type",
    "text-align",
    "text-transform",
    "letter-spacing",
    "word-spacing",
    "white-space",
    "cursor",
    "direction",
    "text-shadow",
    "-webkit-text-fill-color",
    "fill",
];

/// Größe und Gewicht werden relativ zum Elternwert berechnet; wer sie erbt,
/// braucht dessen berechneten Wert, nicht den Text. Der Aufrufer löst
/// `inherit` auf.
fn erbt_berechnet(prop: &str) -> bool {
    prop == "font-size" || prop == "font-weight"
}

/// Ob eine Deklaration `prop` setzt. `-webkit-background-clip` ist ein Alias
/// von `background-clip` (CSS Backgrounds 3 §2.6, Compat 1 §3.2): beide sind
/// dieselbe Eigenschaft, die Kaskadenfolge entscheidet.
fn ist_eigenschaft(decl: &str, prop: &str) -> bool {
    decl == prop || (prop == "background-clip" && decl == "-webkit-background-clip")
}

fn vererbt(prop: &str) -> bool {
    prop.starts_with("--") || VERERBT.contains(&prop)
}

/// Der Regelsatz einer Kaskade: die Stylesheets, gelesen, nach Selektor
/// indiziert und gegen eine [`Environment`] bewertet. Er ändert sich nach dem
/// Bau nie, ist `Send + Sync` und gehört keinem Dokument: ein Host, dessen
/// Seiten dieselben Stylesheets teilen, baut ihn **einmal** und legt je Seite
/// mit [`Cascade::with_rules`] nur noch die Zwischenspeicher an.
///
/// ```
/// use std::sync::Arc;
/// use style_cascade::{Cascade, Environment, RuleSet};
/// use stylesheet_parse::parse_stylesheet;
///
/// let shared = parse_stylesheet("a { color: red }");
/// let rules = Arc::new(RuleSet::new(&[&shared], Environment::default()));
/// let _page_one = Cascade::with_rules(Arc::clone(&rules));
/// let _page_two = Cascade::with_rules(rules);
/// ```
pub struct RuleSet {
    env: Environment,
    rules: Vec<Rule>,
    by_id: HashMap<String, Vec<usize>>,
    by_class: HashMap<String, Vec<usize>>,
    by_type: HashMap<String, Vec<usize>>,
    universal: Vec<usize>,
    imports: Vec<String>,
    /// Ein Selektor nennt einen Fokuszustand nicht im letzten Teil: Der Fokus
    /// auf einem Element ändert dann auch andere (`input:focus + label`).
    focus_remote: bool,
    /// Regeln auf `::before`/`::after` mit `content`.
    pseudo: Vec<PseudoRegel>,
    /// Nennt irgendeine davon eine Adresse (`url(…)`)? Sonst gibt es nichts zu
    /// suchen.
    pseudo_bild: bool,
}

/// Bis zu dieser Zahl von Eigenschaften pro Knoten reicht ein kompakter `Vec`;
/// darüber (z. B. `:root` mit hunderten Custom Properties) wechselt der Cache
/// in eine `HashMap` mit O(1)-Suche.
const SMALL_PROP_CACHE_CAP: usize = 16;

enum NodeProps {
    Small(Vec<(Rc<str>, Specified)>),
    Map(HashMap<Rc<str>, Specified>),
}

impl Default for NodeProps {
    fn default() -> Self {
        Self::Small(Vec::new())
    }
}

impl NodeProps {
    fn get(&self, prop: &str) -> Option<&Specified> {
        match self {
            Self::Small(list) => list.iter().find(|(k, _)| &**k == prop).map(|(_, s)| s),
            Self::Map(map) => map.get(prop),
        }
    }

    fn contains(&self, prop: &str) -> bool {
        match self {
            Self::Small(list) => list.iter().any(|(k, _)| &**k == prop),
            Self::Map(map) => map.contains_key(prop),
        }
    }

    fn insert_if_absent(&mut self, prop: &Rc<str>, value: Specified) {
        match self {
            Self::Small(list) => {
                if list.iter().any(|(k, _)| k == prop) {
                    return;
                }
                if list.len() < SMALL_PROP_CACHE_CAP {
                    list.push((Rc::clone(prop), value));
                } else {
                    let mut map = HashMap::with_capacity(list.len() * 2);
                    for (k, v) in list.drain(..) {
                        map.insert(k, v);
                    }
                    map.insert(Rc::clone(prop), value);
                    *self = Self::Map(map);
                }
            }
            Self::Map(map) => {
                if !map.contains_key(&**prop) {
                    map.insert(Rc::clone(prop), value);
                }
            }
        }
    }
}

type PropCache = HashMap<NodeId, NodeProps>;

/// Die Kaskade über die Stylesheets einer Seite. Die Zwischenspeicher sind
/// nach Knotenkennung geordnet und gelten für das Dokument, das zuletzt
/// gefragt wurde: Kommt ein Knoten eines anderen
/// ([`Node::document_identity`]), werden sie verworfen. Nennt der Host keine
/// Dokumentkennung, gehört die Kaskade zu **einem** Dokument; für das nächste
/// legt `Cascade::with_rules(Arc::clone(cascade.rules()))` eine neue an. Den
/// Regelsatz ([`RuleSet`]) teilen beliebig viele Kaskaden.
pub struct Cascade {
    rs: Arc<RuleSet>,
    /// Das Dokument, zu dem die Zwischenspeicher gehören.
    document: Cell<Option<u64>>,
    matched: RefCell<HashMap<NodeId, Matches>>,
    inline: RefCell<HashMap<NodeId, Rc<Vec<Decl>>>>,
    cache: RefCell<PropCache>,
    pub(crate) sizes: RefCell<HashMap<NodeId, Option<f32>>>,
    pub(crate) min_sizes: RefCell<HashMap<NodeId, Option<f32>>>,
    pub(crate) weights: RefCell<HashMap<NodeId, Option<u16>>>,
    depth: Cell<u32>,
    active_vars: RefCell<Vec<(NodeId, String)>>,
    /// Das Element, das in dieser Kaskade den Fokus hat (siehe
    /// [`Cascade::focus_indicator`]); sonst ruhen alle.
    focus: Option<NodeId>,
}

/// Was beim Fokussieren eines Elements sichtbar wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusIndicator {
    /// Ein Rahmen (der Standard des Browsers oder ein eigener) oder ein
    /// anderer Stil ändert sich.
    Shown,
    /// Der Autor hat den Rahmen entfernt, und nichts, was als Hinweis taugt,
    /// ändert sich (F78).
    Removed,
    /// Nicht bestimmbar: unbekannte Selektoren, `@import`, ein Zustand an
    /// anderer Stelle des Selektors.
    Unknown,
}

/// Eigenschaften, deren Änderung beim Fokussieren als Hinweis gilt, neben dem
/// Rahmen (`outline`).
const FOKUS_HINWEISE: &[&str] = &[
    "box-shadow",
    "border",
    "border-width",
    "border-style",
    "border-color",
    "border-top-width",
    "border-top-style",
    "border-top-color",
    "border-right-width",
    "border-right-style",
    "border-right-color",
    "border-bottom-width",
    "border-bottom-style",
    "border-bottom-color",
    "border-left-width",
    "border-left-style",
    "border-left-color",
    "border-left",
    "border-right",
    "background-color",
    "background-image",
    "color",
    "text-decoration-line",
    "transform",
    "filter",
    "opacity",
    "font-weight",
];

const FOKUS_RAHMEN: &[&str] = &[
    "outline-style",
    "outline-width",
    "outline-color",
    "outline-offset",
];

fn rahmen_ist_weg(stil: &Specified, breite: &Specified) -> bool {
    let weg_stil = matches!(stil, Specified::Set(s) if matches!(s.trim().to_ascii_lowercase().as_str(), "none" | "hidden"));
    let weg_breite = matches!(breite, Specified::Set(b) if {
        let b = b.trim();
        b.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%').parse::<f32>().is_ok_and(|v| v == 0.0)
    });
    weg_stil || weg_breite
}

fn px_val(s: &Specified) -> Option<f32> {
    let Specified::Set(v) = s else { return None };
    let v = v.trim();
    if let Some(n) = v.strip_suffix("px") {
        n.trim().parse::<f32>().ok().filter(|x| x.is_finite())
    } else if v == "0" {
        Some(0.0)
    } else {
        None
    }
}

/// Geometrische Gleichheit: Im Ruhezustand trägt das Element einen einheitlichen
/// Rahmen (`border: W style color`), beim Fokussieren schrumpft der Rahmen auf
/// `W1` und ein unmittelbar anliegender `outline` (`outline-offset: 0`,
/// identische Farbe und Stil) füllt genau `W2 = W - W1` — die gezeichnete
/// Kontur bleibt pixelidentisch und zeigt keinen Fokuswechsel.
fn border_outline_identical<'a, N: Node<'a>>(rest: &Cascade, focus: &Cascade, n: N) -> bool {
    // Im Ruhezustand kein eigener Outline; im Fokus offset == 0 (oder unset).
    if matches!(rest.specified(n, "outline-style"), Specified::Set(s) if !matches!(s.trim().to_ascii_lowercase().as_str(), "none" | "hidden"))
    {
        return false;
    }
    if let Specified::Set(off) = focus.specified(n, "outline-offset")
        && px_val(&Specified::Set(off)).is_none_or(|v| v.abs() > 0.01)
    {
        return false;
    }
    let Some(ow) = px_val(&focus.specified(n, "outline-width")).filter(|w| *w > 0.0) else {
        return false;
    };
    let Specified::Set(os) = focus.specified(n, "outline-style") else {
        return false;
    };
    let Specified::Set(oc) = focus.specified(n, "outline-color") else {
        return false;
    };
    let norm = |s: &str| s.trim().to_ascii_lowercase();
    let (os, oc) = (norm(&os), norm(&oc));
    for side in ["top", "right", "bottom", "left"] {
        let wp = format!("border-{side}-width");
        let sp = format!("border-{side}-style");
        let cp = format!("border-{side}-color");
        let (Some(rw), Some(fw)) = (
            px_val(&rest.specified(n, &wp)),
            px_val(&focus.specified(n, &wp)),
        ) else {
            return false;
        };
        if (fw + ow - rw).abs() > 0.01 {
            return false;
        }
        let same = |prop: &str, want: &str| {
            matches!(rest.specified(n, prop), Specified::Set(v) if norm(&v) == want)
                && matches!(focus.specified(n, prop), Specified::Set(v) if norm(&v) == want)
        };
        if !same(&sp, &os) || !same(&cp, &oc) {
            return false;
        }
    }
    true
}

/// Wie tief sich `var()`-Verweise schachteln, bevor ein Zyklus angenommen
/// wird. Die Vererbung im DOM zählt nicht dazu.
const MAX_TIEFE: u32 = 64;

/// So lang darf ein Wert durch `var()` werden, in Bytes. Verweist jede von
/// zwanzig Eigenschaften zweimal auf die nächste, wird aus wenigen Zeilen CSS
/// sonst ein Wert mit Millionen Gliedern. Eine Grenze verlangt CSS Variables 1
/// §3.3 auch von Browsern; ihre Höhe legt es nicht fest.
const MAX_LAENGE: usize = 1 << 20;

impl RuleSet {
    /// Liest und indiziert die Stylesheets, in Dokumentreihenfolge, gegen
    /// `env`. Die Blätter werden nur gelesen, nicht behalten.
    pub fn new(sheets: &[&Stylesheet], env: Environment) -> Self {
        let mut rs = RuleSet {
            env,
            rules: Vec::new(),
            by_id: HashMap::new(),
            by_class: HashMap::new(),
            by_type: HashMap::new(),
            universal: Vec::new(),
            imports: Vec::new(),
            focus_remote: false,
            pseudo: Vec::new(),
            pseudo_bild: false,
        };
        rs.lade(sheets);
        rs
    }

    /// Die Umgebung, gegen die der Satz bewertet ist.
    pub fn environment(&self) -> &Environment {
        &self.env
    }

    /// Die Vorspänne der `@import`-Regeln, die nicht aufgelöst sind. Solange
    /// es welche gibt, ist jede Antwort `Unknown`, außer sie kommt aus einem
    /// `!important` im `style`-Attribut. Der Host ersetzt dafür jede
    /// `@import`-Regel durch die Regeln des importierten Stylesheets (in
    /// Dokumentreihenfolge, vor den eigenen Regeln des importierenden Blatts),
    /// am einfachsten mit [`expand_imports`](crate::expand_imports); ein
    /// Import, von dem er weiß, dass er keine Regeln liefert (ein
    /// Webfont-Stylesheet), fällt dort mit [`Resolution::Inert`](crate::Resolution::Inert)
    /// weg.
    pub fn unresolved_imports(&self) -> &[String] {
        &self.imports
    }

    fn lade(&mut self, sheets: &[&Stylesheet]) {
        for s in sheets {
            for r in &s.rules {
                if let CssRule::Other(a) = r
                    && a.name == "import"
                {
                    self.imports.push(a.prelude.trim().to_string());
                }
            }
        }
        // Ebenenbaum über alle Blätter, in Dokumentreihenfolge (Cascade 5 §6.4).
        let baum = LayerTree::build(sheets, &self.env);
        let mut knoten: Vec<Option<usize>> = Vec::new();
        let mut pknoten: Vec<Option<usize>> = Vec::new();
        let mut order = 0u32;
        for s in sheets {
            for scoped in s.style_rules() {
                let mut cond = kontext(&scoped.context, &self.env);
                if cond == Match::No {
                    continue;
                }
                let (node, layer_unsure) = match baum.node_of(&scoped.context.groups) {
                    Ok(n) => (n, n.is_some_and(|n| baum.is_unsure(n))),
                    // Ein ungültiger `@layer`-Block: Rang unbekannt.
                    Err(()) => (None, true),
                };
                if layer_unsure {
                    cond = cond.und(Match::Unknown);
                }
                let decls: Arc<[Decl]> = scoped
                    .declarations
                    .iter()
                    .flat_map(|d| {
                        order += 1;
                        let o = order;
                        expand(&d.name, &d.value)
                            .into_iter()
                            .map(move |(prop, value)| Decl {
                                prop,
                                value,
                                important: d.important,
                                order: o,
                            })
                    })
                    .collect();
                if decls.is_empty() {
                    continue;
                }
                for sel in &scoped.selectors {
                    if let Some((quelle, basis)) = pseudo_ende(sel) {
                        let content: Vec<(Expanded, bool, u32)> = decls
                            .iter()
                            .filter(|d| d.prop == "content")
                            .map(|d| (d.value.clone(), d.important, d.order))
                            .collect();
                        if !content.is_empty() {
                            let selector = Selector::parse(&basis);
                            let cond = if selector.is_valid() {
                                cond
                            } else {
                                Match::Unknown
                            };
                            if content.iter().any(|(v, ..)| match v {
                                Expanded::Set(s) => !urls_in(s).is_empty(),
                                _ => false,
                            }) {
                                self.pseudo_bild = true;
                            }
                            // Ein Element mehr in der Spezifität: das Pseudo-Element.
                            let mut spec = selector.specificity();
                            spec.2 += 1;
                            self.pseudo.push(PseudoRegel {
                                quelle,
                                selector,
                                spec,
                                layer: None,
                                layer_unsure,
                                cond,
                                content,
                            });
                            pknoten.push(node);
                        }
                    }
                    let selector = Selector::parse(sel);
                    if selector
                        .focus_beyond_subject()
                        .unwrap_or_else(|| sel.to_ascii_lowercase().contains(":focus"))
                    {
                        self.focus_remote = true;
                    }
                    if selector.is_never() {
                        continue;
                    }
                    let idx = self.rules.len();
                    match selector.key() {
                        Some(Key::Id(i)) => self.by_id.entry(i).or_default().push(idx),
                        Some(Key::Class(c)) => self.by_class.entry(c).or_default().push(idx),
                        Some(Key::Type(t)) => self.by_type.entry(t).or_default().push(idx),
                        None => self.universal.push(idx),
                    }
                    // Ein Selektor, den wir nicht lesen, könnte treffen.
                    let cond = if selector.is_valid() {
                        cond
                    } else {
                        Match::Unknown
                    };
                    self.rules.push(Rule {
                        spec: selector.specificity(),
                        spec_unsure: !selector.specificity_is_known(),
                        selector,
                        layer: None,
                        layer_unsure,
                        cond,
                        decls: Arc::clone(&decls),
                    });
                    knoten.push(node);
                }
            }
        }
        // Dichter Rang je Ebene aus dem Baum (Unterebenen vor der Ebene selbst,
        // Geschwister nach erstem Auftreten); gleiche Ebenen, gleicher Rang.
        let mut schluessel: Vec<Vec<u32>> = knoten.iter().flatten().map(|&n| baum.key(n)).collect();
        schluessel.sort();
        schluessel.dedup();
        for (r, n) in self.pseudo.iter_mut().zip(&pknoten) {
            r.layer = n.map(|n| {
                let k = baum.key(n);
                schluessel.binary_search(&k).unwrap_or_default() as u32
            });
        }
        for (r, n) in self.rules.iter_mut().zip(&knoten) {
            r.layer = n.map(|n| {
                let k = baum.key(n);
                schluessel.binary_search(&k).unwrap_or_default() as u32
            });
        }
    }
}

impl Cascade {
    /// Baut die Kaskade. Die Reihenfolge der Stylesheets ist die im
    /// Dokument. Teilen mehrere Seiten dieselben Stylesheets, ist
    /// [`RuleSet`] mit [`Cascade::with_rules`] billiger.
    pub fn new(sheets: &[Stylesheet], env: Environment) -> Self {
        let refs: Vec<&Stylesheet> = sheets.iter().collect();
        Cascade::with_rules(Arc::new(RuleSet::new(&refs, env)))
    }

    /// Eine Kaskade über einen fertigen, geteilten Regelsatz: nur die
    /// Zwischenspeicher dieses Dokuments werden angelegt.
    pub fn with_rules(rules: Arc<RuleSet>) -> Self {
        Cascade {
            rs: rules,
            document: Cell::new(None),
            matched: RefCell::default(),
            inline: RefCell::default(),
            cache: RefCell::default(),
            sizes: RefCell::default(),
            min_sizes: RefCell::default(),
            weights: RefCell::default(),
            depth: Cell::new(0),
            active_vars: RefCell::default(),
            focus: None,
        }
    }

    /// Die Bilder, die das Stylesheet an `n` einfügt: `content: url(…)` auf
    /// `::before` und `::after`, `background-image: url(…)` am Element. Ein
    /// `content` mit Textersatz (`url(x) / "Logo"`) zählt nicht. `None`, solange
    /// ein `@import` nicht aufgelöst ist: dann kann jede Regel fehlen.
    /// Regeln mit unlesbarem Selektor oder unbekannter Bedingung bleiben außen
    /// vor.
    pub fn generated_images<'a, N: Node<'a>>(&self, n: N) -> Option<Vec<GeneratedImage>> {
        if !self.rs.imports.is_empty() {
            return None;
        }
        let mut out = Vec::new();
        if self.rs.pseudo_bild {
            for quelle in [GeneratedImageSource::Before, GeneratedImageSource::After] {
                let mut best: Option<(Weight, &Expanded)> = None;
                for r in self.rs.pseudo.iter().filter(|r| r.quelle == quelle) {
                    if r.cond != Match::Yes || r.selector.matches(n, Mode::Resting) != Match::Yes {
                        continue;
                    }
                    for (v, important, order) in &r.content {
                        let mut w = weight(*important, true, r.layer, false, r.spec, *order);
                        if r.layer_unsure {
                            w.layer = if *important { u32::MAX } else { u32::MAX - 1 };
                        }
                        if best.is_none_or(|(b, _)| w > b) {
                            best = Some((w, v));
                        }
                    }
                }
                if let Some((_, Expanded::Set(v))) = best
                    && !hat_textersatz(v)
                {
                    out.extend(urls_in(v).into_iter().map(|url| GeneratedImage {
                        source: quelle,
                        url,
                    }));
                }
            }
        }
        if let Specified::Set(v) = self.specified(n, "background-image") {
            out.extend(urls_in(&v).into_iter().map(|url| GeneratedImage {
                source: GeneratedImageSource::Background,
                url,
            }));
        }
        Some(out)
    }

    /// Ob beim Fokussieren von `n` ein Hinweis sichtbar wird: ein Rahmen
    /// (ohne Angabe des Autors zeichnet ihn der Browser) oder eine
    /// Änderung von Schatten, Rahmen, Farbe, Hintergrund oder Textlinie
    /// gegenüber dem Ruhezustand. Rechnet die Kaskade ein zweites Mal mit
    /// `:focus`, `:focus-visible` und `:focus-within` für `n`.
    pub fn focus_indicator<'a, N: Node<'a>>(&self, n: N) -> FocusIndicator {
        if self.focus.is_some() || self.rs.focus_remote || !self.rs.imports.is_empty() {
            return FocusIndicator::Unknown;
        }
        let mut fokus = Cascade::with_rules(Arc::clone(&self.rs));
        fokus.focus = Some(n.id());
        let ruhe = |p: &str| self.specified(n, p);
        let fokussiert = |p: &str| fokus.specified(n, p);
        let [stil, breite] = ["outline-style", "outline-width"].map(fokussiert);
        if stil == Specified::Unknown || breite == Specified::Unknown {
            return FocusIndicator::Unknown;
        }
        let border_outline_same = border_outline_identical(self, &fokus, n);
        if !rahmen_ist_weg(&stil, &breite) && !border_outline_same {
            let beide_leer = FOKUS_RAHMEN
                .iter()
                .all(|p| fokussiert(p) == Specified::Unset);
            let anders = FOKUS_RAHMEN.iter().any(|p| fokussiert(p) != ruhe(p));
            // Ohne eigenen Rahmen zeichnet der Browser seinen; ein eigener, der
            // schon in Ruhe da ist und sich nicht ändert, ist kein Hinweis.
            if beide_leer || anders {
                return FocusIndicator::Shown;
            }
        }
        let mut unbekannt = false;
        for p in FOKUS_HINWEISE {
            if border_outline_same && p.starts_with("border") {
                continue;
            }
            match (ruhe(p), fokussiert(p)) {
                (Specified::Unknown, _) | (_, Specified::Unknown) => unbekannt = true,
                (a, b) if a != b => return FocusIndicator::Shown,
                _ => {}
            }
        }
        // Ein Vorfahre, der mit `:focus-within` sein Aussehen ändert, kann den
        // Fokus anzeigen; ob das genügt, entscheidet die Kaskade nicht.
        let umgebung = a11y_dom::ancestors(n)
            .filter(|a| a.kind() == NodeKind::Element && self.matched(*a) != fokus.matched(*a))
            .any(|a| {
                FOKUS_HINWEISE.iter().chain(FOKUS_RAHMEN).any(|p| {
                    let f = fokus.specified(a, p);
                    f == Specified::Unknown || f != self.specified(a, p)
                })
            });
        if unbekannt || umgebung {
            FocusIndicator::Unknown
        } else {
            FocusIndicator::Removed
        }
    }

    /// Ob der Text von `n` sicher optisch verborgen ist, obwohl `display` und
    /// `visibility` ihn darstellen: die üblichen „nur für Screenreader"-Muster
    /// an `n` oder einem Vorfahren (ein Beschnitt gilt für die Nachkommen):
    /// `clip-path: inset(50%)` oder mehr, `clip: rect(0 0 0 0)` an einem
    /// positionierten Kasten, ein Kasten von höchstens 1 px in beide
    /// Richtungen mit `overflow: hidden`. Ein Wert, den die Kaskade nicht
    /// bestimmen kann, zählt nicht als verborgen.
    pub fn visually_hidden<'a, N: Node<'a>>(&self, n: N) -> bool {
        std::iter::once(n)
            .chain(a11y_dom::ancestors(n))
            .filter(|a| a.kind() == NodeKind::Element)
            .any(|a| self.selbst_verborgen(a))
    }

    fn selbst_verborgen<'a, N: Node<'a>>(&self, n: N) -> bool {
        let v = |p: &str| match self.specified(n, p) {
            Specified::Set(x) => Some(x.trim().to_ascii_lowercase()),
            _ => None,
        };
        let px = |p: &str| {
            v(p).and_then(|x| {
                if let Some(n) = x.strip_suffix("px") {
                    n.trim()
                        .parse::<f32>()
                        .ok()
                        .filter(|val| val.is_finite() && *val >= 0.0)
                } else {
                    x.parse::<f32>().ok().filter(|val| *val == 0.0)
                }
            })
        };
        // `inset(50%)` lässt nichts übrig: gegenüberliegende Seiten ergeben 100 %.
        let pct = |t: &str| t.strip_suffix('%').and_then(|z| z.parse::<f32>().ok());
        let inset_leer = v("clip-path").is_some_and(|c| {
            c.strip_prefix("inset(")
                .and_then(|r| r.strip_suffix(')'))
                .is_some_and(|a| {
                    let a = a.split(" round ").next().unwrap_or(a);
                    let s: Vec<_> = a.split_whitespace().collect();
                    let at = |i: usize| pct(s[i % s.len()]);
                    match s.len() {
                        1 => at(0).is_some_and(|x| x >= 50.0),
                        2 => at(0).is_some_and(|x| x >= 50.0) || at(1).is_some_and(|x| x >= 50.0),
                        3 | 4 => {
                            at(0).zip(at(2)).is_some_and(|(o, u)| o + u >= 100.0)
                                || at(1).zip(at(3)).is_some_and(|(r, l)| r + l >= 100.0)
                        }
                        _ => false,
                    }
                })
        });
        let positioniert = matches!(v("position").as_deref(), Some("absolute" | "fixed"));
        let clip_leer = positioniert
            && v("clip").is_some_and(|c| {
                c.strip_prefix("rect(")
                    .and_then(|r| r.strip_suffix(')'))
                    .is_some_and(|a| {
                        let z: Vec<f32> = a
                            .split([',', ' '])
                            .filter(|t| !t.is_empty())
                            .map(|t| t.trim_end_matches("px").parse().unwrap_or(f32::NAN))
                            .collect();
                        z.len() == 4 && z.iter().all(|x| *x == 0.0)
                    })
            });
        let abgeschnitten = ["overflow", "overflow-x", "overflow-y"]
            .iter()
            .any(|p| matches!(v(p).as_deref(), Some("hidden" | "clip")));
        let winzig =
            px("width").is_some_and(|w| w <= 1.0) && px("height").is_some_and(|h| h <= 1.0);
        inset_leer || clip_leer || (winzig && abgeschnitten)
    }

    /// Der Regelsatz, auf dem diese Kaskade steht.
    pub fn rules(&self) -> &Arc<RuleSet> {
        &self.rs
    }

    pub fn environment(&self) -> &Environment {
        &self.rs.env
    }

    /// Siehe [`RuleSet::unresolved_imports`].
    pub fn unresolved_imports(&self) -> &[String] {
        &self.rs.imports
    }

    /// Vor jedem Zugriff auf einen Zwischenspeicher: Gehört `n` zu einem
    /// anderen Dokument, gilt keiner der Einträge mehr. Innerhalb einer Anfrage
    /// kommen alle Knoten aus einem Dokument, es ist also keiner ausgeliehen.
    pub(crate) fn bind<'a, N: Node<'a>>(&self, n: N) {
        let document = n.document_identity();
        if self.document.replace(document) != document {
            self.matched.borrow_mut().clear();
            self.inline.borrow_mut().clear();
            self.cache.borrow_mut().clear();
            self.sizes.borrow_mut().clear();
            self.min_sizes.borrow_mut().clear();
            self.weights.borrow_mut().clear();
        }
    }

    fn matched<'a, N: Node<'a>>(&self, n: N) -> Matches {
        self.bind(n);
        if let Some(m) = self.matched.borrow().get(&n.id()) {
            return Rc::clone(m);
        }
        let mut kandidaten: Vec<usize> = self.rs.universal.clone();
        if let Some(id) = n.attr("id")
            && let Some(v) = self.rs.by_id.get(id)
        {
            kandidaten.extend(v);
        }
        if let Some(klassen) = n.attr("class") {
            for k in klassen.split_ascii_whitespace() {
                if let Some(v) = self.rs.by_class.get(k) {
                    kandidaten.extend(v);
                }
            }
        }
        if let Some(v) = self.rs.by_type.get(&n.local_name().to_ascii_lowercase()) {
            kandidaten.extend(v);
        }
        kandidaten.sort_unstable();
        kandidaten.dedup();
        let treffer: Vec<(usize, Match)> = kandidaten
            .into_iter()
            .filter_map(|i| {
                let r = &self.rs.rules[i];
                let mode = self.focus.map_or(Mode::Resting, Mode::Focused);
                let m = r.selector.matches(n, mode).und(r.cond);
                (m != Match::No).then_some((i, m))
            })
            .collect();
        let treffer = Rc::new(treffer);
        self.matched
            .borrow_mut()
            .insert(n.id(), Rc::clone(&treffer));
        treffer
    }

    fn inline<'a, N: Node<'a>>(&self, n: N) -> Rc<Vec<Decl>> {
        self.bind(n);
        if let Some(d) = self.inline.borrow().get(&n.id()) {
            return Rc::clone(d);
        }
        let decls: Vec<Decl> = match n.attr("style") {
            Some(text) if !text.trim().is_empty() => {
                let sheet = parse_stylesheet(&format!("*{{{text}}}"));
                sheet
                    .style_rules()
                    .first()
                    .map(|r| r.declarations)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .flat_map(|(i, d)| {
                        expand(&d.name, &d.value)
                            .into_iter()
                            .map(move |(prop, value)| Decl {
                                prop,
                                value,
                                important: d.important,
                                order: i as u32,
                            })
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        let d = Rc::new(decls);
        self.inline.borrow_mut().insert(n.id(), Rc::clone(&d));
        d
    }

    /// Was an `n` gilt: die Angaben der Seite, darunter das Browser-Stylesheet.
    /// `stand` wie bei [`Cascade::authored_below`].
    fn declared<'a, N: Node<'a>>(&self, n: N, prop: &str, stand: &mut Rollback) -> Declared {
        match self.authored_below(n, prop, stand) {
            Declared::Nothing => ua::declared(n, prop).map_or(Declared::Nothing, Declared::Value),
            d => d,
        }
    }

    /// Die Angabe der Seite an `n` (Regeln, `style`, Darstellungsattribute),
    /// ohne das Browser-Stylesheet.
    pub(crate) fn authored<'a, N: Node<'a>>(&self, n: N, prop: &str) -> Declared {
        self.authored_below(n, prop, &mut Rollback::default())
    }

    /// Wie [`Cascade::authored`], aber ohne das, was `stand` schon entfernt
    /// hat. Ein `revert-layer` ist im Ergebnis aufgelöst. Danach steht `stand`
    /// hinter der Ebene der gelieferten Angabe: Ergibt erst ihr `var()` ein
    /// `revert-layer`, liefert der nächste Aufruf die Angabe darunter.
    pub(crate) fn authored_below<'a, N: Node<'a>>(
        &self,
        n: N,
        prop: &str,
        stand: &mut Rollback,
    ) -> Declared {
        loop {
            // `revert-layer` in einem Darstellungsattribut: nicht geregelt.
            if stand.am_ende {
                return Declared::Unknown;
            }
            let (d, w) = self.gewinner(n, prop, *stand);
            if let Some(w) = w {
                stand.hinter(w);
            }
            if !matches!(&d, Declared::Value(v) if ist_revert_layer(v)) {
                return d;
            }
        }
    }

    /// Der Gewinner unter den Angaben, die `stand` übrig lässt, mit seinem Rang.
    fn gewinner<'a, N: Node<'a>>(
        &self,
        n: N,
        prop: &str,
        stand: Rollback,
    ) -> (Declared, Option<Weight>) {
        let mut best: Option<(Weight, &Expanded)> = None;
        let mut unsicher: Option<Weight> = None;
        let treffer = self.matched(n);
        for (idx, m) in treffer.iter() {
            let r = &self.rs.rules[*idx];
            for d in r.decls.iter().filter(|d| ist_eigenschaft(&d.prop, prop)) {
                let mut w = weight(d.important, true, r.layer, false, r.spec, d.order);
                if r.layer_unsure {
                    // Normal: knapp unter „ohne Ebene"; wichtig: ganz oben.
                    w.layer = if d.important { u32::MAX } else { u32::MAX - 1 };
                }
                if r.spec_unsure {
                    w.spec = Specificity(u32::MAX, u32::MAX, u32::MAX);
                }
                if !stand.zaehlt(&w, r.layer_unsure) {
                    continue;
                }
                if *m == Match::Yes && !r.spec_unsure {
                    if best.is_none_or(|(b, _)| w > b) {
                        best = Some((w, &d.value));
                    }
                } else if unsicher.is_none_or(|u| w > u) {
                    unsicher = Some(w);
                }
            }
        }
        let inline = self.inline(n);
        let inline_best = inline
            .iter()
            .filter(|d| !stand.ohne_inline && ist_eigenschaft(&d.prop, prop))
            .map(|d| {
                (
                    weight(
                        d.important,
                        true,
                        None,
                        true,
                        Specificity::default(),
                        d.order,
                    ),
                    d.value.clone(),
                )
            })
            .max_by_key(|(w, _)| *w);
        let (best_w, best_v): (Option<Weight>, Option<Expanded>) = match (best, inline_best) {
            (Some((w, v)), Some((iw, iv))) => {
                if iw > w {
                    (Some(iw), Some(iv))
                } else {
                    (Some(w), Some(v.clone()))
                }
            }
            (Some((w, v)), None) => (Some(w), Some(v.clone())),
            (None, Some((iw, iv))) => (Some(iw), Some(iv)),
            (None, None) => (None, None),
        };
        // Darstellungsattribute stehen unter jeder Regel der Seite.
        let (best_w, best_v) = match ua::hint(n, prop) {
            Some(h) => {
                let w = weight(false, false, None, false, Specificity::default(), 0);
                if best_w.is_none_or(|b| w > b) {
                    (Some(w), Some(h))
                } else {
                    (best_w, best_v)
                }
            }
            None => (best_w, best_v),
        };
        // Ein unaufgelöstes `@import` kann jede Angabe überstimmen, nur nicht
        // ein `!important` im `style`-Attribut.
        if !self.rs.imports.is_empty() && !best_w.is_some_and(|b| b.important && b.inline) {
            return (Declared::Unknown, None);
        }
        if let Some(u) = unsicher
            && best_w.is_none_or(|b| u >= b)
        {
            return (Declared::Unknown, None);
        }
        let d = match best_v {
            Some(Expanded::Unknown) => Declared::Unknown,
            Some(Expanded::Set(v)) => Declared::Value(v),
            Some(Expanded::Pending { shorthand, raw }) => Declared::Pending { shorthand, raw },
            None => Declared::Nothing,
        };
        (d, best_w)
    }

    /// Der angegebene Wert von `prop` an `n`, mit Vererbung.
    ///
    /// `prop` ist klein geschrieben; eigene Eigenschaften (`--x`) behalten ihre
    /// Schreibung. Kurzschreibweisen gibt es hier nicht: sie sind in ihre
    /// Einzeleigenschaften zerlegt.
    pub fn specified<'a, N: Node<'a>>(&self, n: N, prop: &str) -> Specified {
        self.bind(n);
        if let Some(s) = self.cached_specified(n.id(), prop) {
            return s;
        }
        // Von oben nach unten: Die Vererbung findet den Elternwert im
        // Zwischenspeicher, statt je DOM-Ebene zu rekursieren.
        let offen = uncached(n, |id| self.has_cached_specified(id, prop));
        let prop_key: Rc<str> = Rc::from(prop);
        for e in offen {
            let s = self.berechne(e, prop);
            let mut map = self.cache.borrow_mut();
            map.entry(e.id())
                .or_default()
                .insert_if_absent(&prop_key, s);
        }
        self.cached_specified(n.id(), prop)
            .unwrap_or(Specified::Unknown)
    }

    fn cached_specified(&self, id: NodeId, prop: &str) -> Option<Specified> {
        let map = self.cache.borrow();
        map.get(&id)?.get(prop).cloned()
    }

    fn has_cached_specified(&self, id: NodeId, prop: &str) -> bool {
        let map = self.cache.borrow();
        map.get(&id).is_some_and(|props| props.contains(prop))
    }

    fn vom_eltern<'a, N: Node<'a>>(&self, n: N, prop: &str) -> Specified {
        match n.parent().filter(|p| p.kind() == NodeKind::Element) {
            Some(p) => self.specified(p, prop),
            None => Specified::Unset,
        }
    }

    fn berechne<'a, N: Node<'a>>(&self, n: N, prop: &str) -> Specified {
        let mut stand = Rollback::default();
        loop {
            let wert = match self.declared(n, prop, &mut stand) {
                Declared::Unknown => return Specified::Unknown,
                Declared::Nothing => {
                    return if vererbt(prop) {
                        self.vom_eltern(n, prop)
                    } else {
                        Specified::Unset
                    };
                }
                Declared::Pending {
                    shorthand: kurz,
                    raw: roh,
                } => match self.loese_var(n, &roh, 0) {
                    Err(Fehler::Unbekannt) => return Specified::Unknown,
                    Err(Fehler::Ungueltig) => return self.unset(n, prop),
                    Ok(w) => match expand(&kurz, &w).into_iter().find(|(p, _)| p == prop) {
                        Some((_, Expanded::Set(x))) => x,
                        _ => return Specified::Unknown,
                    },
                },
                Declared::Value(v) if v.to_ascii_lowercase().contains("var(") => {
                    match self.loese_var(n, v.trim(), 0) {
                        Ok(w) => w,
                        Err(Fehler::Unbekannt) => return Specified::Unknown,
                        // „Ungültig zur Berechnungszeit": verhält sich wie `unset`.
                        Err(Fehler::Ungueltig) => return self.unset(n, prop),
                    }
                }
                Declared::Value(v) => v,
            };
            // Erst durch `var()` entstanden: eine Ebene tiefer weitersuchen.
            if !ist_revert_layer(&wert) {
                return self.keyword(n, prop, &wert);
            }
        }
    }

    /// Ein Wert nach dem Einsetzen von `var()`: Ist er genau ein CSS-weites
    /// Schlüsselwort, wirkt er als dieses (CSS Cascade 5 §7). `revert-layer`
    /// hat [`Cascade::berechne`] schon aufgelöst.
    fn keyword<'a, N: Node<'a>>(&self, n: N, prop: &str, value: &str) -> Specified {
        let value = value.trim();
        match value.to_ascii_lowercase().as_str() {
            "inherit" if erbt_berechnet(prop) => Specified::Set("inherit".into()),
            "inherit" => self.vom_eltern(n, prop),
            // `Unset` liest sich bei Größe und Gewicht als Elternwert.
            "initial" if prop == "font-size" => Specified::Set("medium".into()),
            "initial" if prop == "font-weight" => Specified::Set("normal".into()),
            "initial" => Specified::Unset,
            "unset" => self.unset(n, prop),
            // Zurück hinter die Autorenangaben (samt Darstellungsattributen),
            // zum Browser-Stylesheet.
            "revert" => match ua::declared(n, prop) {
                Some(v) => Specified::Set(v),
                None => self.unset(n, prop),
            },
            _ => Specified::Set(value.to_string()),
        }
    }

    fn unset<'a, N: Node<'a>>(&self, n: N, prop: &str) -> Specified {
        if erbt_berechnet(prop) {
            Specified::Set("inherit".into())
        } else if vererbt(prop) {
            self.vom_eltern(n, prop)
        } else {
            Specified::Unset
        }
    }

    /// Ersetzt jedes `var(--x, ersatz)` im Wert.
    pub(crate) fn loese_var<'a, N: Node<'a>>(
        &self,
        n: N,
        wert: &str,
        tiefe: u32,
    ) -> Result<String, Fehler> {
        if tiefe > 16 {
            return Err(Fehler::Unbekannt);
        }
        let mut out = String::new();
        let mut rest = wert;
        while let Some(i) = find_var_call(rest) {
            out.push_str(&rest[..i]);
            let nach = &rest[i + 4..];
            let ende = klammer_ende(nach).ok_or(Fehler::Unbekannt)?;
            let inhalt = &nach[..ende];
            let (name, ersatz) = match split_top_comma(inhalt) {
                Some((a, b)) => (a.trim(), Some(b.trim())),
                None => (inhalt.trim(), None),
            };
            if !name.starts_with("--")
                || name.len() <= 2
                || name
                    .bytes()
                    .any(|b| b.is_ascii_whitespace() || matches!(b, b'(' | b')' | b'"' | b'\''))
            {
                return Err(Fehler::Unbekannt);
            }
            if self.depth.get() >= MAX_TIEFE {
                return Err(Fehler::Unbekannt);
            }
            if self
                .active_vars
                .borrow()
                .iter()
                .any(|(id, active)| *id == n.id() && active == name)
            {
                return Err(Fehler::Unbekannt);
            }
            self.active_vars
                .borrow_mut()
                .push((n.id(), name.to_string()));
            self.depth.set(self.depth.get() + 1);
            let verwiesen = self.specified(n, name);
            self.depth.set(self.depth.get() - 1);
            self.active_vars.borrow_mut().pop();
            let w = match verwiesen {
                Specified::Set(w) => w,
                Specified::Unknown => return Err(Fehler::Unbekannt),
                Specified::Unset => match ersatz {
                    Some(e) if find_var_call(e).is_some() => self.loese_var(n, e, tiefe + 1)?,
                    Some(e) => e.to_string(),
                    None => return Err(Fehler::Ungueltig),
                },
            };
            if out.len() + w.len() > MAX_LAENGE {
                return Err(Fehler::Unbekannt);
            }
            out.push_str(&w);
            rest = &nach[ende + 1..];
        }
        if out.len() + rest.len() > MAX_LAENGE {
            return Err(Fehler::Unbekannt);
        }
        out.push_str(rest);
        Ok(out)
    }
}

pub(crate) enum Fehler {
    Unbekannt,
    Ungueltig,
}

/// `n` und die Vorfahren darüber, für die noch kein Wert vorliegt, die
/// äußersten zuerst. So füllt der Aufrufer seinen Zwischenspeicher ohne
/// Rekursion über die DOM-Tiefe.
pub(crate) fn uncached<'a, N: Node<'a>>(n: N, mut cached: impl FnMut(NodeId) -> bool) -> Vec<N> {
    let mut out: Vec<N> = std::iter::successors(Some(n), |e| {
        e.parent().filter(|p| p.kind() == NodeKind::Element)
    })
    .take_while(|e| !cached(e.id()))
    .collect();
    out.reverse();
    out
}

/// Findet den nächsten echten `var(`-Funktionsaufruf außerhalb von Strings.
fn find_var_call(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut anf: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if let Some(q) = anf {
            if b == q {
                anf = None;
            }
            i += 1;
            continue;
        }
        if matches!(b, b'"' | b'\'') {
            anf = Some(b);
            i += 1;
            continue;
        }
        if bytes
            .get(i..i + 4)
            .is_some_and(|w| w.eq_ignore_ascii_case(b"var("))
        {
            let prev_is_ident = i > 0 && {
                let p = bytes[i - 1];
                p.is_ascii_alphanumeric() || p == b'-' || p == b'_' || p >= 0x80
            };
            if !prev_is_ident {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Teilt am ersten Komma der obersten Ebene außerhalb von Klammern und Strings.
fn split_top_comma(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut tiefe = 0u32;
    let mut anf: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if let Some(q) = anf {
            if b == q {
                anf = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => anf = Some(b),
            b'(' => tiefe += 1,
            b')' => tiefe = tiefe.saturating_sub(1),
            b',' if tiefe == 0 => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Position der schließenden Klammer zu einer Klammer, die schon geöffnet ist.
fn klammer_ende(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut tiefe = 1u32;
    let mut anf: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if let Some(q) = anf {
            if b == q {
                anf = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => anf = Some(b),
            b'(' => tiefe += 1,
            b')' => {
                tiefe -= 1;
                if tiefe == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Gilt der Kontext einer Regel (Medien, `@supports` …)? Die Ebene steht im
/// Ebenenbaum.
fn kontext(ctx: &Context<'_>, env: &Environment) -> Match {
    let mut cond = Match::Yes;
    for m in &ctx.media {
        cond = cond.und(eval(m, env));
    }
    for (name, prelude) in &ctx.groups {
        if *name != "layer" {
            cond = cond.und(gruppe(name, prelude));
        }
    }
    cond
}

/// Endet der Selektor auf `::before` oder `::after` (auch mit einem
/// Doppelpunkt)? Dann das Pseudo-Element und der Rest davor.
fn pseudo_ende(sel: &str) -> Option<(GeneratedImageSource, String)> {
    let t = sel.trim();
    let klein = t.to_ascii_lowercase();
    for (suffix, quelle) in [
        ("::before", GeneratedImageSource::Before),
        (":before", GeneratedImageSource::Before),
        ("::after", GeneratedImageSource::After),
        (":after", GeneratedImageSource::After),
    ] {
        if klein.ends_with(suffix) {
            let basis = t[..t.len() - suffix.len()].trim_end();
            let basis = if basis.is_empty() || basis.ends_with(['>', '+', '~']) {
                format!("{basis}*")
            } else {
                basis.to_string()
            };
            return Some((quelle, basis));
        }
    }
    None
}
