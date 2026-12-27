//! Runs the vendored official test suite of the compact syntax
//! (`tests/corpus/relaxng/compacttest.xml`, see `UPSTREAM.md`): every
//! `testCase` has a schema that is `<correct>` or `<incorrect>` compact syntax.
//!
//! What this crate still gets wrong is listed in
//! `tests/compacttest_known_failures.txt`, checked in both directions: a case
//! that starts to pass has to be removed from the list.

use std::collections::BTreeSet;

use relax_ng::{ResolveError, SchemaResolver, SchemaSource, SchemaSyntax, parse, simplify};
use roxmltree::Document;

const SUITE: &str = include_str!("corpus/relaxng/compacttest.xml");
const KNOWN_FAILURES: &str = include_str!("compacttest_known_failures.txt");

struct NoResolver;

impl SchemaResolver for NoResolver {
    fn resolve(&self, href: &str, _base_uri: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new(format!("no resolver for `{href}`")))
    }
}

/// Whether `schema` is accepted as compact syntax. `simplify` only counts for
/// the name class rules of §4.16, which the compact grammar includes and this
/// crate checks there. Its other errors say nothing about the syntax: many
/// correct cases are fragments, such as a lone `foo`.
fn is_accepted(schema: &str) -> bool {
    let source = SchemaSource::new(schema, "", SchemaSyntax::Compact);
    parse(&source).is_ok_and(|document| {
        !simplify(&document, &NoResolver).is_err_and(|error| error.to_string().contains("§4.16"))
    })
}

#[test]
fn compact_syntax_test_suite() {
    let suite = Document::parse(SUITE).expect("the suite is well-formed XML");
    let failures: BTreeSet<u32> = suite
        .descendants()
        .filter(|node| node.has_tag_name("testCase"))
        .filter_map(|case| case.children().find(|n| n.has_tag_name("compact")))
        .flat_map(|compact| compact.children())
        .filter(|node| node.has_tag_name("correct") || node.has_tag_name("incorrect"))
        .filter(|schema| {
            is_accepted(schema.text().unwrap_or_default()) != schema.has_tag_name("correct")
        })
        .map(|schema| suite.text_pos_at(schema.range().start).row)
        .collect();
    let known: BTreeSet<u32> = KNOWN_FAILURES
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.parse().expect("a line number"))
        .collect();

    let new: Vec<_> = failures.difference(&known).collect();
    let fixed: Vec<_> = known.difference(&failures).collect();
    assert!(
        new.is_empty(),
        "lines of compacttest.xml that fail: {new:?}"
    );
    assert!(
        fixed.is_empty(),
        "pass now, remove them from compacttest_known_failures.txt: {fixed:?}"
    );
}
