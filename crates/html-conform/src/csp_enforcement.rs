//! Detects inline script/style content that a `<meta http-equiv="Content-
//! Security-Policy">` declared elsewhere in the same document would
//! block (Phase 08's `html/warnings/csp-*` cluster, 4 fixtures).
//!
//! Same category of thing as `src/scripts.rs`: a genuine cross-element
//! check (does *this* element's content violate a policy declared on
//! *another* element) that needs a real CSP directive-list parser
//! (`csp-parse`, already a dependency for `w:content-security-policy`'s
//! own syntax validation in `src/datatypes/csp.rs`) — not expressible in
//! `rules/*.sch` (XPath 1.0 has no CSP source-list grammar), and not a
//! `w:*` datatype either (this isn't validating one attribute's value
//! grammar, it's checking document-wide enforcement). Walks the raw
//! `html5_parser::Document`, same as `scripts.rs` and `parse.rs`'s
//! `doctype_findings`.
//!
//! **Deliberately narrow, evidence-scoped model**, not a general CSP
//! enforcement engine:
//! - Only `<meta http-equiv>` CSP (no HTTP header — this checker only
//!   ever sees a single HTML document, no response headers). A policy
//!   counts only as a child of `head` and applies to what follows it
//!   (HTML 4.2.5.3).
//! - Only scripts the user agent runs are checked: data blocks and
//!   `nomodule` classic scripts return before the CSP step of HTML
//!   "prepare the script element".
//! - Inline `<script>`/`<style>` follow CSP3 "Does a source list allow all
//!   inline behavior" and the nonce/hash checks: a `'nonce-…'` source
//!   equal to the element's `nonce` attribute allows it; `'unsafe-inline'`
//!   is ignored as soon as the list carries a nonce or hash source (and,
//!   for scripts, `'strict-dynamic'`).
//! - Hash sources are **not evaluated**: no hashing dependency is
//!   justified for this check. An inline element that a hash source might
//!   allow is reported as `Info` ("not evaluated") instead of a warning.
//! - Fallback chains: `script-src-elem`/`script-src-attr` →
//!   `script-src` → `default-src`, and the `style-src-*` analogue.
//! - Multiple `<meta>` CSP declarations are enforced cumulatively (like
//!   multiple HTTP header policies would be): if *any* declared policy
//!   blocks the inline content, it is blocked.

use csp_parse::{
    Keyword, PolicyList, SourceExpression, SourceList, parse_policy_list, parse_source_list,
};
use html5_parser::{Attribute, Document, NodeId, NodeKind};

use crate::datatypes::structural::JAVASCRIPT_MIME_TYPES;
use crate::{Finding, Severity, SourceLocation};

pub(crate) const RULE_ID: &str = "csp.meta-enforcement";

/// Walks the document in order, collecting `Content-Security-Policy`
/// `<meta http-equiv>` policies and flagging the inline scripts/styles/event
/// handlers/style attributes after them that they would block.
pub(crate) fn findings(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    collect_violations(document, document.root(), &mut Vec::new(), &mut findings);
    findings
}

/// The policy a `meta` element enforces, if it does.
fn meta_policy(document: &Document, id: NodeId) -> Option<PolicyList> {
    let NodeKind::Element {
        name, attributes, ..
    } = &document.node(id).kind
    else {
        return None;
    };
    let in_head = document.parent(id).is_some_and(|parent| {
        matches!(&document.node(parent).kind, NodeKind::Element { name, .. } if name == "head")
    });
    let attribute = |wanted: &str| {
        attributes
            .iter()
            .find(|attribute| attribute.name.eq_ignore_ascii_case(wanted))
            .map(|attribute| attribute.value.as_str())
    };
    let enforces = name.eq_ignore_ascii_case("meta")
        && in_head
        && attribute("http-equiv")
            .is_some_and(|value| value.eq_ignore_ascii_case("content-security-policy"));
    enforces
        .then(|| attribute("content"))
        .flatten()
        .map(parse_policy_list)
}

/// The kind of inline script a `script` element is, or `None` when the user
/// agent does not run it (HTML "prepare the script element", which returns
/// for data blocks and `nomodule` classic scripts before the CSP check).
fn script_kind(attributes: &[Attribute]) -> Option<Kind> {
    let attribute = |wanted: &str| {
        attributes
            .iter()
            .find(|attribute| attribute.name.eq_ignore_ascii_case(wanted))
            .map(|attribute| attribute.value.as_str())
    };
    let type_string = match (attribute("type"), attribute("language")) {
        (Some(""), _) | (None, None | Some("")) => "text/javascript".to_owned(),
        (Some(value), _) => value.to_owned(),
        (None, Some(language)) => format!("text/{language}"),
    };
    let essence = type_string.trim_matches(|c: char| c.is_ascii_whitespace());
    if JAVASCRIPT_MIME_TYPES
        .iter()
        .any(|mime| mime.eq_ignore_ascii_case(essence))
    {
        attribute("nomodule").is_none().then_some(SCRIPT_ELEM)
    } else if type_string.eq_ignore_ascii_case("module")
        || type_string.eq_ignore_ascii_case("importmap")
    {
        Some(SCRIPT_ELEM)
    } else if type_string.eq_ignore_ascii_case("speculationrules") {
        Some(SPECULATION_RULES)
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Allowed,
    /// Only a hash source could allow it; hashes are not evaluated.
    HashUnverified,
    Blocked,
}

/// Which inline construct is checked: the fallback chain of fetch
/// directives, and whether a `'strict-dynamic'` source disables
/// `'unsafe-inline'` (scripts only).
#[derive(Clone, Copy)]
struct Kind {
    chain: [&'static str; 3],
    strict_dynamic_counts: bool,
    /// Whether `'inline-speculation-rules'` allows it.
    speculation_rules: bool,
}

const SCRIPT_ELEM: Kind = Kind {
    chain: ["script-src-elem", "script-src", "default-src"],
    strict_dynamic_counts: true,
    speculation_rules: false,
};
const SPECULATION_RULES: Kind = Kind {
    speculation_rules: true,
    ..SCRIPT_ELEM
};
const SCRIPT_ATTR: Kind = Kind {
    chain: ["script-src-attr", "script-src", "default-src"],
    strict_dynamic_counts: true,
    speculation_rules: false,
};
const STYLE_ELEM: Kind = Kind {
    chain: ["style-src-elem", "style-src", "default-src"],
    strict_dynamic_counts: false,
    speculation_rules: false,
};
const STYLE_ATTR: Kind = Kind {
    chain: ["style-src-attr", "style-src", "default-src"],
    strict_dynamic_counts: false,
    speculation_rules: false,
};

/// Combines the verdicts of all declared policies for one inline
/// construct. `nonce` is the element's `nonce` attribute, if any.
fn verdict(policies: &[PolicyList], kind: Kind, nonce: Option<&str>) -> Verdict {
    let mut result = Verdict::Allowed;
    for policy in policies.iter().flat_map(|list| &list.policies) {
        let directive = kind.chain.iter().find_map(|name| {
            policy
                .directives
                .iter()
                .find(|directive| directive.name.eq_ignore_ascii_case(name))
        });
        // Neither the specific directive nor default-src is present:
        // nothing restricts this fetch directive in *this* policy.
        let Some(directive) = directive else {
            continue;
        };
        let Some(raw_value) = &directive.raw_value else {
            return Verdict::Blocked;
        };
        match source_list_verdict(&parse_source_list(raw_value), kind, nonce) {
            Verdict::Blocked => return Verdict::Blocked,
            Verdict::HashUnverified => result = Verdict::HashUnverified,
            Verdict::Allowed => {}
        }
    }
    result
}

fn source_list_verdict(source_list: &SourceList, kind: Kind, nonce: Option<&str>) -> Verdict {
    let SourceList::Sources(entries) = source_list else {
        return Verdict::Blocked;
    };
    let mut has_nonce_or_hash = false;
    let mut has_hash = false;
    let mut unsafe_inline = false;
    let mut strict_dynamic = false;
    if kind.speculation_rules
        && entries
            .iter()
            .any(|entry| entry.raw.eq_ignore_ascii_case("'inline-speculation-rules'"))
    {
        return Verdict::Allowed;
    }
    for expression in entries.iter().filter_map(|entry| entry.expression.as_ref()) {
        match expression {
            SourceExpression::Nonce(value) => {
                if nonce == Some(value.as_str()) {
                    return Verdict::Allowed;
                }
                has_nonce_or_hash = true;
            }
            SourceExpression::Hash(_) => {
                has_nonce_or_hash = true;
                has_hash = true;
            }
            SourceExpression::Keyword(Keyword::UnsafeInline) => unsafe_inline = true,
            SourceExpression::Keyword(Keyword::StrictDynamic) => strict_dynamic = true,
            _ => {}
        }
    }
    // CSP3: 'unsafe-inline' is ignored when the list has a nonce or hash
    // source (or 'strict-dynamic', for scripts).
    let ignored = has_nonce_or_hash || (kind.strict_dynamic_counts && strict_dynamic);
    if unsafe_inline && !ignored {
        Verdict::Allowed
    } else if has_hash {
        Verdict::HashUnverified
    } else {
        Verdict::Blocked
    }
}

const HTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";

/// Returns whether `id` is an HTML element permitted to host a shadow root per
/// WHATWG DOM §4.8 (`Element.attachShadow()`).
fn is_valid_shadow_host(document: &Document, id: NodeId) -> bool {
    let NodeKind::Element {
        name, namespace, ..
    } = &document.node(id).kind
    else {
        return false;
    };
    if namespace.as_deref() != Some(HTML_NAMESPACE) {
        return false;
    }
    matches!(
        name.as_str(),
        "article"
            | "aside"
            | "blockquote"
            | "body"
            | "div"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "main"
            | "nav"
            | "p"
            | "section"
            | "span"
    ) || crate::datatypes::structural::check_custom_element_name(name).is_ok()
}

/// Returns whether a `NodeKind::DocumentFragment` is the content of a
/// declarative shadow root (`<template shadowrootmode="open"|"closed">` as the
/// first such child of a valid shadow host, HTML §13.2.6.4.4).
fn is_declarative_shadow_root(document: &Document, fragment_id: NodeId) -> bool {
    let Some(template_id) = document.parent(fragment_id) else {
        return false;
    };
    let has_shadowrootmode = |id: NodeId| {
        matches!(
            &document.node(id).kind,
            NodeKind::Element {
                name,
                namespace,
                attributes,
            } if namespace.as_deref() == Some(HTML_NAMESPACE)
                && name == "template"
                && attributes.iter().any(|attr| {
                    attr.name.eq_ignore_ascii_case("shadowrootmode")
                        && (attr.value.eq_ignore_ascii_case("open")
                            || attr.value.eq_ignore_ascii_case("closed"))
                })
        )
    };
    if !has_shadowrootmode(template_id) {
        return false;
    }
    let Some(host_id) = document.parent(template_id) else {
        return false;
    };
    if !is_valid_shadow_host(document, host_id) {
        return false;
    }
    document
        .children(host_id)
        .take_while(|&sibling| sibling != template_id)
        .all(|sibling| !has_shadowrootmode(sibling))
}

fn collect_violations(
    document: &Document,
    id: NodeId,
    policies: &mut Vec<PolicyList>,
    findings: &mut Vec<Finding>,
) {
    let node = document.node(id);
    if matches!(node.kind, NodeKind::DocumentFragment) && !is_declarative_shadow_root(document, id)
    {
        return;
    }
    policies.extend(meta_policy(document, id));
    if let NodeKind::Element {
        name, attributes, ..
    } = &node.kind
    {
        let location = node.position.map(|position| SourceLocation {
            line: position.line,
            column: position.column,
            byte_offset: position.byte_offset,
        });
        let nonce = attributes
            .iter()
            .find(|attribute| attribute.name.eq_ignore_ascii_case("nonce"))
            .map(|attribute| attribute.value.as_str());

        if name.eq_ignore_ascii_case("script")
            && !attributes
                .iter()
                .any(|attribute| attribute.name.eq_ignore_ascii_case("src"))
            && let Some(kind) = script_kind(attributes)
        {
            report(
                verdict(policies, kind, nonce),
                "Inline script violates Content Security Policy (meta tag): blocked by \
                 \"script-src\" directive (missing \"'unsafe-inline'\" or nonce/hash)."
                    .to_owned(),
                location,
                findings,
            );
        }
        // Attributes can only be allowed by 'unsafe-inline' (nonces do not
        // apply; 'unsafe-hashes' is not evaluated). Event handler content
        // attributes apply to all HTML elements including custom elements
        // (HTML §8.1.8.2).
        for attribute in attributes {
            if attribute.name.len() > 2
                && attribute.name.as_bytes()[0..2].eq_ignore_ascii_case(b"on")
                && attribute.name.as_bytes()[2].is_ascii_alphabetic()
            {
                report(
                    verdict(policies, SCRIPT_ATTR, None),
                    format!(
                        "Event handler attribute \"{}\" violates Content Security Policy \
                         (meta tag): blocked by \"script-src\" directive.",
                        attribute.name
                    ),
                    location,
                    findings,
                );
            }
        }

        if name.eq_ignore_ascii_case("style") {
            report(
                verdict(policies, STYLE_ELEM, nonce),
                "Inline style violates Content Security Policy (meta tag): blocked by \
                 \"style-src\" directive (missing \"'unsafe-inline'\" or nonce/hash)."
                    .to_owned(),
                location,
                findings,
            );
        }
        if attributes
            .iter()
            .any(|attribute| attribute.name.eq_ignore_ascii_case("style"))
        {
            report(
                verdict(policies, STYLE_ATTR, None),
                "The \"style\" attribute violates Content Security Policy (meta tag): \
                 blocked by \"style-src\" directive."
                    .to_owned(),
                location,
                findings,
            );
        }
    }
    for child in document.children(id) {
        collect_violations(document, child, policies, findings);
    }
}

fn report(
    verdict: Verdict,
    message: String,
    location: Option<SourceLocation>,
    findings: &mut Vec<Finding>,
) {
    match verdict {
        Verdict::Allowed => {}
        Verdict::Blocked => findings.push(finding(message, Severity::Warning, location)),
        Verdict::HashUnverified => findings.push(finding(
            "Inline content is governed by a Content Security Policy (meta tag) with hash \
             sources; hash matching is not evaluated, so whether it is allowed is unknown."
                .to_owned(),
            Severity::Info,
            location,
        )),
    }
}

fn finding(message: String, severity: Severity, location: Option<SourceLocation>) -> Finding {
    Finding {
        rule_id: RULE_ID.to_owned(),
        severity,
        message,
        location,
        detail: None,
    }
}

#[cfg(test)]
mod tests {
    fn csp_findings(html: &str) -> Vec<crate::Finding> {
        crate::check(html)
            .expect("HTML5 parsing should recover")
            .findings
            .into_iter()
            .filter(|finding| finding.rule_id == super::RULE_ID)
            .collect()
    }

    #[test]
    fn no_meta_csp_is_clean() {
        assert!(
            csp_findings("<!doctype html><title>t</title><script>alert(1)</script>").is_empty()
        );
    }

    #[test]
    fn unsafe_inline_script_src_allows_inline_script() {
        assert!(
            csp_findings(
                "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'unsafe-inline'\">\
             <script>alert(1)</script>"
            )
            .is_empty()
        );
    }

    #[test]
    fn inline_script_without_unsafe_inline_is_flagged() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">\
             <script>alert(1)</script>",
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn event_handler_attribute_is_flagged() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">\
             <body><button onclick=\"go()\">x</button></body>",
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn inline_style_element_is_flagged() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"style-src 'self'\">\
             <style>body{color:red}</style>",
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn style_attribute_is_flagged() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"style-src 'self'\">\
             <body><p style=\"color:red\">x</p></body>",
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn default_src_fallback_blocks_inline_script() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'self'\">\
             <script>alert(1)</script>",
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn script_src_present_shadows_default_src_fallback() {
        // default-src forbids unsafe-inline, but the more specific
        // script-src explicitly allows it — script-src wins.
        assert!(
            csp_findings(
                "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" \
             content=\"default-src 'self'; script-src 'unsafe-inline'\">\
             <script>alert(1)</script>"
            )
            .is_empty()
        );
    }

    #[test]
    fn external_script_with_src_is_not_flagged() {
        assert!(
            csp_findings(
                "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">\
             <script src=\"a.js\"></script>"
            )
            .is_empty()
        );
    }

    const NONCE_META: &str = "<!doctype html><title>t</title>\
         <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'nonce-abc123'\">";

    #[test]
    fn matching_nonce_allows_inline_script() {
        assert!(
            csp_findings(&format!(
                "{NONCE_META}<script nonce=\"abc123\">alert(1)</script>"
            ))
            .is_empty()
        );
    }

    #[test]
    fn mismatching_nonce_is_flagged() {
        let findings = csp_findings(&format!(
            "{NONCE_META}<script nonce=\"other\">alert(1)</script>"
        ));
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, crate::Severity::Warning);
    }

    #[test]
    fn missing_nonce_is_flagged() {
        assert_eq!(
            csp_findings(&format!("{NONCE_META}<script>alert(1)</script>")).len(),
            1
        );
    }

    #[test]
    fn unsafe_inline_is_ignored_when_nonce_present() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" \
             content=\"script-src 'unsafe-inline' 'nonce-abc123'\">\
             <script>alert(1)</script>",
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn matching_nonce_allows_inline_style_via_default_src() {
        assert!(
            csp_findings(
                "<!doctype html><title>t</title>\
                 <meta http-equiv=\"Content-Security-Policy\" \
                 content=\"default-src 'nonce-abc123'\">\
                 <style nonce=\"abc123\">body{color:red}</style>"
            )
            .is_empty()
        );
    }

    #[test]
    fn hash_source_downgrades_to_info() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" \
             content=\"script-src 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='\">\
             <script>alert(1)</script>",
        );
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, crate::Severity::Info);
    }
    #[test]
    fn data_blocks_are_not_executed_and_not_flagged() {
        let meta = "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">";
        for script in [
            "<script type=\"application/ld+json\">{}</script>",
            "<script type=\"text/template\">x</script>",
            "<script nomodule>a()</script>",
        ] {
            assert!(
                csp_findings(&format!("{meta}{script}")).is_empty(),
                "{script}"
            );
        }
        for script in [
            "<script type=module>a()</script>",
            "<script type=\"Text/JavaScript\">a()</script>",
            "<script type=importmap>{}</script>",
            "<script type=speculationrules>{}</script>",
        ] {
            assert_eq!(
                csp_findings(&format!("{meta}{script}")).len(),
                1,
                "{script}"
            );
        }
    }

    #[test]
    fn inline_speculation_rules_source_allows_speculation_rules() {
        assert!(
            csp_findings(
                "<!doctype html><title>t</title>\
                 <meta http-equiv=\"Content-Security-Policy\" \
                 content=\"script-src 'inline-speculation-rules'\">\
                 <script type=speculationrules>{}</script>"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_meta_policy_outside_head_is_not_enforced() {
        let meta = "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">";
        for html in [
            format!("<!doctype html><title>t</title><body>{meta}<script>a()</script>"),
            format!(
                "<!doctype html><title>t</title><template>{meta}</template><script>a()</script>"
            ),
        ] {
            assert!(csp_findings(&html).is_empty(), "{html}");
        }
    }

    #[test]
    fn a_meta_policy_does_not_apply_to_content_before_it() {
        let findings = csp_findings(
            "<!doctype html><title>t</title><script>before()</script>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">",
        );
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn custom_element_event_handler_is_flagged() {
        let findings = csp_findings(
            "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">\
             <body><my-el onclick=\"x()\"></my-el></body>",
        );
        assert_eq!(findings.len(), 1, "{findings:?}");
    }

    #[test]
    fn declarative_shadow_root_is_checked_while_inert_template_is_skipped() {
        let meta = "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">";

        // Declarative shadow roots execute scripts and event handlers.
        for body in [
            "<div><template shadowrootmode=\"open\"><script>x()</script></template></div>",
            "<div><template shadowrootmode=\"CLOSED\"><button onclick=\"x()\">b</button></template></div>",
            "<my-el><template shadowrootmode=\"open\"><script>x()</script></template></my-el>",
            "<template shadowrootmode=\"open\"><script>x()</script></template>",
        ] {
            let findings = csp_findings(&format!("{meta}<body>{body}</body>"));
            assert_eq!(findings.len(), 1, "{body}: {findings:?}");
        }

        // Ordinary inert templates, invalid shadowrootmode, non-shadow-host
        // parents, and a second declarative shadow root on the same host stay inert.
        for body in [
            "<div><template><script>x()</script><button onclick=\"x()\">b</button></template></div>",
            "<div><template shadowrootmode=\"invalid\"><script>x()</script></template></div>",
            "<table><template shadowrootmode=\"open\"><script>x()</script></template></table>",
            "<div><template shadowrootmode=\"open\"></template><template shadowrootmode=\"open\"><script>x()</script></template></div>",
        ] {
            let findings = csp_findings(&format!("{meta}<body>{body}</body>"));
            assert!(findings.is_empty(), "{body}: {findings:?}");
        }
    }

    #[test]
    fn script_type_parameters_and_padded_keywords_are_data_blocks() {
        let meta = "<!doctype html><title>t</title>\
             <meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self'\">";
        for script in [
            "<script type=\"text/javascript; charset=utf-8\">x()</script>",
            "<script type=\" module \">x()</script>",
            "<script type=\" importmap \">{}</script>",
            "<script type=\" speculationrules \">{}</script>",
        ] {
            let findings = csp_findings(&format!("{meta}{script}"));
            assert!(findings.is_empty(), "{script}: {findings:?}");
        }
    }
}
