# web-checks

Shared evaluation for web audits. This crate is the middle ground between two
auditors that check the same things on the same site:
[auditmysite](https://crates.io/crates/auditmysite) against a live page in
Chrome, `astro-post-audit` against a built `dist/`. What differs is the
**collection**; what coincides is the **evaluation** — and that lives here.

Two rules keep it small:

1. **Nothing is fetched.** No HTTP, no filesystem, no browser. A host passes in
   text or data, this crate computes.
2. **No wording.** Rule identifiers, severities and report text stay with the
   host — they differ there and are localized. Here you get data and predicates
   a host turns into findings.

```rust
use web_checks::robots::{self, BlockScope};

let robots = robots::parse("User-agent: *\nDisallow: /admin/\n\nUser-agent: GPTBot\nDisallow: /\n");

let gptbot = robots.effective_group("GPTBot").unwrap();
assert!(matches!(gptbot.block_scope(), BlockScope::Full));

let other = robots.effective_group("ClaudeBot").unwrap(); // falls back to `*`
assert!(matches!(other.block_scope(), BlockScope::Partial(_)));
```

## Scope

- `robots` — robots.txt grammar, bot classification, longest-match path rules.
- `meta` — title and meta description length, counted in characters (not bytes),
  with the shared recommended ranges 30–60 and 120–160.
- `social` — OpenGraph and Twitter Card tag lists, presence (empty content counts
  as missing), completeness, valid `twitter:card` values, absolute image URLs.
- `structured_data` — JSON-LD: parse `ld+json` script text into normalized nodes
  (top-level arrays, `@graph`, every `@type` entry, strict schema.org `@context`),
  structural issues as data, per-type property assessment against Google Search
  Central's documented required/recommended properties (with source URL and
  ruleset version), and `@type` values duplicated across blocks.
- `hreflang` — language codes (Google's subset of BCP 47, case-insensitive),
  `x-default`, and whether a page lists itself (`x-default` does not count).
- `third_party` — classify third parties: host or URL, and cookie/storage name →
  provider, category, seat (EU / US / other / unknown), each entry with a
  documented source. Data, no verdict; an unknown host is `None`, not a finding.
- `tech` — technology fingerprints from generator values, asset URLs and response
  headers: CMS, site builder, static site generator, framework, shop, hosting, CDN,
  server, each with confidence and the input that matched. Every fingerprint is
  evidenced by an observed site. `summarize` merges several pages into one stack
  and a site classification; no detection means "not determinable", never "static".
- `site_structure` — size and layout of a site from its sitemap entries, without
  fetching a page: total and per-section counts from URL paths, language prefixes,
  dated paths, child sitemaps by kind (WordPress core, Yoast/Rank Math, Jetpack,
  Shopify names), image/video/news counts, `lastmod` distribution, and a sample
  spread across sections (falling back to the first N URLs).

- `sitemap` (feature `sitemap`, off by default) — sitemap XML: URL set or index,
  entries with `loc`, `lastmod` and image/video/news counts, typed errors.

More families follow one at a time, each checked first for whether it really
asks the same question. "Security" looked like duplication by name; in fact one
tool checks HTTP headers and the other checks HTML.

## AI crawler policy

`robots` answers what a robots.txt asks of AI crawlers: which class a bot belongs
to and whether it is blocked fully, partially or not at all.

A robots.txt is a request, not an enforcement: it is not a form of access
authorization (RFC 9309), and a crawler that ignores it still gets the pages.
Keeping a bot out takes server or CDN rules.

| `BotClass` | What the registry means by it | Examples |
|---|---|---|
| `AiTraining` | collects training data | `GPTBot`, `ClaudeBot`, `CCBot` |
| `AiCitation` | indexes for AI search answers that cite their sources; a block costs visibility there | `OAI-SearchBot`, `Claude-SearchBot`, `PerplexityBot` |
| `UserFetch` | fetches a page because a user asked an assistant or agent for it | `ChatGPT-User`, `Claude-User`, `Perplexity-User` |
| `SearchEngine` | search engine crawler | `Googlebot`, `Bingbot`, `Applebot` |
| `Archive` | web archive | `ia_archiver`, `archive.org_bot` |
| `AiMixed` | both training and answers or grounding | `Google-Extended`, `meta-externalagent` |
| `UnknownAi` | unverified scrapers and SEO bots | `Timpibot`, `AhrefsBot` |
| `General` | known bot without AI relation | `LinkedInBot`, `TwitterBot` |

`classify_bot` also returns `Wildcard` for `*` and `Unknown` for a name the
registry does not have. `robots::known_bots()` lists the registry.

The group that applies to a bot comes from `RobotsTxt::effective_group`:

- Names are compared case-insensitively. A group applies when its `User-agent`
  value is a prefix of the bot's name; the longest such value wins. RFC 9309
  2.2.1 speaks of matching the product token; with the prefix rule a group for
  `Applebot` also applies to `Applebot-Extended` when that bot has no group of
  its own.
- All groups with that name are combined.
- Without such a group the `*` groups apply, combined. A bot with its own group
  does not inherit the `*` rules.
- Without either, nothing is blocked.

`Group::block_scope` then gives `Full` (`Disallow: /` without an `Allow`
exception), `Partial(paths)` (some paths, or everything with exceptions) or
`None`. `Content-Signal:` lines are kept as written in
`RobotsTxt::content_signals`; they are not interpreted and not tied to a group.

The registry is a snapshot, not a census. It follows the operators'
documentation as of web-checks 0.9.0 (2026-11-28); `UserFetch` and `Archive`
are separate classes since 0.10.0. Vendors rename and add crawlers.

The example `ai_crawlers` reads a robots.txt from a path or stdin and prints one
line per known bot:

```sh
cargo run -p web-checks --example ai_crawlers -- robots.txt
```

For this file

```text
User-agent: *
Disallow: /admin/

User-agent: GPTBot
User-agent: ClaudeBot
Disallow: /

User-agent: OAI-SearchBot
Allow: /

User-agent: Applebot
Disallow: /private/

Content-Signal: ai-train=no, search=yes, ai-input=yes
```

the output contains these lines (excerpt):

```text
bot                           class         blocked  rules of
applebot                      SearchEngine  partial  Applebot (/private/)
gptbot                        AiTraining    full     GPTBot
claudebot                     AiTraining    full     ClaudeBot
applebot-extended             AiTraining    partial  Applebot (/private/)
ccbot                         AiTraining    partial  * (/admin/)
oai-searchbot                 AiCitation    no       OAI-SearchBot
chatgpt-user                  UserFetch     partial  * (/admin/)

Content signals:
  ai-train=no, search=yes, ai-input=yes
```

## License

MIT
