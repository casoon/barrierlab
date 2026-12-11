# @casoon/structured-data-wasm

The JSON-LD profiles of [web-checks](https://casoon.github.io/barrierlab/docs/packages/web-checks/)
as WebAssembly, for the browser, Node and Workers. The package translates, it does not judge:
the rules live in the Rust crate. Not yet published to npm.

```js
// Node
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { assess, initSync } from "@casoon/structured-data-wasm";
const wasm = createRequire(import.meta.url).resolve(
  "@casoon/structured-data-wasm/structured_data_wasm_bg.wasm",
);
initSync({ module: readFileSync(wasm) });

const page = assess([JSON.stringify(node1), JSON.stringify(node2)]);
page.blocks[0].nodes[0].assessments; // SchemaRuleAssessment[]
```

- `assess(scripts: string[], productContext?)` returns a `PageAssessment`: `ruleset_version`,
  `schema_org_version`, `blocks` (per script: `issues`, `json_error?`, `nodes` with `types`,
  `assessments` and `vocab_issues`) and `duplicate_types`.
- `rulesetVersion()` and `schemaOrgVersion()` return the versions of the rule table and the
  bundled schema.org vocabulary.
- `collectTypes(scripts)` lists the types on one page; union them over all pages and pass them to
  `assessSiteProfile(profile, foundTypes, ignore?)`, which returns the commonly expected types of
  a site kind (`company`, `local_business`, `blog`, `shop`, `software`, `agency`, `docs`, `event`,
  `association`, `person`, `none`) that occur nowhere in the build, as `{ alternatives, reason }`.
  Hints only. `siteProfiles()` lists all profiles with their expectations.

## License

MIT
