# Regression tests

Project-specific regressions live here, separate from the unmodified
third-party RELAX NG conformance corpus in `tests/corpus/relaxng/`.

- `manual/`: a schema in several files for the long documents that `tests/large_documents.rs`
  and `tests/jing.rs` generate (`tests/common/manual.rs`). `figure.rnc` and `figure.rng` are the
  same pattern in both syntaxes.
