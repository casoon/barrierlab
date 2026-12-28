# @casoon/page-resources-wasm

Two checks of [web-checks](https://casoon.github.io/barrierlab/docs/packages/web-checks/) as
WebAssembly, for a page that is running: who serves a third-party resource, and which elements in
`<head>` block rendering. The package translates, it does not judge: provider list and rules live
in the Rust crate.

```bash
npm install @casoon/page-resources-wasm
```

```js
import init, { classifyUrls, isBlockingScript } from "@casoon/page-resources-wasm";
await init();

classifyUrls(["https://www.google-analytics.com/analytics.js", "https://cdn.example.org/a.js"]);
// [{ id: "google-analytics", name: "Google Analytics", category: "analytics", … }, null]

isBlockingScript(script.getAttribute("type"), script.async, script.defer);
```

- `classifyUrls(urls)` returns one entry per URL: `{ id, name, category, jurisdiction, source }`
  or `null`. `null` means unknown, not "first party" and not "harmless".
- `isBlockingScript(type, hasAsync, hasDefer)` and `isBlockingStylesheetMedia(media)` take the
  attributes of a `<script src>` or `<link rel="stylesheet">` in `<head>`.
- `rulesetVersion()` returns the date of the provider list.

## License

MIT
