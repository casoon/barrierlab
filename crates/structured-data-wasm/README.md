# structured-data-wasm

The WASM boundary over the structured data profiles of
[`web-checks`](https://crates.io/crates/web-checks). It contains **no checks of its own**:
`assess(scripts)` calls `parse_blocks`, `assess_node`, `validate_vocabulary` and
`duplicate_types` and returns the result as plain objects. A missing rule belongs in `web-checks`.

Not yet published: the crate is `publish = false` until its first release. See
[docs/packages/structured-data-wasm.md](https://github.com/casoon/barrierlab/blob/main/docs/packages/structured-data-wasm.md).

## License

MIT
