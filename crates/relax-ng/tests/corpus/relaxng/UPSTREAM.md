# RELAX NG test suites

This directory vendors two unmodified test suites from
[`relaxng/jing-trang`](https://github.com/relaxng/jing-trang):
`spectest.xml` for validation and `compacttest.xml` for the compact syntax.

- Upstream revision: `a6bc0041035988325dfbfe7823ef2c098fc56597`
- Upstream paths: `mod/rng-validate/test/spectest.xml` and
  `mod/rng-schema/test/compacttest.xml`
- License: BSD-3-Clause; see the unmodified upstream `copying.txt` and the
  `.license` files
- Integrity: SHA-256 is recorded in the `.sha256` files and verified by
  `xtask/vendor-testsuite.sh`
- Refresh procedure: run `xtask/vendor-testsuite.sh` (`--check` compares
  without writing); changing the pinned revision or checksum
  requires a corresponding decision entry.

`spectest.xml` is one XML manifest, not a directory-per-case corpus. It contains
385 `testCase` elements at the pinned revision. Each case declares a correct
or incorrect schema and may contain zero or more valid or invalid instance
documents plus referenced resources. Before the validator exists,
`xtask/spectest_inventory.py` assigns document-order IDs of the form
`jing-spectest-0001` and lists every case as `not implemented`.

`compacttest.xml` has 87 `testCase` elements at the pinned revision, each with
one correct or incorrect schema in the compact syntax. A correct one comes with
the same schema in the XML syntax, which the tests here do not use.
