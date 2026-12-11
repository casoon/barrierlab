# @casoon/a11y-browser

The DOM collector for the [barrierlab](https://casoon.github.io/barrierlab) rule engine
([`@casoon/a11y-wasm`](https://www.npmjs.com/package/@casoon/a11y-wasm)): it reads a live page into
the arena the rules expect, runs the rules and returns the report. The inspected subtree is not
mutated: probes that need a temporary change restore the state afterwards. A rule that did not run
is reported as not run, never as passed.

```sh
npm i @casoon/a11y-browser @casoon/a11y-wasm
```

```js
import init from "@casoon/a11y-wasm";
import { scan } from "@casoon/a11y-browser/scan";

await init();
const result = scan(document.documentElement);
result.documents[0].report; // Report: findings, rule runs, summary
```

One entry per module, ESM with type declarations, no TypeScript stripping needed:

| Entry | Purpose |
| --- | --- |
| `/scan` | `scan(root, options)`: collector, rules, probes; same-origin iframes as their own scope |
| `/collect` | the DOM collector alone (arena of a live tree) |
| `/live` | `watch(...)`: debounced re-scan of the changed subtree only |
| `/media` | measures autoplaying media |
| `/taborder` | the effective tab order of a scan |
| `/weight` | page weight, timings and layout shift from the Performance API |
| `/report` | the report types |
| `/visual`, `/visual-entry` | optional visual checks on top of `@casoon/visual-wasm` |

`@casoon/visual-wasm` is an **optional peer dependency**: only `/visual-entry` imports it at
runtime. Install it if you use that entry; everything else works without it.

Comments in the sources refer to decisions of the LiveAudit project, where the collector
originated (`docs/decisions.md` there).

- [Documentation](https://casoon.github.io/barrierlab/docs/packages/a11y-browser/)
- [Source](https://github.com/casoon/barrierlab/tree/main/packages/a11y-browser)

## Verify

Releases are built in GitHub Actions and published with npm provenance. The attestation ties the
package on npm to the commit and workflow that built it:

```sh
npm audit signatures
```

## License

MIT
