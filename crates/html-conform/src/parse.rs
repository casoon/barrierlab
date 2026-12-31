use html5_parser::{Document, NodeKind, ParseError};

use std::collections::HashMap;

use crate::{Finding, Severity, SourceLocation};

/// The rule id of every finding this layer reports.
pub(crate) const RULE_ID: &str = "parser.html5";

/// HTML parsing output retained for the later validation layers.
pub(crate) struct ParsedHtml {
    document: Document,
    diagnostics: Vec<ParseError>,
}

impl ParsedHtml {
    pub(crate) fn document(&self) -> &Document {
        &self.document
    }

    pub(crate) fn diagnostics(&self) -> &[ParseError] {
        &self.diagnostics
    }
}

/// Parses HTML with the WHATWG error-recovery algorithm.
pub(crate) fn parse(html: &str) -> ParsedHtml {
    let result = html5_parser::parse(html);

    ParsedHtml {
        document: result.document,
        diagnostics: result.errors,
    }
}

/// The deepest element nesting in the parsed tree: the number of element
/// nodes on the path from the document node down to the deepest element.
/// `<html>` is level 1, its `<body>` level 2. A `template`'s contents
/// fragment counts as a level of its own, as it does for every later walk;
/// text, comments and other leaves do not.
///
/// Iterative, so measuring a tree cannot fail the way walking it
/// recursively can — this is what [`crate::check_with_options`] consults
/// before any of the recursive validation layers runs.
pub(crate) fn nesting_depth(document: &Document) -> usize {
    let mut deepest = 0;
    let mut open = vec![document.children(document.root())];
    while let Some(children) = open.last_mut() {
        match children.next() {
            Some(child) => {
                if matches!(
                    document.node(child).kind,
                    NodeKind::Element { .. } | NodeKind::DocumentFragment
                ) {
                    deepest = deepest.max(open.len());
                    open.push(document.children(child));
                }
            }
            None => {
                open.pop();
            }
        }
    }
    deepest
}

/// For every element parsed from a start tag: the start tag's start byte
/// offset mapped to the position just past its `>`. Findings of the later
/// layers are anchored at an element's start, so this turns that anchor into
/// the start tag's range.
pub(crate) fn start_tag_ends(document: &Document) -> HashMap<usize, SourceLocation> {
    let mut ends = HashMap::new();
    let mut stack = vec![document.root()];
    while let Some(id) = stack.pop() {
        let node = document.node(id);
        if let (Some(start), Some(end)) = (node.position, node.end_position()) {
            ends.insert(
                start.byte_offset,
                SourceLocation {
                    line: end.line,
                    column: end.column,
                    byte_offset: end.byte_offset,
                },
            );
        }
        stack.extend(document.children(id));
    }
    ends
}

/// The structural path of the elements that start at the given byte offsets,
/// for findings anchored at an element. Selector-like and independent of
/// source text positions: `html > body > table:nth-child(2) > tbody:nth-child(1)`.
/// `html`, `head` and `body` appear bare (there is only one of each), every
/// other element gets `:nth-child(n)`, `n` counting its element siblings from
/// one in the parser tree (comments and text do not count; a `template`'s
/// content counts as its children). Offsets that are not the start of an
/// element parsed from a start tag are left out; where several elements start
/// at one offset (the parser re-creates formatting elements), the first in
/// document order wins.
pub(crate) fn element_paths(
    document: &Document,
    offsets: impl IntoIterator<Item = usize>,
) -> std::collections::BTreeMap<usize, String> {
    let wanted: std::collections::BTreeSet<usize> = offsets.into_iter().collect();
    let mut paths = std::collections::BTreeMap::new();
    if wanted.is_empty() {
        return paths;
    }

    enum Op {
        Enter {
            id: html5_parser::NodeId,
            nth_element: usize,
        },
        LeaveElement,
    }

    let mut segments: Vec<String> = Vec::new();
    let mut stack: Vec<Op> = vec![Op::Enter {
        id: document.root(),
        nth_element: 0,
    }];

    while let Some(op) = stack.pop() {
        match op {
            Op::LeaveElement => {
                segments.pop();
            }
            Op::Enter { id, nth_element } => {
                let node = document.node(id);
                let is_element = if let NodeKind::Element { name, .. } = &node.kind {
                    let lowered = name.to_ascii_lowercase();
                    let seg = if matches!(lowered.as_str(), "html" | "head" | "body") {
                        lowered
                    } else {
                        format!("{lowered}:nth-child({})", nth_element.max(1))
                    };
                    segments.push(seg);
                    if let (Some(start), Some(_)) = (node.position, node.end_position())
                        && wanted.contains(&start.byte_offset)
                        && !paths.contains_key(&start.byte_offset)
                    {
                        paths.insert(start.byte_offset, segments.join(" > "));
                    }
                    true
                } else {
                    false
                };

                if is_element {
                    stack.push(Op::LeaveElement);
                }

                // Push children in reverse order so preorder traversal runs left-to-right;
                // count element children left-to-right first (`1..=k`).
                let push_start = stack.len();
                let mut elem_idx = 0usize;
                for child in document.children(id) {
                    let idx = if matches!(document.node(child).kind, NodeKind::Element { .. }) {
                        elem_idx += 1;
                        elem_idx
                    } else {
                        0
                    };
                    stack.push(Op::Enter {
                        id: child,
                        nth_element: idx,
                    });
                }
                stack[push_start..].reverse();
            }
        }
    }
    paths
}

/// Maps parser diagnostics onto the crate's public finding model.
///
/// Every diagnostic maps to `Severity::Error`. `html5_parser::ParseError`
/// (unlike xmloxide's old `ParseDiagnostic`, which carried its own
/// Warning/Error/Fatal severity) has no severity of its own — a WHATWG
/// "parse error" (§13.2.2) is just that, a single undifferentiated
/// category, and `html5_parser::ParseErrorKind`'s doc comment doesn't
/// define one either. Treating every occurrence as an error is the
/// straightforward reading of the spec, not a guess at a severity
/// gradient the spec itself doesn't define. `Position`'s line/column are
/// always 1-based and meaningful (no "unknown location" sentinel the way
/// xmloxide's `(0, 0)` was), so the location is always `Some`.
pub(crate) fn findings(parsed: &ParsedHtml) -> Vec<Finding> {
    parsed
        .diagnostics()
        .iter()
        .map(|diagnostic| Finding {
            rule_id: RULE_ID.to_owned(),
            severity: Severity::Error,
            message: diagnostic.kind.to_string(),
            location: Some(SourceLocation {
                line: diagnostic.position.line,
                column: diagnostic.position.column,
                byte_offset: diagnostic.position.byte_offset,
            }),
            detail: None,
        })
        .chain(doctype_findings(parsed.document()))
        .chain(charset_after_1024_findings(parsed.document()))
        .collect()
}

/// The "initial" insertion mode's DOCTYPE handling (§13.2.6.4.1) is a
/// **tree-construction**-level parse error, not a tokenizer one — out of
/// scope for `html5_parser::ParseErrorKind` (Phase 07 there, "Slice 1",
/// deliberately scoped to the 52 named *tokenizer* errors only).
/// Detectable entirely from the
/// already-parsed [`Document`] here instead, with no `html5-parser`
/// change needed: a conforming document has exactly one `Doctype` child
/// of the document root, with name `"html"` and no public/system
/// identifier (or a system identifier of exactly `"about:legacy-compat"`)
/// — anything else is a parse error, classified per the spec's own
/// quirks-mode-detection algorithm.
///
/// **Not covered here** (would need real `html5-parser` tree-construction
/// tracking, not post-hoc tree inspection): a *second*, stray `<!DOCTYPE>`
/// appearing after the document preamble is parse-error-and-discarded by
/// the tree builder per spec (never inserted into the tree at all in most
/// insertion modes), so by the time this function sees the final
/// [`Document`] there is no trace of it left to detect — a documented,
/// accepted residual gap (`html/parser/stray-doctype-novalid.html`).
fn doctype_findings(document: &Document) -> Vec<Finding> {
    let doctype = document.children(document.root()).find_map(|id| {
        let NodeKind::Doctype {
            name,
            public_identifier,
            system_identifier,
        } = &document.node(id).kind
        else {
            return None;
        };
        Some((id, name.as_deref(), public_identifier, system_identifier))
    });

    let Some((id, name, public_identifier, system_identifier)) = doctype else {
        // No `Doctype` node in the tree at all — either genuinely no
        // `<!DOCTYPE>` was ever written, or the first thing the parser
        // saw was a start tag/EOF before one. Either way, WHATWG's
        // "initial" insertion mode's "anything else" branch: a parse
        // error. No natural node position exists to attach here (the
        // implicit `<html>` root is itself synthesized, no source
        // position — see `NormalizedNode::position`'s own doc comment).
        return vec![Finding {
            rule_id: RULE_ID.to_owned(),
            severity: Severity::Error,
            message: "start tag seen without seeing a doctype first, expected \
                      “<!DOCTYPE html>”"
                .to_owned(),
            location: None,
            detail: None,
        }];
    };

    let is_public_id_missing = public_identifier.is_none();
    let is_system_id_missing_or_legacy_compat = matches!(
        system_identifier.as_deref(),
        None | Some("about:legacy-compat")
    );
    if name == Some("html") && is_public_id_missing && is_system_id_missing_or_legacy_compat {
        return Vec::new();
    }

    let location = document.node(id).position.map(|position| SourceLocation {
        line: position.line,
        column: position.column,
        byte_offset: position.byte_offset,
    });
    let message = if matches_limited_quirks_doctype(
        public_identifier.as_deref(),
        system_identifier.as_deref(),
    ) {
        "almost standards mode doctype, expected “<!DOCTYPE html>”"
    } else {
        "obsolete doctype, expected “<!DOCTYPE html>”"
    };
    vec![Finding {
        rule_id: RULE_ID.to_owned(),
        severity: Severity::Error,
        message: message.to_owned(),
        location,
        detail: None,
    }]
}

/// WHATWG's "limited-quirks mode" DOCTYPE conditions (§13.2.6.4.1) —
/// ASCII-case-insensitive `public identifier starts-with` matches, two of
/// which are additionally gated on a non-missing/non-empty system
/// identifier. Deliberately *not* also implementing the much larger
/// "full quirks mode" list right above it in the spec: vnu's own two
/// relevant corpus fixtures (`html/parser/legacy-doctype-novalid.html`,
/// a full-quirks-list match, and `quirky-doctype-novalid.html`, which
/// matches neither list at all) both report the exact same "Obsolete
/// doctype" message — the finer WHATWG quirks/no-match distinction
/// collapses to one vnu message either way, so there is nothing the full
/// list would change here.
fn matches_limited_quirks_doctype(
    public_identifier: Option<&str>,
    system_identifier: Option<&str>,
) -> bool {
    let Some(public_identifier) = public_identifier else {
        return false;
    };
    let starts_with_ci = |prefix: &str| {
        public_identifier.len() >= prefix.len()
            && public_identifier[..prefix.len()].eq_ignore_ascii_case(prefix)
    };
    let system_id_present = !matches!(system_identifier, None | Some(""));

    starts_with_ci("-//W3C//DTD XHTML 1.0 Frameset//")
        || starts_with_ci("-//W3C//DTD XHTML 1.0 Transitional//")
        || (system_id_present && starts_with_ci("-//W3C//DTD HTML 4.01 Frameset//"))
        || (system_id_present && starts_with_ci("-//W3C//DTD HTML 4.01 Transitional//"))
}

fn charset_after_1024_findings(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    fn walk(document: &Document, id: html5_parser::NodeId, findings: &mut Vec<Finding>) {
        let node = document.node(id);
        if let NodeKind::Element {
            name, attributes, ..
        } = &node.kind
        {
            let is_meta = name.eq_ignore_ascii_case("meta");
            let has_charset = is_meta
                && attributes.iter().any(|attr| {
                    attr.name.eq_ignore_ascii_case("charset")
                        || (attr.name.eq_ignore_ascii_case("http-equiv")
                            && attr.value.eq_ignore_ascii_case("content-type"))
                });
            if has_charset {
                // The whole declaration, not only its start, has to be within
                // the first 1024 bytes.
                let ends_late = node
                    .end_position()
                    .is_some_and(|end| end.byte_offset > 1024);
                if ends_late && let Some(pos) = node.position {
                    findings.push(Finding {
                        rule_id: RULE_ID.to_owned(),
                        severity: Severity::Error,
                        message:
                            "A “charset” attribute on a “meta” element found after the first 1024 bytes."
                                .to_owned(),
                        location: Some(SourceLocation {
                            line: pos.line,
                            column: pos.column,
                            byte_offset: pos.byte_offset,
                        }),
                        detail: None,
                    });
                }
            }
        }
        for child_id in document.children(id) {
            walk(document, child_id, findings);
        }
    }
    walk(document, document.root(), &mut findings);
    findings
}

#[cfg(test)]
mod tests {
    // Phase 02 dependency spike (now html5-parser): confirm the parser
    // parses minimal HTML into a tree.
    use html5_parser::NodeKind;

    use super::{findings, parse};

    #[test]
    fn smoke_parses_minimal_html_to_tree() {
        let parsed = parse("<p>Hello <b>world</b></p>");
        let document = parsed.document();
        let root_element = document
            .children(document.root())
            .find(|&node| matches!(document.node(node).kind, NodeKind::Element { .. }))
            .expect("document should have a root element");
        let NodeKind::Element { name, .. } = &document.node(root_element).kind else {
            unreachable!("just matched as Element above");
        };
        assert_eq!(name, "html");
    }

    #[test]
    fn retains_recoverable_parse_diagnostic_with_location() {
        // `<!doctype html>` here specifically so this test isolates the
        // tokenizer-level diagnostic it's named for — without it, the new
        // `doctype_findings` (missing doctype) would also fire, adding an
        // unrelated second finding.
        let parsed = parse("<!doctype html><p>&notAnEntity;</p>");
        let parser_findings = findings(&parsed);

        assert_eq!(parser_findings.len(), 1);
        assert_eq!(parser_findings[0].rule_id, "parser.html5");
        assert!(parser_findings[0].location.is_some());
    }

    #[test]
    fn plain_doctype_html_has_no_doctype_finding() {
        let parsed = parse("<!doctype html><title>t</title>");
        assert!(findings(&parsed).is_empty());
    }

    #[test]
    fn missing_doctype_is_a_finding_with_no_location() {
        // html/parser/no-doctype-novalid.html
        let parsed = parse("<meta charset=utf-8><title>no doctype</title>");
        let parser_findings = findings(&parsed);
        assert_eq!(parser_findings.len(), 1);
        assert_eq!(parser_findings[0].rule_id, "parser.html5");
        assert!(
            parser_findings[0]
                .message
                .contains("without seeing a doctype")
        );
        assert_eq!(parser_findings[0].location, None);
    }

    #[test]
    fn legacy_doctype_with_no_quirks_list_match_is_obsolete() {
        // html/parser/legacy-doctype-novalid.html and
        // quirky-doctype-novalid.html: neither matches the
        // limited-quirks list, both get "obsolete doctype".
        let parsed = parse(
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01//EN" "http://www.w3.org/TR/html4/strict.dtd">"#,
        );
        let parser_findings = findings(&parsed);
        assert_eq!(parser_findings.len(), 1);
        assert!(parser_findings[0].message.contains("obsolete doctype"));
        assert!(parser_findings[0].location.is_some());
    }

    #[test]
    fn quirky_doctype_with_no_system_id_is_also_obsolete() {
        let parsed = parse(r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.0//EN">"#);
        let parser_findings = findings(&parsed);
        assert_eq!(parser_findings.len(), 1);
        assert!(parser_findings[0].message.contains("obsolete doctype"));
    }

    #[test]
    fn html_4_01_transitional_with_system_id_is_almost_standards() {
        // html/parser/almost-standards-doctype-novalid.html
        let parsed = parse(
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
        );
        let parser_findings = findings(&parsed);
        assert_eq!(parser_findings.len(), 1);
        assert!(
            parser_findings[0]
                .message
                .contains("almost standards mode doctype")
        );
    }

    #[test]
    fn about_legacy_compat_system_id_is_not_a_finding() {
        // §13.2.6.4.1's explicit allowance for the "iframe srcdoc"
        // legacy-compat sentinel system identifier.
        let parsed = parse(r#"<!DOCTYPE html SYSTEM "about:legacy-compat">"#);
        assert!(findings(&parsed).is_empty());
    }
}
