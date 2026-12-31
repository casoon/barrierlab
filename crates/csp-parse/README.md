# csp-parse

Parses a `Content-Security-Policy` header ([CSP Level 3](https://www.w3.org/TR/CSP3/))
into policies, directives and source expressions, and tells you which parts are
not valid. No dependencies.

Use it to lint a policy in CI, to build a CSP editor or to read the policy of a
page you scan. It does not decide whether a request would be blocked; for that,
use [`content-security-policy`](https://crates.io/crates/content-security-policy).
`parse_hash_expression` also reads the hashes of `integrity` attributes
(Subresource Integrity).

## Usage

```rust
use csp_parse::{parse_policy_list, DirectiveValue};

let list = parse_policy_list("default-src 'self'; script-src 'self' 'nonce-abc123'");
for directive in &list.policies[0].directives {
    match directive.value() {
        DirectiveValue::SourceList(source_list) => println!("{}: {source_list:?}", directive.name),
        other => println!("{}: {other:?}", directive.name),
    }
}
```

See [`examples/parse.rs`](examples/parse.rs) (`cargo run --example
parse`) for a fuller, runnable example.

Parsing is deliberately lenient/infallible, matching CSP's own
forward-compatible design: an unrecognized directive name, an
unrecognized `source-expression` token, or a byte outside a
production's allowed character class does not fail the whole parse —
it's still reported structurally, with per-item validity queryable
separately (`Directive::name_is_valid`/`value_is_valid`,
`DirectiveValue::Unknown`, `SourceListEntry::expression: None`, …).

### Directive registry scope

The directive → value-grammar registry (`registry_lookup`) is a
snapshot of CSP3's directive set at the time this crate was written,
not a permanent guarantee of completeness — new directives get added to
the spec over time faster than the rest of the grammar changes. An
unregistered directive name is not an error (CSP3 itself treats unknown
directives as forward-compatible, not invalid); it just doesn't get a
structured `DirectiveValue` (falls back to `DirectiveValue::Unknown`,
with its raw name/value still available via `Directive`).

### Reuse for Subresource Integrity hash expressions

`parse_hash_expression` parses exactly the `hash-algorithm "-"
base64-value` grammar shared between CSP's `hash-source` (used inside
a `source-list`, quoted: `'sha256-...'`) and Subresource Integrity's
unquoted `integrity=""` hash tokens (`sha256-...`, no quotes). It's
exported as its own building block so callers that only need to
validate/parse SRI hash expressions can use it directly, without
depending on the rest of this crate's CSP-specific parsing.

## Conformance

No official CSP grammar-only testsuite exists to vendor (web-platform-tests'
CSP tests are browser-enforcement tests, not syntax tests); conformance
confidence instead comes from the unit test matrices plus
`tests/spec_examples.rs`.

## Package name and versioning

Published on crates.io as `csp-parse`. The current `0.1.x` is a
pre-release working version, not a semver commitment — breaking changes
to the public API are still expected before a `1.0` release. After
that, this crate follows normal semver.

## License

MIT — see [LICENSE](LICENSE).
