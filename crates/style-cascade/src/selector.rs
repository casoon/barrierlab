//! Ob ein CSS-Selektor ein Element trifft — eine Teilmenge von Selectors
//! Level 4, genug für die Frage „gibt es auf dieser Seite etwas, für das die
//! Regel gilt?".
//!
//! Die Stylesheet-Regeln brauchen das, weil ein Stylesheet mehr beschreibt,
//! als eine Seite benutzt: Keyframes für einen Lade-Kreisel, den die Seite nie
//! einbindet, sind keine Bewegung auf dieser Seite (auditmysite#712,
//! bundesregierung.de). auditmysite fragte dafür `querySelectorAll`; hier
//! steht dieselbe Frage ohne Browser.
//!
//! Drei Antworten, nicht zwei: Was dieser Abgleich nicht versteht (Namensräume,
//! `:has()` in `:has()`), ist [`Match::Unknown`]. Eine
//! Regel behandelt das wie einen Match — lieber ein Hinweis zu viel als
//! eine stille Lücke.
//!
//! Zustände (`:hover`, `:focus`, …) und Pseudo-Elemente (`::before`, …)
//! gelten als erfüllt: `.card:hover` trifft, wo `.card` steht. So rechnete
//! auch auditmysite.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use a11y_dom::{Document, Node, NodeId, NodeKind, descendants, self_and_descendants};

/// Ergebnis eines Abgleichs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Match {
    Yes,
    No,
    Unknown,
}

/// Der Zustand, in dem abgeglichen wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// „Kann diese Regel hier je greifen?": Zustände (`:hover`, `:focus` …)
    /// und Pseudo-Elemente gelten als erfüllt.
    Possible,
    /// Das Element im Ruhezustand, wie die Kaskade es braucht: Bedienzustände
    /// und Pseudo-Elemente treffen nicht.
    Resting,
    /// Das Element mit dieser Kennung hat den Fokus: `:focus` und
    /// `:focus-visible` treffen genau dieses Element, `:focus-within` dieses
    /// und seine Vorfahren. Alle anderen Bedienzustände treffen nicht.
    Focused(NodeId),
}

impl Match {
    pub(crate) fn und(self, other: Match) -> Match {
        match (self, other) {
            (Match::No, _) | (_, Match::No) => Match::No,
            (Match::Yes, Match::Yes) => Match::Yes,
            _ => Match::Unknown,
        }
    }

    pub(crate) fn oder(self, other: Match) -> Match {
        match (self, other) {
            (Match::Yes, _) | (_, Match::Yes) => Match::Yes,
            (Match::No, Match::No) => Match::No,
            _ => Match::Unknown,
        }
    }

    pub(crate) fn nicht(self) -> Match {
        match self {
            Match::Yes => Match::No,
            Match::No => Match::Yes,
            Match::Unknown => Match::Unknown,
        }
    }
}

/// Pseudoklassen, die einen Zustand der Bedienung meinen. Sie gelten als
/// erfüllt.
const ZUSTAENDE: &[&str] = &[
    "hover",
    "focus",
    "focus-visible",
    "focus-within",
    "active",
    "checked",
    "read-only",
    "read-write",
    "target",
    "visited",
    "link",
    "any-link",
    "enabled",
    "disabled",
    "open",
    "closed",
    "popover-open",
    "modal",
    "placeholder-shown",
    "valid",
    "invalid",
    "required",
    "optional",
    "user-invalid",
    "user-valid",
    "indeterminate",
    "default",
    "autofill",
    "-webkit-autofill",
    "playing",
    "paused",
    "fullscreen",
];

/// Pseudo-Elemente, die mit einem Doppelpunkt geschrieben werden dürfen.
const ALTE_PSEUDO_ELEMENTE: &[&str] = &["before", "after", "first-line", "first-letter"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kombinator {
    Nachfahre,
    Kind,
    Nachbar,
    Geschwister,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AttrOp {
    Da,
    Gleich,
    Wort,
    Bindestrich,
    Anfang,
    Ende,
    Teil,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Einfach {
    Typ(String),
    Id(String),
    Klasse(String),
    Attr {
        name: String,
        op: AttrOp,
        wert: String,
        gross_klein_egal: bool,
    },
    Nicht(Vec<Komplex>),
    /// `:has()`: relative Selektoren, jeder mit dem Kombinator, der ihn an das
    /// Bezugselement bindet.
    Hat(Vec<(Kombinator, Komplex)>),
    Eines(Vec<Komplex>),
    /// `:where()`: trifft wie `:is()`, zählt aber nichts zur Spezifität.
    Wo(Vec<Komplex>),
    /// Pseudoklasse eines Bedienzustands (`:hover`, `:link` …).
    Zustand(String),
    /// Pseudo-Element (`::before`, `:after` …).
    PseudoElement,
    Wurzel,
    ErstesKind,
    LetztesKind,
    EinzigesKind,
    OnlyOfType,
    Leer,
    /// `:nth-child(an+b [of S])`, `:nth-last-child`, `:nth-of-type`,
    /// `:nth-last-of-type`.
    Nth {
        a: i64,
        b: i64,
        /// Von hinten zählen.
        letzter: bool,
        /// Nur Geschwister desselben Typs zählen.
        typ: bool,
        von: Option<Vec<Komplex>>,
    },
    Erfuellt,
    /// Trifft kein Element: `:host`, `:host()` und `:host-context()` gelten nur
    /// in Stylesheets eines Shadow Trees; die Kaskade liest Dokument-Stylesheets.
    /// Tailwind v4 schreibt sein Theme als `:root, :host { … }`.
    Nie,
    Unbekannt,
    /// Ein nicht lesbares `:where()`: unbestimmt, zählt aber sicher nichts.
    UnknownWhere,
    /// Ein nicht lesbares Argument, das die Spezifität bestimmt (`:is()`,
    /// `:not()`, `:has()`, `of S`).
    UnreadArgument,
}

type Zusammengesetzt = Vec<Einfach>;

/// Ein komplexer Selektor, von rechts nach links: das Subjekt zuerst.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Komplex {
    subjekt: Zusammengesetzt,
    davor: Vec<(Kombinator, Zusammengesetzt)>,
}

/// So tief dürfen Selektoren in `:is()`, `:not()`, `:where()`, `:has()` und
/// `of S` stecken. Darunter gilt das Argument als nicht gelesen: Lesen,
/// Abgleich und Freigabe steigen je Ebene einmal ab, und `:is(:is(…` in einem
/// Stylesheet darf den Stapel nicht erschöpfen.
const MAX_SCHACHTELUNG: u32 = 32;

/// Was `of S` von [`MAX_SCHACHTELUNG`] verbraucht. Der Abgleich prüft `S` an
/// jedem Geschwister davor; ineinander multipliziert sich das, deshalb reichen
/// zwei Ebenen.
const GEWICHT_OF: u32 = 16;

/// Eine Liste relativer Selektoren. `None`, wenn sie sich nicht lesen ließ.
fn relative(text: &str, tiefe: u32) -> Option<Vec<(Kombinator, Komplex)>> {
    let mut p = Leser::neu(text, tiefe)?;
    let l = p.relative_liste()?;
    p.leer();
    (p.i == p.z.len()).then_some(l)
}

/// Eine Selektorliste. `None`, wenn sie sich nicht lesen ließ.
fn liste(text: &str, tiefe: u32) -> Option<Vec<Komplex>> {
    let mut p = Leser::neu(text, tiefe)?;
    let l = p.liste()?;
    p.leer();
    (p.i == p.z.len()).then_some(l)
}

struct Leser {
    z: Vec<char>,
    i: usize,
    /// Wie viele Pseudoklassen `z` umschließen.
    tiefe: u32,
}

/// CSS-Leerraum nach CSS Syntax Level 3 §4.2: Leerzeichen, Tab, Zeilenumbruch
/// (`\n`, `\r`, `\x0C`), kein Unicode-NBSP (`\u{00A0}`).
fn is_css_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0C')
}

impl Leser {
    /// `None` jenseits von [`MAX_SCHACHTELUNG`].
    fn neu(text: &str, tiefe: u32) -> Option<Self> {
        (tiefe <= MAX_SCHACHTELUNG).then(|| Leser {
            z: text.chars().collect(),
            i: 0,
            tiefe,
        })
    }

    fn sieh(&self) -> Option<char> {
        self.z.get(self.i).copied()
    }

    fn leer(&mut self) -> bool {
        let start = self.i;
        while self.sieh().is_some_and(is_css_whitespace) {
            self.i += 1;
        }
        self.i > start
    }

    /// Ein einzelner CSS-Leerraum beendet eine Hex-Escape-Folge (CSS Syntax 3 §4.3.7).
    fn schlucke_escape_leerraum(&mut self) {
        if self.sieh().is_some_and(is_css_whitespace) {
            if self.sieh() == Some('\r') && self.z.get(self.i + 1) == Some(&'\n') {
                self.i += 2;
            } else {
                self.i += 1;
            }
        }
    }

    /// Ein Bezeichner, mit CSS-Escapes (`\\[`, `\\31 0`; CSS Syntax §4.3.7).
    fn name(&mut self) -> Option<String> {
        let mut out = String::new();
        loop {
            match self.sieh() {
                Some('\\') => {
                    self.i += 1;
                    let c = self.sieh()?;
                    if c.is_ascii_hexdigit() {
                        let start = self.i;
                        while self.i - start < 6
                            && self.sieh().is_some_and(|h| h.is_ascii_hexdigit())
                        {
                            self.i += 1;
                        }
                        let hex: String = self.z[start..self.i].iter().collect();
                        let cp = u32::from_str_radix(&hex, 16).ok()?;
                        self.schlucke_escape_leerraum();
                        out.push(
                            char::from_u32(cp)
                                .filter(|&c| c != '\0')
                                .unwrap_or('\u{FFFD}'),
                        );
                    } else {
                        out.push(c);
                        self.i += 1;
                    }
                }
                Some(c) if c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii() => {
                    out.push(c);
                    self.i += 1;
                }
                _ => break,
            }
        }
        (!out.is_empty()).then_some(out)
    }

    fn liste(&mut self) -> Option<Vec<Komplex>> {
        let mut out = vec![self.komplex()?];
        loop {
            self.leer();
            if self.sieh() == Some(',') {
                self.i += 1;
                out.push(self.komplex()?);
            } else {
                return Some(out);
            }
        }
    }

    /// Eine Liste relativer Selektoren (`:has(> a, + b, c d)`).
    fn relative_liste(&mut self) -> Option<Vec<(Kombinator, Komplex)>> {
        let mut out = Vec::new();
        loop {
            self.leer();
            let k = match self.sieh() {
                Some('>') => Kombinator::Kind,
                Some('+') => Kombinator::Nachbar,
                Some('~') => Kombinator::Geschwister,
                _ => Kombinator::Nachfahre,
            };
            if k != Kombinator::Nachfahre {
                self.i += 1;
            }
            out.push((k, self.komplex()?));
            self.leer();
            if self.sieh() == Some(',') {
                self.i += 1;
            } else {
                return Some(out);
            }
        }
    }

    fn komplex(&mut self) -> Option<Komplex> {
        self.leer();
        let mut teile = vec![self.zusammengesetzt()?];
        let mut kombis = Vec::new();
        loop {
            let leerraum = self.leer();
            let k = match self.sieh() {
                Some('>') => Kombinator::Kind,
                Some('+') => Kombinator::Nachbar,
                Some('~') => Kombinator::Geschwister,
                Some(',') | Some(')') | None => break,
                _ if leerraum => {
                    kombis.push(Kombinator::Nachfahre);
                    teile.push(self.zusammengesetzt()?);
                    continue;
                }
                _ => return None,
            };
            self.i += 1;
            self.leer();
            kombis.push(k);
            teile.push(self.zusammengesetzt()?);
        }
        let subjekt = teile.pop()?;
        let davor = kombis
            .into_iter()
            .rev()
            .zip(teile.into_iter().rev())
            .collect();
        Some(Komplex { subjekt, davor })
    }

    fn zusammengesetzt(&mut self) -> Option<Zusammengesetzt> {
        let mut out = Vec::new();
        match self.sieh() {
            Some('*') => {
                self.i += 1;
                out.push(Einfach::Erfuellt);
            }
            Some(c) if c.is_alphabetic() || c == '_' || c == '-' => {
                let n = self.name()?;
                if self.sieh() == Some('|') {
                    return Some(vec![Einfach::Unbekannt]);
                }
                out.push(Einfach::Typ(n.to_ascii_lowercase()));
            }
            _ => {}
        }
        loop {
            match self.sieh() {
                Some('#') => {
                    self.i += 1;
                    out.push(Einfach::Id(self.name()?));
                }
                Some('.') => {
                    self.i += 1;
                    out.push(Einfach::Klasse(self.name()?));
                }
                Some('[') => {
                    self.i += 1;
                    out.push(self.attribut()?);
                }
                Some(':') => {
                    self.i += 1;
                    out.push(self.pseudo()?);
                }
                Some('\\') | Some('|') => return Some(vec![Einfach::Unbekannt]),
                _ => break,
            }
        }
        (!out.is_empty()).then_some(out)
    }

    fn attribut(&mut self) -> Option<Einfach> {
        self.leer();
        let name = self.name()?.to_ascii_lowercase();
        self.leer();
        let op = match self.sieh()? {
            ']' => {
                self.i += 1;
                return Some(Einfach::Attr {
                    name,
                    op: AttrOp::Da,
                    wert: String::new(),
                    gross_klein_egal: false,
                });
            }
            '=' => AttrOp::Gleich,
            '~' => AttrOp::Wort,
            '|' => AttrOp::Bindestrich,
            '^' => AttrOp::Anfang,
            '$' => AttrOp::Ende,
            '*' => AttrOp::Teil,
            _ => return None,
        };
        self.i += 1;
        if op != AttrOp::Gleich {
            if self.sieh() != Some('=') {
                return None;
            }
            self.i += 1;
        }
        self.leer();
        let wert = match self.sieh()? {
            q @ ('"' | '\'') => {
                self.i += 1;
                let mut w = String::new();
                let mut geschlossen = false;
                while let Some(c) = self.sieh() {
                    if c == q {
                        self.i += 1;
                        geschlossen = true;
                        break;
                    }
                    if c == '\\' {
                        self.i += 1;
                        let esc = self.sieh()?;
                        if matches!(esc, '\n' | '\r' | '\x0C') {
                            if esc == '\r' && self.z.get(self.i + 1) == Some(&'\n') {
                                self.i += 2;
                            } else {
                                self.i += 1;
                            }
                        } else if esc.is_ascii_hexdigit() {
                            let start = self.i;
                            while self.i - start < 6
                                && self.sieh().is_some_and(|h| h.is_ascii_hexdigit())
                            {
                                self.i += 1;
                            }
                            let mut cp = 0u32;
                            for &d in &self.z[start..self.i] {
                                cp = cp * 16 + d.to_digit(16)?;
                            }
                            self.schlucke_escape_leerraum();
                            w.push(
                                char::from_u32(cp)
                                    .filter(|&c| c != '\0')
                                    .unwrap_or('\u{FFFD}'),
                            );
                        } else {
                            w.push(esc);
                            self.i += 1;
                        }
                    } else {
                        w.push(c);
                        self.i += 1;
                    }
                }
                if !geschlossen {
                    return None;
                }
                w
            }
            _ => self.name()?,
        };
        self.leer();
        let mut gross_klein_egal = false;
        if let Some(f) = self.sieh().filter(|c| c.is_alphabetic()) {
            if f.eq_ignore_ascii_case(&'i') {
                gross_klein_egal = true;
            } else if f.eq_ignore_ascii_case(&'s') {
                gross_klein_egal = false;
            } else {
                return None;
            }
            self.i += 1;
            self.leer();
        }
        (self.sieh()? == ']').then(|| self.i += 1)?;
        Some(Einfach::Attr {
            name,
            op,
            wert,
            gross_klein_egal,
        })
    }

    fn pseudo(&mut self) -> Option<Einfach> {
        let element = self.sieh() == Some(':');
        if element {
            self.i += 1;
        }
        let name = self.name()?.to_ascii_lowercase();
        let argument = if self.sieh() == Some('(') {
            self.i += 1;
            let start = self.i;
            // Klammern in Zeichenketten, Attributklammern und Escapes
            // schließen das Argument nicht.
            let mut klammer = 1u32;
            let mut eckig = 0u32;
            let mut anfuehrung = None;
            while let Some(c) = self.sieh() {
                match (anfuehrung, c) {
                    (_, '\\') => self.i += 1,
                    (Some(q), _) if c == q => anfuehrung = None,
                    (Some(_), _) => {}
                    (None, '"' | '\'') => anfuehrung = Some(c),
                    (None, '[') => eckig += 1,
                    (None, ']') => eckig = eckig.saturating_sub(1),
                    (None, '(') if eckig == 0 => klammer += 1,
                    (None, ')') if eckig == 0 => {
                        klammer -= 1;
                        if klammer == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                self.i += 1;
            }
            if klammer != 0 {
                return None;
            }
            let arg: String = self.z[start..self.i].iter().collect();
            self.i += 1;
            Some(arg)
        } else {
            None
        };
        if element || ALTE_PSEUDO_ELEMENTE.contains(&name.as_str()) {
            return Some(Einfach::PseudoElement);
        }
        let innen = self.tiefe + 1;
        Some(match (name.as_str(), argument) {
            ("not", Some(a)) => liste(&a, innen).map_or(Einfach::UnreadArgument, Einfach::Nicht),
            // `:has()` in `:has()` ist ungültig (Selectors 4 §4.5).
            ("has", Some(a)) if !a.to_ascii_lowercase().contains(":has(") => {
                relative(&a, innen).map_or(Einfach::UnreadArgument, Einfach::Hat)
            }
            ("has", Some(_)) => Einfach::UnreadArgument,
            ("where", Some(a)) => liste(&a, innen).map_or(Einfach::UnknownWhere, Einfach::Wo),
            ("is" | "matches" | "-webkit-any" | "-moz-any", Some(a)) => {
                liste(&a, innen).map_or(Einfach::UnreadArgument, Einfach::Eines)
            }
            ("root", None) => Einfach::Wurzel,
            ("host", _) | ("host-context", Some(_)) => Einfach::Nie,
            ("first-child", None) => Einfach::ErstesKind,
            ("last-child", None) => Einfach::LetztesKind,
            ("only-child", None) => Einfach::EinzigesKind,
            ("empty", None) => Einfach::Leer,
            ("first-of-type", None) => nth_typ(0, 1, false),
            ("last-of-type", None) => nth_typ(0, 1, true),
            ("only-of-type", None) => Einfach::OnlyOfType,
            ("nth-child", Some(a)) => nth(&a, false, false, Some(self.tiefe + GEWICHT_OF)),
            ("nth-last-child", Some(a)) => nth(&a, true, false, Some(self.tiefe + GEWICHT_OF)),
            ("nth-of-type", Some(a)) => nth(&a, false, true, None),
            ("nth-last-of-type", Some(a)) => nth(&a, true, true, None),
            (n, None) if ZUSTAENDE.contains(&n) => Einfach::Zustand(n.to_string()),
            ("lang" | "dir", Some(_)) => Einfach::Unbekannt,
            _ => Einfach::Unbekannt,
        })
    }
}

fn nth_typ(a: i64, b: i64, letzter: bool) -> Einfach {
    Einfach::Nth {
        a,
        b,
        letzter,
        typ: true,
        von: None,
    }
}

/// `an+b` (CSS Syntax Level 3 §6): `odd`, `even`, `3`, `n`, `-n+3`, `2n + 1`.
fn an_plus_b(text: &str) -> Option<(i64, i64)> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("odd") {
        return Some((2, 1));
    }
    if t.eq_ignore_ascii_case("even") {
        return Some((2, 0));
    }
    let zahl = |z: &str| -> Option<i64> {
        let ziffern = z.strip_prefix(['+', '-']).unwrap_or(z);
        (!ziffern.is_empty() && ziffern.bytes().all(|c| c.is_ascii_digit()))
            .then(|| z.parse().ok())?
    };
    let Some(n) = t.bytes().position(|b| b == b'n' || b == b'N') else {
        return zahl(t).map(|b| (0, b));
    };
    let (vor, nach) = (&t[..n], t[n + 1..].trim_start());
    // Zwischen Faktor/Vorzeichen und `n` darf kein Leerraum stehen (`2 n` ist ungültig).
    let a = match vor {
        "" | "+" => 1,
        "-" => -1,
        _ => zahl(vor)?,
    };
    let b = if nach.is_empty() {
        0
    } else {
        let sign = nach.as_bytes()[0];
        if sign != b'+' && sign != b'-' {
            return None;
        }
        let digits = nach[1..].trim_start();
        if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let abs: i128 = digits.parse().ok()?;
        let signed = if sign == b'-' { -abs } else { abs };
        i64::try_from(signed).ok()?
    };
    Some((a, b))
}

/// Findet das Schlüsselwort `of` auf oberster Ebene von `:nth-child(… of S)`.
fn split_nth_of(arg: &str) -> Option<(&str, &str)> {
    let bytes = arg.as_bytes();
    let mut klammer = 0u32;
    let mut eckig = 0u32;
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
            b'[' => eckig += 1,
            b']' => eckig = eckig.saturating_sub(1),
            b'(' if eckig == 0 => klammer += 1,
            b')' if eckig == 0 => klammer = klammer.saturating_sub(1),
            _ if klammer == 0
                && eckig == 0
                && i > 0
                && bytes[i - 1].is_ascii_whitespace()
                && bytes
                    .get(i..i + 2)
                    .is_some_and(|w| w.eq_ignore_ascii_case(b"of"))
                && bytes.get(i + 2).is_some_and(|next| {
                    next.is_ascii_whitespace() || matches!(next, b'.' | b'[' | b'#' | b':' | b'*')
                }) =>
            {
                return Some((&arg[..i], arg[i + 2..].trim()));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Das Argument von `:nth-*()`; `of S` nur, wenn `von_tiefe` sagt, wie tief
/// `S` steckt.
fn nth(arg: &str, letzter: bool, typ: bool, von_tiefe: Option<u32>) -> Einfach {
    let (formel, von) = match (split_nth_of(arg), von_tiefe) {
        (Some((f, rest)), Some(tiefe)) => (f, Some(liste(rest, tiefe))),
        (Some(_), None) => return Einfach::Unbekannt,
        (None, _) => (arg, None),
    };
    let Some((a, b)) = an_plus_b(formel) else {
        return Einfach::Unbekannt;
    };
    match von {
        Some(Some(l)) => Einfach::Nth {
            a,
            b,
            letzter,
            typ,
            von: Some(l),
        },
        Some(None) => Einfach::UnreadArgument,
        None => Einfach::Nth {
            a,
            b,
            letzter,
            typ,
            von: None,
        },
    }
}

// --- Abgleich -----------------------------------------------------------------

fn elementkinder<'a, N: Node<'a>>(n: N) -> impl Iterator<Item = N> + 'a {
    n.children().filter(|k| k.kind() == NodeKind::Element)
}

fn element_parent<'a, N: Node<'a>>(n: N) -> Option<N> {
    n.parent().filter(|p| p.kind() == NodeKind::Element)
}

fn geschwister_davor<'a, N: Node<'a>>(n: N) -> Vec<N> {
    let Some(p) = element_parent(n) else {
        return Vec::new();
    };
    let mut davor = Vec::new();
    for k in elementkinder(p) {
        if k.id() == n.id() {
            break;
        }
        davor.push(k);
    }
    davor
}

fn direktes_geschwister_davor<'a, N: Node<'a>>(n: N) -> Option<N> {
    let p = element_parent(n)?;
    let mut prev = None;
    for k in elementkinder(p) {
        if k.id() == n.id() {
            return prev;
        }
        prev = Some(k);
    }
    None
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let nb = needle.as_bytes();
    haystack
        .as_bytes()
        .windows(nb.len())
        .any(|w| w.eq_ignore_ascii_case(nb))
}

fn einfach<'a, N: Node<'a>>(n: N, e: &Einfach, m: Mode) -> Match {
    let ja = |b: bool| if b { Match::Yes } else { Match::No };
    match e {
        Einfach::Typ(t) => ja(n.local_name().eq_ignore_ascii_case(t)),
        Einfach::Id(id) => ja(n.attr("id") == Some(id.as_str())),
        Einfach::Klasse(k) => ja(n
            .attr("class")
            .is_some_and(|c| c.split_ascii_whitespace().any(|x| x == k))),
        Einfach::Attr {
            name,
            op,
            wert,
            gross_klein_egal,
        } => {
            let Some(ist) = n.attr(name) else {
                return Match::No;
            };
            let ci = *gross_klein_egal;
            let ib = ist.as_bytes();
            let wb = wert.as_bytes();
            ja(match op {
                AttrOp::Da => true,
                AttrOp::Gleich => {
                    if ci {
                        ist.eq_ignore_ascii_case(wert)
                    } else {
                        ist == wert
                    }
                }
                AttrOp::Wort => {
                    !wert.is_empty()
                        && !wb.iter().any(u8::is_ascii_whitespace)
                        && ist.split_ascii_whitespace().any(|w| {
                            if ci {
                                w.eq_ignore_ascii_case(wert)
                            } else {
                                w == wert
                            }
                        })
                }
                AttrOp::Bindestrich => {
                    if ci {
                        ist.eq_ignore_ascii_case(wert)
                            || (ib.len() > wb.len()
                                && ib[wb.len()] == b'-'
                                && ib[..wb.len()].eq_ignore_ascii_case(wb))
                    } else {
                        ist == wert
                            || (ib.len() > wb.len()
                                && ib[wb.len()] == b'-'
                                && ist.starts_with(wert.as_str()))
                    }
                }
                AttrOp::Anfang => {
                    !wb.is_empty()
                        && ib.len() >= wb.len()
                        && if ci {
                            ib[..wb.len()].eq_ignore_ascii_case(wb)
                        } else {
                            ist.starts_with(wert.as_str())
                        }
                }
                AttrOp::Ende => {
                    !wb.is_empty()
                        && ib.len() >= wb.len()
                        && if ci {
                            ib[ib.len() - wb.len()..].eq_ignore_ascii_case(wb)
                        } else {
                            ist.ends_with(wert.as_str())
                        }
                }
                AttrOp::Teil => {
                    !wb.is_empty()
                        && if ci {
                            contains_ignore_ascii_case(ist, wert)
                        } else {
                            ist.contains(wert.as_str())
                        }
                }
            })
        }
        Einfach::Nicht(l) => komplex_liste(n, l, m).nicht(),
        Einfach::Hat(l) => hat(n, l, m),
        Einfach::Eines(l) | Einfach::Wo(l) => komplex_liste(n, l, m),
        Einfach::Wurzel => ja(element_parent(n).is_none()),
        // Selectors Level 4 §13.3: elternlose Elemente (wie `<html>`) gelten
        // als einziges Element einer einelementigen Geschwisterliste (1 von 1).
        Einfach::ErstesKind => ja(match n.parent() {
            Some(p) => elementkinder(p)
                .next()
                .is_some_and(|first| first.id() == n.id()),
            None => true,
        }),
        Einfach::LetztesKind => ja(match n.parent() {
            Some(p) => elementkinder(p).last().is_some_and(|l| l.id() == n.id()),
            None => true,
        }),
        Einfach::EinzigesKind => ja(match n.parent() {
            Some(p) => {
                let mut kids = elementkinder(p);
                kids.next().is_some_and(|first| first.id() == n.id()) && kids.next().is_none()
            }
            None => true,
        }),
        Einfach::OnlyOfType => nth_abgleich(n, 0, 1, false, true, None, m)
            .und(nth_abgleich(n, 0, 1, true, true, None, m)),
        Einfach::Leer => ja(n.children().all(|k| {
            k.kind() != NodeKind::Element && (k.kind() != NodeKind::Text || k.text().is_empty())
        })),
        Einfach::Nth {
            a,
            b,
            letzter,
            typ,
            von,
        } => nth_abgleich(n, *a, *b, *letzter, *typ, von.as_deref(), m),
        Einfach::Erfuellt => Match::Yes,
        Einfach::Nie => Match::No,
        // Ein Pseudo-Element gestaltet nur sich selbst (Selectors 4 §3.6),
        // nie das Ursprungselement – in jedem Modus.
        Einfach::PseudoElement => Match::No,
        Einfach::Zustand(z) => zustand(n, z, m),
        Einfach::Unbekannt | Einfach::UnknownWhere | Einfach::UnreadArgument => Match::Unknown,
    }
}

/// Position unter den Elementgeschwistern (1-basiert) gegen `an+b`.
fn nth_abgleich<'a, N: Node<'a>>(
    n: N,
    a: i64,
    b: i64,
    letzter: bool,
    typ: bool,
    von: Option<&[Komplex]>,
    m: Mode,
) -> Match {
    let mut geschwister: Vec<N> = match n.parent() {
        Some(p) => elementkinder(p).collect(),
        None => vec![n],
    };
    if letzter {
        geschwister.reverse();
    }
    // Zählt ein Geschwister mit? Bei `of S` kann das unbekannt sein.
    let zaehlt = |k: N| -> Match {
        if typ {
            if k.local_name().eq_ignore_ascii_case(n.local_name()) {
                Match::Yes
            } else {
                Match::No
            }
        } else if let Some(l) = von {
            komplex_liste(k, l, m)
        } else {
            Match::Yes
        }
    };
    let selbst = zaehlt(n);
    if selbst == Match::No {
        return Match::No;
    }
    // `i128`: `a` und `b` stehen im Stylesheet und dürfen an der Grenze von
    // `i64` liegen.
    let (a, b) = (i128::from(a), i128::from(b));
    let mut sicher = 0i128;
    let mut unsicher = 0i128;
    for k in geschwister {
        if k.id() == n.id() {
            break;
        }
        match zaehlt(k) {
            Match::Yes => sicher += 1,
            Match::Unknown => unsicher += 1,
            Match::No => {}
        }
    }
    // Die Position liegt in sicher+1 ..= sicher+unsicher+1.
    let trifft = |pos: i128| {
        if a == 0 {
            pos == b
        } else {
            let diff = pos - b;
            diff % a == 0 && diff / a >= 0
        }
    };
    let mut moegliche = ((sicher + 1)..=(sicher + unsicher + 1)).filter(|&p| trifft(p));
    let ergebnis = match (moegliche.next(), unsicher) {
        (None, _) => Match::No,
        (Some(_), 0) => Match::Yes,
        (Some(_), _) => Match::Unknown,
    };
    ergebnis.und(selbst)
}

/// Bedienzustände, die im Ruhezustand nicht gelten.
const INTERAKTIV: &[&str] = &[
    "hover",
    "focus",
    "focus-visible",
    "focus-within",
    "active",
    "target",
    "visited",
    "fullscreen",
    "modal",
    "popover-open",
    "user-invalid",
    "user-valid",
    "autofill",
    "-webkit-autofill",
    "playing",
    "paused",
];

/// Ist der Wert von `type` (ASCII-unabhängig von der Schreibweise) einer von `arten`?
fn input_art<'a, N: Node<'a>>(n: N, arten: &[&str]) -> bool {
    n.attr("type")
        .is_some_and(|t| arten.iter().any(|a| t.trim().eq_ignore_ascii_case(a)))
}

/// Ist das Element der erste `legend`-Elementkind von `fieldset`?
fn erste_legende<'a, N: Node<'a>>(fieldset: N, k: N) -> bool {
    elementkinder(fieldset)
        .find(|c| c.is_element("legend"))
        .is_some_and(|l| l.id() == k.id())
}

fn ist_bedienelement<'a, N: Node<'a>>(n: N) -> bool {
    matches!(
        n.local_name(),
        "button" | "input" | "select" | "textarea" | "fieldset" | "optgroup" | "option"
    )
}

/// `:disabled` nach HTML §4.16.3: Bedienelement mit `disabled`, oder unter
/// einem deaktivierten `fieldset` (außer in dessen erster `legend`).
fn deaktiviert<'a, N: Node<'a>>(n: N) -> Match {
    let name = n.local_name();
    if !ist_bedienelement(n) {
        // Ein formularassoziiertes Custom Element kennt nur der Host.
        return if name.contains('-') {
            Match::Unknown
        } else {
            Match::No
        };
    }
    if n.has_attr("disabled") && name != "option" {
        return Match::Yes;
    }
    if name == "option" {
        let eigen = n.has_attr("disabled");
        let gruppe = n
            .parent()
            .is_some_and(|p| p.is_element("optgroup") && p.has_attr("disabled"));
        return if eigen || gruppe {
            Match::Yes
        } else {
            Match::No
        };
    }
    if name == "optgroup" {
        return Match::No;
    }
    let mut kind = n;
    while let Some(p) = kind.parent() {
        if p.is_element("fieldset") && p.has_attr("disabled") && !erste_legende(p, kind) {
            return Match::Yes;
        }
        kind = p;
    }
    Match::No
}

/// `:checked`: angekreuzte Checkbox oder Radio, ausgewählte `option`.
/// Der Ruhezustand ist der ursprüngliche Zustand aus den Attributen.
fn angekreuzt<'a, N: Node<'a>>(n: N) -> Match {
    if n.is_element("input") {
        return if input_art(n, &["checkbox", "radio"]) && n.has_attr("checked") {
            Match::Yes
        } else {
            Match::No
        };
    }
    if !n.is_element("option") {
        return Match::No;
    }
    let select = n
        .parent()
        .filter(|p| p.is_element("optgroup"))
        .and_then(|g| g.parent())
        .or_else(|| n.parent())
        .filter(|s| s.is_element("select"));
    let Some(select) = select else {
        return Match::Unknown;
    };
    if select.has_attr("multiple") {
        return if n.has_attr("selected") {
            Match::Yes
        } else {
            Match::No
        };
    }
    // Einfachauswahl: die letzte `selected`-Option gewinnt; ohne eine
    // wählt der Browser selbst.
    let mut optionen = Vec::new();
    sammle_optionen(select, &mut optionen);
    let letzte = optionen.iter().rev().find(|o| o.has_attr("selected"));
    match letzte {
        Some(l) if l.id() == n.id() => Match::Yes,
        Some(_) => Match::No,
        None => Match::Unknown,
    }
}

fn sammle_optionen<'a, N: Node<'a>>(n: N, out: &mut Vec<N>) {
    for k in elementkinder(n) {
        if k.is_element("option") {
            out.push(k);
        } else {
            sammle_optionen(k, out);
        }
    }
}

/// `:read-write` nach HTML §4.16.3: veränderbares `input`/`textarea`
/// (ohne `readonly`, nicht deaktiviert) oder ein Element, das ein
/// Bearbeitungshost ist oder in einem liegt (`contenteditable`). `:read-only`
/// ist das Gegenteil. Der Entwurfsmodus des Dokuments (`designMode`) ist nur
/// zur Laufzeit gesetzt und aus den Attributen nicht zu sehen; wie bei
/// `:checked` gilt der ursprüngliche Zustand.
fn schreibbar<'a, N: Node<'a>>(n: N) -> bool {
    match n.local_name() {
        "textarea" => !n.has_attr("readonly") && deaktiviert(n) == Match::No,
        "input" => {
            // Ungültige oder fehlende Art ist `text`; `readonly` gilt nur für
            // Texteingaben, Datums- und Zahlenfelder.
            let art = n.attr("type").unwrap_or("").trim().to_ascii_lowercase();
            let kennt_readonly = !matches!(
                art.as_str(),
                "hidden"
                    | "range"
                    | "color"
                    | "checkbox"
                    | "radio"
                    | "file"
                    | "submit"
                    | "image"
                    | "reset"
                    | "button"
            );
            kennt_readonly && !n.has_attr("readonly") && deaktiviert(n) == Match::No
        }
        _ => {
            let mut e = Some(n);
            while let Some(k) = e {
                if let Some(v) = k.attr("contenteditable") {
                    match v.trim().to_ascii_lowercase().as_str() {
                        "" | "true" | "plaintext-only" => return true,
                        "false" => return false,
                        // Ungültiger Wert: wie `inherit`.
                        _ => {}
                    }
                }
                e = k.parent().filter(|p| p.kind() == NodeKind::Element);
            }
            false
        }
    }
}

/// `:required`; das zweite Feld sagt, ob das Element überhaupt `required`
/// tragen kann (dann ist es sonst `:optional`).
fn erforderlich<'a, N: Node<'a>>(n: N) -> (Match, bool) {
    let kann = match n.local_name() {
        "select" | "textarea" => true,
        "input" => !input_art(
            n,
            &[
                "hidden", "range", "color", "submit", "reset", "button", "image",
            ],
        ),
        _ => false,
    };
    if kann && n.has_attr("required") {
        (Match::Yes, true)
    } else {
        (Match::No, kann)
    }
}

fn zustand<'a, N: Node<'a>>(n: N, z: &str, m: Mode) -> Match {
    if m == Mode::Possible {
        return Match::Yes;
    }
    if let Mode::Focused(ziel) = m {
        match z {
            "focus" | "focus-visible" => {
                return if n.id() == ziel {
                    Match::Yes
                } else {
                    Match::No
                };
            }
            "focus-within" => {
                return if self_and_descendants(n).any(|d| d.id() == ziel) {
                    Match::Yes
                } else {
                    Match::No
                };
            }
            _ => {}
        }
    }
    if INTERAKTIV.contains(&z) {
        return Match::No;
    }
    match z {
        "link" | "any-link" => {
            if (n.is_element("a") || n.is_element("area")) && n.has_attr("href") {
                Match::Yes
            } else {
                Match::No
            }
        }
        "disabled" => deaktiviert(n),
        "enabled" if !ist_bedienelement(n) => deaktiviert(n),
        "enabled" => deaktiviert(n).nicht(),
        "checked" => angekreuzt(n),
        "read-write" => {
            if schreibbar(n) {
                Match::Yes
            } else {
                Match::No
            }
        }
        "read-only" => {
            if schreibbar(n) {
                Match::No
            } else {
                Match::Yes
            }
        }
        "required" => erforderlich(n).0,
        "optional" => {
            let (erforderlich, kann) = erforderlich(n);
            if kann && erforderlich == Match::No {
                Match::Yes
            } else {
                Match::No
            }
        }
        // Was vom Inhalt des Formulars oder vom Benutzer abhängt, weiß der
        // Abgleich nicht.
        _ => Match::Unknown,
    }
}

/// `:has()`. Das linke Ende jedes relativen Selektors hängt mit seinem
/// Kombinator am Bezugselement (Selectors 4 §4.5).
fn hat<'a, N: Node<'a>>(n: N, l: &[(Kombinator, Komplex)], m: Mode) -> Match {
    let mut gesamt = Match::No;
    for (k, kx) in l {
        let anker = Some((*k, n.id()));
        let mut zweig = Match::No;
        let mut pruefe = |c: N| {
            zweig = zweig.oder(komplex_ab(c, kx, anker, m));
            zweig == Match::Yes
        };
        match k {
            Kombinator::Kind if kx.davor.is_empty() => {
                for c in elementkinder(n) {
                    if pruefe(c) {
                        return Match::Yes;
                    }
                }
            }
            Kombinator::Kind | Kombinator::Nachfahre => {
                for c in descendants(n).filter(|d| d.kind() == NodeKind::Element) {
                    if pruefe(c) {
                        return Match::Yes;
                    }
                }
            }
            Kombinator::Nachbar | Kombinator::Geschwister => {
                let folgende = element_parent(n)
                    .into_iter()
                    .flat_map(elementkinder)
                    .skip_while(|c| c.id() != n.id())
                    .skip(1);
                if !kx.davor.is_empty() {
                    for c in folgende
                        .flat_map(self_and_descendants)
                        .filter(|d| d.kind() == NodeKind::Element)
                    {
                        if pruefe(c) {
                            return Match::Yes;
                        }
                    }
                } else if *k == Kombinator::Nachbar {
                    for c in folgende.take(1) {
                        if pruefe(c) {
                            return Match::Yes;
                        }
                    }
                } else {
                    for c in folgende {
                        if pruefe(c) {
                            return Match::Yes;
                        }
                    }
                }
            }
        }
        gesamt = gesamt.oder(zweig);
    }
    gesamt
}

fn zusammen<'a, N: Node<'a>>(n: N, z: &Zusammengesetzt, m: Mode) -> Match {
    let mut acc = Match::Yes;
    for e in z {
        acc = acc.und(einfach(n, e, m));
        if acc == Match::No {
            return Match::No;
        }
    }
    acc
}

/// Steht `n` in der Beziehung `k` zum Element `anker` links von ihm?
fn verwandt<'a, N: Node<'a>>(n: N, k: Kombinator, anker: NodeId) -> bool {
    match k {
        Kombinator::Kind => element_parent(n).is_some_and(|p| p.id() == anker),
        Kombinator::Nachfahre => a11y_dom::ancestors(n).any(|p| p.id() == anker),
        Kombinator::Nachbar => direktes_geschwister_davor(n).is_some_and(|g| g.id() == anker),
        Kombinator::Geschwister => element_parent(n).is_some_and(|p| {
            for g in elementkinder(p) {
                if g.id() == n.id() {
                    return false;
                }
                if g.id() == anker {
                    return true;
                }
            }
            false
        }),
    }
}

/// Gleicht `rest` (von rechts nach links) ab, ausgehend von `n`, das schon
/// zum zusammengesetzten Selektor rechts davon passt. Mit `anker` (`:has()`)
/// muss das linke Ende in der genannten Beziehung zu ihm stehen.
fn kette<'a, N: Node<'a>>(
    n: N,
    rest: &[(Kombinator, Zusammengesetzt)],
    anker: Option<(Kombinator, NodeId)>,
    m: Mode,
) -> Match {
    // Schritt für Schritt alle Elemente, die zum bisher gelesenen Teil passen,
    // jedes einmal. Jeden Weg einzeln zu verfolgen kostet bei
    // `.x div div div div div p` in einem tiefen Baum alle Auswahlen von
    // Vorfahren.
    let mut stand = vec![(n, Match::Yes)];
    for (k, z) in rest {
        let mut naechste = links_davon(&stand, *k);
        for (c, t) in &mut naechste {
            *t = t.und(zusammen(*c, z, m));
        }
        naechste.retain(|(_, t)| *t != Match::No);
        if naechste.is_empty() {
            return Match::No;
        }
        stand = naechste;
    }
    stand
        .into_iter()
        .filter(|(n, _)| anker.is_none_or(|(k, a)| verwandt(*n, k, a)))
        .fold(Match::No, |t, (_, u)| t.oder(u))
}

/// Die Elemente, die links vom Kombinator `k` stehen können, wenn eines aus
/// `stand` rechts davon steht, jedes einmal und mit dem besten Ergebnis, das
/// zu ihm führt.
fn links_davon<'a, N: Node<'a>>(stand: &[(N, Match)], k: Kombinator) -> Vec<(N, Match)> {
    let mut links: Vec<(N, Match)> = Vec::new();
    let mut stelle: HashMap<NodeId, usize> = HashMap::new();
    let einzeln = stand.len() == 1;
    for &(n, t) in stand {
        // Vom nächsten zum fernsten: Hat ein Element `t` schon, haben es auch
        // alle dahinter.
        let mut merke = |c: N| {
            if !einzeln {
                match stelle.entry(c.id()) {
                    Entry::Occupied(e) => {
                        let bisher = &mut links[*e.get()].1;
                        let neu = bisher.oder(t);
                        return std::mem::replace(bisher, neu) != neu;
                    }
                    Entry::Vacant(e) => {
                        e.insert(links.len());
                    }
                }
            }
            links.push((c, t));
            true
        };
        match k {
            Kombinator::Kind => {
                if let Some(p) = n.parent().filter(|p| p.kind() == NodeKind::Element) {
                    merke(p);
                }
            }
            Kombinator::Nachfahre => {
                let _ = a11y_dom::ancestors(n)
                    .filter(|p| p.kind() == NodeKind::Element)
                    .all(merke);
            }
            Kombinator::Nachbar => {
                if let Some(g) = direktes_geschwister_davor(n) {
                    merke(g);
                }
            }
            Kombinator::Geschwister => {
                let _ = geschwister_davor(n).into_iter().rev().all(merke);
            }
        }
    }
    links
}

fn komplex_ab<'a, N: Node<'a>>(
    n: N,
    k: &Komplex,
    anker: Option<(Kombinator, NodeId)>,
    m: Mode,
) -> Match {
    let t = zusammen(n, &k.subjekt, m);
    if t == Match::No {
        return t;
    }
    t.und(kette(n, &k.davor, anker, m))
}

fn komplex<'a, N: Node<'a>>(n: N, k: &Komplex, m: Mode) -> Match {
    komplex_ab(n, k, None, m)
}

fn komplex_liste<'a, N: Node<'a>>(n: N, l: &[Komplex], m: Mode) -> Match {
    let mut acc = Match::No;
    for k in l {
        acc = acc.oder(komplex(n, k, m));
        if acc == Match::Yes {
            return Match::Yes;
        }
    }
    acc
}

/// Spezifität nach Selectors Level 4 §17: (Ids, Klassen/Attribute/Pseudoklassen,
/// Typen/Pseudo-Elemente). Die Ordnung ist die der Kaskade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Specificity(pub u32, pub u32, pub u32);

impl Specificity {
    fn plus(self, o: Specificity) -> Specificity {
        Specificity(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}

fn spez_liste(l: &[Komplex]) -> Specificity {
    l.iter().map(spez_komplex).max().unwrap_or_default()
}

fn spez_komplex(k: &Komplex) -> Specificity {
    std::iter::once(&k.subjekt)
        .chain(k.davor.iter().map(|(_, z)| z))
        .flatten()
        .map(spez_einfach)
        .fold(Specificity::default(), Specificity::plus)
}

fn spez_einfach(e: &Einfach) -> Specificity {
    match e {
        Einfach::Id(_) => Specificity(1, 0, 0),
        Einfach::Klasse(_)
        | Einfach::Attr { .. }
        | Einfach::Zustand(_)
        | Einfach::Wurzel
        | Einfach::ErstesKind
        | Einfach::LetztesKind
        | Einfach::EinzigesKind
        | Einfach::Leer
        | Einfach::OnlyOfType
        | Einfach::Nie
        | Einfach::Unbekannt
        | Einfach::UnreadArgument => Specificity(0, 1, 0),
        Einfach::Nth { von, .. } => {
            Specificity(0, 1, 0).plus(von.as_deref().map(spez_liste).unwrap_or_default())
        }
        Einfach::Typ(_) | Einfach::PseudoElement => Specificity(0, 0, 1),
        Einfach::Nicht(l) | Einfach::Eines(l) => spez_liste(l),
        Einfach::Hat(l) => l
            .iter()
            .map(|(_, k)| spez_komplex(k))
            .max()
            .unwrap_or_default(),
        Einfach::Wo(_) | Einfach::UnknownWhere | Einfach::Erfuellt => Specificity::default(),
    }
}

/// Ob alle Argumente gelesen sind; `:where()` eingeschlossen.
fn gelesen(k: &Komplex) -> bool {
    all_compounds(k).all(|e| match e {
        Einfach::UnknownWhere | Einfach::UnreadArgument => false,
        Einfach::Nicht(l) | Einfach::Eines(l) | Einfach::Wo(l) => l.iter().all(gelesen),
        Einfach::Hat(l) => l.iter().all(|(_, k)| gelesen(k)),
        Einfach::Nth { von: Some(l), .. } => l.iter().all(gelesen),
        _ => true,
    })
}

/// Ob die Spezifität feststeht: Das Argument von `:where()` zählt nie.
fn spez_sicher(k: &Komplex) -> bool {
    all_compounds(k).all(|e| match e {
        Einfach::UnreadArgument => false,
        Einfach::Nicht(l) | Einfach::Eines(l) => l.iter().all(spez_sicher),
        Einfach::Hat(l) => l.iter().all(|(_, k)| spez_sicher(k)),
        Einfach::Nth { von: Some(l), .. } => l.iter().all(spez_sicher),
        _ => true,
    })
}

fn all_compounds(k: &Komplex) -> impl Iterator<Item = &Einfach> {
    std::iter::once(&k.subjekt)
        .chain(k.davor.iter().map(|(_, z)| z))
        .flatten()
}

/// Ob ein Fokuszustand ein anderes Element als das Subjekt meint: links von
/// einem Kombinator oder in `:has()`.
fn focus_beyond(k: &Komplex, subject: bool) -> bool {
    let compounds =
        std::iter::once((&k.subjekt, subject)).chain(k.davor.iter().map(|(_, z)| (z, false)));
    compounds
        .flat_map(|(z, on_subject)| z.iter().map(move |e| (e, on_subject)))
        .any(|(e, on_subject)| match e {
            Einfach::Zustand(z) => !on_subject && z.starts_with("focus"),
            Einfach::Nicht(l) | Einfach::Eines(l) | Einfach::Wo(l) => {
                l.iter().any(|k| focus_beyond(k, on_subject))
            }
            Einfach::Hat(l) => l.iter().any(|(_, k)| focus_beyond(k, false)),
            Einfach::Nth { von: Some(l), .. } => l.iter().any(|k| focus_beyond(k, false)),
            _ => false,
        })
}

/// Wonach sich ein Selektor indizieren lässt: das Auffälligste am Subjekt.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Id(String),
    Class(String),
    Type(String),
}

/// Eine einmal gelesene Selektorliste, für viele Abgleiche.
#[derive(Debug, Clone)]
pub struct Selector(Option<Vec<Komplex>>);

impl Selector {
    /// Liest die Liste. Was sich nicht lesen lässt, gleicht als
    /// [`Match::Unknown`] ab.
    pub fn parse(text: &str) -> Self {
        Selector(liste(text.trim(), 0))
    }

    /// Ließ sich der Text lesen?
    pub fn is_valid(&self) -> bool {
        self.0.is_some()
    }

    /// Trifft der Selektor garantiert nie ein Dokument-Element (z. B. `:host`)?
    pub(crate) fn is_never(&self) -> bool {
        self.0.as_deref().is_some_and(|l| {
            !l.is_empty()
                && l.iter().all(|k| {
                    k.subjekt
                        .iter()
                        .any(|e| matches!(e, Einfach::Nie | Einfach::PseudoElement))
                })
        })
    }

    /// Trifft die Liste dieses Element?
    pub fn matches<'a, N: Node<'a>>(&self, n: N, mode: Mode) -> Match {
        match &self.0 {
            Some(l) => komplex_liste(n, l, mode),
            None => Match::Unknown,
        }
    }

    /// Die Spezifität; bei einer Liste die größte.
    pub fn specificity(&self) -> Specificity {
        self.0.as_deref().map(spez_liste).unwrap_or_default()
    }

    /// Ob die Spezifität feststeht. Bei einem unlesbaren Selektor oder
    /// Argument ist [`Selector::specificity`] nur eine Untergrenze.
    pub(crate) fn specificity_is_known(&self) -> bool {
        self.0.as_deref().is_some_and(|l| l.iter().all(spez_sicher))
    }

    /// Ob ein Fokuszustand ein anderes Element als das Subjekt meint; `None`,
    /// wenn ein Teil des Selektors nicht gelesen ist.
    pub(crate) fn focus_beyond_subject(&self) -> Option<bool> {
        let l = self.0.as_deref()?;
        l.iter()
            .all(gelesen)
            .then(|| l.iter().any(|k| focus_beyond(k, true)))
    }

    /// Der Index-Schlüssel eines einzelnen Selektors; `None` bei einer Liste
    /// oder wenn das Subjekt nichts Unterscheidendes hat.
    pub fn key(&self) -> Option<Key> {
        let [k] = self.0.as_deref()? else {
            return None;
        };
        k.subjekt
            .iter()
            .find_map(|e| match e {
                Einfach::Id(i) => Some(Key::Id(i.clone())),
                _ => None,
            })
            .or_else(|| {
                k.subjekt.iter().find_map(|e| match e {
                    Einfach::Klasse(c) => Some(Key::Class(c.clone())),
                    _ => None,
                })
            })
            .or_else(|| {
                k.subjekt.iter().find_map(|e| match e {
                    Einfach::Typ(t) => Some(Key::Type(t.clone())),
                    _ => None,
                })
            })
    }
}

/// Trifft der Selektor irgendein Element im Dokument?
///
/// Ein Selektor, der sich nicht lesen lässt, ist [`Match::Unknown`].
pub fn any_match<D: Document>(doc: &D, selector: &str, mode: Mode) -> Match {
    let sel = Selector::parse(selector);
    let Some(l) = sel.0.as_deref() else {
        return Match::Unknown;
    };
    let mut ergebnis = Match::No;
    for n in a11y_dom::elements(doc) {
        ergebnis = ergebnis.oder(komplex_liste(n, l, mode));
        if ergebnis == Match::Yes {
            break;
        }
    }
    ergebnis
}

#[cfg(test)]
mod tests {
    use super::*;
    use a11y_dom::Arena;

    fn seite() -> Arena {
        Arena::builder()
            .open("html")
            .open("body")
            .open("main")
            .attr("id", "inhalt")
            .open("article")
            .attr("class", "card teaser")
            .open("h2")
            .text("Titel")
            .close()
            .open("a")
            .attr("href", "/x")
            .attr("data-track", "teaser-link")
            .text("Mehr")
            .close()
            .close()
            .open("ul")
            .open("li")
            .text("eins")
            .close()
            .open("li")
            .attr("class", "aktiv")
            .text("zwei")
            .close()
            .close()
            .close()
            .close()
            .close()
            .build()
    }

    fn t(sel: &str) -> Match {
        any_match(&seite(), sel, Mode::Possible)
    }

    #[test]
    fn einfache_selektoren() {
        assert_eq!(t("article"), Match::Yes);
        assert_eq!(t("ARTICLE.card"), Match::Yes);
        assert_eq!(t("#inhalt"), Match::Yes);
        assert_eq!(t(".spinner"), Match::No);
        assert_eq!(t("*"), Match::Yes);
        assert_eq!(t("video"), Match::No);
    }

    #[test]
    fn escapes_im_bezeichner() {
        let d = Arena::builder()
            .open("div")
            .attr("class", "bg-error/20 a:b 10x")
            .close()
            .build();
        let t = |s: &str| any_match(&d, s, Mode::Resting);
        assert_eq!(t(r".bg-error\/20"), Match::Yes);
        assert_eq!(t(r".a\:b"), Match::Yes);
        assert_eq!(t(r".\31 0x"), Match::Yes);
        assert_eq!(t(r".bg-error\/30"), Match::No);
    }

    #[test]
    fn ruhezustand_und_spezifitaet() {
        let d = seite();
        let r = |s: &str| any_match(&d, s, Mode::Resting);
        assert_eq!(r("a:hover"), Match::No);
        assert_eq!(r("a:link"), Match::Yes);
        assert_eq!(r("a::before"), Match::No);
        assert_eq!(r("li:checked"), Match::No);
        assert_eq!(r("li:nth-child(2)"), Match::Yes);
        assert_eq!(any_match(&d, "a:hover", Mode::Possible), Match::Yes);
        let s = |t: &str| Selector::parse(t).specificity();
        assert_eq!(s("#a .b c"), Specificity(1, 1, 1));
        assert_eq!(s("a:hover::before"), Specificity(0, 1, 2));
        assert_eq!(s(":where(#a) b"), Specificity(0, 0, 1));
        assert_eq!(s(":is(#a, .b)"), Specificity(1, 0, 0));
        assert_eq!(s(":not(.x)"), Specificity(0, 1, 0));
        assert_eq!(s("p:only-of-type"), Specificity(0, 1, 1));
        assert_eq!(s("p:where(>)"), Specificity(0, 0, 1));
        assert!(Specificity(0, 2, 0) > Specificity(0, 1, 9));
    }

    #[test]
    fn kombinatoren() {
        assert_eq!(t("main article > a"), Match::Yes);
        assert_eq!(t("main > a"), Match::No);
        assert_eq!(t("h2 + a"), Match::Yes);
        assert_eq!(t("a + h2"), Match::No);
        assert_eq!(t("li ~ li.aktiv"), Match::Yes);
        assert_eq!(t("body .card a"), Match::Yes);
    }

    #[test]
    fn attribute() {
        assert_eq!(t("a[href]"), Match::Yes);
        assert_eq!(t("[data-track^=teaser]"), Match::Yes);
        assert_eq!(t("[data-track$=\"link\"]"), Match::Yes);
        assert_eq!(t("[data-track*=x]"), Match::No);
        assert_eq!(t("[class~=teaser]"), Match::Yes);
        assert_eq!(t("[data-track='TEASER-LINK' i]"), Match::Yes);
        assert_eq!(t("[data-track='TEASER-LINK']"), Match::No);
    }

    #[test]
    fn zustaende_gelten_als_erfuellt_pseudo_elemente_nie() {
        assert_eq!(t(".card:hover"), Match::Yes);
        assert_eq!(t(".spinner:hover"), Match::No);
        assert_eq!(t("a:focus-visible::after"), Match::No);
        assert_eq!(t("li:before"), Match::No);
        assert_eq!(t("li::placeholder"), Match::No);
        assert_eq!(t("::-webkit-calendar-picker-indicator"), Match::No);
        assert_eq!(any_match(&seite(), "li::after", Mode::Possible), Match::No);
    }

    #[test]
    fn logische_pseudoklassen() {
        assert_eq!(t("li:not(.aktiv)"), Match::Yes);
        assert_eq!(t("a:not([href])"), Match::No);
        assert_eq!(t(":is(video, .card)"), Match::Yes);
        assert_eq!(t(":where(.x, .y)"), Match::No);
        assert_eq!(t("li:first-child"), Match::Yes);
        assert_eq!(t("h2:last-child"), Match::No);
        assert_eq!(t("html:root"), Match::Yes);
    }

    #[test]
    fn host_trifft_im_dokument_nie() {
        assert_eq!(t(":host"), Match::No);
        assert_eq!(t(":host(.card)"), Match::No);
        assert_eq!(t(":host-context(main)"), Match::No);
        assert_eq!(t(":root, :host"), Match::Yes);
    }

    #[test]
    fn has_prueft_nachfahren_kinder_und_geschwister() {
        assert_eq!(t("article:has(a)"), Match::Yes);
        assert_eq!(t("article:has(> a)"), Match::Yes);
        assert_eq!(t("article:has(table)"), Match::No);
        assert_eq!(t("main:has(> a)"), Match::No);
        assert_eq!(t("main:has(a)"), Match::Yes);
        assert_eq!(t("h2:has(+ a)"), Match::Yes);
        assert_eq!(t("h2:has(~ a)"), Match::Yes);
        assert_eq!(t("a:has(+ h2)"), Match::No);
        assert_eq!(t("li:has(~ .aktiv)"), Match::Yes);
        assert_eq!(t(".card:has(table, a[href])"), Match::Yes);
        assert_eq!(t("main:has(article a)"), Match::Yes);
        assert_eq!(t("main:has(> article a)"), Match::Yes);
        assert_eq!(t("main:has(> a)"), Match::No);
        assert_eq!(t("main:has(article table)"), Match::No);
        assert_eq!(t(":not(:has(table))"), Match::Yes);
    }

    #[test]
    fn unbekanntes_ist_unbekannt() {
        assert_eq!(t("article:has(a["), Match::Unknown);
        assert_eq!(t("li:nth-child(zwei)"), Match::Unknown);
        assert_eq!(t("svg|rect"), Match::Unknown);
        assert_eq!(t("a[href"), Match::Unknown);
        // Ein sicheres Nein bleibt Nein, auch neben Unbekanntem.
        assert_eq!(t("video:nth-child(2)"), Match::No);
    }

    #[test]
    fn nth_formeln() {
        assert_eq!(an_plus_b("odd"), Some((2, 1)));
        assert_eq!(an_plus_b("EVEN"), Some((2, 0)));
        assert_eq!(an_plus_b("3"), Some((0, 3)));
        assert_eq!(an_plus_b("n"), Some((1, 0)));
        assert_eq!(an_plus_b("-n+3"), Some((-1, 3)));
        assert_eq!(an_plus_b("2n + 1"), Some((2, 1)));
        assert_eq!(an_plus_b("+3n-2"), Some((3, -2)));
        assert_eq!(an_plus_b("2n1"), None);
        assert_eq!(an_plus_b(""), None);
        assert_eq!(an_plus_b("n+"), None);
    }

    #[test]
    fn nth_ueber_geschwister() {
        let d = Arena::builder()
            .open("ul")
            .open("li")
            .close()
            .open("p")
            .close()
            .open("li")
            .attr("class", "x")
            .close()
            .open("li")
            .close()
            .close()
            .build();
        let r = |s: &str| any_match(&d, s, Mode::Resting);
        assert_eq!(r("li:nth-child(1)"), Match::Yes);
        assert_eq!(r("li:nth-child(2)"), Match::No);
        assert_eq!(r("li:nth-child(odd)"), Match::Yes);
        assert_eq!(r("li:nth-child(5)"), Match::No);
        assert_eq!(r("p:nth-child(2n)"), Match::Yes);
        assert_eq!(r("li:nth-last-child(1)"), Match::Yes);
        assert_eq!(r("p:nth-last-child(3)"), Match::Yes);
        assert_eq!(r("li:nth-of-type(3)"), Match::Yes);
        assert_eq!(r("li:nth-of-type(4)"), Match::No);
        assert_eq!(r("p:nth-of-type(1)"), Match::Yes);
        assert_eq!(r("li.x:nth-of-type(2)"), Match::Yes);
        assert_eq!(r("li.x:nth-of-type(3)"), Match::No);
        assert_eq!(r("li:nth-last-of-type(2)"), Match::Yes);
        assert_eq!(r("p:only-of-type"), Match::Yes);
        assert_eq!(r("li:only-of-type"), Match::No);
        assert_eq!(r("li:first-of-type"), Match::Yes);
        assert_eq!(r("li:nth-child(-n+2)"), Match::Yes);
        // `of S` zählt nur Geschwister, die S treffen.
        assert_eq!(r("li:nth-child(2 of .x)"), Match::No);
        assert_eq!(r(".x:nth-child(1 of .x)"), Match::Yes);
        assert_eq!(r(".x:nth-child(2 of .x)"), Match::No);
        assert_eq!(r(":nth-child(2 of li)"), Match::Yes);
        assert_eq!(
            Selector::parse("li:nth-child(2 of .x)").specificity(),
            Specificity(0, 2, 1)
        );
    }

    fn formular() -> Arena {
        let mut b = Arena::builder().open("form");
        let el = |b: Arena2, name: &str, attrs: &[(&str, &str)]| -> Arena2 {
            let mut b = b.open(name);
            for (k, v) in attrs {
                b = b.attr(k, v);
            }
            b.close()
        };
        b = el(b, "button", &[("id", "b1")]);
        b = el(b, "button", &[("disabled", "")]);
        b = el(b, "input", &[("type", "CHECKBOX"), ("checked", "")]);
        b = el(b, "input", &[("type", "radio")]);
        b = el(b, "input", &[("type", "hidden"), ("required", "")]);
        b = el(b, "input", &[("required", "")]);
        b = el(b, "input", &[("type", "range"), ("required", "")]);
        b = el(b, "textarea", &[]);
        b = b.open("fieldset").attr("disabled", "");
        b = b.open("legend");
        b = el(b, "input", &[("id", "inleg")]);
        b = b.close();
        b = b.open("legend");
        b = el(b, "input", &[("id", "inleg2")]);
        b = b.close();
        b = b.open("div");
        b = el(b, "input", &[("id", "infs")]);
        b = el(b, "my-input", &[]);
        b = b.close();
        b = b.close();
        b = el(b, "input", &[("id", "ro1"), ("readonly", "")]);
        b = el(b, "input", &[("id", "ro2"), ("type", "checkbox")]);
        b = el(b, "input", &[("id", "ro3"), ("disabled", "")]);
        b = el(b, "input", &[("id", "rw1"), ("type", "foo")]);
        b = el(b, "textarea", &[("id", "ro4"), ("readonly", "")]);
        b = b
            .open("div")
            .attr("id", "ce")
            .attr("contenteditable", "true");
        b = el(b, "span", &[("id", "ce1")]);
        b = el(b, "span", &[("id", "ce2"), ("contenteditable", "false")]);
        b = b.close();
        b = b.open("select").attr("id", "s1");
        b = el(b, "option", &[]);
        b = el(b, "option", &[("selected", "")]);
        b = b.open("optgroup").attr("disabled", "");
        b = el(b, "option", &[("id", "ino")]);
        b = b.close();
        b = b.close();
        b = b.open("select").attr("multiple", "");
        b = el(b, "option", &[("id", "m1")]);
        b = el(b, "option", &[("id", "m2"), ("selected", "")]);
        b = b.close();
        b.close().build()
    }

    type Arena2 = a11y_dom::ArenaBuilder;

    #[test]
    fn formularzustaende_im_ruhezustand() {
        let d = formular();
        let r = |s: &str| any_match(&d, s, Mode::Resting);
        assert_eq!(r("button:disabled"), Match::Yes);
        assert_eq!(r("#b1:disabled"), Match::No);
        assert_eq!(r("#b1:enabled"), Match::Yes);
        assert_eq!(r("button:not(:disabled)"), Match::Yes);
        assert_eq!(r("div:disabled"), Match::No);
        assert_eq!(r("div:enabled"), Match::No);
        assert_eq!(r("fieldset:disabled"), Match::Yes);
        assert_eq!(r("#inleg:disabled"), Match::No);
        assert_eq!(r("#inleg:enabled"), Match::Yes);
        assert_eq!(r("#inleg2:disabled"), Match::Yes);
        assert_eq!(r("#infs:disabled"), Match::Yes);
        assert_eq!(r("my-input:disabled"), Match::Unknown);
        assert_eq!(r("option:disabled"), Match::Yes);
        assert_eq!(r("#ino:enabled"), Match::No);
        assert_eq!(r("input:checked"), Match::Yes);
        assert_eq!(r("input[type=radio]:checked"), Match::No);
        assert_eq!(r("button:checked"), Match::No);
        assert_eq!(r("#s1 option:checked"), Match::Yes);
        assert_eq!(r("#m1:checked"), Match::No);
        assert_eq!(r("#m2:checked"), Match::Yes);
        assert_eq!(r("input[type=hidden]:required"), Match::No);
        assert_eq!(r("input[type=hidden]:optional"), Match::No);
        assert_eq!(r("input[type=range]:required"), Match::No);
        assert_eq!(r("input:required"), Match::Yes);
        assert_eq!(r("textarea:required"), Match::No);
        assert_eq!(r("textarea:optional"), Match::Yes);
        assert_eq!(r("div:required"), Match::No);
        // HTML §4.16.3: read-write / read-only.
        assert_eq!(r("#rw1:read-write"), Match::Yes);
        assert_eq!(r("#ro1:read-write"), Match::No);
        assert_eq!(r("#ro1:read-only"), Match::Yes);
        assert_eq!(r("#ro2:read-only"), Match::Yes);
        assert_eq!(r("#ro3:read-only"), Match::Yes);
        assert_eq!(r("#ro4:read-only"), Match::Yes);
        assert_eq!(r("textarea:not([readonly]):read-write"), Match::Yes);
        assert_eq!(r("#ce:read-write"), Match::Yes);
        assert_eq!(r("#ce1:read-write"), Match::Yes);
        assert_eq!(r("#ce2:read-write"), Match::No);
        assert_eq!(r("#ce2:read-only"), Match::Yes);
        assert_eq!(r("#b1:read-only"), Match::Yes);
        // Möglich: Zustände gelten weiter als erfüllt.
        assert_eq!(any_match(&d, "#b1:disabled", Mode::Possible), Match::Yes);
    }

    #[test]
    fn liste_trifft_wenn_ein_teil_trifft() {
        assert_eq!(t(".spinner, .card"), Match::Yes);
        assert_eq!(t(".spinner, .loader"), Match::No);
    }

    #[test]
    fn nth_an_der_grenze_von_i64() {
        for s in [
            "li:nth-child(n-9223372036854775808)",
            "li:nth-child(9223372036854775807n-9223372036854775806)",
            "li:nth-child(-1n+9223372036854775807)",
        ] {
            assert_eq!(t(s), Match::Yes, "{s}");
        }
        assert_eq!(
            t("li:nth-child(-9223372036854775808n-9223372036854775808)"),
            Match::No
        );
    }

    #[test]
    fn verschachtelte_selektoren_ohne_stapelueberlauf() {
        // 2 MiB: die Vorgabe für Arbeitsthreads.
        std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                for f in [":is(", ":not(", ":where(", ":nth-child(1 of "] {
                    let s = format!("{}li{}", f.repeat(10_000), ")".repeat(10_000));
                    assert_ne!(t(&s), Match::Yes, "{f}");
                }
            })
            .unwrap()
            .join()
            .unwrap();
        let is = |n| format!("{}li{}", ":is(".repeat(n), ")".repeat(n));
        assert_eq!(t(&is(32)), Match::Yes);
        assert_eq!(t(&is(33)), Match::Unknown);
    }

    /// Hängt der Aufwand an der Zahl der Wege statt an der der Elemente,
    /// endet dieser Test nicht.
    #[test]
    fn viele_wege_durch_den_baum_kosten_nicht_mehr_als_die_elemente() {
        let mut b = Arena::builder().open("main");
        for _ in 0..60 {
            b = b.open("div");
        }
        for _ in 0..60 {
            b = b.open("i").close();
        }
        b = b.open("p").close();
        for _ in 0..60 {
            b = b.close();
        }
        let d = b.close().build();
        let r = |s: &str| any_match(&d, s, Mode::Resting);
        let div = "div ".repeat(8);
        let geschwister = "i ~ ".repeat(8);
        assert_eq!(r(&format!("main {div} p")), Match::Yes);
        assert_eq!(r(&format!(".fehlt {div} p")), Match::No);
        assert_eq!(r(&format!(".fehlt ~ {geschwister} p")), Match::No);
        assert_eq!(r(&format!("main:has(.fehlt {div} i)")), Match::No);
        // Sechzig `div`: 60 Glieder passen, 61 nicht.
        assert_eq!(r(&format!("{} p", "div ".repeat(60))), Match::Yes);
        assert_eq!(r(&format!("{} p", "div ".repeat(61))), Match::No);
    }

    #[test]
    fn of_s_in_of_s_bleibt_begrenzt() {
        let mut b = Arena::builder().open("ul");
        for _ in 0..12 {
            b = b.open("li").close();
        }
        let d = b.close().build();
        let s = |n: usize| format!("{}li{}", ":nth-child(n of ".repeat(n), ")".repeat(n));
        assert_eq!(any_match(&d, &s(2), Mode::Resting), Match::Yes);
        assert_eq!(any_match(&d, &s(30), Mode::Resting), Match::Unknown);
    }
}
