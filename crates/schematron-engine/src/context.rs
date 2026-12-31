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
fn is_ncname_start_byte(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x80
}

#[cfg(feature = "xpath2")]
fn is_ncname_cont_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.') || b >= 0x80
}

/// Skips ASCII whitespace and nested XPath 2.0 `(: ... :)` comments starting at `i`.
/// Returns `None` if an unclosed comment is encountered.
#[cfg(feature = "xpath2")]
fn skip_ws_and_comments(src: &str, mut i: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b'(' if bytes[i..].starts_with(b"(:") => {
                let mut depth = 1usize;
                i += 2;
                while i < bytes.len() && depth > 0 {
                    if bytes[i..].starts_with(b"(:") {
                        depth += 1;
                        i += 2;
                    } else if bytes[i..].starts_with(b":)") {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                if depth != 0 {
                    return None;
                }
            }
            _ => break,
        }
    }
    Some(i)
}

/// Whether `src` begins with an XPath 2.0 `if`/`for`/`some`/`every` expression,
/// where any top-level `|` or `union` belongs to the inner branch rather than
/// separating independent rule context alternatives.
#[cfg(feature = "xpath2")]
fn starts_with_lower_precedence_expr_v2(src: &str) -> bool {
    let Some(i) = skip_ws_and_comments(src, 0) else {
        return true;
    };
    let rest = &src[i..];
    let bytes = rest.as_bytes();
    for (kw, expected_next) in [("if", b'('), ("for", b'$'), ("some", b'$'), ("every", b'$')] {
        if rest.starts_with(kw)
            && !bytes.get(kw.len()).copied().is_some_and(is_ident_byte)
            && let Some(after) = skip_ws_and_comments(rest, kw.len())
            && bytes.get(after) == Some(&expected_next)
        {
            return true;
        }
    }
    false
}

#[cfg(feature = "xpath2")]
fn split_top_level_unions_v2(src: &str) -> Option<Vec<&str>> {
    if starts_with_lower_precedence_expr_v2(src) {
        return None;
    }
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
            b',' if paren_depth == 0 && bracket_depth == 0 => {
                return None;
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
    let mut prev_was_operand = false;
    while i < bytes.len() {
        let Some(next_i) = skip_ws_and_comments(src, i) else {
            return true;
        };
        i = next_i;
        if i >= bytes.len() {
            break;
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
                if paren_depth == 0 && bracket_depth == 0 {
                    prev_was_operand = true;
                }
            }
            b'(' => {
                paren_depth += 1;
                i += 1;
            }
            b')' => {
                if paren_depth == 0 {
                    return true;
                }
                paren_depth -= 1;
                i += 1;
                if paren_depth == 0 && bracket_depth == 0 {
                    prev_was_operand = true;
                }
            }
            b'[' => {
                bracket_depth += 1;
                i += 1;
            }
            b']' => {
                if bracket_depth == 0 {
                    return true;
                }
                bracket_depth -= 1;
                i += 1;
                if paren_depth == 0 && bracket_depth == 0 {
                    prev_was_operand = true;
                }
            }
            _ if paren_depth > 0 || bracket_depth > 0 => {
                i += 1;
            }
            b',' | b'=' | b'<' | b'>' | b'+' | b'-' | b'|' | b'!' => {
                return true;
            }
            b'*' => {
                if prev_was_operand {
                    return true;
                }
                prev_was_operand = true;
                i += 1;
            }
            b'/' => {
                prev_was_operand = false;
                i += 1;
            }
            b'@' => {
                prev_was_operand = false;
                i += 1;
            }
            b':' => {
                if bytes[i..].starts_with(b"::") {
                    i += 2;
                } else {
                    i += 1;
                }
                prev_was_operand = false;
            }
            b'.' => {
                prev_was_operand = true;
                i += 1;
            }
            b'$' => {
                i += 1;
                while i < bytes.len() && is_ident_byte(bytes[i]) {
                    i += 1;
                }
                prev_was_operand = true;
            }
            b'0'..=b'9' => {
                return true;
            }
            b if is_ncname_start_byte(b) => {
                let start = i;
                i += 1;
                while i < bytes.len() && is_ncname_cont_byte(bytes[i]) {
                    i += 1;
                }
                let word = &src[start..i];
                if prev_was_operand {
                    // A word directly following an operand at top level (separated by
                    // whitespace/comments, not `/`, `::`, `@`, or `:`) is an infix/keyword
                    // operator (`intersect`, `except`, `and`, `or`, `div`, `mod`, ...).
                    return true;
                }
                if matches!(word, "if" | "for" | "some" | "every")
                    && let Some(after) = skip_ws_and_comments(src, i)
                {
                    let expected = if word == "if" { b'(' } else { b'$' };
                    if bytes.get(after) == Some(&expected) {
                        return true;
                    }
                }
                prev_was_operand = true;
            }
            _ => {
                return true;
            }
        }
    }
    paren_depth != 0 || bracket_depth != 0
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
        let starts_with_slash =
            skip_ws_and_comments(part, 0).is_some_and(|i| part.as_bytes().get(i) == Some(&b'/'));
        if starts_with_slash && !has_top_level_non_path_syntax_v2(part) {
            if let Ok(parsed) = xpath_eval::parse_versioned(part, XPathVersion::V2) {
                out.push(parsed);
                continue;
            }
        } else if !starts_with_slash && !has_top_level_non_path_syntax_v2(part) {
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

#[cfg(all(test, feature = "xpath2"))]
mod tests {
    use super::*;

    #[test]
    fn v2_non_path_syntax_allows_top_level_whitespace_and_flags_operators() {
        assert!(!has_top_level_non_path_syntax_v2("/r/a [true()]"));
        assert!(!has_top_level_non_path_syntax_v2("/r / a"));
        assert!(!has_top_level_non_path_syntax_v2(
            "/r/a (: comment :) [true()]"
        ));
        assert!(!has_top_level_non_path_syntax_v2("a / b [1]"));
        assert!(!has_top_level_non_path_syntax_v2("/a/ns:*"));
        assert!(!has_top_level_non_path_syntax_v2("/my-root/my-elem"));

        assert!(has_top_level_non_path_syntax_v2("/r/a intersect /r/b"));
        assert!(has_top_level_non_path_syntax_v2("/r/a except b"));
        assert!(has_top_level_non_path_syntax_v2("/r/a and /r/b"));
        assert!(has_top_level_non_path_syntax_v2("/r/a = /r/b"));
        assert!(has_top_level_non_path_syntax_v2("a * b"));
        assert!(has_top_level_non_path_syntax_v2("a - b"));
        assert!(has_top_level_non_path_syntax_v2(
            "if (true()) then a else b"
        ));
    }

    #[test]
    fn v2_union_splitter_does_not_split_if_for_some_every() {
        assert!(split_top_level_unions_v2("if (true()) then a else b | c").is_none());
        assert!(split_top_level_unions_v2("for $x in a return $x | b").is_none());
        assert!(split_top_level_unions_v2("some $x in a satisfies $x | b").is_none());
        assert!(split_top_level_unions_v2("every $x in a satisfies $x | b").is_none());
        assert!(split_top_level_unions_v2("a, b | c").is_none());

        // An element literally named `if` followed by `|` is still a union.
        assert_eq!(split_top_level_unions_v2("if | a"), Some(vec!["if", "a"]));
        assert_eq!(
            split_top_level_unions_v2("/r/a | /r/b"),
            Some(vec!["/r/a", "/r/b"])
        );
    }
}
