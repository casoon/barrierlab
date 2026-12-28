---
title: "page-resources-wasm"
description: "Third-party providers and render-blocking elements from web-checks as WebAssembly."
order: 28
---

`third_party` and `render_blocking` of `web-checks` as WebAssembly, for a host that looks at a
running page: who serves a resource from another origin, and which elements in `<head>` hold back
rendering. The package translates, it does not judge.

## Status

npm package `@casoon/page-resources-wasm`, not published yet. The release path is the one of the
other WASM packages (tag prefix `page-resources-wasm-npm-v` in `release-npm.yml`,
[Releases](https://github.com/casoon/barrierlab/blob/main/docs/releasing.md)); the first version has
to be published by hand. The crate is not on crates.io (`publish = false`). Written for the page
weight view of liveaudit.

## Public surface

- `classifyUrls(urls: string[]): (ThirdPartyMatch | null)[]`: one entry per URL, in order. A
  `ThirdPartyMatch` is `{ id, name, category, jurisdiction, source }`; the category follows the path
  rules of `classify_url`. `null` means the host is not in the list, or the URL is not absolute.
- `isBlockingScript(type, hasAsync, hasDefer): boolean` and
  `isBlockingStylesheetMedia(media): boolean`: the attributes of a `<script src>` or
  `<link rel="stylesheet">` in `<head>`; an absent attribute is `null` or `undefined`.
- `rulesetVersion(): string`: the date of the provider list.

The TypeScript types are hand-written; a test compares fields, categories and jurisdictions with the
serialisation and the provider list.

## Building

`packages/page-resources-wasm/build.mjs` builds like the other WASM packages and checks the size
budget (24 KiB gzip; measured 22.9 KiB with `wasm-opt`). `npm test` runs the Node tests against
`pkg/`.

## Dependencies

Downward: `web-checks`. Upward: nobody inside this repository.

## Limits

The package sees only what the host passes in. A script inserted by another script is asynchronous
without carrying the attribute, and a stylesheet can change its `media` after loading: the host has
to pass the state that applied. Whether a provider may load before consent is a legal question and
not answered here.
