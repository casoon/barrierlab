# Changelog

All notable changes to this crate are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Releases up to 0.2.1 are described
in the git history only.

## [Unreleased]

## [0.2.14] - 2026-12-31

### Added

- **API:** `StreamValidator::reset` and `StreamValidator::finish_and_reset` reuse a streaming
  validator and its compiled pattern interner across documents without reallocating derivative
  tables.
- **API:** `Validator` (`Schema::validator`) validates multiple `Element` trees while reusing the
  derivative interner across runs.
- **Benchmarks:** `benches/validate.rs` covers 1,000,000-element streaming vs. tree validation and
  cold vs. warm multi-document validation on the 108,000-element manual.

### Fixed

- **Nesting:** a schema nested deeper than 64 levels, including nested annotations such as
  `[ a [ a [ … ] ] ]`, is an error in either syntax. It used to overflow the stack.
- **Definitions:** a chain of thousands of definitions no longer overflows the stack. Through more than
  512 nested patterns without an `element` it is a schema error. Illegal recursion (§4.19) through
  `attribute`, `list`, and `data`/`except` is also rejected at compile time.
- **Definitions:** a schema whose definitions each name the next one twice, as in `a = b | b`, compiles in
  linear time. It used to double the work with every definition.
- **Compact syntax:** a second repetition operator, as in `text?*`, and unparenthesized `|` mixed
  with `-` in a name class, as in `element * - a | b { empty }`, are syntax errors, as the grammar
  asks for.
- **Compact syntax:** all 87 cases of the official RELAX NG Compact Syntax test suite
  (`compacttest.xml`) now pass (`tests/compacttest_known_failures.txt` is empty), covering
  annotation attributes and elements after primary patterns, C1 control-character rejection,
  default-namespace inheritance on bare `<value>` tokens, `div` grammar blocks, and grammar-level
  annotations.
- **Serialization:** `Schema::from_bytes` iteratively rejects cyclic unguarded `Ref` graphs and
  overly deep patterns or name classes in crafted `.rngc` artefacts without overflowing the stack
  even on 100,000-element `Ref` chains.
- **XSD datatypes:** `xsd:float` parses at IEEE-754 single precision (`f32`) rather than `f64`,
  only `"INF"`, `"-INF"` and `"NaN"` are accepted as special float/double literals (rejecting Rust
  `"inf"`/`"Infinity"` spellings), and `time`, timezone offsets and `duration` enforce strict XSD
  lexical digit rules.

## [0.2.13] - 2026-12-30

### Added

- **API:** `StreamValidator::findings` gives the findings so far, so a caller can stop early.

### Changed

- **Validator:** a `choice` with eight or more literals looks a value up in a set instead of
  comparing it with every literal, and a `pattern` facet no longer clones its compiled expression
  for each value.
- **Validator:** element and attribute names met lately are recognized by comparison, without
  hashing the name and its namespace again.

### Fixed

- **Compact syntax:** strings in three quotes, `"""…"""` and `'''…'''`, which can contain quotes and
  line breaks. They were a syntax error.
- **Compact syntax:** escapes with more than one `x`, such as `\xx{66}`, and `\x` without a `{`, as in
  the quoted name `\xfoo` or in a string. Both were syntax errors.

## [0.2.12] - 2026-12-29

### Changed

- **Schema:** a `data`, `value` or `list` that is repeated, such as `string*`, is a schema error, as
  section 7.2 of the specification asks for. Such a schema used to compile.

### Fixed

- **Validator:** a missing attribute is reported where the schema offers an element in its place and
  more content follows, as in `(attribute x { text } | element c { empty }), element a { empty }`.
  Such a document passed as valid.
- **Schema:** a definition that `start` does not reach no longer makes a correct schema fail to
  compile. It is removed before the restrictions of section 7 are checked (4.19, 4.20), and
  `definition_count` no longer counts it.

## [0.2.11] - 2026-12-29

### Added

- **Tests:** the official test suite for the compact syntax (`compacttest.xml` from jing-trang) runs
  next to the one for validation. 65 of its 87 cases pass; the others are listed in
  `tests/compacttest_known_failures.txt`.

### Changed

- **Validator:** a text is derived once per pattern where no `data`, `value` or `list` compares it,
  not once per text. HTML pages validate about 10% faster.

### Fixed

- **Memory:** it no longer grows with the document when elements keep bringing new mixes of
  optional attributes, new attribute names or new namespace declarations. Once the validator's
  tables take roughly 16 MB, it drops the patterns no open element needs.
- **Compact syntax:** a datatype without parameters can have an exception, as in
  `xsd:token - "x"`. That was a syntax error; it only worked after `{ … }`. An exception mixed with
  another operator without parentheses, as in `string { … } - "x" | "y"`, is now the syntax error
  the specification asks for.
- **Compact syntax:** `~` joins strings, as in `"it's" ~ ' "x"'`. That was a syntax error outside of
  annotations.

## [0.2.10] - 2026-12-27

### Changed

- **Validator:** an attribute whose content is `text` is derived once per name, not once per value.
  Ids and URLs rarely repeat, so documents with many of them validate in about half the time.

## [0.2.9] - 2026-12-26

### Fixed

- **Compact syntax:** `include "…" inherit = prefix` and `external "…" inherit = prefix` hand that
  namespace to the referenced file. The clause was parsed and then ignored, so unprefixed names
  there ended up in the including file's `default namespace`, or in none.
- **Composition:** the inherited namespace also crosses from one syntax to the other: a `default
  namespace` reaches a referenced file in the XML syntax, and `ns` one in the compact syntax.
- **Compact syntax:** a quoted identifier (`\list`, `\start`) is the name without its backslash and
  never a keyword. The backslash used to stay in the name, so `element \list { … }` matched no
  document.
- **Whitespace:** a no-break space or another Unicode space is no longer taken for whitespace.
  Between elements, or inside an element whose content is `empty`, it was ignored; it is now
  reported as unexpected text. XSD values and the names in a schema are trimmed the same way.
- **Dates:** a date or time value with a non-ASCII character near its end, such as U+FEFF before
  `2026`, no longer panics. Years far beyond the usual range compare correctly; they overflowed.

## [0.2.8] - 2026-12-26

### Fixed

- **Validation:** several elements of the same name in one content model, told apart by their
  attributes or content, now keep their order and number. `a*, b?` with both an `element s` also
  accepted `b` before `a` and `b` twice: a child was matched against the content of all candidates
  at once and the parent moved on as if it had been each of them.
- **Validation:** an element that contains only whitespace also matches a pattern for no content
  (specification 6.2.7) when another branch accepts the text but needs more after it.

## [0.2.7] - 2026-12-25

### Fixed

- **totalDigits:** the facet is a maximum, not the exact number of digits.
- **pattern:** the value is matched after the whitespace handling of its type; for `string` surrounding white space is no longer trimmed.
- **List types:** empty `NMTOKENS`, `IDREFS` and `ENTITIES` are rejected.
- **Dates:** days that do not exist in their month (`2026-02-31`) and the year `0000` (XSD 1.0) are rejected.

## [0.2.6] - 2026-11-11

### Changed

- **Internals:** the tree path (`validate`, `validate_with_options`, `Schema::validate`) now runs
  on the `StreamValidator` core and only turns the `Element` tree into events, so there is one
  implementation of the derivation steps (barrierlab#77). Findings, their order and the opt-in
  recovery are unchanged; `Element::Location` still needs no `Clone`.

### Fixed

- **Memory:** the memo of attribute derivatives kept one entry per distinct attribute value, so
  unique ids or URLs made memory grow with document size, also in `StreamValidator`. It now holds
  at most 1,024 values per pattern and attribute name; findings are unchanged. On 1,000,000
  elements the push path peaks at 0.3 MiB instead of 302 MiB. Numbers:
  [Measured](https://casoon.github.io/barrierlab/docs/packages/relax-ng/#measured).

## [0.2.5] - 2026-11-10

### Added

- **API:** `StreamValidator` (also `Schema::stream_validator`) and `StreamError` validate a
  document from `start_element`/`text`/`end_element` events without an `Element` tree; the findings
  equal those of `validate` (barrierlab#77). No new dependencies.
- **Datatypes:** `pattern` facets accept the XSD name escapes `\i`, `\I`, `\c`, `\C` and
  character-class subtraction (`[\i-[:]]`); the `regex` crate knows neither (barrierlab#173).
- **API:** `validate_with_options`/`Schema::validate_with_options` with `ValidationOptions` add an
  opt-in recovery after an unexpected element: its subtree is checked against the element's
  definitions elsewhere in the schema, and the extra errors report `is_recovered()`. Off by
  default; the verdict and the plain error list are unchanged. The tree walk only; `StreamValidator` has no recovery (barrierlab#76).

## [0.2.4] - 2026-11-09

### Added

- **API:** feature `serialize` adds `Schema::to_bytes`/`from_bytes`, a stable, versioned binary
  form of the compiled schema that a host can build once and load instead of compiling
  (barrierlab#72). Malformed input is a `LoadError`; no new dependencies.

### Changed

- **Datatypes:** XSD `pattern` facets compile their regular expression once per thread instead of on
  every value check (barrierlab#70); results are unchanged.
- **Validator:** document names, attribute values and namespace bindings are hashed once per lookup
  instead of two to four times (name interning, value memo, table growth), still with a randomly
  seeded SipHash so documents cannot be crafted to collide. Schema validation of large real HTML
  pages is about a fifth faster (barrierlab#70); results are unchanged.

## [0.2.3] - 2026-10-31

### Changed

- **Validator:** attribute and child-element events skip every `ref` whose definition cannot
  lead to a matching name, instead of walking it each time. On real HTML pages validation does
  about half the work (astro-post-audit#109); results and their order are unchanged.
- **Validator:** patterns are interned during validation, so equal patterns are shared and
  compared by number; nullability and element and attribute derivatives are computed once per
  pattern, and `ref` is resolved by position instead of by name. On top of the change above,
  schema validation of real HTML pages runs 20–60 times faster (barrierlab#65); results are
  unchanged.

## [0.2.2] - 2026-10-27

### Fixed

- **Validator:** `validate` no longer recurses once per element nesting level; open elements are
  kept on a heap stack, so arbitrarily deep documents cannot overflow the call stack
  (auditmysite#783). Results and their order are unchanged.