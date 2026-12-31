//! Validates a document (via the generic [`Element`] trait) against a
//! [`CompiledSchema`](crate::CompiledSchema) using Brzozowski-derivative
//! pattern matching — the standard approach for RELAX NG validators,
//! derived independently from the pattern algebra in the spec (not ported
//! from any other implementation).
//!
//! # The derivative idea
//!
//! A pattern describes the set of "things" (child sequences, attribute
//! sets, text values) it accepts. Given one such thing has just been seen
//! (an attribute, a child element, a run of text), the *derivative* of the
//! pattern with respect to it is a new pattern describing what must still
//! follow. A pattern is *nullable* if it accepts having nothing more
//! follow at all. Validating a whole element reduces to: derive its
//! content pattern through every attribute (unordered) and then every
//! child in order, and check the result is nullable.
//!
//! The derivatives themselves live in `crate::derive`, on interned
//! patterns. Every one of them transparently follows `ref` — including
//! through `interleave` — which is deliberate: the most serious bug found
//! in the `xmloxide` RELAX NG parser (the reason this crate exists at all)
//! was exactly a `ref` inside `interleave` not
//! being resolved for attribute matching, rejecting almost every attribute
//! in a modular schema. `attribute_matches_through_ref_and_interleave_xmloxide_issue_56`
//! (in the test module) is a standing regression test for that failure
//! mode.
//!
//! # Datatypes
//!
//! `data`/`value` matching is delegated to a [`DatatypeRegistry`] the
//! caller supplies to [`validate`] — this module never hardcodes datatype
//! semantics itself (see `crate::datatypes`). Every `data`/`value`
//! reachable in the schema is checked against the registry once, upfront,
//! before any document is touched, so an unregistered `datatypeLibrary` or
//! an invalid facet fails fast with a single, clear [`DatatypeError`]
//! rather than partway through validation.

use std::collections::BTreeSet;
use std::fmt;

use crate::CompiledSchema;
use crate::datatypes::{DatatypeError, DatatypeRegistry};
use crate::derive::param_pairs;
use crate::grammar::Pattern;
use crate::simplify::Definitions;

mod stream;
pub use stream::{StreamError, StreamValidator};

/// An expanded (namespace-resolved) name: local name plus an optional
/// namespace URI. `None` means "no namespace" — the caller's document
/// implementation is responsible for resolving any prefixes itself (this
/// crate has no XML/namespace parser of its own).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ExpandedName {
    /// The namespace URI, or `None` for "no namespace".
    pub namespace: Option<String>,
    /// The local (unprefixed) name.
    pub local: String,
}

impl ExpandedName {
    /// Builds an expanded name from a namespace (`None` for "no
    /// namespace") and a local name.
    pub fn new(namespace: Option<impl Into<String>>, local: impl Into<String>) -> Self {
        Self {
            namespace: namespace.map(Into::into),
            local: local.into(),
        }
    }
}

impl fmt::Display for ExpandedName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.namespace {
            Some(namespace) => write!(formatter, "{{{namespace}}}{}", self.local),
            None => formatter.write_str(&self.local),
        }
    }
}

/// One child of an element, in document order. Comments and processing
/// instructions are not part of this model — a correct `Element`
/// implementation simply never yields them here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Content<E> {
    /// A child element.
    Element(E),
    /// A single, non-empty, already-merged run of text — if two text
    /// nodes are adjacent in the underlying document (however "adjacent"
    /// is defined there, e.g. around a comment), the implementation must
    /// merge them into one `Text` before they reach here.
    Text(String),
}

/// The minimal view of a document element this crate needs to validate it.
/// Implement this over whatever tree type the caller already has — no
/// document is parsed by this crate itself.
pub trait Element: Sized {
    /// Whatever shape of location this implementation can report per
    /// element — a formatted `String` (`"line:column"` or an XPath-like
    /// pointer), a structured `{line, column, byte_offset}` struct the
    /// caller defines, or `()` for callers with no location tracking at
    /// all. Carried through unchanged into any [`ValidationError`] raised
    /// against the element, so callers with real position data don't
    /// have to re-parse a formatted string to get it back out — see
    /// [`ValidationError::location`].
    type Location;
    /// This element's expanded name.
    fn name(&self) -> ExpandedName;
    /// This element's attributes, in any order (attribute order is never
    /// significant in XML, and RELAX NG never treats it as such either).
    /// `xmlns`/`xmlns:*` namespace declarations are not attributes for
    /// RELAX NG's purposes and must not be yielded here.
    fn attributes(&self) -> impl Iterator<Item = (ExpandedName, String)>;
    /// This element's children, in document order.
    fn children(&self) -> impl Iterator<Item = Content<Self>>;
    /// An optional location, included in any [`ValidationError`] raised
    /// against this element when available.
    fn location(&self) -> Option<Self::Location> {
        None
    }
    /// The XML namespace prefix bindings in scope at this element
    /// (`("", uri)` for the default namespace), including any inherited
    /// from ancestors — needed only to resolve `QName`/`NOTATION`-typed
    /// attribute/text *values* (not element/attribute names, which arrive
    /// already-expanded via [`Self::name`]). Default: no bindings, so
    /// `QName`/`NOTATION` values only match when unprefixed and the
    /// default namespace (if any) is what the schema expects.
    fn namespace_bindings(&self) -> impl Iterator<Item = (String, String)> {
        std::iter::empty()
    }
}

/// Validates `root` against `schema` using `registry` to check `data`/
/// `value` patterns. Returns the list of problems found (empty means
/// valid) — or, if the schema uses a `datatypeLibrary`/type/parameter
/// `registry` doesn't recognize, a [`DatatypeError`] *instead of*
/// attempting validation at all, since we can't know whether the document
/// would pass a check we can't perform.
///
/// An element no position allows is reported and its content is *not*
/// checked; see [`validate_with_options`] and [`ValidationOptions`] for
/// the opt-in recovery that looks inside it.
pub fn validate<E: Element>(
    schema: &CompiledSchema,
    registry: &DatatypeRegistry,
    root: &E,
) -> Result<Vec<ValidationError<E::Location>>, DatatypeError> {
    validate_with_options(schema, registry, root, ValidationOptions::default())
}

/// What [`validate_with_options`] does beyond deciding validity. The
/// default is exactly [`validate`].
///
/// # Error recovery after an unexpected element
///
/// RELAX NG defines which documents are valid, not how to carry on after
/// finding one that is not. By default an element that the pattern does not
/// allow at its position is reported once as
/// [`ValidationErrorKind::UnexpectedElement`] and its subtree is skipped,
/// so everything inside it goes unchecked. With
/// [`recover_after_unexpected_element`](Self::recover_after_unexpected_element)
/// the validator additionally looks inside such a subtree:
///
/// - The content is checked against the union (a `choice`) of the content
///   of *every* `element` pattern anywhere in the schema whose name class
///   matches the element's name. An element name with no definition at all
///   is skipped as before.
/// - Every error found there (attributes, text, children, missing
///   content, nested unexpected elements, which recurse the same way) has
///   [`ValidationError::is_recovered`] set. The path of such an error
///   starts like any other, at the document root.
/// - The parent is unaffected: a skipped element never advances its
///   parent's pattern, with or without recovery. Its siblings are validated
///   as if it were absent, so one misplaced element costs one error at its
///   own level, not a cascade.
///
/// Guarantees:
///
/// - **Same verdict.** The errors a run without recovery reports are
///   reported unchanged and in the same order relative to each other, and
///   recovery only adds errors beneath an element that already produced an
///   `UnexpectedElement`. The list is empty with recovery exactly when it
///   is empty without.
/// - **Deterministic**: the same input gives the same errors in the same
///   order.
/// - **No false errors from ambiguity.** Where an element name is defined
///   several times (an HTML `a` in flow and in phrasing content, say), a
///   child is accepted if *any* definition accepts it.
///
/// Limits (it is a heuristic for reporting, never for deciding validity):
///
/// - The definition of the name elsewhere in the schema is a guess at what
///   the author meant. Errors in a recovered subtree are relative to that
///   guess; context-dependent restrictions (an element allowed inside `a`
///   but not inside `button` elsewhere) are not known there.
/// - If the schema does not define the name, nothing is found, as without
///   recovery; if it defines it with wide content, little is.
/// - A misplaced element that, placed correctly, would have filled a
///   required slot of its parent still leaves that slot empty, so the
///   parent's `MissingContent` can follow the `UnexpectedElement`. This is
///   the same without recovery.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct ValidationOptions {
    recover_after_unexpected_element: bool,
}

impl ValidationOptions {
    /// Switches the recovery described in the type documentation on or off.
    /// Off by default.
    ///
    /// Recovery exists only in the tree walk ([`validate_with_options`],
    /// `Schema::validate_with_options`); [`StreamValidator`] has none and
    /// always behaves as with this option off.
    #[must_use]
    pub fn recover_after_unexpected_element(mut self, recover: bool) -> Self {
        self.recover_after_unexpected_element = recover;
        self
    }
}

/// [`validate`] with [`ValidationOptions`]. With the default options the
/// result is the same as [`validate`]'s.
pub fn validate_with_options<E: Element>(
    schema: &CompiledSchema,
    registry: &DatatypeRegistry,
    root: &E,
    options: ValidationOptions,
) -> Result<Vec<ValidationError<E::Location>>, DatatypeError> {
    let mut validator = StreamValidator::<usize>::with_recovery(
        schema,
        registry,
        options.recover_after_unexpected_element,
    )?;
    Ok(drive(&mut validator, root))
}

/// A reusable tree validator bound to a [`CompiledSchema`] and
/// [`DatatypeRegistry`].
///
/// Unlike [`validate`] / [`Schema::validate`](crate::Schema::validate), which
/// build a fresh pattern interner and derivative cache per call, [`Validator`]
/// checks datatype support once at construction and reuses its interned
/// patterns and derivative memos across any number of documents.
///
/// # Thread safety
///
/// `Validator` is `!Send` and `!Sync` because its internal derivative cache
/// uses `Rc`. [`CompiledSchema`], [`Schema`](crate::Schema), and
/// [`DatatypeRegistry`] are `Send + Sync`, so each worker thread in a pool
/// should create and reuse its own `Validator` borrowing the shared schema and
/// registry.
pub struct Validator<'s> {
    inner: StreamValidator<'s, usize>,
}

impl<'s> Validator<'s> {
    /// Creates a reusable validator for `schema` and `registry`, checking
    /// upfront that every datatype in `schema` is supported by `registry`.
    pub fn new(
        schema: &'s CompiledSchema,
        registry: &'s DatatypeRegistry,
    ) -> Result<Self, DatatypeError> {
        Ok(Self {
            inner: StreamValidator::new(schema, registry)?,
        })
    }

    /// Validates `root` against the bound schema, keeping interned patterns
    /// and derivative memos warm for subsequent documents.
    pub fn validate<E: Element>(&mut self, root: &E) -> Vec<ValidationError<E::Location>> {
        self.validate_with_options(root, ValidationOptions::default())
    }

    /// [`Self::validate`] with [`ValidationOptions`].
    pub fn validate_with_options<E: Element>(
        &mut self,
        root: &E,
        options: ValidationOptions,
    ) -> Vec<ValidationError<E::Location>> {
        self.inner
            .set_recover(options.recover_after_unexpected_element);
        drive(&mut self.inner, root)
    }
}

/// A single validation problem, with the path of element names from the
/// document root down to (and including) the element it occurred on, and
/// an optional location if [`Element::location`] provided one.
///
/// Generic over `L` (== the reporting [`Element`] implementation's own
/// [`Element::Location`]) rather than hardcoding a formatted `String`, so
/// a caller with real per-node position data (line/column/byte offset,
/// or anything else) gets it back out structured, not as text to
/// re-parse.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationError<L> {
    kind: ValidationErrorKind,
    path: Vec<ExpandedName>,
    location: Option<L>,
    recovered: bool,
}

impl<L> ValidationError<L> {
    /// What kind of problem this is.
    pub fn kind(&self) -> &ValidationErrorKind {
        &self.kind
    }
    /// The element names from the document root down to (and including)
    /// the element this problem occurred on.
    pub fn path(&self) -> &[ExpandedName] {
        &self.path
    }
    /// The location [`Element::location`] provided for the affected
    /// element, if any.
    pub fn location(&self) -> Option<&L> {
        self.location.as_ref()
    }
    /// Whether this error was found by the opt-in recovery inside an
    /// element the schema does not allow at its position
    /// ([`ValidationOptions`]), and so is measured against a guessed
    /// definition of that element. Always `false` without recovery.
    pub fn is_recovered(&self) -> bool {
        self.recovered
    }
}

impl<L: fmt::Display> fmt::Display for ValidationError<L> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.kind)?;
        if let Some(location) = &self.location {
            write!(formatter, " at {location}")?;
        }
        Ok(())
    }
}

impl<L: fmt::Debug + fmt::Display> std::error::Error for ValidationError<L> {}

/// What kind of problem a [`ValidationError`] describes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ValidationErrorKind {
    /// An element with this name isn't allowed at this position.
    UnexpectedElement(ExpandedName),
    /// A text child isn't allowed at this position (and isn't part of a
    /// `data`/`value`/`list` that could accept it).
    UnexpectedText,
    /// This attribute name isn't allowed on this element at all.
    UnexpectedAttribute(ExpandedName),
    /// This attribute is allowed on this element, but its value doesn't
    /// match what the schema requires.
    InvalidAttributeValue(ExpandedName, String),
    /// The element ended while the schema still required more content
    /// (a missing child element, missing text, or a missing attribute).
    MissingContent,
}

impl fmt::Display for ValidationErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedElement(name) => write!(formatter, "unexpected element `{name}`"),
            Self::UnexpectedText => formatter.write_str("unexpected text"),
            Self::UnexpectedAttribute(name) => write!(formatter, "unexpected attribute `{name}`"),
            Self::InvalidAttributeValue(name, value) => {
                write!(formatter, "invalid value `{value}` for attribute `{name}`")
            }
            Self::MissingContent => formatter.write_str("missing required content"),
        }
    }
}

/// An element the tree walk has entered and not yet left.
struct Open<E: Element> {
    /// Its number in document order; it is the location the validator
    /// carries for the element, resolved by [`resolve_locations`].
    serial: usize,
    /// `None` for the root, which the caller only lends.
    element: Option<E>,
    children: std::vec::IntoIter<Content<E>>,
}

/// The tree path: turns `root` into the events [`StreamValidator`] takes
/// and returns its findings with the elements' own locations. Iterative
/// over document depth: each open element is an [`Open`] on a
/// heap-allocated stack, so a document nested arbitrarily deep cannot
/// overflow the call stack (the pattern walks in the validator still
/// recurse, but only as deep as the schema's own pattern nesting).
///
/// The validator is given a serial number per element instead of the
/// element's [`Element::Location`], which need not be `Clone`; a finding's
/// location is read from the element as soon as the finding exists, while
/// that element is still open.
fn drive<E: Element>(
    validator: &mut StreamValidator<'_, usize>,
    root: &E,
) -> Vec<ValidationError<E::Location>> {
    validator.reset();
    let mut locations: Vec<Option<E::Location>> = Vec::new();
    let mut stack: Vec<Open<E>> = Vec::new();
    let mut serial = 0;
    enter(validator, root, &mut stack, &mut locations, None, serial);

    while let Some(top) = stack.last_mut() {
        match top.children.next() {
            None => {
                validator
                    .end_element()
                    .expect("the walk emits balanced events");
                resolve_locations(validator, root, &stack, &mut locations);
                stack.pop();
            }
            Some(Content::Text(text)) => {
                validator
                    .text_owned(text)
                    .expect("text is inside the root element");
            }
            Some(Content::Element(child)) => {
                serial += 1;
                enter(
                    validator,
                    root,
                    &mut stack,
                    &mut locations,
                    Some(child),
                    serial,
                );
            }
        }
    }

    validator
        .finish_and_reset()
        .expect("the walk emits one complete element")
        .into_iter()
        .zip(locations)
        .map(|(error, location)| ValidationError {
            kind: error.kind,
            path: error.path,
            location,
            recovered: error.recovered,
        })
        .collect()
}

/// Starts `element` (`None`: the root) in the validator. Its children are
/// collected only if the validator looks inside it; a skipped subtree is
/// not walked at all.
fn enter<E: Element>(
    validator: &mut StreamValidator<'_, usize>,
    root: &E,
    stack: &mut Vec<Open<E>>,
    locations: &mut Vec<Option<E::Location>>,
    element: Option<E>,
    serial: usize,
) {
    stack.push(Open {
        serial,
        element,
        children: Vec::new().into_iter(),
    });
    let element = stack
        .last()
        .and_then(|open| open.element.as_ref())
        .unwrap_or(root);
    validator
        .start_element(
            element.name(),
            element.attributes(),
            element.namespace_bindings(),
            Some(serial),
        )
        .expect("the walk emits one root element");
    let children: Vec<_> = if validator.is_skipping() {
        Vec::new()
    } else {
        element.children().collect()
    };
    resolve_locations(validator, root, stack, locations);
    if validator.is_skipping() {
        validator
            .end_element()
            .expect("the walk emits balanced events");
        stack.pop();
    } else if let Some(open) = stack.last_mut() {
        open.children = children.into_iter();
    }
}

/// Reads the location of the element each new finding was raised against.
/// That element is always still open: the one just started or ended, or an
/// ancestor whose pending text was flushed.
fn resolve_locations<E: Element>(
    validator: &StreamValidator<'_, usize>,
    root: &E,
    stack: &[Open<E>],
    locations: &mut Vec<Option<E::Location>>,
) {
    for error in &validator.findings()[locations.len()..] {
        let serial = error.location().expect("every element carries a serial");
        let open = stack
            .iter()
            .rev()
            .find(|open| open.serial == *serial)
            .expect("the finding's element is open");
        locations.push(open.element.as_ref().unwrap_or(root).location());
    }
}

/// Every `data`/`value` reachable in the schema must use a `datatypeLibrary`
/// `registry` has an implementation for, with a known type name and
/// well-formed, applicable parameters — checked once, upfront, over the
/// *whole* schema (not lazily as validation happens to reach one), so the
/// caller gets a clear, consistent error regardless of which document path
/// would have triggered it.
fn check_datatypes_supported(
    pattern: &Pattern,
    definitions: &Definitions,
    registry: &DatatypeRegistry,
    checked_refs: &mut BTreeSet<String>,
) -> Result<(), DatatypeError> {
    // A list instead of recursion, since the way through `ref`s is as long as
    // the schema has definitions. Children go on it in reverse, so that the
    // first error in schema order is the one returned.
    let mut pending = vec![pattern];
    while let Some(pattern) = pending.pop() {
        match pattern {
            Pattern::Data {
                datatype,
                datatype_library,
                params,
                except,
                ..
            } => {
                let library = datatype_library.as_deref().unwrap_or("");
                let implementation = registry
                    .get(library)
                    .ok_or_else(|| DatatypeError::unsupported_library(library))?;
                implementation
                    .validate_params(datatype, &param_pairs(params))
                    .map_err(|reason| DatatypeError::type_problem(library, datatype, &reason))?;
                pending.extend(except.iter().rev());
            }
            Pattern::Value {
                datatype,
                datatype_library,
                ..
            } => {
                let library = datatype_library.as_deref().unwrap_or("");
                let type_name = datatype.as_deref().unwrap_or("token");
                let implementation = registry
                    .get(library)
                    .ok_or_else(|| DatatypeError::unsupported_library(library))?;
                implementation
                    .validate_params(type_name, &[])
                    .map_err(|reason| DatatypeError::type_problem(library, type_name, &reason))?;
            }
            Pattern::Element { body, .. } | Pattern::Attribute { body, .. } => {
                pending.extend(body.iter().rev());
            }
            Pattern::Group(values)
            | Pattern::Interleave(values)
            | Pattern::Choice(values)
            | Pattern::OneOrMore(values)
            | Pattern::List(values) => pending.extend(values.iter().rev()),
            Pattern::Ref(name) => {
                if checked_refs.insert(name.clone()) {
                    pending.extend(definitions.get(name));
                }
            }
            Pattern::Empty | Pattern::NotAllowed | Pattern::Text => {}
            Pattern::Optional(_)
            | Pattern::ZeroOrMore(_)
            | Pattern::Mixed(_)
            | Pattern::ExternalRef { .. }
            | Pattern::ParentRef(_)
            | Pattern::Grammar(_) => {
                unreachable!("resolved into other patterns by simplify_pattern")
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datatypes::{DatatypeContext, DatatypeLibrary};
    use crate::derive::{Interner, NOT_ALLOWED};
    use crate::{ResolveError, SchemaResolver, SchemaSource, SchemaSyntax};

    struct NoResolver;

    impl SchemaResolver for NoResolver {
        fn resolve(&self, href: &str, _base_uri: &str) -> Result<SchemaSource, ResolveError> {
            Err(ResolveError::new(format!(
                "validator tests don't use includes (requested `{href}`)"
            )))
        }
    }

    fn schema(text: &str) -> CompiledSchema {
        let document = crate::parse(&SchemaSource::new(
            text,
            "memory:/main.rnc",
            SchemaSyntax::Compact,
        ))
        .expect("schema parses");
        crate::simplify(&document, &NoResolver).expect("schema simplifies")
    }

    fn xml_schema(text: &str) -> CompiledSchema {
        let document = crate::parse(&SchemaSource::new(
            text,
            "memory:/main.rng",
            SchemaSyntax::Xml,
        ))
        .expect("schema parses");
        crate::simplify(&document, &NoResolver).expect("schema simplifies")
    }

    fn registry() -> DatatypeRegistry {
        DatatypeRegistry::new()
    }

    /// A minimal, structured (not pre-formatted) location — exercises
    /// [`Element::Location`] as something other than `String`/`()`, the
    /// whole point of that associated type being generic rather than
    /// hardcoded.
    #[derive(Clone, Debug, Eq, PartialEq)]
    struct TestLocation {
        line: u32,
        column: u32,
    }

    impl fmt::Display for TestLocation {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "{}:{}", self.line, self.column)
        }
    }

    #[derive(Clone, Debug)]
    struct TestElement {
        name: ExpandedName,
        attributes: Vec<(ExpandedName, String)>,
        children: Vec<Content<TestElement>>,
        namespace_bindings: Vec<(String, String)>,
        location: Option<TestLocation>,
    }

    impl TestElement {
        fn new(local: &str) -> Self {
            Self {
                name: ExpandedName::new(None::<String>, local),
                attributes: Vec::new(),
                children: Vec::new(),
                namespace_bindings: Vec::new(),
                location: None,
            }
        }

        fn new_namespaced(namespace: &str, local: &str) -> Self {
            Self {
                name: ExpandedName::new(Some(namespace), local),
                attributes: Vec::new(),
                children: Vec::new(),
                namespace_bindings: Vec::new(),
                location: None,
            }
        }

        fn at(mut self, line: u32, column: u32) -> Self {
            self.location = Some(TestLocation { line, column });
            self
        }

        fn attr(mut self, local: &str, value: &str) -> Self {
            self.attributes
                .push((ExpandedName::new(None::<String>, local), value.to_owned()));
            self
        }

        fn text(mut self, text: &str) -> Self {
            self.children.push(Content::Text(text.to_owned()));
            self
        }

        fn child(mut self, element: TestElement) -> Self {
            self.children.push(Content::Element(element));
            self
        }

        fn xmlns(mut self, prefix: &str, uri: &str) -> Self {
            self.namespace_bindings
                .push((prefix.to_owned(), uri.to_owned()));
            self
        }
    }

    impl Element for TestElement {
        type Location = TestLocation;
        fn name(&self) -> ExpandedName {
            self.name.clone()
        }
        fn attributes(&self) -> impl Iterator<Item = (ExpandedName, String)> {
            self.attributes.clone().into_iter()
        }
        fn children(&self) -> impl Iterator<Item = Content<Self>> {
            self.children.clone().into_iter()
        }
        fn location(&self) -> Option<Self::Location> {
            self.location.clone()
        }
        fn namespace_bindings(&self) -> impl Iterator<Item = (String, String)> {
            self.namespace_bindings.clone().into_iter()
        }
    }

    fn kinds(errors: &[ValidationError<TestLocation>]) -> Vec<ValidationErrorKind> {
        errors.iter().map(|error| error.kind().clone()).collect()
    }

    fn name(local: &str) -> ExpandedName {
        ExpandedName::new(None::<String>, local)
    }

    // --- nullable ---

    /// Whether `pattern` is nullable, interned against `definitions`.
    fn nullable(pattern: &Pattern, definitions: &Definitions) -> bool {
        let registry = registry();
        let mut interner = Interner::new(definitions, &registry);
        let id = interner.intern(pattern);
        interner.nullable(id)
    }

    /// The element content of `compiled`'s `start = element … { content }`.
    fn start_content(compiled: &CompiledSchema) -> &Pattern {
        let Pattern::Element { body, .. } = &compiled.start else {
            panic!("expected an element pattern");
        };
        &body[0]
    }

    #[test]
    fn nullable_base_cases() {
        let definitions = Definitions::default();
        assert!(nullable(&Pattern::Empty, &definitions));
        assert!(!nullable(&Pattern::NotAllowed, &definitions));
        assert!(nullable(&Pattern::Text, &definitions));
    }

    #[test]
    fn nullable_group_requires_every_operand_nullable() {
        let definitions = Definitions::default();
        assert!(nullable(
            &Pattern::Group(vec![Pattern::Empty, Pattern::Text].into()),
            &definitions
        ));
        assert!(!nullable(
            &Pattern::Group(vec![Pattern::Empty, Pattern::NotAllowed].into()),
            &definitions
        ));
    }

    #[test]
    fn nullable_choice_requires_any_operand_nullable() {
        let definitions = Definitions::default();
        assert!(nullable(
            &Pattern::Choice(vec![Pattern::NotAllowed, Pattern::Empty].into()),
            &definitions
        ));
        assert!(!nullable(
            &Pattern::Choice(vec![Pattern::NotAllowed, Pattern::NotAllowed].into()),
            &definitions
        ));
    }

    #[test]
    fn nullable_one_or_more_delegates_to_inner() {
        let definitions = Definitions::default();
        assert!(nullable(
            &Pattern::OneOrMore(vec![Pattern::Empty].into()),
            &definitions
        ));
        assert!(!nullable(
            &Pattern::OneOrMore(vec![Pattern::NotAllowed].into()),
            &definitions
        ));
    }

    #[test]
    fn nullable_list_delegates_to_inner_same_as_zero_tokens_would() {
        let definitions = Definitions::default();
        // `list { empty }` accepts having no text at all.
        assert!(nullable(
            &Pattern::List(vec![Pattern::Empty].into()),
            &definitions
        ));
        assert!(!nullable(
            &Pattern::List(vec![Pattern::NotAllowed].into()),
            &definitions
        ));
    }

    #[test]
    fn nullable_ref_resolves_through_definitions() {
        let definitions = Definitions::new(std::collections::BTreeMap::from([(
            "x".to_owned(),
            Pattern::Empty,
        )]));
        assert!(nullable(&Pattern::Ref("x".into()), &definitions));
    }

    // --- individual derivative functions: element / attribute / text ---

    #[test]
    fn deriv_element_event_matches_by_name_and_rejects_others() {
        let compiled = schema("start = element foo { empty }");
        let registry = registry();
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let start = interner.intern(&compiled.start);
        let after_foo = interner.deriv_element(start, &name("foo"));
        assert!(interner.nullable(after_foo));
        assert_eq!(interner.deriv_element(start, &name("bar")), NOT_ALLOWED);
    }

    #[test]
    fn deriv_attribute_checks_name_and_value() {
        let compiled = schema(r#"start = element foo { attribute id { "x" } }"#);
        let registry = registry();
        let context = DatatypeContext::empty();
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let context_id = interner.context_id(&[]);
        let content = interner.intern(start_content(&compiled));
        let matched = interner.deriv_attribute(content, &name("id"), "x", context_id, &context);
        assert!(interner.nullable(matched));
        assert_eq!(
            interner.deriv_attribute(content, &name("id"), "y", context_id, &context),
            NOT_ALLOWED
        );
        assert_eq!(
            interner.deriv_attribute(content, &name("other"), "x", context_id, &context),
            NOT_ALLOWED
        );
    }

    #[test]
    fn deriv_text_data_accepts_any_string_value_requires_exact_match() {
        let registry = registry();
        let context = DatatypeContext::empty();
        let compiled = schema("start = element foo { token }");
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let content = interner.intern(start_content(&compiled));
        let derived = interner.deriv_text(content, "whatever text", &context);
        assert!(interner.nullable(derived));

        let compiled = schema(r#"start = element foo { "exact" }"#);
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let content = interner.intern(start_content(&compiled));
        let derived = interner.deriv_text(content, "exact", &context);
        assert!(interner.nullable(derived));
        assert_eq!(
            interner.deriv_text(content, "different", &context),
            NOT_ALLOWED
        );
    }

    #[test]
    fn deriv_text_token_equality_collapses_whitespace() {
        let registry = registry();
        let context = DatatypeContext::empty();
        let compiled = schema(r#"start = element foo { token "a b" }"#);
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let content = interner.intern(start_content(&compiled));
        let derived = interner.deriv_text(content, "a   b", &context);
        assert!(interner.nullable(derived));
    }

    // --- `group` (sequential/"after") vs `interleave` (unordered) ---

    #[test]
    fn group_derivative_is_sequential() {
        let registry = registry();
        let compiled = schema("start = element root { element a { empty }, element b { empty } }");
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let content = interner.intern(start_content(&compiled));
        // "b" cannot be matched before "a" — group is ordered.
        assert_eq!(interner.deriv_element(content, &name("b")), NOT_ALLOWED);
        let after_a = interner.deriv_element(content, &name("a"));
        let after_a_b = interner.deriv_element(after_a, &name("b"));
        assert!(interner.nullable(after_a_b));
    }

    #[test]
    fn interleave_derivative_allows_either_order() {
        let registry = registry();
        let compiled = schema("start = element root { element a { empty } & element b { empty } }");
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let content = interner.intern(start_content(&compiled));
        // Unlike `group`, "b" is allowed to come before "a".
        let after_b = interner.deriv_element(content, &name("b"));
        assert_ne!(after_b, NOT_ALLOWED);
        let after_b_a = interner.deriv_element(after_b, &name("a"));
        assert!(interner.nullable(after_b_a));
    }

    // --- the xmloxide regression this crate exists to fix (issue #56):
    // `ref` inside `interleave` must resolve for *attribute* matching. ---

    #[test]
    fn attribute_matches_through_ref_and_interleave_xmloxide_issue_56() {
        let compiled = schema(
            "start = element foo { attrs & text }\n\
             attrs = attribute id { text }",
        );
        let document = TestElement::new("foo").attr("id", "x").text("hello");
        let errors = validate(&compiled, &registry(), &document).expect("builtin datatypes only");
        assert_eq!(kinds(&errors), Vec::<ValidationErrorKind>::new());
    }

    #[test]
    fn attribute_name_known_resolves_ref_through_group_and_choice_too() {
        // The same transparency, exercised for `group` (attribute-matching
        // semantics, unordered) and `choice`.
        let compiled = schema(
            "start = element foo { a, b }\n\
             a = attribute x { text } | attribute y { text }\n\
             b = empty",
        );
        let registry = registry();
        let mut interner = Interner::new(&compiled.definitions, &registry);
        let content = interner.intern(start_content(&compiled));
        assert!(interner.attribute_name_known(content, &name("x")));
        assert!(interner.attribute_name_known(content, &name("y")));
        assert!(!interner.attribute_name_known(content, &name("z")));
    }

    #[test]
    fn ref_is_transparent_for_child_elements_through_choice_and_group() {
        let compiled = schema(
            "start = element foo { greeting, farewell }\n\
             greeting = element hello { empty } | element hi { empty }\n\
             farewell = element bye { empty }",
        );
        let document = TestElement::new("foo")
            .child(TestElement::new("hi"))
            .child(TestElement::new("bye"));
        let errors = validate(&compiled, &registry(), &document).expect("builtin datatypes only");
        assert_eq!(kinds(&errors), Vec::<ValidationErrorKind>::new());
    }

    // --- end-to-end `validate()`: hand-picked valid/invalid document pairs ---

    #[test]
    fn valid_document_with_required_attribute_and_text() {
        let compiled = schema("start = element foo { attribute id { text }, text }");
        let document = TestElement::new("foo").attr("id", "1").text("hello");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert!(errors.is_empty());
    }

    #[test]
    fn missing_required_attribute_is_reported() {
        let compiled = schema("start = element foo { attribute id { text }, text }");
        let document = TestElement::new("foo").text("hello");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(kinds(&errors), vec![ValidationErrorKind::MissingContent]);
    }

    /// An element offered instead of the attribute does not excuse it when
    /// neither is there and more content follows.
    #[test]
    fn missing_attribute_with_an_element_as_alternative_is_reported() {
        let element = TestElement::new;
        for alternative in ["element c { empty }", "c", "(c, c)", "(c & text)", "c+"] {
            let compiled = schema(&format!(
                "start = element r {{ (attribute x {{ text }} | {alternative}), element a {{ empty }} }}
                 c = element c {{ empty }}"
            ));
            let missing = element("r").child(element("a"));
            let errors = validate(&compiled, &registry(), &missing).unwrap();
            assert_eq!(
                kinds(&errors),
                vec![ValidationErrorKind::MissingContent],
                "{alternative}"
            );
            let given = element("r").attr("x", "").child(element("a"));
            assert!(
                validate(&compiled, &registry(), &given).unwrap().is_empty(),
                "{alternative}"
            );
        }
        // What may be left out still may.
        let compiled = schema(
            "start = element r { (attribute x { text } | element c { empty }?), element a { empty } }",
        );
        let without = element("r").child(element("a"));
        assert!(
            validate(&compiled, &registry(), &without)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn unexpected_attribute_is_reported() {
        let compiled = schema("start = element foo { empty }");
        let document = TestElement::new("foo").attr("id", "1");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(
            kinds(&errors),
            vec![ValidationErrorKind::UnexpectedAttribute(name("id"))]
        );
    }

    /// `Element::Location` is generic — a caller with real structured
    /// position data (not just a pre-formatted string) gets it back out
    /// of `ValidationError::location()` unchanged, not re-parsed from
    /// text. `TestLocation` (`{line, column}`) stands in for whatever
    /// shape a real caller's own position type has.
    #[test]
    fn structured_location_is_reported_on_the_validation_error() {
        let compiled = schema("start = element foo { empty }");
        let document = TestElement::new("foo").attr("id", "1").at(3, 7);
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].location(),
            Some(&TestLocation { line: 3, column: 7 })
        );
        // `Display` still renders it as formatted text for messages that
        // want that.
        assert_eq!(errors[0].to_string(), "unexpected attribute `id` at 3:7");
    }

    #[test]
    fn invalid_attribute_value_is_reported_distinctly_from_unexpected_attribute() {
        let compiled = schema(r#"start = element foo { attribute id { "x" } }"#);
        let document = TestElement::new("foo").attr("id", "y");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        // The mismatched attribute is left unconsumed (so later attributes
        // keep being checked against the schema rather than being drowned
        // out by one bad value), which is also, truthfully, "required
        // content still missing" once the element ends.
        assert_eq!(
            kinds(&errors),
            vec![
                ValidationErrorKind::InvalidAttributeValue(name("id"), "y".to_owned()),
                ValidationErrorKind::MissingContent,
            ]
        );
    }

    #[test]
    fn unexpected_child_element_is_reported() {
        let compiled = schema("start = element foo { element bar { empty } }");
        let document = TestElement::new("foo").child(TestElement::new("baz"));
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(
            kinds(&errors),
            vec![
                ValidationErrorKind::UnexpectedElement(name("baz")),
                ValidationErrorKind::MissingContent,
            ]
        );
    }

    #[test]
    fn unexpected_root_element_is_reported() {
        let compiled = schema("start = element foo { empty }");
        let document = TestElement::new("bar");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(
            kinds(&errors),
            vec![ValidationErrorKind::UnexpectedElement(name("bar"))]
        );
    }

    #[test]
    fn unexpected_text_is_reported() {
        let compiled = schema("start = element foo { empty }");
        let document = TestElement::new("foo").text("surprise");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(kinds(&errors), vec![ValidationErrorKind::UnexpectedText]);
    }

    #[test]
    fn one_or_more_children_are_validated_recursively_and_repeatedly() {
        let compiled = schema("start = element foo { element item { text }+ }");
        let document = TestElement::new("foo")
            .child(TestElement::new("item").text("a"))
            .child(TestElement::new("item").text("b"));
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert!(errors.is_empty());
    }

    /// Several `element` patterns of one name are told apart by the
    /// attributes or content of the child, and which of them it was decides
    /// what may follow.
    #[test]
    fn same_named_elements_keep_their_order_and_number() {
        let by_attribute: fn(&str) -> TestElement =
            |kind| TestElement::new("s").attr("class", kind);
        let by_text: fn(&str) -> TestElement = |kind| TestElement::new("s").text(kind);
        let by_child: fn(&str) -> TestElement =
            |kind| TestElement::new("s").child(TestElement::new(kind));
        for (element, contents) in [
            (
                by_attribute,
                ["a", "b", "c"].map(|kind| format!("attribute class {{ \"{kind}\" }}")),
            ),
            (by_text, ["a", "b", "c"].map(|kind| format!("\"{kind}\""))),
            (
                by_child,
                ["a", "b", "c"].map(|kind| format!("element {kind} {{ empty }}")),
            ),
        ] {
            let [a, b, c] = contents;
            let compiled = schema(&format!(
                "start = element r {{ element s {{ {a} }}*, element s {{ {b} }}?, element s {{ {c} }}* }}"
            ));
            let is_valid = |order: &str| {
                let document = order
                    .split_terminator(' ')
                    .fold(TestElement::new("r"), |r, kind| r.child(element(kind)));
                validate(&compiled, &registry(), &document)
                    .expect("datatypes supported")
                    .is_empty()
            };
            for order in ["", "a", "c", "a a", "b c c", "a a b c c"] {
                assert!(is_valid(order), "{order:?} with {a}");
            }
            for order in ["b a", "c a", "c b", "b b", "a b b", "b c b", "d"] {
                assert!(!is_valid(order), "{order:?} with {a}");
            }
        }
    }

    /// A child with wrong content is one finding: the parent goes on as if
    /// the child had matched, also if nothing can (`notAllowed`).
    #[test]
    fn wrong_content_of_a_child_is_no_finding_of_its_parent() {
        for content in ["notAllowed", "element c { empty }"] {
            let compiled = schema(&format!(
                "start = element r {{ element a {{ {content} }}, element b {{ empty }} }}"
            ));
            for a in [TestElement::new("a"), TestElement::new("a").text(" ")] {
                let document = TestElement::new("r").child(a).child(TestElement::new("b"));
                let errors =
                    validate(&compiled, &registry(), &document).expect("datatypes supported");
                assert_eq!(kinds(&errors), [ValidationErrorKind::MissingContent]);
                assert_eq!(errors[0].path(), [name("r"), name("a")]);
            }
        }
    }

    /// §6.2.7: whitespace that is all of the content also matches as none,
    /// whatever else in the schema would take it as text.
    #[test]
    fn whitespace_as_the_only_content_also_counts_as_none() {
        let compiled = schema(
            "start = element r { (s, b) | (element s { text }, c) }
             s = element s { empty }
             b = element b { empty }
             c = element c { empty }",
        );
        for (text, follower, valid) in [
            (" ", "b", true),
            (" ", "c", true),
            ("x", "b", false),
            ("x", "c", true),
        ] {
            let document = TestElement::new("r")
                .child(TestElement::new("s").text(text))
                .child(TestElement::new(follower));
            let errors = validate(&compiled, &registry(), &document).expect("datatypes supported");
            assert_eq!(errors.is_empty(), valid, "{text:?} before {follower}");
        }

        let compiled = schema("start = element a { empty | (text, element b { empty }) }");
        let document = TestElement::new("a").text(" ");
        let errors = validate(&compiled, &registry(), &document).expect("datatypes supported");
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn one_or_more_requires_at_least_one_occurrence() {
        let compiled = schema("start = element foo { element item { empty }+ }");
        let document = TestElement::new("foo");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(kinds(&errors), vec![ValidationErrorKind::MissingContent]);
    }

    #[test]
    fn interleaved_text_and_element_children_validate_regardless_of_order() {
        let compiled = schema("start = element foo { mixed { element bar { empty } } }");
        let document = TestElement::new("foo")
            .text("before ")
            .child(TestElement::new("bar"))
            .text(" after");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert!(errors.is_empty());
    }

    #[test]
    fn list_datatype_matches_whitespace_separated_tokens() {
        let compiled = schema("start = element foo { list { token+ } }");
        let document = TestElement::new("foo").text("a b   c");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert!(errors.is_empty());
    }

    #[test]
    fn list_datatype_rejects_a_token_that_does_not_match() {
        let compiled = schema(r#"start = element foo { list { "a", "b" } }"#);
        let document = TestElement::new("foo").text("a c");
        let errors = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(
            kinds(&errors),
            vec![
                ValidationErrorKind::UnexpectedText,
                ValidationErrorKind::MissingContent,
            ]
        );
    }

    #[test]
    fn unsupported_datatype_library_fails_fast_before_validating() {
        // Deliberately the whattf library, not XSD — `DatatypeRegistry::new`
        // now supports XSD out of the box, so
        // this needs a genuinely unregistered library to still exercise
        // the fail-fast path; the whattf library is exactly that (a
        // caller like html-conform must register its own implementation).
        // XML syntax, not compact: compact-syntax identifiers don't accept
        // `-`, and `non-empty-string` is vnu's real type name.
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo">
                 <data type="non-empty-string" datatypeLibrary="http://whattf.org/datatype-draft"/>
               </element>"#,
        );
        let document = TestElement::new("foo").text("hello");
        let error = validate(&compiled, &registry(), &document).unwrap_err();
        assert_eq!(error.library(), "http://whattf.org/datatype-draft");
    }

    #[test]
    fn builtin_only_registry_rejects_xsd_too() {
        let compiled = schema(
            "datatypes xsd = \"http://www.w3.org/2001/XMLSchema-datatypes\"\n\
             start = element foo { xsd:string }",
        );
        let document = TestElement::new("foo").text("hello");
        let error = validate(&compiled, &DatatypeRegistry::builtin_only(), &document).unwrap_err();
        assert_eq!(
            error.library(),
            "http://www.w3.org/2001/XMLSchema-datatypes"
        );
    }

    // --- XSD, via the default registry ---

    #[test]
    fn xsd_string_and_integer_types_match() {
        // Note: RNG XML's `type` attribute is always a bare string, never a
        // namespace-prefixed QName — the library comes from the separate
        // `datatypeLibrary` attribute (or §4.3 inheritance from an
        // ancestor), unlike compact syntax's `prefix:typeName` sugar.
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo" datatypeLibrary="http://www.w3.org/2001/XMLSchema-datatypes">
                 <group>
                   <attribute name="count"><data type="positiveInteger"/></attribute>
                   <data type="string"/>
                 </group>
               </element>"#,
        );
        let valid = TestElement::new("foo").attr("count", "3").text("hello");
        assert!(validate(&compiled, &registry(), &valid).unwrap().is_empty());

        let invalid = TestElement::new("foo").attr("count", "0").text("hello");
        let errors = validate(&compiled, &registry(), &invalid).unwrap();
        assert_eq!(
            kinds(&errors),
            vec![
                ValidationErrorKind::InvalidAttributeValue(name("count"), "0".to_owned()),
                ValidationErrorKind::MissingContent,
            ]
        );
    }

    #[test]
    fn xsd_pattern_facet_is_enforced() {
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo" datatypeLibrary="http://www.w3.org/2001/XMLSchema-datatypes">
                 <data type="string"><param name="pattern">[a-z]+</param></data>
               </element>"#,
        );
        let valid = TestElement::new("foo").text("abc");
        assert!(validate(&compiled, &registry(), &valid).unwrap().is_empty());
        let invalid = TestElement::new("foo").text("ABC");
        assert_eq!(
            kinds(&validate(&compiled, &registry(), &invalid).unwrap()),
            vec![
                ValidationErrorKind::UnexpectedText,
                ValidationErrorKind::MissingContent,
            ]
        );
    }

    #[test]
    fn xsd_decimal_value_equality_ignores_lexical_differences() {
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" xmlns:xsd="http://www.w3.org/2001/XMLSchema-datatypes" name="foo">
                 <value type="decimal" datatypeLibrary="http://www.w3.org/2001/XMLSchema-datatypes">1.50</value>
               </element>"#,
        );
        // `1.5` and `01.50` are the same `decimal` value, just spelled
        // differently — real bignum-style equality, not string equality.
        let document = TestElement::new("foo").text("01.500");
        assert!(
            validate(&compiled, &registry(), &document)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn xsd_qname_resolves_prefix_via_document_namespace_bindings() {
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo">
                 <data type="QName" datatypeLibrary="http://www.w3.org/2001/XMLSchema-datatypes"/>
               </element>"#,
        );
        let document = TestElement::new("foo")
            .xmlns("h", "urn:example:h")
            .text("h:widget");
        assert!(
            validate(&compiled, &registry(), &document)
                .unwrap()
                .is_empty()
        );

        // No `h` binding in scope at all — the QName can't be resolved, so
        // it isn't a legal QName *value* here even though it's lexically
        // shaped like one.
        let unresolved = TestElement::new("foo").text("h:widget");
        assert_eq!(
            kinds(&validate(&compiled, &registry(), &unresolved).unwrap()),
            vec![
                ValidationErrorKind::UnexpectedText,
                ValidationErrorKind::MissingContent,
            ]
        );
    }

    #[test]
    fn xsd_unknown_type_name_is_a_datatype_error() {
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo" datatypeLibrary="http://www.w3.org/2001/XMLSchema-datatypes">
                 <data type="not-a-real-type"/>
               </element>"#,
        );
        let document = TestElement::new("foo").text("hello");
        let error = validate(&compiled, &registry(), &document).unwrap_err();
        assert_eq!(
            error.library(),
            "http://www.w3.org/2001/XMLSchema-datatypes"
        );
    }

    // --- external plugin: a dummy library, demonstrating the trait
    // contract a caller like html-conform would implement for vnu's
    // `http://whattf.org/datatype-draft` (not shipped by this crate). ---

    struct DummyNonEmptyStringLibrary;

    impl DatatypeLibrary for DummyNonEmptyStringLibrary {
        fn validate_params(&self, type_name: &str, params: &[(&str, &str)]) -> Result<(), String> {
            if type_name != "non-empty-string" {
                return Err(format!("unknown dummy type `{type_name}`"));
            }
            if let Some((param, _)) = params.first() {
                return Err(format!(
                    "`non-empty-string` takes no parameters, found `{param}`"
                ));
            }
            Ok(())
        }

        fn matches(
            &self,
            type_name: &str,
            _params: &[(&str, &str)],
            value: &str,
            _context: &DatatypeContext,
        ) -> bool {
            type_name == "non-empty-string" && !value.is_empty()
        }

        fn values_equal(
            &self,
            type_name: &str,
            expected: &str,
            _expected_context: &DatatypeContext,
            actual: &str,
            _actual_context: &DatatypeContext,
        ) -> bool {
            type_name == "non-empty-string" && expected == actual
        }
    }

    #[test]
    fn external_plugin_library_can_be_registered_and_used() {
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo">
                 <data type="non-empty-string" datatypeLibrary="http://whattf.org/datatype-draft"/>
               </element>"#,
        );
        let mut registry = DatatypeRegistry::new();
        registry.register(
            "http://whattf.org/datatype-draft",
            DummyNonEmptyStringLibrary,
        );

        let valid = TestElement::new("foo").text("hello");
        assert!(validate(&compiled, &registry, &valid).unwrap().is_empty());

        // An empty text *event* against a bare `data` isn't excused by
        // §6.2.7 weak-match rule 2: that rule only drops a whitespace-only
        // event when the content seen *so far* already, strictly,
        // satisfies the pattern without it — a bare `data`/`value` never
        // does (it structurally requires a real event), so this is
        // reported directly, same as a genuinely non-empty mismatch would
        // be.
        let invalid = TestElement::new("foo").text("");
        assert_eq!(
            kinds(&validate(&compiled, &registry, &invalid).unwrap()),
            vec![
                ValidationErrorKind::UnexpectedText,
                ValidationErrorKind::MissingContent,
            ]
        );
    }

    // --- adapter smoke test: a realistic html-conform/xmloxide-shaped tree
    // (namespace-qualified elements, an unprefixed attribute, nested
    // children, text) — this crate has no dependency on html-conform or
    // xmloxide (no HTML/XML-parser dependency in the core), so `TestElement` stands in for its sibling
    // project's `NormalizedNode` adapter output, confirming the `Element`
    // trait contract works for that shape before the Public-API phase. ---

    #[test]
    fn adapter_smoke_test_with_a_realistic_xhtml_shaped_tree() {
        const XHTML: &str = "http://www.w3.org/1999/xhtml";
        // Compact-syntax (`.rnc`) prefixed element names are a known,
        // separate gap outside Phase 05's scope
        // — the XML (`.rng`) syntax resolves `xmlns:`-qualified names
        // correctly, so this realistic, namespace-qualified smoke test
        // uses that syntax instead.
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" xmlns:xhtml="http://www.w3.org/1999/xhtml" name="xhtml:html">
                 <group>
                   <element name="xhtml:head"><empty/></element>
                   <element name="xhtml:body">
                     <element name="xhtml:p">
                       <group>
                         <attribute name="id"><text/></attribute>
                         <text/>
                       </group>
                     </element>
                   </element>
                 </group>
               </element>"#,
        );
        let document = TestElement::new_namespaced(XHTML, "html")
            .child(TestElement::new_namespaced(XHTML, "head"))
            .child(
                TestElement::new_namespaced(XHTML, "body").child(
                    TestElement::new_namespaced(XHTML, "p")
                        .attr("id", "intro")
                        .text("hello"),
                ),
            );
        let errors = validate(&compiled, &registry(), &document).expect("builtin datatypes only");
        assert_eq!(kinds(&errors), Vec::<ValidationErrorKind>::new());
    }

    /// A chain of `div`s `remaining` levels deep, generated on the fly
    /// (a boxed test tree would overflow on its own recursive `Drop`),
    /// ending in a `span`.
    struct Chain {
        remaining: usize,
    }

    impl Element for Chain {
        type Location = usize;
        fn name(&self) -> ExpandedName {
            name(if self.remaining == 0 { "span" } else { "div" })
        }
        fn attributes(&self) -> impl Iterator<Item = (ExpandedName, String)> {
            std::iter::empty()
        }
        fn children(&self) -> impl Iterator<Item = Content<Self>> {
            (self.remaining > 0)
                .then(|| {
                    Content::Element(Chain {
                        remaining: self.remaining - 1,
                    })
                })
                .into_iter()
        }
        fn location(&self) -> Option<Self::Location> {
            Some(self.remaining)
        }
    }

    fn recovering() -> ValidationOptions {
        ValidationOptions::default().recover_after_unexpected_element(true)
    }

    /// `(kind, recovered)` per error, in order.
    fn flagged(errors: &[ValidationError<TestLocation>]) -> Vec<(ValidationErrorKind, bool)> {
        errors
            .iter()
            .map(|error| (error.kind().clone(), error.is_recovered()))
            .collect()
    }

    /// `other` and `c` are defined, but only inside `wrap`, where `doc`
    /// never puts them in the places the tests use them.
    const RECOVERY_SCHEMA: &str = "
        start = element doc { item*, element wrap { other?, c? } }
        item = element item { element title { text } }
        other = element other { attribute id { text }, element title { text } }
        c = element c { attribute k { text } }
    ";

    fn doc(children: Vec<TestElement>) -> TestElement {
        let mut element = TestElement::new("doc");
        for child in children {
            element = element.child(child);
        }
        element.child(TestElement::new("wrap"))
    }

    fn item() -> TestElement {
        TestElement::new("item").child(TestElement::new("title"))
    }

    #[test]
    fn recovery_is_off_by_default() {
        let compiled = schema(RECOVERY_SCHEMA);
        let document = doc(vec![TestElement::new("other").attr("bogus", "1")]);
        let plain = validate(&compiled, &registry(), &document).unwrap();
        let with_default_options = validate_with_options(
            &compiled,
            &registry(),
            &document,
            ValidationOptions::default(),
        )
        .unwrap();
        assert_eq!(plain, with_default_options);
        assert_eq!(
            flagged(&plain),
            vec![(ValidationErrorKind::UnexpectedElement(name("other")), false)]
        );
    }

    #[test]
    fn recovery_reports_several_independent_errors() {
        let compiled = schema(RECOVERY_SCHEMA);
        let document = doc(vec![
            TestElement::new("other").attr("bogus", "1"),
            item(),
            TestElement::new("other")
                .attr("id", "x")
                .child(TestElement::new("title"))
                .child(TestElement::new("junk")),
            TestElement::new("c"),
        ]);
        let errors =
            validate_with_options(&compiled, &registry(), &document, recovering()).unwrap();
        assert_eq!(
            flagged(&errors),
            vec![
                (ValidationErrorKind::UnexpectedElement(name("other")), false),
                (
                    ValidationErrorKind::UnexpectedAttribute(name("bogus")),
                    true
                ),
                (ValidationErrorKind::MissingContent, true),
                (ValidationErrorKind::UnexpectedElement(name("other")), false),
                (ValidationErrorKind::UnexpectedElement(name("junk")), true),
                (ValidationErrorKind::UnexpectedElement(name("c")), false),
                (ValidationErrorKind::MissingContent, true),
            ]
        );
        // The paths of recovered errors start at the document root.
        assert_eq!(errors[1].path(), [name("doc"), name("other")]);
    }

    #[test]
    fn no_cascade_after_a_skipped_subtree() {
        let compiled = schema(RECOVERY_SCHEMA);
        // A valid `other` in the wrong place: one error for the misplaced
        // element, nothing for its content, and the items on both sides
        // are matched as if it were absent.
        let document = doc(vec![
            item(),
            TestElement::new("other")
                .attr("id", "x")
                .child(TestElement::new("title").text("t")),
            item(),
        ]);
        let errors =
            validate_with_options(&compiled, &registry(), &document, recovering()).unwrap();
        assert_eq!(
            flagged(&errors),
            vec![(ValidationErrorKind::UnexpectedElement(name("other")), false)]
        );
    }

    #[test]
    fn unknown_element_names_are_skipped_as_without_recovery() {
        let compiled = schema(RECOVERY_SCHEMA);
        let document = doc(vec![
            TestElement::new("nowhere").child(TestElement::new("deeper")),
        ]);
        let plain = validate(&compiled, &registry(), &document).unwrap();
        let errors =
            validate_with_options(&compiled, &registry(), &document, recovering()).unwrap();
        assert_eq!(plain, errors);
    }

    #[test]
    fn recovery_inside_interleave_choice_and_one_or_more() {
        // `wrap` ends the start pattern's group, `c` is defined on the side.
        let wrap = "element wrap { c }\n}\nc = element c { attribute k { text } }\n";
        for (content, children) in [
            ("element a { empty } & element b { empty }", ["a", "c", "b"]),
            ("element a { empty } | element b { empty }", ["c", "b", "b"]),
            ("element a { empty }+", ["a", "c", "a"]),
        ] {
            let compiled = schema(&format!("start = element doc {{ ({content}), {wrap}"));
            let mut document = TestElement::new("doc");
            for child in children {
                let element = if child == "c" {
                    TestElement::new("c").attr("zz", "1")
                } else {
                    TestElement::new(child)
                };
                document = document.child(element);
            }
            let document = document
                .child(TestElement::new("wrap").child(TestElement::new("c").attr("k", "1")));
            let errors =
                validate_with_options(&compiled, &registry(), &document, recovering()).unwrap();
            let kinds = flagged(&errors);
            // `c` is skipped, its unknown attribute (and the missing `k`)
            // found inside, and nothing else reported for `doc`. The
            // choice case also has a surplus `b`, which is its own error.
            assert!(
                kinds.contains(&(ValidationErrorKind::UnexpectedAttribute(name("zz")), true)),
                "{content}: {kinds:?}"
            );
            let plain = validate(&compiled, &registry(), &document).unwrap();
            let kept: Vec<_> = errors
                .iter()
                .filter(|e| !e.is_recovered())
                .cloned()
                .collect();
            assert_eq!(kept, plain, "{content}");
        }
    }

    #[test]
    fn a_child_is_accepted_when_any_definition_of_the_name_accepts_it() {
        let compiled = schema(
            "start = element doc { element x { p | q } }\n\
             p = element p { element b { empty } }\n\
             q = element q { element p { element i { empty } } }",
        );
        // `p` directly in `x` is fine; the document's `r` is not defined.
        let accepted_by_first = TestElement::new("doc")
            .child(TestElement::new("x").child(TestElement::new("p").child(TestElement::new("b"))));
        assert!(
            validate_with_options(&compiled, &registry(), &accepted_by_first, recovering())
                .unwrap()
                .is_empty()
        );
        // A misplaced `p` (directly under `doc`) holding `i`, which only
        // the second definition allows, is fine under recovery; one holding
        // `u` is allowed by neither.
        // (`u` is unexpected, and the required `b`/`i` is missing.)
        for (inner, expected) in [("i", 0usize), ("u", 2)] {
            let document = TestElement::new("doc")
                .child(TestElement::new("p").child(TestElement::new(inner)))
                .child(
                    TestElement::new("x").child(TestElement::new("p").child(TestElement::new("b"))),
                );
            let errors =
                validate_with_options(&compiled, &registry(), &document, recovering()).unwrap();
            assert_eq!(
                errors.iter().filter(|e| e.is_recovered()).count(),
                expected,
                "{inner}: {:?}",
                flagged(&errors)
            );
        }
    }

    #[test]
    fn an_unexpected_root_is_recovered_too() {
        let compiled = schema("start = element a { element b { element c { empty } } }");
        let document = TestElement::new("b").child(TestElement::new("z"));
        let plain = validate(&compiled, &registry(), &document).unwrap();
        assert_eq!(
            flagged(&plain),
            vec![(ValidationErrorKind::UnexpectedElement(name("b")), false)]
        );
        let errors =
            validate_with_options(&compiled, &registry(), &document, recovering()).unwrap();
        assert_eq!(
            flagged(&errors),
            vec![
                (ValidationErrorKind::UnexpectedElement(name("b")), false),
                (ValidationErrorKind::UnexpectedElement(name("z")), true),
                (ValidationErrorKind::MissingContent, true),
            ]
        );
    }

    /// auditmysite#783: validation recursed once per nesting level and
    /// aborted the process with a stack overflow at a few hundred levels
    /// on a 2 MiB thread (tokio's worker default). It now keeps open
    /// elements on a heap stack; depth costs memory, not call frames.
    #[test]
    fn arbitrarily_deep_documents_do_not_overflow_the_stack() {
        const DEPTH: usize = 100_000;
        let errors = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let compiled = schema("start = d\nd = element div { d? }");
                validate(&compiled, &registry(), &Chain { remaining: DEPTH }).unwrap()
            })
            .unwrap()
            .join()
            .expect("validation must not overflow the stack");

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].kind(),
            &ValidationErrorKind::UnexpectedElement(name("span"))
        );
        assert_eq!(errors[0].path().len(), DEPTH);
        assert_eq!(errors[0].location(), Some(&0));
    }

    /// `Element::Location` carries no `Clone` bound; findings on an element
    /// and on its parent (text flushed when a child starts) both get the
    /// location of the right element.
    #[test]
    fn locations_need_no_clone_and_belong_to_the_right_element() {
        #[derive(Debug, PartialEq)]
        struct Position(&'static str);

        /// An element with optional text and optionally one empty child.
        struct Node(&'static str, Option<&'static str>);

        impl Element for Node {
            type Location = Position;
            fn name(&self) -> ExpandedName {
                name(self.0)
            }
            fn attributes(&self) -> impl Iterator<Item = (ExpandedName, String)> {
                std::iter::empty()
            }
            fn children(&self) -> impl Iterator<Item = Content<Self>> {
                [
                    Content::Text("stray".to_owned()),
                    Content::Element(Node(self.1.unwrap_or("none"), None)),
                ]
                .into_iter()
                .filter(|child| self.1.is_some() || matches!(child, Content::Text(_)))
            }
            fn location(&self) -> Option<Position> {
                Some(Position(self.0))
            }
        }

        let compiled = schema("start = element a { element b { empty } }");
        let errors = validate(&compiled, &registry(), &Node("a", Some("c"))).unwrap();
        let found: Vec<_> = errors
            .iter()
            .map(|error| (error.kind().clone(), error.location().map(|p| p.0)))
            .collect();
        assert_eq!(
            found,
            [
                (ValidationErrorKind::UnexpectedText, Some("a")),
                (ValidationErrorKind::UnexpectedElement(name("c")), Some("c")),
                (ValidationErrorKind::MissingContent, Some("a")),
            ]
        );
    }

    #[test]
    fn reusable_validator_matches_one_shot_across_documents_and_recovery_modes() {
        let source = SchemaSource::new(RECOVERY_SCHEMA, "memory:/r.rnc", SchemaSyntax::Compact);
        let compiled_schema = crate::Schema::compile(&source, &NoResolver).unwrap();
        let reg = registry();
        let mut reusable = compiled_schema.validator(&reg).unwrap();

        let docs = [
            doc(vec![item(), item()]),
            doc(vec![TestElement::new("other").attr("bogus", "1")]),
            doc(vec![
                item(),
                TestElement::new("other")
                    .attr("id", "x")
                    .child(TestElement::new("title"))
                    .child(TestElement::new("junk")),
            ]),
            doc(vec![TestElement::new("c")]),
        ];

        for (i, d) in docs.iter().enumerate() {
            assert_eq!(
                reusable.validate(d),
                compiled_schema.validate(&reg, d).unwrap(),
                "plain doc {i}"
            );
            assert_eq!(
                reusable.validate_with_options(d, recovering()),
                compiled_schema
                    .validate_with_options(&reg, d, recovering())
                    .unwrap(),
                "recovering doc {i}"
            );
        }
    }

    #[test]
    fn compact_value_inherits_default_namespace_for_unprefixed_qname() {
        let compiled = schema(
            r#"default namespace = "urn:def"
               start = element root { xsd:QName "item" }"#,
        );
        let reg = registry();
        let ok_doc = TestElement::new_namespaced("urn:def", "root")
            .xmlns("p", "urn:def")
            .text("p:item");
        let wrong_ns_doc = TestElement::new_namespaced("urn:def", "root").text("item");
        assert!(validate(&compiled, &reg, &ok_doc).unwrap().is_empty());
        assert!(!validate(&compiled, &reg, &wrong_ns_doc).unwrap().is_empty());
    }

    #[test]
    fn custom_library_non_matching_value_literal_is_not_a_fatal_datatype_error() {
        // RELAX NG §6.2.8: a `<value>` literal that the known datatype library
        // considers non-matching simply never matches at validation time — it
        // must not abort `validate` with `Err(DatatypeError)` when another
        // branch (such as `text`) can match the document.
        let compiled = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo">
                 <choice>
                   <text/>
                   <value type="non-empty-string" datatypeLibrary="http://whattf.org/datatype-draft"/>
                 </choice>
               </element>"#,
        );
        let mut reg = DatatypeRegistry::new();
        reg.register(
            "http://whattf.org/datatype-draft",
            DummyNonEmptyStringLibrary,
        );
        let doc = TestElement::new("foo").text("hello");
        assert!(validate(&compiled, &reg, &doc).unwrap().is_empty());

        // Without the `text` fallback, validation still runs cleanly and
        // reports a normal validation finding rather than `Err(DatatypeError)`.
        let strict = xml_schema(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="foo">
                 <value type="non-empty-string" datatypeLibrary="http://whattf.org/datatype-draft"/>
               </element>"#,
        );
        let findings = validate(&strict, &reg, &doc).expect("known library and type");
        assert!(!findings.is_empty());

        // Custom library with a type whose `matches` always returns false:
        // `text | w:never "x"` must validate `<r>ok</r>` via the `text` branch.
        struct NeverMatches;
        impl DatatypeLibrary for NeverMatches {
            fn validate_params(
                &self,
                type_name: &str,
                _params: &[(&str, &str)],
            ) -> Result<(), String> {
                if type_name == "never" {
                    Ok(())
                } else {
                    Err(format!("unknown type `{type_name}`"))
                }
            }
            fn matches(
                &self,
                _type_name: &str,
                _params: &[(&str, &str)],
                _value: &str,
                _context: &DatatypeContext,
            ) -> bool {
                false
            }
            fn values_equal(
                &self,
                _type_name: &str,
                _schema_value: &str,
                _schema_context: &DatatypeContext,
                _doc_value: &str,
                _doc_context: &DatatypeContext,
            ) -> bool {
                false
            }
        }

        let choice_schema = schema(
            r#"datatypes w = "urn:w"
               start = element r { text | w:never "x" }"#,
        );
        let mut custom_reg = DatatypeRegistry::new();
        custom_reg.register("urn:w", NeverMatches);
        let ok = TestElement::new("r").text("hello");
        assert!(
            validate(&choice_schema, &custom_reg, &ok)
                .expect("known library and type must not error")
                .is_empty()
        );
    }
}
