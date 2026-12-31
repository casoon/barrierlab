//! Rule contexts, parsed once at schema load into [`CompiledContext`].
//!
//! A Schematron rule matches the nodes `descendant-or-self::node()/context`
//! selects. The context is parsed with `xpath_eval::parse` and rewritten on
//! the AST, one [`Alternative`] per top-level `|` operand.

use std::borrow::Cow;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashMap;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::RwLock;

#[cfg(feature = "xpath2")]
use std::sync::OnceLock;

use xpath_eval::{
    Axis, Expr, FilterExpr, LocationPath, NodeTest, ParseError, PathExpr, PrimaryExpr, Step,
};
#[cfg(feature = "xpath2")]
use xpath_eval::{Expression, VersionedError, XPathVersion};

/// Thread-safe lazy pool of parsed XPath 1.0 and 2.0 expressions cached on
/// [`crate::schema::Schema`], eliminating repeated XPath parsing across
/// multiple `evaluate` calls while preserving lazy-on-first-use semantics and
/// string-keyed freshness when fields are mutated after parsing.
#[derive(Default)]
pub(crate) struct SchemaExprPool {
    #[cfg(not(target_arch = "wasm32"))]
    v1: RwLock<HashMap<String, Arc<Expr>>>,
    #[cfg(all(feature = "xpath2", not(target_arch = "wasm32")))]
    v2: RwLock<HashMap<String, Arc<Expression>>>,
}

impl Clone for SchemaExprPool {
    fn clone(&self) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let v1 = self.v1.read().map(|g| g.clone()).unwrap_or_default();
            #[cfg(feature = "xpath2")]
            let v2 = self.v2.read().map(|g| g.clone()).unwrap_or_default();
            Self {
                v1: RwLock::new(v1),
                #[cfg(feature = "xpath2")]
                v2: RwLock::new(v2),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self {}
        }
    }
}

impl std::fmt::Debug for SchemaExprPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SchemaExprPool").finish()
    }
}

impl PartialEq for SchemaExprPool {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for SchemaExprPool {}

impl SchemaExprPool {
    pub(crate) fn get_v1(&self, raw: &str) -> Result<Arc<Expr>, ParseError> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(guard) = self.v1.read()
                && let Some(found) = guard.get(raw)
            {
                return Ok(Arc::clone(found));
            }
            let parsed = Arc::new(xpath_eval::parse(raw)?);
            if let Ok(mut guard) = self.v1.write() {
                guard.insert(raw.to_owned(), Arc::clone(&parsed));
            }
            Ok(parsed)
        }
        #[cfg(target_arch = "wasm32")]
        {
            xpath_eval::parse(raw).map(Arc::new)
        }
    }

    #[cfg(feature = "xpath2")]
    pub(crate) fn get_v2(&self, raw: &str) -> Result<Arc<Expression>, VersionedError> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(guard) = self.v2.read()
                && let Some(found) = guard.get(raw)
            {
                return Ok(Arc::clone(found));
            }
            let parsed = Arc::new(xpath_eval::parse_versioned(raw, XPathVersion::V2)?);
            if let Ok(mut guard) = self.v2.write() {
                guard.insert(raw.to_owned(), Arc::clone(&parsed));
            }
            Ok(parsed)
        }
        #[cfg(target_arch = "wasm32")]
        {
            xpath_eval::parse_versioned(raw, XPathVersion::V2).map(Arc::new)
        }
    }
}

/// One operand of a (possibly unioned) rule context.
#[derive(Clone, Debug)]
pub(crate) enum Alternative {
    /// A single `child::` step whose predicates do not depend on position:
    /// a node matches iff its test and predicates hold for it alone, so it
    /// can be tested while walking the document once.
    Node {
        test: NodeTest,
        predicates: Vec<Expr>,
        /// The whole `self::` step, for node tests matched by evaluation.
        step: Expr,
    },
    /// Anything else: evaluated once, from the document root, to the set of
    /// matching nodes.
    Set(Expr),
}

/// The parsed form of a `Rule.context`. Keeps the source it was parsed from,
/// so a `context` edited after parsing is compiled afresh instead of used
/// stale.
#[derive(Clone, Debug)]
pub(crate) struct CompiledContext {
    source: String,
    alternatives: Result<Vec<Alternative>, ParseError>,
    #[cfg(feature = "xpath2")]
    alternatives_v2: OnceLock<Result<Vec<Expression>, VersionedError>>,
}

/// Compiled contexts of the same source are the same, so schemas compare by
/// their source text alone.
impl PartialEq for CompiledContext {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for CompiledContext {}

impl CompiledContext {
    pub(crate) fn new(context: &str) -> Self {
        CompiledContext {
            source: context.to_owned(),
            alternatives: compile(context),
            #[cfg(feature = "xpath2")]
            alternatives_v2: OnceLock::new(),
        }
    }

    /// The alternatives for `context`, the rule's current context string.
    pub(crate) fn alternatives(&self, context: &str) -> Result<Cow<'_, [Alternative]>, ParseError> {
        if self.source == context {
            self.alternatives
                .as_deref()
                .map(Cow::Borrowed)
                .map_err(Clone::clone)
        } else {
            compile(context).map(Cow::Owned)
        }
    }

    #[cfg(feature = "xpath2")]
    pub(crate) fn alternatives_v2(
        &self,
        context: &str,
    ) -> Result<Cow<'_, [Expression]>, VersionedError> {
        if self.source == context {
            self.alternatives_v2
                .get_or_init(|| compile_v2(context))
                .as_deref()
                .map(Cow::Borrowed)
                .map_err(Clone::clone)
        } else {
            compile_v2(context).map(Cow::Owned)
        }
    }
}

#[cfg(feature = "xpath2")]
fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':') || b >= 0x80
}

#[cfg(feature = "xpath2")]
fn split_top_level_unions_v2(src: &str) -> Option<Vec<&str>> {
    let bytes = src.as_bytes();
    let mut parts = Vec::new();
    let mut seg_start = 0usize;
    let mut i = 0usize;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut comment_depth = 0usize;

    while i < bytes.len() {
        if comment_depth > 0 {
            if bytes[i..].starts_with(b"(:") {
                comment_depth += 1;
                i += 2;
            } else if bytes[i..].starts_with(b":)") {
                comment_depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"(:") {
            comment_depth += 1;
            i += 2;
            continue;
        }
        match bytes[i] {
            q @ (b'\'' | b'"') => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == q {
                        i += 1;
                        if bytes.get(i) == Some(&q) {
                            i += 1;
                        } else {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'(' => {
                paren_depth += 1;
                i += 1;
            }
            b')' => {
                paren_depth = paren_depth.saturating_sub(1);
                i += 1;
            }
            b'[' => {
                bracket_depth += 1;
                i += 1;
            }
            b']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                i += 1;
            }
            b'|' if paren_depth == 0 && bracket_depth == 0 => {
                let piece = src[seg_start..i].trim();
                if piece.is_empty() {
                    return None;
                }
                parts.push(piece);
                i += 1;
                seg_start = i;
            }
            b'u' if paren_depth == 0
                && bracket_depth == 0
                && bytes[i..].starts_with(b"union")
                && (i == 0 || !is_ident_byte(bytes[i - 1]))
                && !bytes.get(i + 5).copied().is_some_and(is_ident_byte) =>
            {
                // Make sure `union` isn't a child step name like `union/x` or `a/union` or `union(...)`
                let before_trimmed = src[seg_start..i].trim_end();
                let after_trimmed = src[i + 5..].trim_start();
                let is_step_name = before_trimmed.is_empty()
                    || before_trimmed.ends_with('/')
                    || before_trimmed.ends_with("::")
                    || before_trimmed.ends_with('@')
                    || after_trimmed.starts_with('(');
                if !is_step_name {
                    if before_trimmed.is_empty() {
                        return None;
                    }
                    parts.push(before_trimmed);
                    i += 5;
                    seg_start = i;
                } else {
                    i += 5;
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    if comment_depth != 0 || paren_depth != 0 || bracket_depth != 0 {
        return None;
    }
    let tail = src[seg_start..].trim();
    if tail.is_empty() {
        return None;
    }
    parts.push(tail);
    Some(parts)
}

#[cfg(feature = "xpath2")]
fn has_top_level_non_path_syntax_v2(src: &str) -> bool {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut comment_depth = 0usize;
    while i < bytes.len() {
        if comment_depth > 0 {
            if bytes[i..].starts_with(b"(:") {
                comment_depth += 1;
                i += 2;
            } else if bytes[i..].starts_with(b":)") {
                comment_depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"(:") {
            comment_depth += 1;
            i += 2;
            continue;
        }
        match bytes[i] {
            q @ (b'\'' | b'"') => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == q {
                        i += 1;
                        if bytes.get(i) == Some(&q) {
                            i += 1;
                        } else {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'(' => {
                paren_depth += 1;
                i += 1;
            }
            b')' => {
                paren_depth = paren_depth.saturating_sub(1);
                i += 1;
            }
            b'[' => {
                bracket_depth += 1;
                i += 1;
            }
            b']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                i += 1;
            }
            b',' | b'=' | b'<' | b'>' | b'+' if paren_depth == 0 && bracket_depth == 0 => {
                return true;
            }
            b' ' | b'\t' | b'\n' | b'\r' if paren_depth == 0 && bracket_depth == 0 => {
                // Any top-level keyword operator (`intersect`, `except`, `and`, `or`, `if`, `for`, ...)
                // is preceded or followed by whitespace; returning true lets those fall back safely
                // to `/descendant-or-self::node()/(alt)`.
                return true;
            }
            _ => {
                i += 1;
            }
        }
    }
    false
}

#[cfg(feature = "xpath2")]
fn compile_v2(context: &str) -> Result<Vec<Expression>, VersionedError> {
    let trimmed = context.trim();
    let Some(parts) = split_top_level_unions_v2(trimmed) else {
        let fallback = format!("descendant-or-self::node()/({trimmed})");
        return Ok(vec![xpath_eval::parse_versioned(
            &fallback,
            XPathVersion::V2,
        )?]);
    };
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        if part.starts_with('/') && !has_top_level_non_path_syntax_v2(part) {
            if let Ok(parsed) = xpath_eval::parse_versioned(part, XPathVersion::V2) {
                out.push(parsed);
                continue;
            }
        } else if !part.starts_with('/') && !has_top_level_non_path_syntax_v2(part) {
            let fast = format!("//{part}");
            if let Ok(parsed) = xpath_eval::parse_versioned(&fast, XPathVersion::V2) {
                out.push(parsed);
                continue;
            }
        }
        let fallback = format!("/descendant-or-self::node()/({part})");
        out.push(xpath_eval::parse_versioned(&fallback, XPathVersion::V2)?);
    }
    Ok(out)
}

fn compile(context: &str) -> Result<Vec<Alternative>, ParseError> {
    let mut alternatives = Vec::new();
    collect(xpath_eval::parse(context)?, &mut alternatives);
    Ok(alternatives)
}

fn collect(expr: Expr, out: &mut Vec<Alternative>) {
    match expr {
        Expr::Union(left, right) => {
            collect(*left, out);
            collect(*right, out);
        }
        Expr::Path(PathExpr::Location(path)) => out.push(location(path)),
        Expr::Path(PathExpr::Filter(FilterExpr {
            primary: PrimaryExpr::Parenthesized(inner),
            predicates,
        })) if predicates.is_empty() => collect(*inner, out),
        other => out.push(Alternative::Set(other)),
    }
}

fn location(mut path: LocationPath) -> Alternative {
    if path.is_absolute {
        return Alternative::Set(Expr::Path(PathExpr::Location(path)));
    }
    if let [step] = path.steps.as_slice()
        && step.axis == Axis::Child
        && step.predicates.iter().all(is_boolean_valued)
    {
        let step = path.steps.remove(0);
        return Alternative::Node {
            test: step.node_test.clone(),
            predicates: step.predicates.clone(),
            step: Expr::Path(PathExpr::Location(LocationPath {
                is_absolute: false,
                steps: vec![Step {
                    axis: Axis::SelfAxis,
                    ..step
                }],
            })),
        };
    }
    path.steps.insert(
        0,
        Step {
            axis: Axis::DescendantOrSelf,
            node_test: NodeTest::Node,
            predicates: Vec::new(),
        },
    );
    Alternative::Set(Expr::Path(PathExpr::Location(path)))
}

/// Whether a predicate is certainly a boolean test, never a position: a
/// number-valued predicate means `position() = n`, and `position()`/`last()`
/// see the step's context size, which a per-node test does not have.
fn is_boolean_valued(predicate: &Expr) -> bool {
    let boolean_shaped = match predicate {
        Expr::Or(..) | Expr::And(..) | Expr::Equality(..) | Expr::Relational(..) => true,
        Expr::Path(PathExpr::Location(_)) => true,
        Expr::Path(PathExpr::Filter(FilterExpr {
            primary: PrimaryExpr::Function(call),
            predicates,
        })) => {
            predicates.is_empty()
                && call.name.prefix.is_none()
                && matches!(
                    call.name.local.as_str(),
                    "not" | "boolean" | "contains" | "starts-with" | "true" | "false" | "lang"
                )
        }
        _ => false,
    };
    boolean_shaped && !mentions_position(predicate)
}

fn mentions_position(expr: &Expr) -> bool {
    match expr {
        Expr::Or(a, b) | Expr::And(a, b) | Expr::Union(a, b) => {
            mentions_position(a) || mentions_position(b)
        }
        Expr::Equality(a, _, b)
        | Expr::Relational(a, _, b)
        | Expr::Additive(a, _, b)
        | Expr::Multiplicative(a, _, b) => mentions_position(a) || mentions_position(b),
        Expr::Negate(a) => mentions_position(a),
        Expr::Path(PathExpr::Location(path)) => location_mentions_position(path),
        Expr::Path(PathExpr::Filter(filter)) => filter_mentions_position(filter),
        Expr::Path(PathExpr::FilterLocation(filter, path)) => {
            filter_mentions_position(filter) || location_mentions_position(path)
        }
    }
}

fn location_mentions_position(path: &LocationPath) -> bool {
    path.steps
        .iter()
        .any(|step| step.predicates.iter().any(mentions_position))
}

fn filter_mentions_position(filter: &FilterExpr) -> bool {
    filter.predicates.iter().any(mentions_position)
        || match &filter.primary {
            PrimaryExpr::Parenthesized(inner) => mentions_position(inner),
            PrimaryExpr::Function(call) => {
                matches!(call.name.local.as_str(), "position" | "last")
                    || call.args.iter().any(mentions_position)
            }
            PrimaryExpr::Variable(_) | PrimaryExpr::Literal(_) | PrimaryExpr::Number(_) => false,
        }
}
