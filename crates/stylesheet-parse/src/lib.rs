//! Ein Stylesheet-Parser nach CSS Syntax Level 3 §5 („Parsing") mit
//! CSS Nesting, in sicherem Rust.
//!
//! Das Paket nimmt rohen CSS-Text entgegen — aus den Stylesheets eines
//! Browsers, aus `dist/*.css`, aus `<style>` — und liefert Regeln mit
//! serialisierten Präludien und Deklarationen. Es holt nichts, es bewertet
//! nichts. Tokenisiert wird mit dem Tokenizer aus `css-tokenize`.
//!
//! Fehlerbehandlung wie in der Spezifikation: Eine ungültige Deklaration
//! fällt bis zum nächsten `;` derselben Ebene weg, offene Blöcke schließt das
//! Dateiende, `<!--`/`-->` auf oberster Ebene zählen nicht. Keine Eingabe
//! führt zu einem Panic.
//!
//! Stilregeln und Deklarationen tragen ihre Stelle im Quelltext
//! ([`Position`]).
//!
//! # Gleichheit
//!
//! `==` vergleicht den Inhalt, nicht die Herkunft: `position` und `source`
//! an [`Stylesheet`], [`StyleRule`], [`Declaration`] und [`Scoped`] zählen
//! nicht. Dasselbe CSS an anderer Stelle oder von Hand gebaut ist gleich.
//!
//! # Beispiel
//!
//! ```
//! use stylesheet_parse::parse_stylesheet;
//!
//! let sheet = parse_stylesheet(
//!     "@media (prefers-reduced-motion: reduce) { .a { animation: none !important } }
//!      .b { &:focus { outline: none } }",
//! );
//! let rules = sheet.style_rules();
//! assert_eq!(rules[0].selectors, [".a"]);
//! assert_eq!(rules[0].context.media, ["(prefers-reduced-motion: reduce)"]);
//! assert!(rules[0].declarations[0].important);
//! assert_eq!(rules[2].selectors, [".b:focus"]);
//! assert_eq!(rules[2].declarations[0].value, "none");
//! let at = rules[2].declarations[0].position.unwrap();
//! assert_eq!((at.line, at.column), (2, 21));
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

mod parser;
mod serialize;

use std::ops::Range;
use std::sync::Arc;

use css_tokenize::{Token, tokenize, tokenize_with_spans};

use crate::parser::{Block, BlockItem, Parser, Raw, components, contains_bad_tokens};
use crate::serialize::{Writer, serialize};

/// Eine Stelle im Quelltext, wie er hereinkam (vor der Vorverarbeitung nach
/// CSS Syntax §3.3): auf das erste Zeichen.
///
/// Dieselben Einheiten wie `a11y_report::SourcePosition`. Als Zeilenende
/// zählen LF, CRLF, CR und Form Feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    /// Zeile, ab 1.
    pub line: u32,
    /// Spalte, ab 1, in Unicode-Skalarwerten.
    pub column: u32,
    /// Byte-Versatz im Quelltext, ab 0.
    pub byte_offset: usize,
}

/// Ein geparstes Stylesheet.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct Stylesheet {
    /// Die Regeln der obersten Ebene, in Quellreihenfolge.
    pub rules: Vec<Rule>,
    /// Wie der Host die Quelle nennt (Dateiname, URL). [`parse_stylesheet`]
    /// lässt es leer.
    pub source: Option<String>,
}

impl Stylesheet {
    /// Ein Stylesheet aus Regeln, ohne Quellnamen.
    pub fn new(rules: Vec<Rule>) -> Self {
        Stylesheet {
            rules,
            source: None,
        }
    }
}

impl PartialEq for Stylesheet {
    fn eq(&self, other: &Self) -> bool {
        self.rules == other.rules
    }
}

/// Eine Regel.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// Eine Stilregel (`a, b { … }`).
    Style(StyleRule),
    /// `@media`.
    Media(MediaRule),
    /// `@keyframes`, auch mit Herstellerpräfix (`@-webkit-keyframes`).
    Keyframes(KeyframesRule),
    /// Block-At-Regeln, die Regeln enthalten: `@supports`, `@layer { … }`,
    /// `@container`, `@scope`, `@document`, `@-moz-document`,
    /// `@starting-style`.
    Group(GroupRule),
    /// Jede andere At-Regel: `@import`, `@font-face`, `@charset`,
    /// `@layer a, b;`, `@page` … sowie die obigen ohne Block.
    Other(AtRule),
}

/// Eine Stilregel.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct StyleRule {
    /// Die Selektoren, an Kommas der obersten Ebene getrennt. Verschachtelte
    /// Regeln tragen sie relativ (`&:hover`, `.kind`), aufgelöst werden sie
    /// erst in [`Stylesheet::style_rules`].
    pub selectors: Vec<String>,
    /// Die Deklarationen.
    pub declarations: Vec<Declaration>,
    /// Verschachtelte Regeln (CSS Nesting): Stilregeln sowie `@media` und
    /// Gruppenregeln. Deklarationen direkt in einer solchen verschachtelten
    /// At-Regel stehen dort als Stilregel mit dem Selektor `&`.
    pub nested: Vec<Rule>,
    /// Der Anfang des Präludiums; bei einer solchen `&`-Regel die erste
    /// Deklaration. `None` bei von Hand gebauten Regeln.
    pub position: Option<Position>,
    /// Die Quelle, auf die sich die Positionen dieser Regel beziehen, wenn es
    /// nicht die ihres Stylesheets ist — etwa nach dem Einsetzen eines
    /// `@import`. [`parse_stylesheet`] lässt es leer.
    pub source: Option<Arc<str>>,
    /// Für `nested[i]`: wie viele eigene `declarations` vor dieser
    /// verschachtelten Regel standen (`CSSNestedDeclarations`-Reihenfolge in
    /// [`Stylesheet::style_rules`]). Leer bei [`StyleRule::new`].
    nested_at: Vec<usize>,
    /// Synthetische `&`-Regel für direkte Deklarationen in einer
    /// verschachtelten `@media`-/Gruppenregel (`CSSNestedDeclarations`):
    /// übernimmt in [`Stylesheet::style_rules`] die Elternselektoren direkt
    /// statt `:is(…)`.
    implicit_parent: bool,
}

impl StyleRule {
    /// Eine Stilregel ohne Position.
    pub fn new(selectors: Vec<String>, declarations: Vec<Declaration>, nested: Vec<Rule>) -> Self {
        StyleRule {
            selectors,
            declarations,
            nested,
            position: None,
            source: None,
            nested_at: Vec::new(),
            implicit_parent: false,
        }
    }

    /// Effektive Trennstellen in `declarations` vor jeder verschachtelten Regel
    /// (monoton, auf `0..=declarations.len()` begrenzt). Passen `nested_at`
    /// und `nested` nicht in der Länge (z. B. nach [`StyleRule::new`] oder
    /// Änderungen an den öffentlichen Feldern), stehen alle Deklarationen vor
    /// den verschachtelten Regeln.
    fn effective_nested_at(&self) -> Vec<usize> {
        if self.nested.is_empty() {
            return Vec::new();
        }
        let len = self.declarations.len();
        if self.nested_at.len() != self.nested.len() {
            return vec![len; self.nested.len()];
        }
        let mut prev = 0;
        self.nested_at
            .iter()
            .map(|&at| {
                let clamped = at.min(len).max(prev);
                prev = clamped;
                clamped
            })
            .collect()
    }
}

impl PartialEq for StyleRule {
    fn eq(&self, other: &Self) -> bool {
        self.selectors == other.selectors
            && self.declarations == other.declarations
            && self.nested == other.nested
            && self.implicit_parent == other.implicit_parent
            && self.effective_nested_at() == other.effective_nested_at()
    }
}

/// `@media`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaRule {
    /// Die Bedingung, serialisiert — zum Auswerten an
    /// `media_query_parse::parse_media_query_list` weiterreichen.
    pub condition: String,
    /// Die enthaltenen Regeln.
    pub rules: Vec<Rule>,
}

/// `@keyframes`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframesRule {
    /// Der Name, in der Schreibung der Quelle; bei einem String-Namen dessen
    /// Inhalt.
    pub name: String,
    /// Das Herstellerpräfix ohne Bindestriche (`webkit` bei
    /// `@-webkit-keyframes`), sonst `None`.
    pub vendor: Option<String>,
    /// Die Keyframes.
    pub frames: Vec<Keyframe>,
}

/// Ein Keyframe in `@keyframes`.
#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    /// Die Keyframe-Selektoren (`from`, `50%` …), klein geschrieben.
    pub selectors: Vec<String>,
    /// Die Deklarationen.
    pub declarations: Vec<Declaration>,
}

/// Eine Block-At-Regel, die Regeln enthält (siehe [`Rule::Group`]).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRule {
    /// Der Name ohne `@`, klein geschrieben.
    pub name: String,
    /// Das Präludium, serialisiert.
    pub prelude: String,
    /// Die enthaltenen Regeln.
    pub rules: Vec<Rule>,
}

/// Jede andere At-Regel (siehe [`Rule::Other`]).
#[derive(Debug, Clone, PartialEq)]
pub struct AtRule {
    /// Der Name ohne `@`, klein geschrieben.
    pub name: String,
    /// Das Präludium, serialisiert.
    pub prelude: String,
    /// Deklarationen des Blocks (`@font-face`, `@page`), sonst leer.
    /// Regeln in einem solchen Block (Randbereiche von `@page`) fehlen.
    pub declarations: Vec<Declaration>,
}

/// Eine Deklaration.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Declaration {
    /// Der Eigenschaftsname, klein geschrieben; Custom Properties (`--x`)
    /// in der Schreibung der Quelle.
    pub name: String,
    /// Der Wert, serialisiert, ohne `!important`.
    pub value: String,
    /// Stand `!important` am Ende?
    pub important: bool,
    /// Der Anfang des Namens. `None` bei von Hand gebauten Deklarationen.
    pub position: Option<Position>,
}

impl Declaration {
    /// Eine Deklaration ohne Position.
    pub fn new(name: impl Into<String>, value: impl Into<String>, important: bool) -> Self {
        Declaration {
            name: name.into(),
            value: value.into(),
            important,
            position: None,
        }
    }
}

impl PartialEq for Declaration {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.value == other.value && self.important == other.important
    }
}

/// Eine Stilregel mit aufgelösten Selektoren und ihrem Kontext, aus
/// [`Stylesheet::style_rules`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Scoped<'a> {
    /// Die Selektoren, Verschachtelung aufgelöst.
    pub selectors: Vec<String>,
    /// Die Deklarationen der Regel.
    pub declarations: &'a [Declaration],
    /// Die umgebenden At-Regeln.
    pub context: Context<'a>,
    /// [`StyleRule::position`].
    pub position: Option<Position>,
    /// [`StyleRule::source`].
    pub source: Option<&'a str>,
}

impl PartialEq for Scoped<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.selectors == other.selectors
            && self.declarations == other.declarations
            && self.context == other.context
    }
}

/// Die At-Regeln, in denen eine Regel steht, jeweils von außen nach innen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Context<'a> {
    /// Die Bedingungen umgebender `@media`-Regeln.
    pub media: Vec<&'a str>,
    /// Umgebende Gruppenregeln als `(name, prelude)`.
    pub groups: Vec<(&'a str, &'a str)>,
}

/// Parst ein Stylesheet (CSS Syntax Level 3 §5.3.3 „parse a stylesheet").
/// Scheitert nie; was nicht zu lesen ist, fällt nach den Regeln der
/// Spezifikation weg.
///
/// Ein U+FEFF am Anfang gilt als Byte Order Mark und zählt nicht zum Inhalt.
/// Streng genommen entfernt es schon das Dekodieren (CSS Syntax §3.2), in
/// einem unverändert von der Platte gelesenen `&str` steht es aber noch.
/// Zeile und Spalte beginnen dahinter, der Byte-Versatz zählt es mit.
pub fn parse_stylesheet(css: &str) -> Stylesheet {
    let text = css.strip_prefix('\u{feff}').unwrap_or(css);
    let bom = css.len() - text.len();
    let mut toks = Vec::new();
    let mut positions = Vec::new();
    let mut at = Position {
        line: 1,
        column: 1,
        byte_offset: bom,
    };
    for (token, range) in tokenize_with_spans(text) {
        advance(&mut at, css, bom + range.start);
        toks.push(token);
        positions.push(at);
    }
    let raws = Parser::new(&toks, &positions).stylesheet();
    Stylesheet::new(convert(&toks, raws, false))
}

/// Rückt `at` bis zum Byte `to` von `css` vor. Zeilenenden wie in der
/// Vorverarbeitung (CSS Syntax §3.3).
fn advance(at: &mut Position, css: &str, to: usize) {
    let bytes = css.as_bytes();
    for i in at.byte_offset..to {
        let newline = match bytes[i] {
            b'\n' | 0x0C => true,
            // Bei CRLF zählt das LF.
            b'\r' => bytes.get(i + 1) != Some(&b'\n'),
            // Folgebyte in UTF-8: kein neuer Skalarwert.
            0x80..0xC0 => continue,
            _ => false,
        };
        if newline {
            at.line += 1;
            at.column = 1;
        } else {
            at.column += 1;
        }
    }
    at.byte_offset = to;
}

/// Block-At-Regeln, die Regeln enthalten.
const GROUP_NAMES: &[&str] = &[
    "supports",
    "layer",
    "container",
    "scope",
    "document",
    "-moz-document",
    "starting-style",
];

/// `keyframes` → `None`, `-webkit-keyframes` → `Some("webkit")`.
fn keyframes_vendor(name: &str) -> Option<Option<String>> {
    if name == "keyframes" {
        return Some(None);
    }
    let vendor = name.strip_prefix('-')?.strip_suffix("-keyframes")?;
    if vendor.is_empty() || vendor.contains('-') {
        return None;
    }
    Some(Some(vendor.to_owned()))
}

/// Ordnet rohe Regeln ein. `nested`: innerhalb einer Stilregel, wo nur
/// Stilregeln, `@media` und Gruppenregeln gelten (CSS Nesting §3.2).
fn convert(toks: &[Token], raws: Vec<Raw>, nested: bool) -> Vec<Rule> {
    let mut out = Vec::new();
    for raw in raws {
        if let Some(rule) = convert_one(toks, raw, nested) {
            out.push(rule);
        }
    }
    out
}

fn make_amp_decl_rule(declarations: Vec<Declaration>) -> Rule {
    let position = declarations.first().and_then(|d| d.position);
    let mut rule = StyleRule::new(vec!["&".to_owned()], declarations, Vec::new());
    rule.position = position;
    rule.implicit_parent = true;
    Rule::Style(rule)
}

fn convert_one(toks: &[Token], raw: Raw, nested: bool) -> Option<Rule> {
    match raw {
        Raw::Qualified {
            prelude,
            position,
            block,
        } => {
            let selectors = selector_list(toks, prelude, false)?;
            let mut declarations = Vec::new();
            let mut nested_rules = Vec::new();
            let mut nested_at = Vec::new();
            for item in block.items {
                match item {
                    BlockItem::Decl(d) => declarations.push(d),
                    BlockItem::Rule(child_raw) => {
                        if let Some(converted) = convert_one(toks, child_raw, true) {
                            nested_at.push(declarations.len());
                            nested_rules.push(converted);
                        }
                    }
                }
            }
            Some(Rule::Style(StyleRule {
                selectors,
                declarations,
                nested: nested_rules,
                position: Some(position),
                source: None,
                nested_at,
                implicit_parent: false,
            }))
        }
        Raw::At {
            name,
            prelude,
            block: Some(block),
        } if name == "media" || GROUP_NAMES.contains(&name.as_str()) => {
            let prelude = serialize(&toks[prelude]);
            let rules = group_body(toks, block, nested);
            Some(if name == "media" {
                Rule::Media(MediaRule {
                    condition: prelude,
                    rules,
                })
            } else {
                Rule::Group(GroupRule {
                    name,
                    prelude,
                    rules,
                })
            })
        }
        // Andere At-Regeln sind in einer Stilregel ungültig.
        Raw::At { .. } if nested => None,
        Raw::At {
            name,
            prelude,
            block: Some(block),
        } if keyframes_vendor(&name).is_some() => {
            let vendor = keyframes_vendor(&name).flatten();
            Some(Rule::Keyframes(KeyframesRule {
                name: keyframes_name(toks, prelude),
                vendor,
                frames: keyframe_list(toks, block),
            }))
        }
        Raw::At {
            name,
            prelude,
            block,
        } => Some(Rule::Other(AtRule {
            name,
            prelude: serialize(&toks[prelude]),
            declarations: block.map(Block::into_all_declarations).unwrap_or_default(),
        })),
    }
}

/// Inhalt von `@media` oder einer Gruppenregel. Verschachtelt gelten
/// Deklarationen direkt darin der umgebenden Stilregel (CSS Nesting §3.2);
/// sie werden zur Stilregel `&` in exakter Quellreihenfolge (`CSSNestedDeclarations`).
/// Auf oberster Ebene sind sie ungültig.
fn group_body(toks: &[Token], block: Block, nested: bool) -> Vec<Rule> {
    let mut rules = Vec::new();
    let mut pending_decls = Vec::new();
    for item in block.items {
        match item {
            BlockItem::Decl(d) => {
                if nested {
                    pending_decls.push(d);
                }
            }
            BlockItem::Rule(raw) => {
                if let Some(converted) = convert_one(toks, raw, nested) {
                    if !pending_decls.is_empty() {
                        rules.push(make_amp_decl_rule(std::mem::take(&mut pending_decls)));
                    }
                    rules.push(converted);
                }
            }
        }
    }
    if !pending_decls.is_empty() {
        rules.push(make_amp_decl_rule(pending_decls));
    }
    rules
}

fn keyframes_name(toks: &[Token], prelude: Range<usize>) -> String {
    let mut it = toks[prelude.clone()]
        .iter()
        .filter(|t| !matches!(t, Token::Whitespace));
    match (it.next(), it.next()) {
        (Some(Token::Ident(s) | Token::String(s)), None) => s.clone(),
        _ => serialize(&toks[prelude]),
    }
}

fn keyframe_list(toks: &[Token], block: Block) -> Vec<Keyframe> {
    block
        .items
        .into_iter()
        .filter_map(|item| match item {
            BlockItem::Rule(Raw::Qualified { prelude, block, .. }) => Some(Keyframe {
                selectors: selector_list(toks, prelude, true)?,
                declarations: block.into_all_declarations(),
            }),
            _ => None,
        })
        .collect()
}

/// Trennt ein Präludium an Kommas der obersten Ebene. `None`, wenn die Liste
/// sicher ungültig ist — ein leerer Eintrag oder fehlerhafte Token, auf die
/// keine Selektorgrammatik passt; eine solche Regel verwirft auch ein
/// Browser. Weiter geht die Prüfung nicht.
fn selector_list(toks: &[Token], prelude: Range<usize>, lowercase: bool) -> Option<Vec<String>> {
    if contains_bad_tokens(&toks[prelude.clone()]) {
        return None;
    }
    let mut out = Vec::new();
    let mut start = prelude.start;
    let comps = components(toks, prelude.clone());
    let commas = comps
        .iter()
        .filter(|r| matches!(toks[r.start], Token::Comma))
        .map(|r| r.start)
        .chain(std::iter::once(prelude.end));
    for end in commas {
        let s = serialize(&toks[start..end]);
        if s.is_empty() {
            return None;
        }
        out.push(if lowercase { s.to_ascii_lowercase() } else { s });
        start = end + 1;
    }
    Some(out)
}

/// Obergrenze in Bytes für einen aufgelösten Selektor und für die
/// Selektorliste einer Regel. Verschachtelung mit mehreren `&` je Ebene
/// wächst exponentiell; was darüber liegt, fällt samt Nachkommen weg.
const MAX_SELECTOR_LEN: usize = 64 * 1024;

/// Ob nach `t` ein neuer zusammengesetzter Selektor beginnt.
fn ends_compound(t: &Token) -> bool {
    matches!(
        t,
        Token::Whitespace
            | Token::Comma
            | Token::OpenParen
            | Token::Function(_)
            | Token::Delim('>' | '+' | '~')
    )
}

/// Länge des Typselektors, der direkt auf `&` folgt (`div`, `*`, `svg|a`),
/// 0, wenn keiner folgt. `None`, wenn dort etwas steht, das kein Selektor
/// sein kann (`&-1`, `&f(`).
fn type_selector_len(rest: &[Token]) -> Option<usize> {
    match rest.first() {
        Some(Token::Ident(_) | Token::Delim('*' | '|')) => Some(
            rest.iter()
                .take_while(|t| matches!(t, Token::Ident(_) | Token::Delim('*' | '|')))
                .count(),
        ),
        Some(
            Token::Function(_)
            | Token::Number { .. }
            | Token::Percentage { .. }
            | Token::Dimension { .. }
            | Token::Delim('-'),
        ) => None,
        _ => Some(0),
    }
}

/// Löst einen verschachtelten Selektor gegen die Selektoren der
/// Elternregel auf (CSS Nesting §4). Ohne `&` gilt er als `& <selektor>`.
/// Ein Typselektor hinter `&` (`&div`) wandert davor: `div:is(<eltern>)`.
/// `&` am Anfang wird bei genau einem Elternselektor durch diesen ersetzt,
/// sonst durch `:is(<eltern>)` — eine Textersetzung mitten im Selektor
/// änderte, was er trifft (`.c &` mit `.a .b`).
fn resolve(selector: &str, parents: &[String]) -> Option<String> {
    let is_form = || format!(":is({})", parents.join(", "));
    let leading = || {
        if parents.len() == 1 {
            parents[0].clone()
        } else {
            is_form()
        }
    };
    if !selector.contains('&') {
        let resolved = format!("{} {selector}", leading());
        return (resolved.len() <= MAX_SELECTOR_LEN).then_some(resolved);
    }
    let toks = tokenize(selector);
    let has_amp = toks.iter().any(|t| matches!(t, Token::Delim('&')));
    let resolved = if has_amp {
        let mut w = Writer::new();
        let mut i = 0;
        while i < toks.len() {
            if !matches!(toks[i], Token::Delim('&')) {
                w.token(&toks[i]);
                i += 1;
            } else {
                let run = toks[i..]
                    .iter()
                    .take_while(|t| matches!(t, Token::Delim('&')))
                    .count();
                let starts_compound = i == 0 || ends_compound(&toks[i - 1]);
                let at_start = toks[..i].iter().all(|t| matches!(t, Token::Whitespace));
                let type_len = type_selector_len(&toks[i + run..])?;
                if type_len > 0 {
                    // `&div`: der Typselektor gehört an den Anfang des
                    // zusammengesetzten Selektors.
                    if !starts_compound {
                        return None;
                    }
                    for t in &toks[i + run..i + run + type_len] {
                        w.token(t);
                    }
                }
                for n in 0..run {
                    let text = if at_start && n == 0 && type_len == 0 {
                        leading()
                    } else {
                        is_form()
                    };
                    if text.len() > MAX_SELECTOR_LEN {
                        return None;
                    }
                    w.raw(&text);
                }
                i += run + type_len;
            }
            if w.len() > MAX_SELECTOR_LEN {
                return None;
            }
        }
        w.finish()
    } else {
        format!("{} {selector}", leading())
    };
    (resolved.len() <= MAX_SELECTOR_LEN).then_some(resolved)
}

impl Stylesheet {
    /// Jede Stilregel, durch `@media`, Gruppenregeln und Verschachtelung
    /// hindurch eingeebnet, mit aufgelösten Selektoren und Kontext. Reihenfolge
    /// wie in der Quelle, Elternregel vor ihren verschachtelten Regeln.
    pub fn style_rules(&self) -> Vec<Scoped<'_>> {
        self.collect().styles
    }

    /// Jede `@keyframes`-Regel, eingeebnet, mit Kontext.
    pub fn keyframes(&self) -> Vec<(&KeyframesRule, Context<'_>)> {
        let mut out = Vec::new();
        collect_keyframes(&self.rules, &Context::default(), &mut out);
        out
    }

    fn collect(&self) -> Collect<'_> {
        let mut c = Collect { styles: Vec::new() };
        c.walk(&self.rules, None, &Context::default());
        c
    }
}

fn collect_keyframes<'a>(
    rules: &'a [Rule],
    ctx: &Context<'a>,
    out: &mut Vec<(&'a KeyframesRule, Context<'a>)>,
) {
    for rule in rules {
        match rule {
            Rule::Keyframes(k) => out.push((k, ctx.clone())),
            Rule::Media(media) => {
                let mut inner = ctx.clone();
                inner.media.push(&media.condition);
                collect_keyframes(&media.rules, &inner, out);
            }
            Rule::Group(group) => {
                let mut inner = ctx.clone();
                inner.groups.push((&group.name, &group.prelude));
                collect_keyframes(&group.rules, &inner, out);
            }
            Rule::Style(style) => collect_keyframes(&style.nested, ctx, out),
            Rule::Other(_) => {}
        }
    }
}

struct Collect<'a> {
    styles: Vec<Scoped<'a>>,
}

impl<'a> Collect<'a> {
    fn walk(&mut self, rules: &'a [Rule], parents: Option<&[String]>, ctx: &Context<'a>) {
        for rule in rules {
            match rule {
                Rule::Style(style) => {
                    let selectors: Vec<String> = match parents {
                        None => style.selectors.clone(),
                        Some(p) if style.implicit_parent => p.to_vec(),
                        Some(p) => style
                            .selectors
                            .iter()
                            .filter_map(|s| resolve(s, p))
                            .collect(),
                    };
                    let total: usize = selectors.iter().map(String::len).sum();
                    if selectors.is_empty() || total > MAX_SELECTOR_LEN {
                        continue;
                    }
                    // Eltern vor Kindern, wie in der Quelle; Deklarationen nach
                    // verschachtelten Regeln folgen in Quellreihenfolge
                    // (`CSSNestedDeclarations`, CSS Nesting §4.2).
                    if style.nested.is_empty() || style.nested_at.len() != style.nested.len() {
                        self.styles.push(Scoped {
                            selectors: selectors.clone(),
                            declarations: &style.declarations,
                            context: ctx.clone(),
                            position: style.position,
                            source: style.source.as_deref(),
                        });
                        self.walk(&style.nested, Some(&selectors), ctx);
                    } else {
                        let len = style.declarations.len();
                        let first_end = style.nested_at[0].min(len);
                        self.styles.push(Scoped {
                            selectors: selectors.clone(),
                            declarations: &style.declarations[..first_end],
                            context: ctx.clone(),
                            position: style.position,
                            source: style.source.as_deref(),
                        });
                        let mut start = first_end;
                        for (idx, child) in style.nested.iter().enumerate() {
                            self.walk(std::slice::from_ref(child), Some(&selectors), ctx);
                            let end = style
                                .nested_at
                                .get(idx + 1)
                                .map_or(len, |&at| at.min(len).max(start));
                            if start < end {
                                let slice = &style.declarations[start..end];
                                self.styles.push(Scoped {
                                    selectors: selectors.clone(),
                                    declarations: slice,
                                    context: ctx.clone(),
                                    position: slice[0].position.or(style.position),
                                    source: style.source.as_deref(),
                                });
                            }
                            start = end;
                        }
                    }
                }
                Rule::Media(media) => {
                    let mut inner = ctx.clone();
                    inner.media.push(&media.condition);
                    self.walk(&media.rules, parents, &inner);
                }
                Rule::Group(group) => {
                    let mut inner = ctx.clone();
                    inner.groups.push((&group.name, &group.prelude));
                    self.walk(&group.rules, parents, &inner);
                }
                Rule::Keyframes(_) | Rule::Other(_) => {}
            }
        }
    }
}
