use std::collections::HashMap;

use a11y_dom::{Node, NodeKind, ancestors, elements};
use a11y_report::{Evaluations, InputKind, InputNote, Location, Report, SourcePosition};
use a11y_rules::{Locale, Scope, meta_for};
use style_cascade::{Environment, ExpandedImports, Resolution, expand_imports, wrap_media};
use stylesheet_parse::Stylesheet;

use crate::help::rule_help_url;
use crate::host::Host;

/// A parsed HTML document.
#[derive(Debug)]
pub struct Page {
    doc: html5_parser::Document,
    duplicate_attrs: Vec<(u32, u32, usize)>,
}

/// A stylesheet the page references, in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StylesheetRef {
    /// `<link rel=stylesheet href=…>`: the host fetches `href` and hands the
    /// text back as a [`Sheet`] with `source == href`.
    Link {
        /// The `href` attribute, as written.
        href: String,
        /// The `media` attribute, if present and not empty.
        media: Option<String>,
    },
    /// A `<style>` element; its text is already here.
    Inline {
        /// The text content.
        css: String,
        /// The `media` attribute, if present and not empty.
        media: Option<String>,
    },
}

/// A stylesheet the host fetched, or failed to fetch.
///
/// `source` is a URL **as written** in the document (or in the importing
/// sheet); this crate never resolves URLs. Resolving, fetching and size or
/// scheme policy are the host's job. Build one with [`Sheet::new`] or
/// [`Sheet::failed`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Sheet {
    /// The `href` of the [`StylesheetRef::Link`] this answers, verbatim.
    pub source: String,
    /// The stylesheet text. Ignored when `failure` is set.
    pub css: String,
    /// The `media` attribute of the `<link>` this answers, as written
    /// (compared trimmed and ASCII case-insensitively). With `None` the sheet
    /// answers any link with that `href`; an exact `href` plus `media` match
    /// wins over such a sheet.
    pub media: Option<String>,
    /// Why the host could not supply the text (HTTP 404, too large,
    /// unsupported scheme, ...). It becomes the detail of the input note.
    pub failure: Option<String>,
    /// The sheets this one imports with `@import`, for a host that loads
    /// them. Each answers the `@import` whose URL equals its `source`.
    pub imports: Vec<Sheet>,
    /// The host declares: this sheet contains no rules that set a style (a
    /// web-font stylesheet with only `@font-face`). An `@import` it answers
    /// is dropped instead of making every style undetermined. See
    /// [`Sheet::inert`].
    pub inert: bool,
}

impl Sheet {
    /// A fetched sheet.
    pub fn new(source: impl Into<String>, css: impl Into<String>) -> Self {
        Sheet {
            source: source.into(),
            css: css.into(),
            media: None,
            failure: None,
            imports: Vec::new(),
            inert: false,
        }
    }

    /// A sheet the host declares as **without effect on styles**: it holds
    /// only things like `@font-face`, no rule that sets a property. Typical
    /// for the `@import` of a web-font stylesheet on a host the crate cannot
    /// know (`fonts.googleapis.com`). The host decides; the crate never
    /// guesses from a URL. Nothing is fetched or read. The `@import` it
    /// answers disappears, so colours stay determined (and, if the sheet does
    /// set colours after all, the findings are wrong, not undetermined).
    /// As a `<link>` answer it contributes no rules either.
    pub fn inert(source: impl Into<String>) -> Self {
        Sheet {
            inert: true,
            ..Sheet::new(source, "")
        }
    }

    /// A sheet the host tried to fetch and could not. `reason` ends up in the
    /// [`InputNote`] detail; contrast stays `untested`.
    pub fn failed(source: impl Into<String>, reason: impl Into<String>) -> Self {
        Sheet {
            failure: Some(reason.into()),
            ..Sheet::new(source, "")
        }
    }

    /// Restricts the sheet to links with this `media` attribute.
    pub fn with_media(mut self, media: impl Into<String>) -> Self {
        self.media = Some(media.into());
        self
    }

    /// Hands over the sheets this one imports.
    pub fn with_imports(mut self, imports: Vec<Sheet>) -> Self {
        self.imports = imports;
        self
    }
}

fn non_empty(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

enum Ref {
    Public(StylesheetRef),
    EmptyHref,
}

impl Page {
    /// Parses `html`. Never fails: the HTML parser recovers from any input.
    pub fn parse(html: &str) -> Page {
        let parsed = html5_parser::parse(html);
        let duplicate_attrs = parsed
            .errors
            .into_iter()
            .filter(|e| e.kind == html5_parser::ParseErrorKind::DuplicateAttribute)
            .map(|e| (e.position.line, e.position.column, e.position.byte_offset))
            .collect();
        Page {
            doc: parsed.document,
            duplicate_attrs,
        }
    }

    /// The stylesheets the page references, in document order.
    ///
    /// A `<link>` counts when its `rel` has the token `stylesheet` but not
    /// `alternate`, it has no `disabled` attribute and a non-empty `href`.
    /// A `<link>` that otherwise qualifies but has no usable `href` is not
    /// listed (there is nothing to fetch); [`Page::audit`] notes it.
    /// A `<style>` always counts. Elements inside `<template>` are inert and
    /// skipped. Whether a `media` condition holds is decided later, by the
    /// cascade, against the [`Environment`].
    pub fn stylesheet_refs(&self) -> Vec<StylesheetRef> {
        self.refs()
            .into_iter()
            .filter_map(|r| match r {
                Ref::Public(r) => Some(r),
                Ref::EmptyHref => None,
            })
            .collect()
    }

    fn refs(&self) -> Vec<Ref> {
        elements(&self.doc)
            .filter(|n| !ancestors(*n).any(|a| a.is_element("template")))
            .filter_map(|n| {
                let media = non_empty(n.attr("media"));
                if n.is_element("style") {
                    let css = n
                        .children()
                        .filter(|k| k.kind() == NodeKind::Text)
                        .map(|k| k.text())
                        .collect();
                    return Some(Ref::Public(StylesheetRef::Inline { css, media }));
                }
                let rel = n.attr("rel").unwrap_or("");
                let has = |t: &str| rel.split_whitespace().any(|r| r.eq_ignore_ascii_case(t));
                if n.is_element("link")
                    && has("stylesheet")
                    && !has("alternate")
                    && !n.has_attr("disabled")
                {
                    return Some(match non_empty(n.attr("href")) {
                        Some(href) => Ref::Public(StylesheetRef::Link { href, media }),
                        None => Ref::EmptyHref,
                    });
                }
                None
            })
            .collect()
    }

    /// Runs every rule over the page.
    ///
    /// Inline `<style>` texts and the supplied `sheets` form the cascade, in
    /// document order. A `<link>` is answered by the sheet with the same
    /// `href` and `media` (see [`Sheet::media`]). `@import` rules are replaced
    /// by the sheets handed over in [`Sheet::imports`] (for an inline
    /// `<style>`: by the top-level `sheets` with that `source`); imports are
    /// never fetched here. A `sheets` entry that answers nothing is ignored.
    ///
    /// The report carries an [`InputKind::StylesheetUnavailable`] note for
    /// every `<link>` without a usable sheet (the detail is the host's
    /// [`Sheet::failure`] if given) and for every `<link>` without `href`,
    /// and an [`InputKind::StylesheetUnresolved`] note for every `@import`
    /// that stays unresolved. While any such note exists the contrast rules
    /// stay `untested`.
    ///
    /// Findings with a node get `Location::position` (the `<` of the start
    /// tag) and `Location::end`. The `end` is the end of the **start tag**
    /// (exclusive), not of the whole element; it is empty for text nodes.
    ///
    /// Findings of the stylesheet rules that come from a declaration carry it
    /// as evidence `declared_at` with the value `source:line:column`: the
    /// `href` of a linked sheet or the URL of an `@import`, both as written.
    /// A `<style>` block has no name and is `stylesheet n`, counted over the
    /// stylesheets that could be read, in document order; its lines start at
    /// the block's content.
    pub fn audit(&self, sheets: &[Sheet], env: Environment, locale: Locale) -> Report {
        let inputs = self.inputs(sheets);
        let host = self.host(&inputs, env);
        let report = a11y_rules::run_full_in(&host, locale);
        let mut report = a11y_rules::run_stylesheets_in(report, &host, &inputs.parsed, locale);
        for note in inputs.notes(&host) {
            report.note_input(note);
        }
        self.fill_positions(report.findings.iter_mut().map(|f| &mut f.location));
        for f in &mut report.findings {
            if f.help_url.is_none() {
                f.help_url = rule_help_url(&f.rule_id);
            }
        }
        report
    }

    /// Evaluates the page per target: passed, failed, inapplicable, can't
    /// tell or untested, for every rule id, with a reason or evidence.
    ///
    /// This is a separate, opt-in run over the same inputs as
    /// [`Page::audit`]; the report of `audit` does not change. Only a few
    /// rules report outcomes per target so far (see
    /// [`a11y_rules::evaluate_full`]), every other id is `untested`. Sum up
    /// per rule with [`Evaluations::summaries`].
    ///
    /// While a stylesheet is missing or an `@import` is unresolved, it is not
    /// known which elements are rendered: rules that only look at rendered
    /// content then keep their failures, but do not pass and are not
    /// inapplicable. Element targets get `Location::position` and
    /// `Location::end` like findings do.
    pub fn evaluate(&self, sheets: &[Sheet], env: Environment, locale: Locale) -> Evaluations {
        let inputs = self.inputs(sheets);
        let host = self.host(&inputs, env);
        let mut out = a11y_rules::evaluate_full(&host, locale);
        for note in inputs.notes(&host) {
            out.note_input(note, |id| {
                meta_for(id).is_none_or(|m| m.scope != Scope::Markup)
            });
        }
        self.fill_positions(out.evaluations.iter_mut().map(|e| &mut e.target.location));
        out
    }

    fn host(&self, inputs: &Inputs, env: Environment) -> Host<'_> {
        Host::new(
            &self.doc,
            &inputs.parsed,
            env,
            !inputs.missing.is_empty(),
            &self.duplicate_attrs,
        )
    }

    fn inputs(&self, sheets: &[Sheet]) -> Inputs {
        let mut parsed = Vec::new();
        let mut missing: Vec<(Option<String>, String)> = Vec::new();
        let mut import_failures: Vec<(String, String)> = Vec::new();
        for r in self.refs() {
            match r {
                Ref::EmptyHref => missing.push((
                    None,
                    "<link rel=stylesheet> has an empty or missing href".into(),
                )),
                Ref::Public(StylesheetRef::Inline { css, media }) => {
                    let out = expand(&css, sheets);
                    import_failures.extend(out.failures);
                    parsed.push(wrap_media(out.rules, media.as_deref()));
                }
                Ref::Public(StylesheetRef::Link { href, media }) => {
                    match find_sheet(sheets, &href, media.as_deref()) {
                        Some(s) => match &s.failure {
                            None => {
                                let out = expand(&s.css, &s.imports);
                                import_failures.extend(out.failures);
                                let mut sheet = wrap_media(out.rules, media.as_deref());
                                sheet.source = Some(href);
                                parsed.push(sheet);
                            }
                            Some(reason) => missing.push((Some(href), reason.clone())),
                        },
                        None => missing.push((
                            Some(href),
                            "no stylesheet text was supplied for this <link>".into(),
                        )),
                    }
                }
            }
        }
        Inputs {
            parsed,
            missing,
            import_failures,
        }
    }

    /// Sets `Location::position` and `Location::end` on every location that
    /// names a node, from the parser's source offsets. `end` is the end of
    /// the start tag (exclusive), not of the whole element, and stays empty
    /// for nodes without a start tag (text). A node the parser synthesized
    /// (implied `<tbody>`, `<html>`, `<head>`, `<body>`) takes the position
    /// and end of its nearest ancestor that comes from the source; without
    /// one both stay empty. Nothing is invented.
    fn fill_positions<'l>(&self, locations: impl Iterator<Item = &'l mut Location>) {
        type Span = (SourcePosition, Option<SourcePosition>);
        let to_pos =
            |p: html5_parser::Position| SourcePosition::new(p.line, p.column, p.byte_offset);
        let mut spans: HashMap<u32, Span> = HashMap::new();
        let mut stack = vec![(self.doc.root(), None::<Span>)];
        while let Some((id, inherited)) = stack.pop() {
            let node = self.doc.node(id);
            let own = node
                .position
                .map(|p| (to_pos(p), node.end_position().map(to_pos)));
            let here = own.or(inherited);
            if let Some(span) = here {
                spans.insert(id.as_u32(), span);
            }
            stack.extend(self.doc.children(id).map(|c| (c, here)));
        }
        for location in locations {
            if location.position.is_some() {
                continue;
            }
            let span = location
                .node
                .as_deref()
                .and_then(|n| n.parse::<u32>().ok())
                .and_then(|n| spans.get(&n).copied());
            if let Some((start, end)) = span {
                location.position = Some(start);
                location.end = end;
            }
        }
    }
}

/// The stylesheets of one run and what was missing.
struct Inputs {
    parsed: Vec<Stylesheet>,
    /// `href` (if any) and reason per `<link>` without a usable sheet.
    missing: Vec<(Option<String>, String)>,
    /// Prelude and reason per `@import` the host could not load.
    import_failures: Vec<(String, String)>,
}

impl Inputs {
    fn notes(&self, host: &Host<'_>) -> Vec<InputNote> {
        let mut notes = Vec::new();
        for (href, detail) in &self.missing {
            let mut note =
                InputNote::new(InputKind::StylesheetUnavailable).with_detail(detail.as_str());
            if let Some(href) = href {
                note = note.with_subject(href.as_str());
            }
            notes.push(note);
        }
        for prelude in host.unresolved_imports() {
            let detail = self
                .import_failures
                .iter()
                .find(|(p, _)| p == prelude)
                .map(|(_, d)| d.as_str())
                .unwrap_or("@import is not resolved; styles that depend on it are undetermined");
            notes.push(
                InputNote::new(InputKind::StylesheetUnresolved)
                    .with_subject(prelude.clone())
                    .with_detail(detail),
            );
        }
        notes
    }
}

fn same_media(a: &str, b: Option<&str>) -> bool {
    b.is_some_and(|b| a.trim().eq_ignore_ascii_case(b.trim()))
}

/// Exact `href` plus `media` first, then a sheet without `media`.
fn find_sheet<'s>(sheets: &'s [Sheet], href: &str, media: Option<&str>) -> Option<&'s Sheet> {
    let same_href = || sheets.iter().filter(|s| s.source == href);
    same_href()
        .find(|s| non_empty(s.media.as_deref()).is_some_and(|m| same_media(&m, media)))
        .or_else(|| same_href().find(|s| non_empty(s.media.as_deref()).is_none()))
}

/// Answers an `@import` from the sheets the host handed over: the sheet whose
/// `source` equals the URL, looked up in `level` for a top-level import and in
/// the `imports` of the sheets along `chain` below that.
fn answer(level: &[Sheet], chain: &[String], url: &str) -> Resolution {
    let mut level = level;
    for source in chain {
        match level.iter().find(|s| &s.source == source) {
            Some(s) => level = &s.imports,
            None => return Resolution::Unresolved,
        }
    }
    match level.iter().find(|s| s.source == url) {
        None => Resolution::Unresolved,
        Some(s) => match (&s.failure, s.inert) {
            (Some(reason), _) => Resolution::Failed(reason.clone()),
            (None, true) => Resolution::Inert,
            (None, false) => Resolution::Css(s.css.clone()),
        },
    }
}

/// `level` is where the imports of `css` are looked up: the top-level sheets
/// for an inline `<style>`, `Sheet::imports` for a linked sheet.
fn expand(css: &str, level: &[Sheet]) -> ExpandedImports {
    expand_imports(css, &mut |import, chain| answer(level, chain, &import.url))
}

/// One call: parses `html` and audits it with the default [`Locale`] (English).
pub fn audit(html: &str, sheets: &[Sheet], env: Environment) -> Report {
    Page::parse(html).audit(sheets, env, Locale::default())
}
