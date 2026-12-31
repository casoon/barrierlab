# Changelog

All notable changes to this crate are documented here. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); this project does not yet promise strict
[SemVer](https://semver.org/) API stability (still `0.x`) but avoids breaking changes without a
version bump.

## [Unreleased]

## [0.6.0] - 2026-12-31

### Breaking

- **API:** `Schema` carries a crate-private compiled expression pool (`compiled_exprs`), so it can
  no longer be constructed with a struct literal or struct-update syntax (`Schema { ..s }`) outside
  the crate (same as `Rule` since 0.3.0; mutate fields on a parsed `Schema` instead).

### Changed

- **Performance:** `Schema` caches parsed XPath 1.0 and 2.0 expressions (`test`, `<let>`,
  `<value-of>`, `<name>`, `xsl:function` bodies and compiled 2.0 rule contexts) in a thread-safe
  lazy pool across `evaluate` calls and uses `DocumentCache` during XPath 2.0 rule matching.
- **Abstract patterns:** parameter substitution (`$param`) expands all parameters of an
  instantiation in one simultaneous single pass (avoiding order-dependent cascading and exponential
  expansion) while respecting XML `NCName` boundaries so `$a` never corrupts `$amount`, and still
  substituting inside string literals and before `:` (e.g. `$ns:r`) per ISO Schematron
  (`iso_abstract_expand.xsl`).

### Fixed

- **Messages:** `<name path="...">` dynamically builds `name(path)` and routes through the
  text-keyed expression pool instead of the pointer-keyed cache, preventing equal-length temporary
  strings from aliasing cached ASTs.
- **XPath 2.0 & `xsl:function`:** rule `@context` splits top-level `|` and `union` branches
  outside predicates/parentheses (without splitting `if`/`for`/`some`/`every` branches) and
  evaluates `/`-anchored paths with top-level whitespace once from the document root. `xsl:function`
  globals include schema-level, active phase-level, and active pattern-level `<let>`s (excluding
  inactive patterns in the selected phase), updated immediately as each `<let>` evaluates in
  sequence so functions called inside `<let>` initializers see current bindings and pattern
  shadowing never leaks stale values. `xsl:param`/`xsl:variable` support prefixed QName names,
  `@name` is trimmed, and SVRL `location_path` handles values containing both `'` and `"` via
  `concat(...)`.
- **Variables:** `<let name="prefix:local">` with an undeclared namespace prefix reports an error
  instead of binding `$local`.
- **Parser hardening:** XML element nesting depth is bounded (256) before `roxmltree` parsing,
  message and literal `<let>` traversal is iterative without recursion, and `<include>` resolution
  limits nesting depth (64) and total expansions (1024).

## [0.5.1] - 2026-12-25

### Fixed

- **`xsl:function`:** `xsl:value-of` and `xsl:text` give `xs:untypedAtomic`, so the declared type of a function converts their result; a function with `as="xs:boolean"` ended in `XPTY0004` (casoon/barrierlab#364).
- **Rule context:** in XPath 1.0 schemas, `rule/@context` can read the schema, phase and pattern `<let>`s, as in 2.0 mode; it ended in an unbound-variable error.

## [0.5.0] - 2026-11-11

### Added

- **XSLT functions:** `xsl:function` declarations run when an XPath 2.0 expression calls them (a
  subset of XSLT: params, variables, `xsl:sequence`, `xsl:if`, `xsl:choose`, recursion); anything
  else leaves the function marked unsupported (`Schema.functions`). Peppol BIS Billing 3.0 and
  XRechnung (UBL, CII) run end to end. Details in `docs/packages/schematron-engine.md`
  (casoon/barrierlab#62).

### Changed

- **Variables:** in XPath 2.0 mode a pattern with `<let>`s and no rule declares variables for the
  whole schema (the idiom of XRechnung's `common.sch`), and a rule `context` can read the variables
  in scope (`Party[$supplierCountry = 'NO']`). `Schema` gained the field `functions` (with the
  feature `xpath2`), so struct literals need a minor version bump (casoon/barrierlab#62).
- **API:** a call of a declared function with an arity the declaration does not have is the
  unknown-function error `XPST0017`, no longer an unsupported-feature error (casoon/barrierlab#62).

## [0.4.0] - 2026-11-11

### Added

- **Query binding:** `queryBinding="xslt2"` and `"xpath2"` run the schema in the XPath 2.0 mode of
  `xpath-eval`; the EN 16931 UBL validation Schematron runs end to end on its example invoices.
  `SchematronEvalError::Query` carries XPath 2.0 errors and `is_unsupported()` tells an incomplete
  run from a failed one. Cargo feature `xpath2`, on by default. Details in
  `docs/packages/schematron-engine.md` (casoon/barrierlab#62).
- **API:** `Schema.xslt_functions` lists the `xsl:function` names a schema declares; calling one
  ends the run as unsupported with the function named (XSLT is not run) (casoon/barrierlab#62).

### Changed

- **Query binding:** `ParseError::UnsupportedQueryBinding` is now raised for bindings other than
  `xslt`, `xpath`, `xslt2`, `xpath2`; `xslt2` and `xpath2` used to be rejected.
  `SchematronEvalError` gained the variant `Query` and `Schema` the field `xslt_functions`, so
  exhaustive matches and struct literals need a minor version bump (casoon/barrierlab#62).

## [0.3.1] - 2026-11-09

### Added

- **API:** SVRL output (barrierlab#79): `evaluate_trace` / `evaluate_trace_with_phase` return the
  run as `Event`s (active patterns, fired rules, fired checks with their `test`), `to_svrl` and
  `to_svrl_with` write them as an SVRL document string, `location_path` builds an XPath location
  for a node from the `Node` trait. No new dependency; `evaluate` and its results are unchanged.

### Changed

- **Scope:** pattern-level `<let>` stays scoped to its pattern, checked against ISO/IEC 19757-3:2016
  3.26 and 5.4.5 (barrierlab#2); the schxslt case `let-pattern-global` is a known difference, not
  a bug. No behaviour change.

## [0.3.0] - 2026-11-06

### Changed

- **Evaluation:** a rule's `context` is parsed once when the schema is loaded and rewritten on the
  XPath AST instead of spliced as a string; contexts of one child step with name test and
  position-free predicates are looked up in a per-document element-name index instead of walking
  the whole document per rule (barrierlab#115). A relative context starting with `/` is now
  absolute (before, `/a/b` matched anywhere).
- **API:** `Rule` carries a crate-private compiled form, so it can no longer be built with a
  struct literal outside the crate.

## [0.2.1] - 2026-10-31

### Added

- **API:** `evaluate_with_cache` evaluates against a caller-held `xpath_eval::DocumentCache`, so
  several schemas checked against one document share it (barrierlab#69).

### Changed

- **Evaluation:** each expression is parsed once per document instead of once per context node,
  `<let>` scopes are no longer copied per node, and `assert`/`report` tests are evaluated as
  booleans. Reports are unchanged.

## [0.2.0] - 2026-08-29

### Breaking

- **API:** `LetBinding.value` is now `LetValue` (was a raw `String`). These public API changes are
  why this is `0.2.0`, not a patch release.
- **API:** `Schema` gains `properties: Vec<Property>` and `query_binding: Option<String>`;
  `MessagePart` gains a `Name` variant; `ParseError` gains `UnsupportedQueryBinding`,
  `CyclicInclude`, `UnresolvableInclude` and `InvalidInclude`.

### Added

- **API:** New public items `Property`, `parse_with_resolver`, `SchemaResolver`/`SchemaSource`/
  `ResolveError` (new `resolver` module).
- **Includes:** `<include href="...">` resolution (issue #2) via
  `parse_with_resolver(xml, base_uri, resolver)`; plain `parse` is unchanged (still
  `ParseError::UnexpectedElement` for `<include>`). A text-substitution pass (`resolve_includes`)
  splices each `<include>`'s resolved root element in, recursively, before any structural parsing,
  so every structural check applies to the expanded result. Only `href` without `#fragment`.
- **Includes:** `<extends href="...">` is deliberately not wired up: the ISO reference
  implementation (`iso_dsdl_include.xsl`) labels it experimental/non-standard, with child-splicing
  rather than element-splicing substitution semantics.
- **Let:** `<let>` with literal-XML (`foreign-element+`) content (issue #3): `LetValue::Literal(String)`,
  pre-computed to the content's string-value at parse time and bound as `Value::String`, as XSLT
  1.0 treats a variable bound to a result-tree fragment by default (usable as a string, not a
  node-set; no `exsl:node-set()` equivalent, consistent with implementing XPath 1.0 only).
- **Messages:** `<name>` message element (issue #4): `MessagePart::Name(Option<String>)`, rendered
  via `xpath-eval`'s own `name()` (`name()`/`name(path)`), reusing its qualified-name formatting.
- **Properties:** `<properties>`/`<property>` (issue #5, ISO Schematron 2016 extension):
  `Schema.properties: Vec<Property>`. The per-check IDREFS attribute `assert|report/@properties` is
  not modeled, like several other unread `assert`/`report` attributes.
- **Query binding:** `schema/@queryBinding` is read and validated (issue #6):
  `Schema.query_binding: Option<String>`; `"xslt"`/`"xpath"` (case-insensitive) run as XPath 1.0,
  anything else is `ParseError::UnsupportedQueryBinding` instead of silently running as XPath 1.0.

### Changed

- **Conformance:** Closes issues #2–#9 and #11 from the conformance tracking (#10) filed after
  0.1.0's release: broader conformance, external resources, literal-XML `<let>`.
- **Ids:** `id` uniqueness is now document-wide (issue #8), not just `pattern`/`diagnostic`:
  `check_document_wide_id_uniqueness` walks the raw XML tree once, before structural parsing, and
  checks every `xsd:ID`-typed element (`pattern`, `rule`, `assert`, `report`, `phase`,
  `diagnostic`, `property`) against one shared id space, matching XML `ID` semantics.
- **Contributors:** Vendored conformance corpus `tests/corpus/schxslt-testsuite/` (issue #9;
  27 cases, MIT-licensed, checksum-pinned, see its `UPSTREAM.md`), run by
  `tests/schxslt_testsuite.rs`. A handful of cases are skipped with a documented reason each
  (`<extends href>`, `pattern/@documents`, comment/PI node kinds the fixture doesn't model, the
  XSLT-only `document()` function), see its `SKIP` list.
- **Contributors:** The corpus surfaced issue #12, deferred: whether pattern-level `<let>` needs
  document-wide rather than per-pattern scope per ISO Schematron 2016 §5.4.5 clause 1. A plausible
  gap, but fixing it would change shipped, tested scoping, so it needs its own ISO-text verification.
- **Contributors:** The roxmltree `Document`/`Node` adapter moved from `tests/integration.rs` to
  `tests/support/mod.rs`, shared with the corpus test, and now normalizes `xmlns=""` (roxmltree's
  `Some("")`) to `None`; otherwise an unprefixed XPath name test silently fails to match (found via
  the corpus fixtures).

### Fixed

- **Context:** `rule/@context="/"`, ISO's bare root-node pattern, produced an invalid, unparseable
  `descendant-or-self::node()//`; the bare path `/` is now used unprefixed (issue #11, found via
  the corpus).
- **Ids:** Two abstract `pattern/@id`s colliding is now an error; the old, narrower check never
  caught it.
- **Let:** A `<let>` on an abstract rule pulled in via `<extends>` is now applied (issue #7):
  `collect_checks` (`src/parser.rs`) collects `<let>`s the way it inlines checks, in document order
  and recursing into `<extends>` where it appears, so an inherited `<let>` shadows or is shadowed by
  the rule's own `<let>`s depending on where `<extends>` stands.

## [0.1.2] - 2026-08-28

### Changed

- **Contributors:** No test caught the union bug below because every fixture in `engine.rs`'s
  suite was flat (`doc_with_root_children`), where a prefixed and a bare relative match coincide for
  a direct root child. New regression tests: `context_union_matches_through_every_alternative`
  (new `doc_with_nested_item` fixture, two levels down) and `split_top_level_union_ignores_nested_pipes`.

### Fixed

- **Context:** Only the first alternative of a `|`-union `context` ever matched: `context="a | b"`
  was evaluated as `descendant-or-self::node()/a | b` (XPath's `/` binds tighter than `|`), so `b`
  ran as a bare relative path from the root, matching only a direct root child named `b`, in
  practice never. Found via `html-conform`'s Phase 08 corpus work.
- **Context:** `context` is now split on top-level `|` (ignoring `|` inside `[...]`, `(...)` and
  quoted strings; new `split_top_level_union` helper) and each alternative is prefixed. No public
  API change (`evaluate`/`evaluate_with_phase` unchanged); single-alternative contexts are
  unaffected, multi-alternative contexts now match strictly more nodes, never fewer.

## [0.1.1] - 2026-08-22

### Changed

- **Internals:** Deduplication found via `cargo judge`'s duplicate-code analysis (22 findings down
  to 0). No public API or observable-behavior change (same 68 unit + 8 integration tests +
  1 doctest, all green before and after).
- **Internals:** `src/parser.rs`: required-attribute-or-`MissingAttribute` reads go through
  `required_attribute()`; "filter children by tag, parse each" positions (`let*`, `param*`,
  `active*`, `ns*`, `phase*`) through `collect_children()`; `role`/message-content extraction
  (shared by `<diagnostic>` and `<assert>`/`<report>`) through `parse_role_and_message()`.
- **Internals:** `src/engine.rs`: every "parse XPath, build variable/namespace hooks, evaluate"
  block (`<let>` binding, check `test`, `<value-of>`) goes through one `evaluate_xpath()` helper.

## [0.1.0] - 2026-08-21

### Added

- **Diagnostics:** `<diagnostic>`/`<diagnostics>`.
- **Ids:** Referential-integrity checking: duplicate `pattern`/`diagnostic` ids, unknown
  `active/@pattern` and `assert|report/@diagnostics` references are parse errors, not silently dropped.
- **Let:** `<let>` variable bindings (schema/pattern/rule/phase level).
- **Messages:** `<value-of>` message interpolation.
- **Patterns:** Abstract patterns/`is-a` (with parameter substitution) and `<rule>` `<extends>`.
- **Phases:** `phase` selection (`evaluate_with_phase`, `#ALL`/`#DEFAULT` semantics).
- **Schema:** Initial release: both ISO Schematron stages targeted by this crate (see `README.md`,
  "Scope and the name \"engine\"") are implemented. Schema parsing (`pattern`/`rule`/`assert`/
  `report`, `<ns>`) and evaluation against a caller-provided document (via `xpath-eval`).
- **Validation:** Unrecognized or misplaced Schematron-namespace elements are parse errors
  (`ParseError::UnexpectedElement`) rather than silently ignored; `README.md`'s support matrix says
  exactly what is and isn't covered.
