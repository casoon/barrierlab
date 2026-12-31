# Changelog

All notable changes to this crate are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Release 0.1.0 is described in the
git history only.

## [Unreleased]

### Fixed

- **Host sources:** `://` inside the URL path of a host source without an explicit scheme (such as `example.com/path://x`) is no longer mistaken for a scheme separator.
- **`frame-ancestors` & `report-to`:** an empty `frame-ancestors` source list is rejected as invalid, and single-token directives (`ValueGrammar::Token`, e.g. `report-to`) reject extra whitespace-separated tokens.

## [0.1.2] - 2026-12-25

### Fixed

- **Source lists:** The path of a host source follows RFC 3986 `path-absolute`, as CSP3 requires.
  A token with a query, a fragment, a second leading slash or other foreign characters is no longer
  recognised as a host source.

## [0.1.1] - 2026-11-06

### Fixed

- **Source lists:** `'none'`, keyword sources, the `'nonce-` prefix and hash algorithm names
  match ASCII case-insensitively, so `'UNSAFE-INLINE'` or `'SHA256-…'` are recognised; nonce and
  hash values keep their case (#38). `parse_hash_expression` accepts upper-case algorithm names
  for the same reason.
