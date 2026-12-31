use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use roxmltree::Node;

use crate::datatypes::XSD_DATATYPE_LIBRARY;
use crate::grammar::{
    Combine, Context, Grammar, GrammarItem, NameClass, Param, Pattern, Root, SchemaDocument,
};
use crate::{SchemaSource, SchemaSyntax};

const RNG_NAMESPACE: &str = "http://relaxng.org/ns/structure/1.0";
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns";

fn is_xmlns_uri(uri: &str) -> bool {
    uri.trim_end_matches('/') == XMLNS_NAMESPACE
}

fn is_rnc_keyword(word: &str) -> bool {
    matches!(
        word,
        "attribute"
            | "default"
            | "datatypes"
            | "div"
            | "element"
            | "empty"
            | "external"
            | "grammar"
            | "include"
            | "inherit"
            | "list"
            | "mixed"
            | "namespace"
            | "notAllowed"
            | "parent"
            | "start"
            | "string"
            | "text"
            | "token"
    )
}

/// A schema's text isn't well-formed RELAX NG in its declared
/// [`SchemaSyntax`] — malformed XML/compact-syntax tokens, an unknown
/// element/attribute, a structural violation the syntax layer itself
/// checks (wrong child count, an `attribute`/`start` with more than one
/// pattern child, ...).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseError {
    message: String,
}

impl ParseError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parses `source`'s text (in its declared [`SchemaSyntax`]) into a
/// [`SchemaDocument`] — this step alone doesn't resolve `include`/
/// `externalRef` or check most of RELAX NG's composition-time
/// restrictions; pass the result to [`crate::simplify`] for that (or use
/// [`crate::Schema::compile`], which does both steps).
pub fn parse(source: &SchemaSource) -> Result<SchemaDocument, ParseError> {
    parse_with_inherited_ns(source, None)
}

/// Like [`parse`], but for a file an `include`/`externalRef` names: §4.6/§4.7
/// have the namespace in force at the reference transfer to the referenced
/// content, exactly as if that content stood in its place. It applies to
/// names the file gives no namespace of their own, whichever syntax either
/// file is in: it starts out as the `ns` of the XML syntax and as the
/// `default namespace` of the compact syntax. (`datatypeLibrary` deliberately
/// does *not* transfer this way, per spec.)
pub(crate) fn parse_with_inherited_ns(
    source: &SchemaSource,
    inherited_ns: Option<String>,
) -> Result<SchemaDocument, ParseError> {
    match source.syntax() {
        SchemaSyntax::Xml => parse_xml(source, inherited_ns),
        SchemaSyntax::Compact => CompactParser::new(source, inherited_ns).parse(),
    }
}

/// The bare `Context` a schema's syntax layer starts from, before any
/// element's own attributes (`xml_context`/`CompactParser::declaration`)
/// narrow it further.
fn initial_context(
    source: &SchemaSource,
    datatype_library: Option<String>,
    ns: Option<String>,
) -> Context {
    Context {
        base_uri: source.base_uri().to_owned(),
        namespaces: BTreeMap::new(),
        default_namespace: None,
        datatype_library,
        ns,
    }
}

/// Deepest nesting of patterns, name classes and grammars either syntax
/// accepts. The parser, the simplification, the validator and the drop of the
/// tree recurse on it, and `((((…` must be an error, not a stack overflow. An
/// unoptimized build takes about 20 KB per level, and a worker thread has 2 MiB.
const MAX_NESTING: usize = 64;

fn too_deep() -> ParseError {
    ParseError::new(format!("schema is nested too deeply (limit {MAX_NESTING})"))
}

fn check_xml_nesting(root: Node<'_, '_>) -> Result<(), ParseError> {
    let mut level = vec![root];
    for _ in 0..MAX_NESTING {
        level = level
            .into_iter()
            .flat_map(|node| node.children().filter(Node::is_element))
            .collect();
        if level.is_empty() {
            return Ok(());
        }
    }
    Err(too_deep())
}

fn parse_xml(
    source: &SchemaSource,
    inherited_ns: Option<String>,
) -> Result<SchemaDocument, ParseError> {
    let document = roxmltree::Document::parse(source.text())
        .map_err(|error| ParseError::new(format!("invalid XML schema: {error}")))?;
    let root = document.root_element();
    if root.tag_name().namespace() != Some(RNG_NAMESPACE) {
        return Err(ParseError::new(
            "schema root must use the RELAX NG namespace",
        ));
    }
    check_xml_nesting(root)?;
    // §4.3: the default when no ancestor sets `datatypeLibrary` is the
    // empty string, not "unset" — the built-in datatype library. §4.9: no
    // ancestor to inherit `ns` from yet, other than what an
    // externalRef/include passed in — the root element's own `ns` (if any)
    // still wins over this, picked up by `xml_context` below.
    let root_context = initial_context(source, Some(String::new()), inherited_ns);
    let context = xml_context(root, &root_context)?;
    let parsed = match root.tag_name().name() {
        "grammar" => Root::Grammar(xml_grammar(root, context)?),
        _ => Root::Pattern(xml_pattern(root, context)?),
    };
    Ok(SchemaDocument { root: parsed })
}

fn xml_context(node: Node<'_, '_>, parent: &Context) -> Result<Context, ParseError> {
    let mut namespaces = BTreeMap::new();
    let mut default_namespace = None;
    for namespace in node.namespaces() {
        let uri = namespace.uri().to_owned();
        match namespace.name() {
            Some(prefix) => {
                namespaces.insert(prefix.to_owned(), uri);
            }
            None => default_namespace = Some(uri),
        }
    }
    namespaces
        .entry("xml".to_owned())
        .or_insert_with(|| "http://www.w3.org/XML/1998/namespace".to_owned());
    // §4.3: this node's own `datatypeLibrary` wins; otherwise inherit the
    // nearest ancestor's (which may itself already be inherited).
    let datatype_library = match token_attribute(node, "datatypeLibrary") {
        Some(value) => {
            if !is_valid_datatype_library_uri(&value) {
                return Err(ParseError::new(format!(
                    "`datatypeLibrary` must be an absolute URI with no fragment identifier, got `{value}`"
                )));
            }
            Some(value)
        }
        None => parent.datatype_library.clone(),
    };
    // §4.9: this node's own `ns` wins; otherwise inherit the nearest
    // ancestor's (which may itself already be inherited, or `None` if no
    // ancestor ever set one — resolved to "" wherever `ns` is used).
    let ns = token_attribute(node, "ns").or_else(|| parent.ns.clone());
    // XML Base: `xml:base` establishes a new base URI for this node and
    // its descendants, resolved against the nearest ancestor's — needed
    // for `include`/`externalRef` `href`s nested under it to resolve
    // correctly (the actual `href` resolution itself is still entirely
    // the `SchemaResolver`'s job; this only tracks *which* base a given
    // node's `href` should be resolved against).
    let base_uri = match node.attribute(("http://www.w3.org/XML/1998/namespace", "base")) {
        Some(value) => resolve_relative_reference(&parent.base_uri, value.trim_ascii()),
        None => parent.base_uri.clone(),
    };
    Ok(Context {
        base_uri,
        namespaces,
        default_namespace,
        datatype_library,
        ns,
    })
}

/// A minimal RFC 3986 §5.3-style merge for `xml:base` chains: an absolute
/// `reference` (one with a `scheme:` prefix) replaces `base` outright;
/// otherwise `reference` is appended to `base`'s directory (everything up
/// to and including the last `/`, or nothing if `base` has none). This
/// crate has no opinion on URI schemes beyond that — a `SchemaResolver`
/// resolving a relative `href` against the resulting base does the same
/// kind of merge itself, using whatever scheme-specific rules apply.
fn resolve_relative_reference(base: &str, reference: &str) -> String {
    let is_absolute = reference
        .split_once(':')
        .is_some_and(|(scheme, _)| is_valid_uri_scheme(scheme));
    if is_absolute {
        return reference.to_owned();
    }
    let directory = match base.rfind('/') {
        Some(index) => &base[..=index],
        None => "",
    };
    format!("{directory}{reference}")
}

/// RFC 2396 §3: `datatypeLibrary` (when not the empty-string built-in-
/// library sentinel) must be an `absoluteURI` — `scheme ":" (hier_part |
/// opaque_part)` — with no fragment identifier.
fn is_valid_datatype_library_uri(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    let Some((scheme, rest)) = value.split_once(':') else {
        return false; // no scheme => a relative reference, not absolute
    };
    is_valid_uri_scheme(scheme)
        && !rest.is_empty()
        && !rest.contains('#')
        && is_valid_uri_rest(rest)
}

fn is_valid_uri_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Validates the part of a URI after `scheme ":"` — permissively, against
/// the union of `hier_part`'s and `opaque_part`'s `uric` character sets
/// (RFC 2396 doesn't need us to tell which of the two productions applies
/// here, just that every character is legal in *some* URI position), with
/// `%` escapes required to be exactly two hex digits.
fn is_valid_uri_rest(rest: &str) -> bool {
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let (Some(a), Some(b)) = (chars.next(), chars.next()) else {
                return false;
            };
            if !a.is_ascii_hexdigit() || !b.is_ascii_hexdigit() {
                return false;
            }
        } else if !is_uric_char(c) {
            return false;
        }
    }
    true
}

fn is_uric_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '-' | '_'
                | '.'
                | '!'
                | '~'
                | '*'
                | '\''
                | '('
                | ')'
                | ';'
                | '/'
                | '?'
                | ':'
                | '@'
                | '&'
                | '='
                | '+'
                | '$'
                | ','
        )
}

fn rng_children<'a, 'input>(node: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children()
        .filter(|child| child.is_element() && child.tag_name().namespace() == Some(RNG_NAMESPACE))
}

fn attribute(node: Node<'_, '_>, name: &str) -> Option<String> {
    node.attribute(name).map(str::to_owned)
}

/// `name`, `ns` and `combine` are token-typed (NCName/anyURI-like)
/// attributes — per XML attribute-value normalization their leading and
/// trailing whitespace must be stripped before comparison.
fn token_attribute(node: Node<'_, '_>, name: &str) -> Option<String> {
    node.attribute(name)
        .map(|value| value.trim_ascii().to_owned())
}

fn require_attribute_value(value: Option<String>, name: &str) -> Result<String, ParseError> {
    value.ok_or_else(|| ParseError::new(format!("missing required `{name}` attribute")))
}

fn required_token_attribute(node: Node<'_, '_>, name: &str) -> Result<String, ParseError> {
    require_attribute_value(token_attribute(node, name), name)
}

/// The required `name` attribute, additionally checked to be a valid
/// NCName under `label` — `ref`/`parentRef`/`define` all resolve their
/// identifying name this way.
fn required_ncname_attribute(node: Node<'_, '_>, label: &str) -> Result<String, ParseError> {
    let name = required_token_attribute(node, "name")?;
    require_ncname(&name, label)?;
    Ok(name)
}

/// Approximates the XML Names `NCName` production (`(Letter|'_') (Letter |
/// Digit | '.' | '-' | '_' | CombiningChar | Extender)*`) with Unicode's
/// XID_Start/XID_Continue (`unicode-ident`, the same crate rustc itself
/// uses for identifiers) rather than XML 1.0's own (dated, Unicode 2.0)
/// character tables — crucially, unlike `char::is_alphabetic`, XID_Start
/// correctly excludes combining marks (e.g. Thai vowel signs), which are
/// only valid as non-initial characters.
pub(crate) fn is_valid_ncname(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if unicode_ident::is_xid_start(first) || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| unicode_ident::is_xid_continue(c) || c == '-' || c == '.')
}

fn require_ncname(value: &str, label: &str) -> Result<(), ParseError> {
    if is_valid_ncname(value) {
        Ok(())
    } else {
        Err(ParseError::new(format!("`{value}` is not a valid {label}")))
    }
}

/// Rejects any attribute on `node` that isn't in `allowed`. `ns` and
/// `datatypeLibrary` are "common attributes" the spec allows on *every*
/// element regardless of `allowed`. A "foreign attribute" — one the spec
/// always permits, for annotation purposes — is one whose namespace is
/// neither absent (unprefixed) *nor the RELAX NG namespace itself*: an
/// attribute explicitly in the RNG namespace (however prefixed) is still
/// RNG's own attribute set and must be checked against `allowed`.
/// Builds a `ParseError` in the `` `<tag>` <message> `` shape every
/// structural check below reports — `node`'s own tag name is filled in
/// automatically.
fn tag_error(node: Node<'_, '_>, message: impl fmt::Display) -> ParseError {
    ParseError::new(format!("`<{}>` {message}", node.tag_name().name()))
}

fn reject_unknown_attributes(node: Node<'_, '_>, allowed: &[&str]) -> Result<(), ParseError> {
    for attr in node.attributes() {
        let name = attr.name();
        let is_foreign = matches!(attr.namespace(), Some(namespace) if namespace != RNG_NAMESPACE);
        if is_foreign || name == "ns" || name == "datatypeLibrary" || allowed.contains(&name) {
            continue;
        }
        return Err(tag_error(
            node,
            format!("does not allow a `{name}` attribute"),
        ));
    }
    Ok(())
}

fn require_at_least_one_child(node: Node<'_, '_>) -> Result<(), ParseError> {
    if rng_children(node).next().is_none() {
        return Err(tag_error(node, "requires at least one child"));
    }
    Ok(())
}

fn reject_children(node: Node<'_, '_>) -> Result<(), ParseError> {
    if rng_children(node).next().is_some() {
        return Err(tag_error(node, "must not have children"));
    }
    Ok(())
}

/// Like `reject_children`, but for the handful of elements (`name`,
/// `value`, `param`) whose content is plain text — unlike every other RNG
/// element, these have no "annotation slot", so even a *foreign* child
/// element (which `reject_children`/`rng_children` would silently ignore
/// elsewhere) is invalid here.
fn reject_all_children(node: Node<'_, '_>) -> Result<(), ParseError> {
    if node.children().any(|child| child.is_element()) {
        return Err(tag_error(node, "must not have child elements"));
    }
    Ok(())
}

/// `reject_unknown_attributes` followed by `require_at_least_one_child` —
/// the pairing every container element (`group`, `start`, `define`, an
/// `except`'s own body, ...) starts with.
fn require_children(node: Node<'_, '_>, allowed: &[&str]) -> Result<(), ParseError> {
    reject_unknown_attributes(node, allowed)?;
    require_at_least_one_child(node)
}

/// `reject_unknown_attributes` followed by `reject_children` — the pairing
/// every childless leaf element (`empty`, `text`, `ref`, ...) starts with.
fn require_no_children(node: Node<'_, '_>, allowed: &[&str]) -> Result<(), ParseError> {
    reject_unknown_attributes(node, allowed)?;
    reject_children(node)
}

/// `reject_unknown_attributes` followed by `reject_all_children` — for the
/// plain-text elements (`name`, `value`, `param`).
fn require_no_child_elements(node: Node<'_, '_>, allowed: &[&str]) -> Result<(), ParseError> {
    reject_unknown_attributes(node, allowed)?;
    reject_all_children(node)
}

fn xml_pattern_seq<'a, 'input: 'a>(
    children: impl Iterator<Item = Node<'a, 'input>>,
    context: &Context,
) -> Result<Vec<Pattern>, ParseError> {
    children
        .map(|child| xml_pattern(child, xml_context(child, context)?))
        .collect()
}

fn xml_patterns(node: Node<'_, '_>, context: &Context) -> Result<Vec<Pattern>, ParseError> {
    xml_pattern_seq(rng_children(node), context)
}

/// Parses an `except` child (at most one is allowed, and it must itself
/// have at least one child) shared by `data`'s and `anyName`/`nsName`'s
/// name classes — `too_many` builds the error for a second `except`,
/// `parse_child` parses each of its children (`xml_pattern` or
/// `xml_name_class`, respectively).
fn xml_except<'a, 'input: 'a, T>(
    node: Node<'a, 'input>,
    context: &Context,
    too_many: impl FnOnce() -> ParseError,
    parse_child: impl Fn(Node<'a, 'input>, Context) -> Result<T, ParseError>,
) -> Result<Vec<T>, ParseError> {
    let mut except_children =
        rng_children(node).filter(|child| child.tag_name().name() == "except");
    match (except_children.next(), except_children.next()) {
        (None, _) => Ok(Vec::new()),
        (Some(only), None) => {
            require_children(only, &[])?;
            rng_children(only)
                .map(|child| parse_child(child, xml_context(child, context)?))
                .collect()
        }
        (Some(_), Some(_)) => Err(too_many()),
    }
}

/// §4.9: `value` and `nsName` both fall back to the inherited `ns` when
/// they don't set their own.
fn inherited_ns_attribute(node: Node<'_, '_>, context: &Context) -> Option<String> {
    Some(token_attribute(node, "ns").unwrap_or_else(|| context.ns.clone().unwrap_or_default()))
}

fn xml_pattern(node: Node<'_, '_>, context: Context) -> Result<Pattern, ParseError> {
    let children = || xml_patterns(node, &context);
    let container = || -> Result<Vec<Pattern>, ParseError> {
        require_children(node, &[])?;
        children()
    };
    match node.tag_name().name() {
        "element" => {
            let (name, body) = xml_named_pattern(node, &context, None)?;
            Ok(Pattern::Element {
                name: name.into(),
                body: body.into(),
                context: context.into(),
            })
        }
        "attribute" => {
            let (name, body) = xml_named_pattern(node, &context, Some(Pattern::Text))?;
            Ok(Pattern::Attribute {
                name: name.into(),
                body: body.into(),
                context: context.into(),
            })
        }
        "group" => Ok(Pattern::Group(container()?.into())),
        "interleave" => Ok(Pattern::Interleave(container()?.into())),
        "choice" => Ok(Pattern::Choice(container()?.into())),
        "optional" => Ok(Pattern::Optional(container()?.into())),
        "zeroOrMore" => Ok(Pattern::ZeroOrMore(container()?.into())),
        "oneOrMore" => Ok(Pattern::OneOrMore(container()?.into())),
        "list" => Ok(Pattern::List(container()?.into())),
        "mixed" => Ok(Pattern::Mixed(container()?.into())),
        "empty" => {
            require_no_children(node, &[])?;
            Ok(Pattern::Empty)
        }
        "notAllowed" => {
            require_no_children(node, &[])?;
            Ok(Pattern::NotAllowed)
        }
        "text" => {
            require_no_children(node, &[])?;
            Ok(Pattern::Text)
        }
        "ref" => {
            require_no_children(node, &["name"])?;
            Ok(Pattern::Ref(required_ncname_attribute(node, "ref name")?))
        }
        "parentRef" => {
            require_no_children(node, &["name"])?;
            Ok(Pattern::ParentRef(required_ncname_attribute(
                node,
                "parentRef name",
            )?))
        }
        "externalRef" => {
            require_no_children(node, &["href"])?;
            Ok(Pattern::ExternalRef {
                href: required_attribute(node, "href")?,
                inherit_namespace: context.ns.clone(),
                context,
            })
        }
        "grammar" => Ok(Pattern::Grammar(xml_grammar(node, context)?)),
        "data" => {
            reject_unknown_attributes(node, &["type"])?;
            let params = rng_children(node)
                .filter(|child| child.tag_name().name() == "param")
                .map(|child| {
                    require_no_child_elements(child, &["name"])?;
                    Ok(Param {
                        name: required_attribute(child, "name")?,
                        value: child.text().unwrap_or_default().to_owned(),
                        context: xml_context(child, &context)?,
                    })
                })
                .collect::<Result<Vec<_>, ParseError>>()?;
            let except = xml_except(
                node,
                &context,
                || ParseError::new("`<data>` may have at most one `except`"),
                xml_pattern,
            )?;
            Ok(Pattern::Data {
                datatype: required_token_attribute(node, "type")?,
                // §4.3: `context.datatype_library` already resolved this
                // node's own attribute (if any) against its ancestors'.
                datatype_library: context.datatype_library.clone(),
                params,
                except: except.into(),
                context: context.into(),
            })
        }
        "value" => {
            require_no_child_elements(node, &["type"])?;
            let datatype = token_attribute(node, "type");
            // §4.4: a `value` with no `type` attribute defaults to `token`
            // in the *built-in* (empty-string) library, regardless of any
            // `datatypeLibrary` in scope — matching the compact-syntax
            // bare-string-literal case, which already does this.
            let datatype_library = if datatype.is_some() {
                context.datatype_library.clone()
            } else {
                None
            };
            // §4.9: `value` inherits `ns` like `name`/`nsName` do.
            let namespace = inherited_ns_attribute(node, &context);
            Ok(Pattern::Value {
                value: node.text().unwrap_or_default().to_owned(),
                datatype,
                datatype_library,
                namespace,
                context: context.into(),
            })
        }
        name => Err(ParseError::new(format!(
            "unsupported RELAX NG pattern `{name}`"
        ))),
    }
}

/// Looks `prefix` up in `namespaces`, or fails with `error_prefix` (e.g.
/// `"unknown namespace prefix"`) followed by the prefix itself.
fn resolve_namespace(
    namespaces: &BTreeMap<String, String>,
    prefix: &str,
    error_prefix: &str,
) -> Result<String, ParseError> {
    namespaces
        .get(prefix)
        .cloned()
        .ok_or_else(|| ParseError::new(format!("{error_prefix} `{prefix}`")))
}

/// §4.10 QNames: a `name`/shorthand `name=` value of the form `prefix:local`
/// resolves `prefix` against the in-scope namespace bindings — unless an
/// explicit `ns` attribute is already present, which wins outright.
/// `unqualified_default` is what an unprefixed name with no explicit `ns`
/// resolves to — normally the §4.9-inherited `ns`, except §4.8's special
/// case for the `attribute` element's `name=` shorthand (see its caller).
fn resolve_name_lexical(
    lexical: String,
    explicit_ns: Option<String>,
    unqualified_default: Option<String>,
    context: &Context,
) -> Result<(String, Option<String>), ParseError> {
    if explicit_ns.is_some() {
        return Ok((lexical, explicit_ns));
    }
    match lexical.split_once(':') {
        Some((prefix, local)) => {
            let uri = resolve_namespace(&context.namespaces, prefix, "unknown namespace prefix")?;
            Ok((local.to_owned(), Some(uri)))
        }
        None => Ok((lexical, Some(unqualified_default.unwrap_or_default()))),
    }
}

fn xml_named_pattern(
    node: Node<'_, '_>,
    context: &Context,
    // §4.12: an `attribute` with only a name class gets an implicit `text`
    // body; `element` has no such default and must spell out its content.
    empty_body_default: Option<Pattern>,
) -> Result<(NameClass, Vec<Pattern>), ParseError> {
    reject_unknown_attributes(node, &["name"])?;
    // §4.12 groups multi-child bodies for `element` (and several other
    // elements) automatically, but says nothing of the kind for
    // `attribute` — only the empty-body-defaults-to-`text` case is
    // defined. `empty_body_default` is only `Some` for `attribute`, so it
    // doubles as that discriminator here.
    let finish_body = |body: Vec<Pattern>| -> Result<Vec<Pattern>, ParseError> {
        if empty_body_default.is_some() && body.len() > 1 {
            return Err(ParseError::new(format!(
                "`<{}>` must have at most one pattern child",
                node.tag_name().name()
            )));
        }
        if !body.is_empty() {
            return Ok(body);
        }
        empty_body_default
            .clone()
            .map(|pattern| vec![pattern])
            .ok_or_else(|| {
                ParseError::new(format!(
                    "`<{}>` requires at least one pattern child",
                    node.tag_name().name()
                ))
            })
    };
    if let Some(name) = token_attribute(node, "name") {
        // §4.8: the `name=` shorthand on `attribute` (unlike `element`)
        // desugars an unprefixed, `ns`-less name to `ns=""` — no `ns`
        // inheritance, unlike the `<name>` child-element form.
        let unqualified_default = if empty_body_default.is_some() {
            Some(String::new())
        } else {
            context.ns.clone()
        };
        let (lexical, namespace) = resolve_name_lexical(
            name,
            token_attribute(node, "ns"),
            unqualified_default,
            context,
        )?;
        require_ncname(&lexical, "name")?;
        return Ok((
            NameClass::Name {
                lexical,
                namespace,
                context: context.clone(),
            },
            finish_body(xml_patterns(node, context)?)?,
        ));
    }
    let mut children = rng_children(node);
    let name = children
        .next()
        .ok_or_else(|| ParseError::new("element or attribute requires a name class"))?;
    let name = xml_name_class(name, xml_context(name, context)?)?;
    let body = xml_pattern_seq(children, context)?;
    Ok((name, finish_body(body)?))
}

fn xml_name_class_seq<'a, 'input: 'a>(
    children: impl Iterator<Item = Node<'a, 'input>>,
    context: &Context,
) -> Result<Vec<NameClass>, ParseError> {
    children
        .map(|child| xml_name_class(child, xml_context(child, context)?))
        .collect()
}

fn xml_name_class(node: Node<'_, '_>, context: Context) -> Result<NameClass, ParseError> {
    match node.tag_name().name() {
        "name" => {
            require_no_child_elements(node, &[])?;
            let raw = node.text().unwrap_or_default().trim_ascii().to_owned();
            let (lexical, namespace) = resolve_name_lexical(
                raw,
                token_attribute(node, "ns"),
                context.ns.clone(),
                &context,
            )?;
            require_ncname(&lexical, "name")?;
            Ok(NameClass::Name {
                lexical,
                namespace,
                context,
            })
        }
        "anyName" | "nsName" => {
            let allowed: &[&str] = if node.tag_name().name() == "nsName" {
                &["ns"]
            } else {
                &[]
            };
            reject_unknown_attributes(node, allowed)?;
            let except = xml_except(
                node,
                &context,
                || {
                    ParseError::new(format!(
                        "`{}` may have at most one `except`",
                        node.tag_name().name()
                    ))
                },
                xml_name_class,
            )?;
            if node.tag_name().name() == "anyName" {
                Ok(NameClass::Any { except, context })
            } else {
                // §4.9: `nsName` inherits `ns` like `name`/`value` do.
                let namespace = inherited_ns_attribute(node, &context);
                Ok(NameClass::Namespace {
                    namespace,
                    except,
                    context,
                })
            }
        }
        "choice" => {
            require_children(node, &[])?;
            Ok(NameClass::Choice(xml_name_class_seq(
                rng_children(node),
                &context,
            )?))
        }
        name => Err(ParseError::new(format!(
            "unsupported RELAX NG name class `{name}`"
        ))),
    }
}

fn xml_grammar_item_seq<'a, 'input: 'a>(
    children: impl Iterator<Item = Node<'a, 'input>>,
    context: &Context,
) -> Result<Vec<GrammarItem>, ParseError> {
    children
        .map(|child| xml_grammar_item(child, xml_context(child, context)?))
        .collect()
}

fn xml_grammar(node: Node<'_, '_>, context: Context) -> Result<Grammar, ParseError> {
    reject_unknown_attributes(node, &[])?;
    let items = xml_grammar_item_seq(rng_children(node), &context)?;
    Ok(Grammar { context, items })
}

/// §4.12: `start`/`define` with more than one child pattern get those
/// children wrapped in an implicit `group` — unlike multiple *separate*
/// same-named `start`/`define` elements (which require `combine` to
/// merge), this is a single element's own content.
fn implicit_group(body: Vec<Pattern>) -> Vec<Pattern> {
    if body.len() > 1 {
        vec![Pattern::Group(body.into())]
    } else {
        body
    }
}

fn xml_grammar_item(node: Node<'_, '_>, context: Context) -> Result<GrammarItem, ParseError> {
    match node.tag_name().name() {
        "start" => {
            require_children(node, &["combine"])?;
            let body = xml_patterns(node, &context)?;
            // §4.12 defines implicit grouping for `define`'s multiple
            // children, but not for `start`'s — unlike `define`, `start`
            // isn't listed there, so (like `attribute`) it's simply
            // limited to exactly one pattern child.
            if body.len() > 1 {
                return Err(ParseError::new(
                    "`<start>` must have at most one pattern child",
                ));
            }
            Ok(GrammarItem::Start {
                combine: xml_combine(node)?,
                body,
            })
        }
        "define" => {
            require_children(node, &["name", "combine"])?;
            let name = required_ncname_attribute(node, "define name")?;
            Ok(GrammarItem::Define {
                name,
                combine: xml_combine(node)?,
                body: implicit_group(xml_patterns(node, &context)?),
            })
        }
        "div" => {
            reject_unknown_attributes(node, &[])?;
            Ok(GrammarItem::Div(xml_grammar_item_seq(
                rng_children(node),
                &context,
            )?))
        }
        "include" => {
            reject_unknown_attributes(node, &["href"])?;
            Ok(GrammarItem::Include {
                href: required_attribute(node, "href")?,
                inherit_namespace: context.ns.clone(),
                body: xml_grammar_item_seq(rng_children(node), &context)?,
                context,
            })
        }
        name => Err(ParseError::new(format!(
            "unsupported RELAX NG grammar item `{name}`"
        ))),
    }
}

fn xml_combine(node: Node<'_, '_>) -> Result<Option<Combine>, ParseError> {
    match token_attribute(node, "combine").as_deref() {
        None => Ok(None),
        Some("choice") => Ok(Some(Combine::Choice)),
        Some("interleave") => Ok(Some(Combine::Interleave)),
        Some(value) => Err(ParseError::new(format!("unknown combine value `{value}`"))),
    }
}

fn required_attribute(node: Node<'_, '_>, name: &str) -> Result<String, ParseError> {
    require_attribute_value(attribute(node, name), name)
}

struct CompactParser {
    tokens: Vec<Token>,
    position: usize,
    context: Context,
    datatypes: BTreeMap<String, String>,
    inherited_ns: Option<String>,
    inherit_prefixes: BTreeSet<String>,
    /// Patterns, name classes and grammars around the current token.
    depth: usize,
}

impl CompactParser {
    /// One level deeper; the caller takes it back with `self.depth -= 1`. An
    /// error ends the parse, so nothing restores the count then.
    fn descend(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(too_deep());
        }
        Ok(())
    }

    /// `inherited_ns` seeds this file's `default namespace` (see
    /// [`parse_with_inherited_ns`]); a declaration in the file itself
    /// overrides it.
    fn new(source: &SchemaSource, inherited_ns: Option<String>) -> Self {
        let mut context = initial_context(source, None, None);
        context.default_namespace = inherited_ns.clone();
        context
            .namespaces
            .insert("xml".into(), XML_NAMESPACE.into());
        let datatypes = BTreeMap::from([("xsd".into(), XSD_DATATYPE_LIBRARY.into())]);
        Self {
            tokens: prepare_compact_input(source.text())
                .and_then(|text| lex(&text))
                .unwrap_or_else(|error| vec![Token::Error(error)]),
            position: 0,
            context,
            datatypes,
            inherited_ns,
            inherit_prefixes: BTreeSet::new(),
            depth: 0,
        }
    }
    fn parse(mut self) -> Result<SchemaDocument, ParseError> {
        if let Some(Token::Error(message)) = self.tokens.first() {
            return Err(ParseError::new(message.clone()));
        }
        while self.peek_word("namespace")
            || self.peek_word("default")
            || self.peek_word("datatypes")
        {
            self.declaration()?;
        }
        let before_leading = self.position;
        let _ = self.parse_annotations()?;
        let root = if self.peek_word("grammar") {
            self.word("grammar")?;
            let grammar = self.grammar()?;
            if self.peek_follow_annotation() {
                return Err(ParseError::new(
                    "following annotation is not allowed on a root pattern",
                ));
            }
            Root::Grammar(grammar)
        } else if self.peek_word("start")
            || self.peek_word("include")
            || self.peek_word("div")
            || self.looks_like_definition()
            || (self.position == before_leading && self.looks_like_standalone_annotation())
        {
            Root::Grammar(self.grammar_contents(false)?)
        } else {
            self.position = before_leading;
            Root::Pattern(self.top_level_pattern()?)
        };
        self.end()?;
        Ok(SchemaDocument { root })
    }

    fn validate_namespace_binding(
        prefix: Option<&str>,
        uri: &str,
        is_inherit: bool,
    ) -> Result<(), ParseError> {
        if let Some(prefix) = prefix {
            if prefix == "xmlns" {
                return Err(ParseError::new(
                    "`xmlns` cannot be declared as a namespace prefix",
                ));
            }
            if prefix == "xml" && (is_inherit || uri != XML_NAMESPACE) {
                return Err(ParseError::new(
                    "`xml` prefix must be bound to the XML namespace",
                ));
            }
            if prefix != "xml" && !is_inherit && uri == XML_NAMESPACE {
                return Err(ParseError::new(
                    "only the `xml` prefix may be bound to the XML namespace",
                ));
            }
        } else if !is_inherit && uri == XML_NAMESPACE {
            return Err(ParseError::new(
                "the XML namespace cannot be declared as the default namespace",
            ));
        }
        if !is_inherit && is_xmlns_uri(uri) {
            return Err(ParseError::new("the `xmlns` namespace URI cannot be bound"));
        }
        Ok(())
    }

    fn namespace_uri_literal(&mut self) -> Result<(String, bool), ParseError> {
        if self.peek_word("inherit") {
            self.word("inherit")?;
            Ok((self.inherited_ns.clone().unwrap_or_default(), true))
        } else {
            Ok((self.string()?, false))
        }
    }

    fn declaration(&mut self) -> Result<(), ParseError> {
        if self.peek_word("namespace") {
            self.word("namespace")?;
            let prefix = self.ncname_or_keyword()?;
            self.symbol('=')?;
            let (uri, is_inherit) = self.namespace_uri_literal()?;
            Self::validate_namespace_binding(Some(&prefix), &uri, is_inherit)?;
            if is_inherit {
                self.inherit_prefixes.insert(prefix.clone());
            } else {
                self.inherit_prefixes.remove(&prefix);
            }
            self.context.namespaces.insert(prefix, uri);
        } else if self.peek_word("datatypes") {
            self.word("datatypes")?;
            let prefix = self.ncname_or_keyword()?;
            self.symbol('=')?;
            let uri = self.string()?;
            self.datatypes.insert(prefix, uri);
        } else {
            self.word("default")?;
            self.word("namespace")?;
            // `default namespace PREFIX = "URI"` (RNC §4.15) binds *both*
            // the default namespace *and* `PREFIX` as an explicit,
            // usable prefix for the same URI — not just a documentation
            // convenience to discard. Without registering it, a later
            // explicit `PREFIX:name` in the same file (MathML's
            // `mathml3-common.rnc`: `default namespace m = "..."`, then
            // `m:something` elsewhere) fails to resolve.
            let prefix = if self.peek_identifier() {
                Some(self.ncname_or_keyword()?)
            } else {
                None
            };
            self.symbol('=')?;
            let (uri, is_inherit) = self.namespace_uri_literal()?;
            Self::validate_namespace_binding(prefix.as_deref(), &uri, is_inherit)?;
            if let Some(prefix) = prefix {
                if is_inherit {
                    self.inherit_prefixes.insert(prefix.clone());
                } else {
                    self.inherit_prefixes.remove(&prefix);
                }
                self.context.namespaces.insert(prefix, uri.clone());
            }
            self.context.default_namespace = if is_inherit {
                self.inherited_ns.clone()
            } else {
                Some(uri)
            };
        }
        Ok(())
    }

    fn grammar(&mut self) -> Result<Grammar, ParseError> {
        self.symbol('{')?;
        let grammar = self.grammar_contents(true)?;
        self.symbol('}')?;
        Ok(grammar)
    }
    fn grammar_contents(&mut self, braces: bool) -> Result<Grammar, ParseError> {
        self.descend()?;
        let mut items = Vec::new();
        while !(matches!(self.peek(), Token::End) || braces && self.peek_symbol('}')) {
            if self.looks_like_standalone_annotation() {
                self.parse_annotation_element(false)?;
                continue;
            }
            let has_annotations = self.peek_symbol('[');
            let _ = self.parse_annotations()?;
            if !has_annotations
                && (matches!(self.peek(), Token::End) || braces && self.peek_symbol('}'))
            {
                break;
            }
            if self.peek_word("div") {
                self.word("div")?;
                self.symbol('{')?;
                let nested = self.grammar_contents(true)?;
                self.symbol('}')?;
                items.push(GrammarItem::Div(nested.items));
                continue;
            }
            if self.peek_word("include") {
                let (href, inherit_namespace) = self.href_and_inherit_namespace("include")?;
                let body = if self.peek_symbol('{') {
                    self.symbol('{')?;
                    let nested = self.grammar_contents(true)?;
                    self.symbol('}')?;
                    nested.items
                } else {
                    Vec::new()
                };
                items.push(GrammarItem::Include {
                    href,
                    inherit_namespace,
                    body,
                    context: self.context.clone(),
                });
                continue;
            }
            let is_start = self.peek_word("start");
            let name = if is_start {
                self.word("start")?;
                "start".to_owned()
            } else {
                self.unprefixed_identifier()?
            };
            let combine = if self.peek_symbol('|') {
                self.symbol('|')?;
                self.symbol('=')?;
                Some(Combine::Choice)
            } else if self.peek_symbol('&') {
                self.symbol('&')?;
                self.symbol('=')?;
                Some(Combine::Interleave)
            } else {
                self.symbol('=')?;
                None
            };
            let body = vec![self.pattern()?];
            if is_start {
                items.push(GrammarItem::Start { combine, body });
            } else {
                items.push(GrammarItem::Define {
                    name,
                    combine,
                    body,
                });
            }
        }
        self.depth -= 1;
        Ok(Grammar {
            context: self.context.clone(),
            items,
        })
    }

    fn top_level_pattern(&mut self) -> Result<Pattern, ParseError> {
        let (pattern, invalid_at_root) = self.pattern_inner(true)?;
        if invalid_at_root {
            return Err(ParseError::new(
                "annotation element is not allowed at the root of a pattern schema",
            ));
        }
        Ok(pattern)
    }

    fn pattern(&mut self) -> Result<Pattern, ParseError> {
        Ok(self.pattern_inner(false)?.0)
    }

    fn pattern_inner(&mut self, top_level: bool) -> Result<(Pattern, bool), ParseError> {
        self.descend()?;
        let parenthesized = self.peek_symbol('(');
        let (mut pattern, mut invalid_at_root) = self.choice(top_level)?;
        // Here and not in `primary`, because `-` must not be mixed with other
        // operators: `string - "a" | "b"` is an error without parentheses.
        if !parenthesized
            && let Pattern::Data { except, .. } = &mut pattern
            && self.peek_symbol('-')
        {
            self.symbol('-')?;
            let (except_primary, _) = self.lead_annotated_primary(false)?;
            *except = Arc::from([except_primary]);
            let had_follow = self.parse_follow_annotations()?;
            invalid_at_root = top_level && had_follow;
        }
        self.depth -= 1;
        Ok((pattern, invalid_at_root))
    }
    fn left_assoc_pattern(
        &mut self,
        separator: char,
        top_level: bool,
        mut parse_one: impl FnMut(&mut Self, bool) -> Result<(Pattern, bool), ParseError>,
        wrap: impl FnOnce(Vec<Pattern>) -> Pattern,
    ) -> Result<(Pattern, bool), ParseError> {
        let first = parse_one(self, top_level)?;
        if !self.peek_symbol(separator) {
            return Ok(first);
        }
        let mut values = vec![first.0];
        while self.peek_symbol(separator) {
            self.symbol(separator)?;
            values.push(parse_one(self, false)?.0);
        }
        Ok((wrap(values), false))
    }
    fn choice(&mut self, top_level: bool) -> Result<(Pattern, bool), ParseError> {
        self.left_assoc_pattern('|', top_level, Self::interleave, |values| {
            Pattern::Choice(values.into())
        })
    }
    fn interleave(&mut self, top_level: bool) -> Result<(Pattern, bool), ParseError> {
        self.left_assoc_pattern('&', top_level, Self::group, |values| {
            Pattern::Interleave(values.into())
        })
    }
    fn group(&mut self, top_level: bool) -> Result<(Pattern, bool), ParseError> {
        self.left_assoc_pattern(',', top_level, Self::postfix, |values| {
            Pattern::Group(values.into())
        })
    }
    fn postfix(&mut self, top_level: bool) -> Result<(Pattern, bool), ParseError> {
        let (mut pattern, mut invalid_at_root) = self.lead_annotated_primary(top_level)?;
        let mut repeated = false;
        // At most one: `repeatedPrimary` repeats a `primary`, not itself.
        pattern = match self.peek() {
            Token::Symbol('?') => {
                self.position += 1;
                repeated = true;
                Pattern::Optional(vec![pattern].into())
            }
            Token::Symbol('*') => {
                self.position += 1;
                repeated = true;
                Pattern::ZeroOrMore(vec![pattern].into())
            }
            Token::Symbol('+') => {
                self.position += 1;
                repeated = true;
                Pattern::OneOrMore(vec![pattern].into())
            }
            _ => pattern,
        };
        if repeated {
            invalid_at_root = false;
        }
        let had_follow = self.parse_follow_annotations()?;
        if top_level && had_follow {
            invalid_at_root = true;
        }
        Ok((pattern, invalid_at_root))
    }
    fn lead_annotated_primary(&mut self, top_level: bool) -> Result<(Pattern, bool), ParseError> {
        let has_elements = self.parse_annotations()?;
        let pattern = self.primary()?;
        let invalid_at_root = top_level && has_elements && matches!(pattern, Pattern::Value { .. });
        Ok((pattern, invalid_at_root))
    }
    fn primary(&mut self) -> Result<Pattern, ParseError> {
        if self.peek_symbol('(') {
            self.symbol('(')?;
            let value = self.pattern()?;
            self.symbol(')')?;
            return Ok(value);
        }
        if self.peek_word("element") || self.peek_word("attribute") {
            let element = self.peek_word("element");
            self.position += 1;
            let name = self.name_class(!element)?;
            self.symbol('{')?;
            let body = vec![self.pattern()?];
            self.symbol('}')?;
            return Ok(if element {
                Pattern::Element {
                    name: name.into(),
                    body: body.into(),
                    context: Arc::new(self.context.clone()),
                }
            } else {
                Pattern::Attribute {
                    name: name.into(),
                    body: body.into(),
                    context: Arc::new(self.context.clone()),
                }
            });
        }
        if self.peek_word("list") || self.peek_word("mixed") {
            let mixed = self.peek_word("mixed");
            self.position += 1;
            self.symbol('{')?;
            let body = vec![self.pattern()?];
            self.symbol('}')?;
            return Ok(if mixed {
                Pattern::Mixed(body.into())
            } else {
                Pattern::List(body.into())
            });
        }
        if self.peek_word("grammar") {
            self.word("grammar")?;
            return Ok(Pattern::Grammar(self.grammar()?));
        }
        if self.peek_word("external") {
            let (href, inherit_namespace) = self.href_and_inherit_namespace("external")?;
            return Ok(Pattern::ExternalRef {
                href,
                inherit_namespace,
                context: self.context.clone(),
            });
        }
        if self.peek_word("parent") {
            self.word("parent")?;
            return Ok(Pattern::ParentRef(self.unprefixed_identifier()?));
        }
        for (word, pattern) in [
            ("empty", Pattern::Empty),
            ("text", Pattern::Text),
            ("notAllowed", Pattern::NotAllowed),
        ] {
            if self.peek_word(word) {
                self.position += 1;
                return Ok(pattern);
            }
        }
        if matches!(self.peek(), Token::String(_)) {
            return Ok(Pattern::Value {
                value: self.string()?,
                datatype: None,
                datatype_library: None,
                namespace: self.context.default_namespace.clone(),
                context: Arc::new(self.context.clone()),
            });
        }
        if matches!(self.peek(), Token::Quoted(_)) {
            return Ok(Pattern::Ref(self.identifier()?));
        }
        let name = self.identifier()?;
        if matches!(self.peek(), Token::String(_)) {
            let value = self.string()?;
            let (datatype, datatype_library) = self.datatype_parts(name)?;
            if datatype_library.as_deref() == Some(XSD_DATATYPE_LIBRARY)
                && matches!(datatype.as_str(), "QName" | "NOTATION")
                && let Some((prefix, _)) = value.trim_ascii().split_once(':')
                && !self.context.namespaces.contains_key(prefix)
            {
                return Err(ParseError::new(format!(
                    "undeclared namespace prefix `{prefix}` in `{datatype}` value `{value}`"
                )));
            }
            return Ok(Pattern::Value {
                value,
                datatype: Some(datatype),
                datatype_library,
                namespace: self.context.default_namespace.clone(),
                context: Arc::new(self.context.clone()),
            });
        }
        if self.peek_symbol('{') {
            self.symbol('{')?;
            let mut params = Vec::new();
            while !self.peek_symbol('}') {
                let _ = self.parse_annotations()?;
                let param = self.ncname_or_keyword()?;
                self.symbol('=')?;
                let value = self.string()?;
                let _ = self.parse_follow_annotations()?;
                params.push(Param {
                    name: param,
                    value,
                    context: self.context.clone(),
                });
            }
            self.symbol('}')?;
            let (datatype, datatype_library) = self.datatype_parts(name)?;
            return Ok(Pattern::Data {
                datatype,
                datatype_library,
                params,
                except: Arc::from([]),
                context: Arc::new(self.context.clone()),
            });
        }
        if name.contains(':') {
            let (datatype, datatype_library) = self.datatype_parts(name)?;
            return Ok(self.simple_data(datatype, datatype_library));
        }
        if name == "string" || name == "token" {
            return Ok(self.simple_data(name, Some(String::new())));
        }
        if is_rnc_keyword(&name) {
            return Err(ParseError::new(format!(
                "unexpected keyword `{name}` in pattern position"
            )));
        }
        Ok(Pattern::Ref(name))
    }
    /// A `Pattern::Data` with no `param`/`except` children — the bare
    /// `datatype`-name and `string`/`token`-literal forms.
    fn simple_data(&self, datatype: String, datatype_library: Option<String>) -> Pattern {
        Pattern::Data {
            datatype,
            datatype_library,
            params: Vec::new(),
            except: Arc::from([]),
            context: Arc::new(self.context.clone()),
        }
    }
    /// `is_attribute` is only relevant to unprefixed plain names (not
    /// wildcards): per the Compact Syntax spec, `default namespace`
    /// applies to unprefixed *element* names but never to attribute
    /// names, which always get the empty (no) namespace unless explicitly
    /// prefixed. It propagates into `except` name classes too, since
    /// those still denote possible attribute names in that position.
    fn name_class(&mut self, is_attribute: bool) -> Result<NameClass, ParseError> {
        self.descend()?;
        let (first, had_except) = self.name_class_atom(is_attribute, true)?;
        let class = if self.peek_symbol('|') {
            if had_except {
                self.depth -= 1;
                return Err(ParseError::new(
                    "cannot mix `-` and `|` in a name class without parentheses",
                ));
            }
            let mut values = vec![first];
            while self.peek_symbol('|') {
                self.symbol('|')?;
                let (next, _) = self.name_class_atom(is_attribute, false)?;
                values.push(next);
            }
            NameClass::Choice(values)
        } else {
            first
        };
        let _ = self.parse_follow_annotations()?;
        self.depth -= 1;
        Ok(class)
    }
    fn name_class_atom(
        &mut self,
        is_attribute: bool,
        allow_except: bool,
    ) -> Result<(NameClass, bool), ParseError> {
        let _ = self.parse_annotations()?;
        let base = if self.peek_symbol('(') {
            self.symbol('(')?;
            let inner = self.name_class(is_attribute)?;
            self.symbol(')')?;
            let _ = self.parse_follow_annotations()?;
            return Ok((inner, false));
        } else if self.peek_symbol('*') {
            self.symbol('*')?;
            NameClass::Any {
                except: Vec::new(),
                context: self.context.clone(),
            }
        } else if let Some(prefix) = self.take_ns_wildcard_prefix() {
            self.symbol('*')?;
            let namespace = self.resolve_namespace_prefix(&prefix)?;
            NameClass::Namespace {
                namespace: Some(namespace),
                except: Vec::new(),
                context: self.context.clone(),
            }
        } else {
            let lexical = self.identifier()?;
            let (lexical, namespace) = self.resolve_compact_name(lexical, is_attribute)?;
            NameClass::Name {
                lexical,
                namespace,
                context: self.context.clone(),
            }
        };
        let (result, had_except) = if self.peek_symbol('-') {
            if !allow_except {
                return Err(ParseError::new(
                    "cannot mix `-` and `|` in a name class without parentheses",
                ));
            }
            self.symbol('-')?;
            self.descend()?;
            let (except, _) = self.name_class_atom(is_attribute, true)?;
            self.depth -= 1;
            let result = match base {
                NameClass::Any { context, .. } => NameClass::Any {
                    except: vec![except],
                    context,
                },
                NameClass::Namespace {
                    namespace, context, ..
                } => NameClass::Namespace {
                    namespace,
                    except: vec![except],
                    context,
                },
                _ => return Err(ParseError::new("only wildcard name classes may use except")),
            };
            (result, true)
        } else {
            (base, false)
        };
        let _ = self.parse_follow_annotations()?;
        Ok((result, had_except))
    }
    /// Resolves a namespace prefix (from `prefix:*` or `prefix:local`)
    /// against the schema's `namespace`/`datatypes` declarations, or
    /// fails with a clear error if it was never declared.
    fn resolve_namespace_prefix(&self, prefix: &str) -> Result<String, ParseError> {
        resolve_namespace(&self.context.namespaces, prefix, "unknown namespace prefix")
    }
    /// Resolves a plain (non-wildcard) element/attribute name: `prefix:local`
    /// resolves `prefix` against the schema's `namespace` declarations
    /// (an unknown prefix is a parse error); an unprefixed name gets the
    /// declared `default namespace` for an element, or always the empty
    /// (no) namespace for an attribute — see [`Self::name_class`]'s docs.
    fn resolve_compact_name(
        &self,
        lexical: String,
        is_attribute: bool,
    ) -> Result<(String, Option<String>), ParseError> {
        match lexical.split_once(':') {
            Some((prefix, local)) => {
                let namespace = self.resolve_namespace_prefix(prefix)?;
                Ok((local.to_owned(), Some(namespace)))
            }
            None => {
                let namespace = if is_attribute {
                    Some(String::new())
                } else {
                    self.context.default_namespace.clone()
                };
                Ok((lexical, namespace))
            }
        }
    }
    fn inherit_namespace(&mut self) -> Result<Option<String>, ParseError> {
        if !self.peek_word("inherit") {
            return Ok(None);
        }
        self.word("inherit")?;
        self.symbol('=')?;
        let prefix = self.ncname_or_keyword()?;
        resolve_namespace(
            &self.context.namespaces,
            &prefix,
            "unknown inherited namespace prefix",
        )
        .map(Some)
    }
    /// `word` followed by a string literal `href` and an optional `inherit
    /// = prefix` — the pairing both `external`'s and `include`'s syntax
    /// share. Without the clause the referenced file inherits this file's
    /// `default namespace`.
    fn href_and_inherit_namespace(
        &mut self,
        word: &str,
    ) -> Result<(String, Option<String>), ParseError> {
        self.word(word)?;
        let href = self.string()?;
        let inherit_namespace = self
            .inherit_namespace()?
            .or_else(|| self.context.default_namespace.clone());
        Ok((href, inherit_namespace))
    }
    fn datatype_parts(&self, name: String) -> Result<(String, Option<String>), ParseError> {
        match name.split_once(':') {
            Some((prefix, local)) => {
                let uri = resolve_namespace(&self.datatypes, prefix, "unknown datatype prefix")?;
                Ok((local.to_owned(), Some(uri)))
            }
            None if name == "string" || name == "token" => Ok((name, Some(String::new()))),
            None => Err(ParseError::new(format!(
                "unknown unprefixed datatype `{name}`"
            ))),
        }
    }
    fn resolve_annotation_prefix(&self, prefix: &str) -> Result<String, ParseError> {
        if self.inherit_prefixes.contains(prefix) {
            return Err(ParseError::new(format!(
                "annotation prefix `{prefix}` cannot be bound to `inherit`"
            )));
        }
        let uri = resolve_namespace(
            &self.context.namespaces,
            prefix,
            "unknown annotation namespace prefix",
        )?;
        if uri == "inherit" {
            return Err(ParseError::new(format!(
                "annotation prefix `{prefix}` cannot use `inherit`"
            )));
        }
        Ok(uri)
    }
    fn parse_annotations(&mut self) -> Result<bool, ParseError> {
        if !self.peek_symbol('[') {
            return Ok(false);
        }
        self.symbol('[')?;
        let mut seen_attrs = BTreeSet::new();
        let mut seen_elements = false;
        while !self.peek_symbol(']') {
            if !self.peek_identifier() {
                return Err(ParseError::new(
                    "expected annotation attribute or element inside `[ ... ]`",
                ));
            }
            match self.tokens.get(self.position + 1) {
                Some(Token::Symbol('=')) => {
                    if seen_elements {
                        return Err(ParseError::new(
                            "annotation attribute cannot follow an annotation element",
                        ));
                    }
                    let name = self.identifier()?;
                    let Some((prefix, local)) = name.split_once(':') else {
                        return Err(ParseError::new(
                            "foreign annotation attribute must have a namespace prefix",
                        ));
                    };
                    let uri = self.resolve_annotation_prefix(prefix)?;
                    if uri.is_empty() || uri == RNG_NAMESPACE || is_xmlns_uri(&uri) {
                        return Err(ParseError::new(format!(
                            "annotation attribute `{name}` uses a disallowed namespace `{uri}`"
                        )));
                    }
                    if !seen_attrs.insert((uri, local.to_owned())) {
                        return Err(ParseError::new(format!(
                            "duplicate annotation attribute `{name}`"
                        )));
                    }
                    self.symbol('=')?;
                    let _ = self.string()?;
                }
                Some(Token::Symbol('[')) => {
                    seen_elements = true;
                    self.parse_annotation_element(false)?;
                }
                _ => {
                    return Err(ParseError::new(
                        "expected `=` or `[` after name in annotation",
                    ));
                }
            }
        }
        self.symbol(']')?;
        Ok(seen_elements)
    }
    fn parse_annotation_element(&mut self, nested: bool) -> Result<(), ParseError> {
        self.descend()?;
        let elem_name = self.identifier()?;
        if let Some((prefix, _)) = elem_name.split_once(':') {
            let uri = self.resolve_annotation_prefix(prefix)?;
            if is_xmlns_uri(&uri) || (!nested && uri == RNG_NAMESPACE) {
                return Err(ParseError::new(format!(
                    "annotation element `{elem_name}` uses a disallowed namespace `{uri}`"
                )));
            }
        }
        self.symbol('[')?;
        let mut seen_attrs = BTreeSet::new();
        let mut seen_content = false;
        while !self.peek_symbol(']') {
            if matches!(self.peek(), Token::String(_)) {
                seen_content = true;
                let _ = self.string()?;
            } else if self.peek_identifier() {
                match self.tokens.get(self.position + 1) {
                    Some(Token::Symbol('=')) => {
                        if seen_content {
                            return Err(ParseError::new(
                                "annotation attribute cannot follow child elements or text",
                            ));
                        }
                        let attr_name = self.identifier()?;
                        let (uri, local) = match attr_name.split_once(':') {
                            Some((prefix, local)) => {
                                let uri = self.resolve_annotation_prefix(prefix)?;
                                if is_xmlns_uri(&uri) {
                                    return Err(ParseError::new(format!(
                                        "annotation attribute `{attr_name}` cannot use the `xmlns` namespace"
                                    )));
                                }
                                (uri, local.to_owned())
                            }
                            None => {
                                if attr_name == "xmlns" {
                                    return Err(ParseError::new(
                                        "annotation attribute cannot be `xmlns`",
                                    ));
                                }
                                (String::new(), attr_name.clone())
                            }
                        };
                        if !seen_attrs.insert((uri, local)) {
                            return Err(ParseError::new(format!(
                                "duplicate annotation attribute `{attr_name}`"
                            )));
                        }
                        self.symbol('=')?;
                        let _ = self.string()?;
                    }
                    Some(Token::Symbol('[')) => {
                        seen_content = true;
                        self.parse_annotation_element(true)?;
                    }
                    _ => {
                        return Err(ParseError::new("expected `=` or `[` in annotation element"));
                    }
                }
            } else {
                return Err(ParseError::new("unexpected token in annotation element"));
            }
        }
        self.symbol(']')?;
        self.depth -= 1;
        Ok(())
    }
    fn peek_follow_annotation(&self) -> bool {
        matches!(self.peek(), Token::FollowAnnotation)
    }
    fn parse_follow_annotations(&mut self) -> Result<bool, ParseError> {
        let mut any = false;
        while self.peek_follow_annotation() {
            self.position += 1;
            self.parse_annotation_element(false)?;
            any = true;
        }
        Ok(any)
    }
    /// Whether the current position is a *foreign element annotation*
    /// used as its own standalone statement — `foreignElementNameNotKeyword "["
    /// ... "]"` (RNC §5), e.g. `a:documentation [ "..." ]` or `foo []` — as
    /// opposed to a `name = pattern`/`name |= pattern`/`name &= pattern`
    /// definition.
    fn looks_like_standalone_annotation(&self) -> bool {
        let is_non_keyword_name = match self.peek() {
            Token::Word(word) => {
                !word.ends_with(':') && (word.contains(':') || !is_rnc_keyword(word))
            }
            Token::Quoted(_) => true,
            _ => false,
        };
        is_non_keyword_name
            && matches!(self.tokens.get(self.position + 1), Some(Token::Symbol('[')))
    }
    fn peek(&self) -> &Token {
        self.tokens.get(self.position).unwrap_or(&Token::End)
    }
    fn peek_word(&self, word: &str) -> bool {
        matches!(self.peek(), Token::Word(value) if value == word)
    }
    fn peek_symbol(&self, symbol: char) -> bool {
        matches!(self.peek(), Token::Symbol(value) if *value == symbol)
    }
    /// Advances past the current token if `matched`, else fails with
    /// `` expected `description` `` — shared by `word` and `symbol`.
    fn expect(&mut self, matched: bool, description: impl fmt::Display) -> Result<(), ParseError> {
        if matched {
            self.position += 1;
            Ok(())
        } else {
            Err(ParseError::new(format!("expected `{description}`")))
        }
    }
    fn word(&mut self, word: &str) -> Result<(), ParseError> {
        self.expect(self.peek_word(word), word)
    }
    fn symbol(&mut self, symbol: char) -> Result<(), ParseError> {
        self.expect(self.peek_symbol(symbol), symbol)
    }
    /// Advances past and returns the current token's payload if `extract`
    /// matches it, else fails with `` expected <description> `` — shared by
    /// `identifier` and `string_segment`.
    fn expect_token(
        &mut self,
        extract: impl FnOnce(&Token) -> Option<String>,
        description: &str,
    ) -> Result<String, ParseError> {
        match extract(self.peek()) {
            Some(value) => {
                self.position += 1;
                Ok(value)
            }
            None => Err(ParseError::new(format!("expected {description}"))),
        }
    }
    fn peek_identifier(&self) -> bool {
        matches!(
            self.peek(),
            Token::Word(value) if !value.ends_with(':')
        ) || matches!(self.peek(), Token::Quoted(_))
    }
    fn take_ns_wildcard_prefix(&mut self) -> Option<String> {
        if let Token::Word(value) = self.peek()
            && let Some(prefix) = value.strip_suffix(':')
            && matches!(self.tokens.get(self.position + 1), Some(Token::Symbol('*')))
        {
            let prefix = prefix.to_owned();
            self.position += 1;
            Some(prefix)
        } else {
            None
        }
    }
    fn identifier(&mut self) -> Result<String, ParseError> {
        self.expect_token(
            |token| match token {
                Token::Word(value) if !value.ends_with(':') => Some(value.clone()),
                Token::Quoted(value) => Some(value.clone()),
                _ => None,
            },
            "identifier",
        )
    }
    fn ncname_or_keyword(&mut self) -> Result<String, ParseError> {
        self.expect_token(
            |token| match token {
                Token::Word(value) if !value.contains(':') => Some(value.clone()),
                Token::Quoted(value) => Some(value.clone()),
                _ => None,
            },
            "NCName",
        )
    }
    fn unprefixed_identifier(&mut self) -> Result<String, ParseError> {
        self.expect_token(
            |token| match token {
                Token::Word(value) if !value.contains(':') && !is_rnc_keyword(value) => {
                    Some(value.clone())
                }
                Token::Quoted(value) => Some(value.clone()),
                _ => None,
            },
            "identifier",
        )
    }
    /// `literal ::= literalSegment ("~" literalSegment)*`, joined.
    fn string(&mut self) -> Result<String, ParseError> {
        let mut value = self.string_segment()?;
        while self.peek_symbol('~') {
            self.symbol('~')?;
            value.push_str(&self.string_segment()?);
        }
        Ok(value)
    }
    fn string_segment(&mut self) -> Result<String, ParseError> {
        self.expect_token(
            |token| match token {
                Token::String(value) => Some(value.clone()),
                _ => None,
            },
            "string literal",
        )
    }
    fn end(&self) -> Result<(), ParseError> {
        if matches!(self.peek(), Token::End) {
            Ok(())
        } else {
            Err(ParseError::new("unexpected trailing compact syntax"))
        }
    }
    fn looks_like_definition(&self) -> bool {
        let is_define_name = match self.peek() {
            Token::Word(word) => !word.contains(':') && !is_rnc_keyword(word),
            Token::Quoted(_) => true,
            _ => false,
        };
        is_define_name
            && matches!(
                self.tokens.get(self.position + 1),
                Some(Token::Symbol('=')) | Some(Token::Symbol('|')) | Some(Token::Symbol('&'))
            )
    }
}

/// Sentinel representing a raw unescaped newline (after `\r\n` / `\r` / `\n`
/// normalization, before `\x{...}` expansion) per RNC §2.3–§2.4. Raw NUL is
/// illegal in XML 1.0 and rejected up front, so `'\0'` is unambiguous.
const NEWLINE_SENTINEL: char = '\0';

fn is_xml_char(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

fn is_rnc_whitespace(c: char) -> bool {
    matches!(c, NEWLINE_SENTINEL | ' ' | '\t' | '\n')
}

#[derive(Clone, Debug)]
enum Token {
    Word(String),
    /// `\name` (`quotedIdentifier` in the compact syntax), without its
    /// backslash: always an identifier, never a keyword.
    Quoted(String),
    String(String),
    Symbol(char),
    FollowAnnotation,
    End,
    Error(String),
}

fn lex(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            whitespace if is_rnc_whitespace(whitespace) => {}
            '#' => {
                while matches!(chars.peek(), Some(value) if *value != NEWLINE_SENTINEL) {
                    chars.next();
                }
            }
            quote @ ('"' | '\'') => {
                let mut delimiter = String::from(quote);
                while delimiter.len() < 3
                    && let Some(next) = chars.next_if_eq(&quote)
                {
                    delimiter.push(next);
                }
                let mut value = String::new();
                // Two quotes are the empty string, already complete.
                if delimiter.len() == 1 {
                    loop {
                        let next = chars.next().ok_or("unterminated string literal")?;
                        if next == NEWLINE_SENTINEL {
                            return Err("unescaped newline in string literal".into());
                        }
                        if next == quote {
                            break;
                        }
                        value.push(next);
                    }
                } else if delimiter.len() == 3 {
                    while !value.ends_with(&delimiter) {
                        let next = chars.next().ok_or("unterminated string literal")?;
                        value.push(if next == NEWLINE_SENTINEL { '\n' } else { next });
                    }
                    value.truncate(value.len() - delimiter.len());
                }
                tokens.push(Token::String(value));
            }
            '>' => {
                if chars.next_if_eq(&'>').is_some() {
                    tokens.push(Token::FollowAnnotation);
                } else {
                    return Err("unexpected `>` in compact syntax".into());
                }
            }
            '{' | '}' | '(' | ')' | '[' | ']' | ',' | '|' | '&' | '?' | '*' | '+' | '-' | '='
            | '~' => tokens.push(Token::Symbol(character)),
            _ => {
                let mut value = String::from(character);
                while matches!(chars.peek(), Some(next) if !is_rnc_whitespace(*next) && !"{}()[],|&?*+=~\"'#>".contains(*next))
                {
                    value.push(chars.next().unwrap());
                }
                tokens.push(match value.strip_prefix('\\') {
                    Some(name) if is_valid_ncname(name) => Token::Quoted(name.to_owned()),
                    Some(name) => {
                        return Err(format!("expected a name after `\\`, found `{name}`"));
                    }
                    None => {
                        let valid_word = if let Some((prefix, local)) = value.split_once(':') {
                            is_valid_ncname(prefix)
                                && (is_valid_ncname(local)
                                    || (local.is_empty() && chars.peek() == Some(&'*')))
                        } else {
                            is_valid_ncname(&value)
                        };
                        if !valid_word {
                            return Err(format!("invalid identifier `{value}` in compact syntax"));
                        }
                        Token::Word(value)
                    }
                });
            }
        }
    }
    tokens.push(Token::End);
    Ok(tokens)
}

/// RNC §2.3–§2.4 character stream preparation:
/// 1. Validates every raw character against XML 1.0 `Char` and normalizes raw
///    `\r\n`, `\r`, and `\n` to [`NEWLINE_SENTINEL`].
/// 2. Expands `\x+{HEX}` escapes, checking that each decoded scalar is also a
///    valid XML 1.0 `Char` (leaving `\x{A}` as `'\n'` and `\x{D}` as `'\r'`,
///    distinct from raw newlines).
fn prepare_compact_input(input: &str) -> Result<String, String> {
    let mut normalized = String::with_capacity(input.len());
    let mut raw = input.chars().peekable();
    while let Some(c) = raw.next() {
        if !is_xml_char(c) {
            return Err("invalid XML character in compact syntax".into());
        }
        match c {
            '\r' => {
                raw.next_if_eq(&'\n');
                normalized.push(NEWLINE_SENTINEL);
            }
            '\n' => normalized.push(NEWLINE_SENTINEL),
            other => normalized.push(other),
        }
    }
    decode_unicode_escapes(&normalized)
}

/// Replaces each escape `\x{…}` by its character (section 2.4). Several `x`
/// mean the same as one. Without the `{` it is no escape but a quoted name
/// such as `\xfoo`, or text in a string.
fn decode_unicode_escapes(input: &str) -> Result<String, String> {
    let mut output = String::new();
    let mut chars = input.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        let mut opening = String::from(character);
        while let Some(x) = chars.next_if_eq(&'x') {
            opening.push(x);
        }
        if opening.len() == 1 || chars.next_if_eq(&'{').is_none() {
            output.push_str(&opening);
            continue;
        }
        let mut hexadecimal = String::new();
        loop {
            match chars.next() {
                Some('}') => break,
                Some(value) if value.is_ascii_hexdigit() => hexadecimal.push(value),
                _ => return Err("invalid Unicode escape in compact syntax".into()),
            }
        }
        let scalar = u32::from_str_radix(&hexadecimal, 16)
            .map_err(|_| "invalid Unicode escape in compact syntax")?;
        let decoded =
            char::from_u32(scalar).ok_or("invalid Unicode scalar value in compact syntax")?;
        if !is_xml_char(decoded) {
            return Err("invalid XML character in Unicode escape".into());
        }
        output.push(decoded);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SchemaSyntax;

    fn source(text: &str, syntax: SchemaSyntax) -> SchemaSource {
        SchemaSource::new(text, "memory:/schema.rng", syntax)
    }

    #[test]
    fn parses_equivalent_simple_schemas() {
        let compact = parse(&source(
            "element book { attribute id { text }, element title { text } }",
            SchemaSyntax::Compact,
        ))
        .expect("compact schema parses");
        let xml = parse(&source(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" name="book"><attribute name="id"><text/></attribute><element name="title"><text/></element></element>"#,
            SchemaSyntax::Xml,
        ))
        .expect("XML schema parses");
        assert!(matches!(
            compact.root,
            Root::Pattern(Pattern::Element { .. })
        ));
        assert!(matches!(xml.root, Root::Pattern(Pattern::Element { .. })));
    }

    #[test]
    fn compact_parser_supports_declarations_and_grammar_content() {
        let document = parse(&source(
            "# comment\nnamespace h = \"urn:html\"\nstart = element h:html { text }\nitem |= element item { empty }",
            SchemaSyntax::Compact,
        ))
        .expect("compact grammar parses");
        let Root::Grammar(grammar) = document.root else {
            panic!("expected grammar")
        };
        assert_eq!(grammar.items.len(), 2);
        assert!(matches!(
            grammar.items[1],
            GrammarItem::Define {
                combine: Some(Combine::Choice),
                ..
            }
        ));
    }

    #[test]
    fn compact_parser_supports_annotations_datatypes_and_inheritance() {
        let document = parse(&source(
            r#"namespace a = "urn:annotations"
               namespace h = "urn:html"
               datatypes x = "urn:types"
               [ a:documentation [ "example" ] ]
               include "base.rnc" inherit = h {
                 start = element h:root { x:number { min = "1" } - x:number "0" }
               }"#,
            SchemaSyntax::Compact,
        ))
        .expect("compact schema parses");
        let Root::Grammar(grammar) = document.root else {
            panic!("expected grammar")
        };
        assert!(matches!(
            grammar.items[0],
            GrammarItem::Include {
                inherit_namespace: Some(_),
                ..
            }
        ));
    }

    /// `\name` is the name `name`, not a name with a backslash, and never a
    /// keyword. Before, the backslash stayed in the name: `element \list`
    /// (MathML 3's `mathml3-content.rnc`) matched no document, and a
    /// `\start` definition was a pattern nobody could reference as `start`.
    #[test]
    fn compact_parser_reads_quoted_identifiers() {
        let parsed = |text: &str| parse(&source(text, SchemaSyntax::Compact));
        for (quoted, plain) in [
            (
                "start = a\na = element \\list { attribute \\text { text } }",
                "start = a\na = element list { attribute text { text } }",
            ),
            (
                "start = \\a\n\\a = element b { empty }",
                "start = a\na = element b { empty }",
            ),
            (
                "start = \\a\na = element b { empty }\n\\a |= element c { empty }",
                "start = a\na = element b { empty }\na |= element c { empty }",
            ),
        ] {
            assert_eq!(parsed(quoted).unwrap(), parsed(plain).unwrap(), "{quoted}");
        }
        let Root::Grammar(grammar) = parsed("start = \\start\n\\start = \\empty\n\\empty = empty")
            .unwrap()
            .root
        else {
            panic!("expected a grammar")
        };
        assert!(matches!(
            &grammar.items[..],
            [
                GrammarItem::Start { .. },
                GrammarItem::Define { name: start, .. },
                GrammarItem::Define { name: empty, .. },
            ] if start == "start" && empty == "empty"
        ));
        for invalid in ["\\ a", "\\", "\\m:a", "\\1"] {
            let text =
                format!("namespace m = \"urn:m\"\nstart = {invalid}\na = element a {{ empty }}");
            assert!(parsed(&text).is_err(), "{invalid}");
        }
    }

    #[test]
    fn compact_parser_decodes_unicode_escapes() {
        let parse = |text: &str| parse(&source(text, SchemaSyntax::Compact));
        for (literal, expected) in [
            (r"\x{66}oo", "foo"),
            (r"\xxx{66}oo", "foo"),
            (r"\x{5C}x{66}", r"\x{66}"),
            (r"\x \xx \{66} \", r"\x \xx \{66} \"),
        ] {
            let root = parse(&format!("\"{literal}\"")).unwrap().root;
            assert!(
                matches!(&root, Root::Pattern(Pattern::Value { value, .. }) if value == expected),
                "{root:?}"
            );
        }
        for (name, expected) in [(r"\x", "x"), (r"\xx\x{66}oo", "xxfoo")] {
            let quoted = parse(&format!("element {name} {{ empty }}")).unwrap().root;
            let plain = parse(&format!("element {expected} {{ empty }}"))
                .unwrap()
                .root;
            assert_eq!(quoted, plain);
        }
        for invalid in [r"\x{", r"\xx{}", r"\x{zz}", r"\x{D800}"] {
            assert!(parse(&format!("\"{invalid}\"")).is_err(), "{invalid}");
        }
    }

    /// Regression for a bug found via `html-conform`'s SVG 1.1/MathML 3
    /// schema vendoring: a *standalone* foreign element annotation (RNC
    /// Annex C.2, e.g. MathML's own `a:documentation [ "..." ~ "..." ]`)
    /// used as its own statement inside a `grammar { ... }` body —
    /// distinct from the already-supported leading `[ ... ]` form before
    /// a component.
    #[test]
    fn compact_parser_accepts_standalone_foreign_element_annotation_in_grammar_body() {
        let document = parse(&source(
            r#"namespace a = "urn:annotations"
               grammar {
                 a:documentation [ "doc" ~ "more" ]
                 start = element foo { empty }
               }"#,
            SchemaSyntax::Compact,
        ))
        .expect("standalone foreign element annotation parses");
        let Root::Grammar(grammar) = document.root else {
            panic!("expected grammar")
        };
        // The annotation contributes no item — just the `start`.
        assert_eq!(grammar.items.len(), 1);
    }

    /// Regression for the same class of bug: a leading `[ ... ]`
    /// annotation directly on a pattern particle *inside* a `,`-group
    /// (not just before a top-level component) — e.g. SVG's
    /// `[ a:defaultValue = "..." ] attribute foo { text }?, attribute bar
    /// { text }?`.
    #[test]
    fn compact_parser_accepts_leading_annotation_on_a_group_member() {
        parse(&source(
            r#"namespace a = "urn:annotations"
               element foo {
                 attribute a { text }?,
                 [ a:defaultValue = "x" ]
                 attribute b { text }?
               }"#,
            SchemaSyntax::Compact,
        ))
        .expect("leading annotation on a group member parses");
    }

    /// Regression: RNC allows single- *or* double-quoted string literals
    /// (no in-string escaping needed for the other quote character —
    /// write it in the other quote style instead). Confirmed via
    /// `html-conform`'s vendored MathML `length` datatype's regex
    /// `pattern` facet, which uses the single-quoted form.
    #[test]
    fn compact_parser_accepts_single_quoted_strings() {
        let document = parse(&source(
            r#"element foo { attribute a { 'she said "hi"' } }"#,
            SchemaSyntax::Compact,
        ))
        .expect("single-quoted string containing literal double quotes parses");
        let Root::Pattern(Pattern::Element { body, .. }) = document.root else {
            panic!("expected element pattern")
        };
        let Pattern::Attribute {
            body: attr_body, ..
        } = &body[0]
        else {
            panic!("expected attribute pattern")
        };
        let Pattern::Value { value, .. } = &attr_body[0] else {
            panic!("expected value pattern")
        };
        assert_eq!(value, r#"she said "hi""#);
    }

    /// Regression: RNC's only string escape is `\x{XXXX}` (fully consumed
    /// by `decode_unicode_escapes` before this lexer ever runs) — any
    /// other backslash reaching a string literal is ordinary content and
    /// must survive verbatim, not have itself silently dropped.
    #[test]
    fn compact_parser_preserves_literal_backslashes_in_strings() {
        let document = parse(&source(
            r#"element foo { attribute pattern { "\s*\d+" } }"#,
            SchemaSyntax::Compact,
        ))
        .expect("string with raw backslashes parses");
        let Root::Pattern(Pattern::Element { body, .. }) = document.root else {
            panic!("expected element pattern")
        };
        let Pattern::Attribute {
            body: attr_body, ..
        } = &body[0]
        else {
            panic!("expected attribute pattern")
        };
        let Pattern::Value { value, .. } = &attr_body[0] else {
            panic!("expected value pattern")
        };
        assert_eq!(value, "\\s*\\d+");
    }

    #[test]
    fn compact_parser_resolves_prefixed_element_and_attribute_names() {
        let document = parse(&source(
            "namespace h = \"urn:html\"\n\
             element h:foo { attribute h:bar { text } }",
            SchemaSyntax::Compact,
        ))
        .expect("compact schema parses");
        let Root::Pattern(Pattern::Element { name, body, .. }) = document.root else {
            panic!("expected an element pattern");
        };
        let NameClass::Name {
            lexical, namespace, ..
        } = &*name
        else {
            panic!("expected a plain name class");
        };
        assert_eq!(lexical, "foo");
        assert_eq!(namespace.as_deref(), Some("urn:html"));
        let Pattern::Attribute {
            name: attr_name, ..
        } = &body[0]
        else {
            panic!("expected an attribute pattern");
        };
        let NameClass::Name {
            lexical, namespace, ..
        } = &**attr_name
        else {
            panic!("expected a plain name class");
        };
        assert_eq!(lexical, "bar");
        assert_eq!(namespace.as_deref(), Some("urn:html"));
    }

    /// §4.2 trims XML's whitespace from names, and the compact syntax
    /// separates tokens by it. A no-break space is neither.
    #[test]
    fn a_no_break_space_is_not_whitespace_in_a_schema() {
        const RNG: &str = "xmlns=\"http://relaxng.org/ns/structure/1.0\"";
        for (space, valid) in [(" ", true), ("\n", true), ("\u{a0}", false)] {
            for (text, syntax) in [
                (
                    format!("<element {RNG} name=\"{space}a\"><empty/></element>"),
                    SchemaSyntax::Xml,
                ),
                (
                    format!("<element {RNG}><name>{space}a</name><empty/></element>"),
                    SchemaSyntax::Xml,
                ),
                (
                    format!("element{space}a {{ empty }}"),
                    SchemaSyntax::Compact,
                ),
            ] {
                assert_eq!(parse(&source(&text, syntax)).is_ok(), valid, "{text:?}");
            }
        }
    }

    #[test]
    fn compact_parser_applies_default_namespace_to_unprefixed_elements_but_not_attributes() {
        let document = parse(&source(
            "default namespace = \"urn:html\"\n\
             element foo { attribute bar { text } }",
            SchemaSyntax::Compact,
        ))
        .expect("compact schema parses");
        let Root::Pattern(Pattern::Element { name, body, .. }) = document.root else {
            panic!("expected an element pattern");
        };
        let NameClass::Name { namespace, .. } = &*name else {
            panic!("expected a plain name class");
        };
        // §4.8/the Compact Syntax spec's equivalent: `default namespace`
        // applies to unprefixed *element* names...
        assert_eq!(namespace.as_deref(), Some("urn:html"));
        let Pattern::Attribute {
            name: attr_name, ..
        } = &body[0]
        else {
            panic!("expected an attribute pattern");
        };
        let NameClass::Name { namespace, .. } = &**attr_name else {
            panic!("expected a plain name class");
        };
        // ...but never to unprefixed *attribute* names, which always get
        // no namespace regardless of any declared default.
        assert_eq!(namespace.as_deref(), Some(""));
    }

    /// Regression: `default namespace PREFIX = "URI"` (RNC §4.15) must
    /// also register `PREFIX` as an explicit, usable prefix for the same
    /// URI — not just set the default namespace and discard the prefix.
    /// Found via `html-conform`'s vendored `mathml3-common.rnc`
    /// (`default namespace m = "..."`, later `m:something`).
    #[test]
    fn compact_parser_registers_the_prefix_from_default_namespace_with_prefix() {
        let document = parse(&source(
            "default namespace m = \"urn:math\"\n\
             element m:foo { empty }",
            SchemaSyntax::Compact,
        ))
        .expect("explicit use of the default-namespace's own prefix parses");
        let Root::Pattern(Pattern::Element { name, .. }) = document.root else {
            panic!("expected an element pattern");
        };
        let NameClass::Name { namespace, .. } = &*name else {
            panic!("expected a plain name class");
        };
        assert_eq!(namespace.as_deref(), Some("urn:math"));
    }

    #[test]
    fn compact_parser_rejects_an_unknown_namespace_prefix() {
        let error = parse(&source(
            "start = element unknown:foo { empty }",
            SchemaSyntax::Compact,
        ))
        .expect_err("undeclared prefix must be a parse error");
        assert!(error.to_string().contains("unknown"));
    }

    #[test]
    fn compact_parser_allows_hyphens_inside_identifiers() {
        // `-` is a valid NCName character and must be consumed as part of
        // a longest-match identifier when adjacent to other identifier
        // characters, not split off as the `except` operator (real-world
        // schemas commonly use hyphenated names, e.g. `browsing-context`).
        let document = parse(&source(
            "browsing-context = empty\nstart = browsing-context",
            SchemaSyntax::Compact,
        ))
        .expect("hyphenated identifiers parse");
        assert!(matches!(document.root, Root::Grammar(_)));
    }

    #[test]
    fn compact_parser_reads_triple_quoted_strings() {
        let parse = |literal: &str| parse(&source(literal, SchemaSyntax::Compact));
        for quote in ["\"", "'"] {
            let delimiter = quote.repeat(3);
            for content in ["", "\"a\" 'b'\n\"\"c\"\" ''d''."] {
                let root = parse(&format!("{delimiter}{content}{delimiter}"))
                    .unwrap()
                    .root;
                assert!(
                    matches!(&root, Root::Pattern(Pattern::Value { value, .. }) if value == content),
                    "{root:?}"
                );
            }
            // The first three quotes end the string, so the last one is left over.
            assert!(parse(&format!("{delimiter}a{quote}{delimiter}")).is_err());
            assert!(parse(&format!("{delimiter}a")).is_err());
        }
    }

    #[test]
    fn compact_parser_joins_literal_segments() {
        let schema = r#"namespace eg = "urn:"~"eg" element eg:a { "it's" ~ ' "x"' ~ "" }"#;
        let document = parse(&source(schema, SchemaSyntax::Compact)).unwrap();
        let Root::Pattern(Pattern::Element { name, body, .. }) = document.root else {
            panic!("expected an element pattern");
        };
        assert!(
            matches!(&*name, NameClass::Name { namespace: Some(ns), .. } if ns == "urn:eg"),
            "{name:?}"
        );
        assert!(
            matches!(&body[..], [Pattern::Value { value, .. }] if value == r#"it's "x""#),
            "{body:?}"
        );
    }

    #[test]
    fn compact_parser_reads_an_except_after_any_datatype() {
        for datatype in ["x:t", r#"x:t { p = "1" }"#, "string", "token"] {
            let schema =
                format!(r#"datatypes x = "urn:types" element a {{ {datatype} - ("b" | "c") }}"#);
            let document = parse(&source(&schema, SchemaSyntax::Compact)).expect(datatype);
            let Root::Pattern(Pattern::Element { body, .. }) = document.root else {
                panic!("expected an element pattern");
            };
            assert!(
                matches!(&body[0], Pattern::Data { except, .. } if except.len() == 1),
                "{datatype}"
            );
        }
    }

    #[test]
    fn compact_parser_rejects_an_except_mixed_with_other_operators() {
        // The first three are from jing-trang's `compacttest.xml`.
        for schema in [
            r#"string - "foo"*"#,
            r#"string - "foo" | string - "bar""#,
            r#"string - string - "foo""#,
            r#"string { length = "3" } - "foo" | "bar""#,
            r#"(string) - "foo""#,
        ] {
            assert!(
                parse(&source(schema, SchemaSyntax::Compact)).is_err(),
                "{schema}"
            );
        }
    }

    #[test]
    fn compact_parser_supports_parenthesized_except_name_classes() {
        // `nameClass ::= ... | "(" nameClass ")"` — needed for excepting
        // more than one name, e.g. `attribute * - ( a | b ) { text }`.
        let document = parse(&source(
            "attribute * - ( a | b ) { text }",
            SchemaSyntax::Compact,
        ))
        .expect("parenthesized except name class parses");
        let Root::Pattern(Pattern::Attribute { name, .. }) = document.root else {
            panic!("expected an attribute pattern");
        };
        let NameClass::Any { except, .. } = &*name else {
            panic!("expected an Any name class");
        };
        assert_eq!(except.len(), 1);
        assert!(matches!(except[0], NameClass::Choice(ref choices) if choices.len() == 2));
    }

    #[test]
    fn compact_parser_rejects_unparenthesized_choice_with_except_name_class() {
        for invalid in [
            "start = element * - a | b { empty }",
            r#"namespace ns = "urn:ns" start = element ns:* - ns:a | ns:b { empty }"#,
            "start = element a | * - b { empty }",
            r#"namespace ns = "urn:ns" start = element ns:a | ns:* - ns:b { empty }"#,
        ] {
            assert!(
                parse(&source(invalid, SchemaSyntax::Compact)).is_err(),
                "must reject unparenthesized `-` mixed with `|`: {invalid}"
            );
        }

        for valid in [
            "start = element (* - a) | b { empty }",
            "start = element * - (a | b) { empty }",
            "start = element a | (* - b) { empty }",
            r#"namespace ns = "urn:ns" start = element (* - ns:a) | ns:b { empty }"#,
            r#"namespace ns = "urn:ns" start = element ns:* - (ns:a | ns:b) { empty }"#,
        ] {
            assert!(
                parse(&source(valid, SchemaSyntax::Compact)).is_ok(),
                "must accept parenthesized name class: {valid}"
            );
        }
    }

    #[test]
    fn compact_parser_rejects_repeated_postfix_operators_and_checks_follow_annotations() {
        for invalid in [
            "element a { text** }",
            "element a { text?+ }",
            "element a { text?* }",
            "element a { text++ }",
            "element a { text?? }",
            "element a { text+* }",
            r#"namespace a = "urn:a" element r { text* [ a:b = "c" ] }"#,
            r#"namespace a = "urn:a" element r { text* [ a:b = "c" ] + }"#,
            r#"namespace a = "urn:a" element r { text* >> a:b [] + }"#,
        ] {
            assert!(
                parse(&source(invalid, SchemaSyntax::Compact)).is_err(),
                "must reject invalid repetition/annotation syntax: {invalid}"
            );
        }

        for valid in [
            r#"namespace a = "urn:a" element r { text* >> a:b [] }"#,
            "element a { (text*)+ }",
        ] {
            assert!(
                parse(&source(valid, SchemaSyntax::Compact)).is_ok(),
                "must accept valid syntax: {valid}"
            );
        }
    }

    #[test]
    fn xml_parser_ignores_foreign_annotations() {
        let document = parse(&source(
            r#"<element xmlns="http://relaxng.org/ns/structure/1.0" xmlns:a="http://relaxng.org/ns/compatibility/annotations/1.0" name="book"><a:documentation>Book</a:documentation><empty/></element>"#,
            SchemaSyntax::Xml,
        ))
        .expect("XML schema parses");
        let Root::Pattern(Pattern::Element { body, .. }) = document.root else {
            panic!("expected element")
        };
        assert_eq!(body, vec![Pattern::Empty].into());
    }
}
