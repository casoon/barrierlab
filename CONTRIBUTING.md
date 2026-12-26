# Contributing

Bug reports and pull requests are welcome. For a larger change, please open an issue first.

## Pull requests

- **One change per pull request**, bug fixes first. If you plan several, say in the issue which one
  comes next and roughly when, so that nobody opens the same change twice.
- **Tests:** a bug fix comes with a test that fails without it. A new rule points to a case from a
  real corpus.
- **Comparisons:** if you compare with another tool such as jing or vnu, add its version and the
  command or script, so that the result can be reproduced.
- **AI-generated code** is fine if you have reviewed it yourself. Please leave out
  `Co-Authored-By` trailers for tools.
- **Language:** code, commit titles and changelogs are in English.

Pull requests are squashed, and you stay the author of the commit. CI for your first pull request
starts once a maintainer approves it.

## Changelog

Each crate has its own `CHANGELOG.md`. Add your entry under `## [Unreleased]`, starting with the
area in bold.

- After a rebase, check that the entry is still under `[Unreleased]`. If there was a release in
  between, it can end up under the released version.
- If the change alters what another crate reports, add an entry there as well. A fix in `relax-ng`,
  for example, can change the findings of `html-conform`.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`html-conform` contains two compiled schemas. If a change in `relax-ng` alters them, regenerate both
and commit them with the change:

```sh
UPDATE_PREBUILT=1 cargo test -p html-conform --features rdfa-lite prebuilt_
```

Whether `html-conform` still agrees with vnu is checked by:

```sh
cargo test --release -p html-conform --test differential -- --ignored
```

Vendored files, such as schemas and test corpora, are not edited by hand. They are updated with the
`vendor-*.sh` scripts in the `xtask` folder of the crate.

## License

Contributions are published under the [MIT license](LICENSE).
