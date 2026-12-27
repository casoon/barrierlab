---
title: "web-checks"
description: "The shared evaluation of two auditors: robots.txt, meta lengths, OpenGraph and Twitter Cards, structured data, hreflang."
order: 14
---

The shared evaluation of two auditors that check the same thing on the same page:
auditmysite via a live page in Chrome, astro-post-audit via a built
`dist/`. The collection differs, the evaluation is the same.

## Status

On [crates.io](https://crates.io/crates/web-checks), used by auditmysite and
astro-post-audit. Families `robots`, `meta`, `social`, `structured_data`, `hreflang`,
`third_party`, `tech`, `site_structure` and `sitemap` (behind the feature of the
same name). `tech` and `site_structure` serve the site profile of
auditmysite (casoon/auditmysite#1291) and so far have one consumer. More follow individually; render-blocking was examined and stays out (shared, it would be about
five lines, the rest are different checks).

## What the package does not do

- **It fetches nothing.** No HTTP, no file system, no browser.
- **It words nothing.** Finding identifiers, severities and texts stay with the
  host; they differ there and are multilingual. What lives here is data and
  predicates.

The second is a decision against the first draft: shared
`Finding` return values would have forced unifying the identifiers of both tools.
That is a separate, visible decision — not the side effect of a move.

## Structure

```mermaid
flowchart LR
  a["auditmysite\nrobots.txt via HTTP"] --> txt["robots.txt as text"]
  b["astro-post-audit\ndist/robots.txt"] --> txt
  txt --> parse["robots::parse"]
  parse --> groups["Group\nuser_agent · allows · disallows · crawl_delay"]
  parse --> sm["sitemaps"]
  groups --> cls["classify_bot → BotClass"]
  groups --> pd["path_is_disallowed\nlongest rule wins"]
  cls & pd & sm --> host["Host findings\n(own identifiers, own language)"]
```

## What the merge uncovered

The two tools contradicted each other on the same bots — on the same page
they would have reported opposite things:

| Bot | auditmysite | astro-post-audit | now |
|---|---|---|---|
| GPTBot | Training | **Citation** | Training |
| ClaudeBot | Mixed | **Citation** | Training |
| anthropic-ai | Mixed | **Citation** | Mixed |

What counts is what the vendors themselves write: OpenAI separates `GPTBot`
(training) from `OAI-SearchBot` (search), Anthropic `ClaudeBot` from
`Claude-SearchBot` and `Claude-User`. The search variants were missing from both
registries and are now included.

Since 0.9.0 the registry follows the current operator documentation:
`ClaudeBot` counts as training, `Google-Extended` as mixed, `Applebot` and
`GoogleOther` as search engines. `Content-Signal:` lines are kept in
`RobotsTxt::content_signals`.

Since 0.10.0 `BotClass` separates a fetch triggered by a user's request
(`UserFetch`: `ChatGPT-User`, `Claude-User`, `Perplexity-User`, `DuckAssistBot`,
`MistralAI-User`) from AI search indexing (`AiCitation`), and web archives
(`ia_archiver`, `archive.org_bot`) get their own class `Archive`. Blocking a
bot is not all-or-nothing either: `block_scope` returns `None`, `Partial(paths)`
or `Full` for a group, with `Allow` exceptions resolved by RFC 9309 specificity,
and `RobotsTxt::effective_group(user_agent)` picks the group that actually applies
to a bot (most specific match, groups of the same agent merged, else `*`).

That is the yield of this slice: not fewer lines, but **one** answer
instead of two contradictory ones. For astro-post-audit the findings change
accordingly — "AI citation bot blocked" becomes, for GPTBot,
"AI training bot blocked", which is the usual and unremarkable situation.

### `meta` and `social` (0.3.0)

Both tools checked title and description length with the same limits
(60 / 160) — and both in **bytes**: an umlaut counted twice, "Überschrift"
was too long sooner than "Ueberschrift". `meta::length` counts characters after
browser-style whitespace collapsing. The minimum lengths (30 / 120) existed
only in auditmysite; the package carries both limits, the host decides which
it reports.

For OpenGraph, a tag counted as present in auditmysite as soon as the element
existed, in astro-post-audit only with content. Now uniform: empty
content counts as missing. The value checks from astro-post-audit (`twitter:card` only
`summary`, `summary_large_image`, `app`, `player`; `og:image` absolute) are
now available to both.

### `structured_data` (0.4.0)

Both tools evaluate JSON-LD, and their tables contradicted each other on
almost every shared type. The basis is now auditmysite's table, because it is
documented: every assessment references the Google Search Central page on the
feature and carries the table's version. The decisions in detail:

| Point | astro-post-audit | auditmysite | now |
|---|---|---|---|
| Presence | key exists | not empty | not empty (`""`, `null`, `[]`, `{}` count as missing) |
| `@context` | substring `schema.org` | exact, lists, `@vocab`, inheritance in `@graph` | exact like auditmysite; missing and foreign kept separate; under a foreign context only full schema.org IRIs count as a type (JSON-LD 1.1) |
| Root list, `@type` list | not resolved, only first type | resolved, all types | resolved, all types |
| Organization, Person, WebSite | `name` (and `url`) required | recommendations only | recommendations only (as Google documents it) |
| Article | `headline` required | recommendations only | recommendations only |
| NewsArticle `publisher` | required | — | recommended |
| WebSite `potentialAction` | low | — | not checked since 0.9.0 (sitelinks search box retired in 2024); `alternateName` is recommended instead (Google site names) |
| LocalBusiness | `name` required | `name`, `address` required | `name`, `address` required |
| FAQPage | `acceptedAnswer` per question | only `mainEntity` | both, plus `name` per question and `text` per answer (Google FAQ) |
| BreadcrumbList | `name` also via `item.name` | ≥ 2 entries, `item` except for the last, `name` directly | ≥ 2 entries, `item` except for the last, `name` also via `item.name` |
| Duplicate `@type` across blocks | yes | no | `duplicate_types`, the host switches it |
| Service, SoftwareSourceCode, CreativeWork, CreativeWorkSeries, CollectionPage | — | — | recommendations only (schema.org, no Google feature); `CreativeWork` matches only the exact types `CreativeWork` and `CreativeWorkSeries`; `CollectionPage` is assessed twice (`item_list` as before, plus `collection_page`) |
| FAQPage availability | `limited` | — | `retired`: Google stopped showing FAQ rich results on 7 May 2026 and removed the documentation (Search Central changelog, 8 May and 15 June 2026); the required-property check stays, `FAQPage` remains valid schema.org |
| ImageObject (`image_metadata`) | — | — | Google image metadata: required `contentUrl` (`url` accepted as fallback) and one of `creator`, `creditText`, `copyrightNotice`, `license`; recommended those four, `contentUrl` and `acquireLicensePage`. Only a node whose `@type` is `ImageObject` is assessed; an `ImageObject` nested in another node is assessed when the host passes it in |
| CreativeWork family with `isAccessibleForFree: false` (`paywalled_content`) | — | — | Google paywalled content: an extra assessment next to the profile of the type (Article etc.), only when `isAccessibleForFree` is `false` or `"False"`/`"false"`. Google lists `isAccessibleForFree` as the only required property; `hasPart` with `@type` `WebPageElement`, `isAccessibleForFree` false and `cssSelector` is recommended and checked per entry |
| DiscussionForumPosting, SocialMediaPosting (`discussion_forum`) | — | — | Google discussion forum: required `author` with `author.name`, `datePublished` and one of `text`, `image`, `video`; recommended `author.url`, `comment`, `commentCount`, `dateModified`, `headline`, `interactionStatistic`, `isPartOf`, `url`. Google waives the content property for a post that stands for another page with its own `url`; that is not visible in the markup and is not checked. Both types are still assessed as an article as well; a nested `Comment` is not assessed |
| QAPage (`qa_page`) | — | — | Google Q&A page: required `mainEntity` with `name`, `answerCount` (`0` counts) and `acceptedAnswer` or `suggestedAnswer`, and `text` per answer; recommended `author`, `datePublished`, `text`, `upvoteCount` on the question and `url`, `author`, `datePublished`, `upvoteCount` on each answer. `QAPage` is still assessed as a web page as well |
| Course, ItemList of courses (`course_list`) | — | — | Google course list (`context_dependent`: carousel on a summary page): `Course` requires `name` and `description`, recommends `provider`. An `ItemList` with `Course` entries gets the same assessment next to `item_list`: at least three courses, each with `name` and `description`. The retired course info is not modelled |
| EmployerAggregateRating (`employer_aggregate_rating`) | — | — | Google employer aggregate rating: required `itemReviewed` (an `Organization`), `ratingValue` and `ratingCount` or `reviewCount`; recommended `bestRating`, `worstRating` |
| Review, AggregateRating, `review` and `aggregateRating` on supported types (`review_snippet`) | `review`/`aggregateRating` present (Product, SoftwareApplication) | — | Google review snippet: a standalone `Review` requires `author` (name shorter than 100 characters), `itemReviewed.name`, `itemReviewed.@type` (a supported type or subtype), `reviewRating.ratingValue`; a standalone `AggregateRating` requires `itemReviewed.name`, `itemReviewed.@type`, `ratingValue`, `ratingCount` or `reviewCount`. The author-name limit also applies to nested `review` entries (`review[i].author.name`). A node of a supported type (Book, Course, Event, LocalBusiness, Movie, Product, Recipe, SoftwareApplication, CreativeWorkSeason/Series, Episode, Game, HowTo, MediaObject, MusicPlaylist, MusicRecording, Organization and subtypes) with `review` or `aggregateRating` gets an extra assessment of the embedded values (the node `name` replaces `itemReviewed.name`; recommended `datePublished`, `bestRating`, `worstRating`). `bestRating` and `worstRating` are only recommended when `ratingValue` is not a number from 1 to 5, since Google assumes that scale without them (a percentage, a fraction or a value outside 1–5 keeps the recommendation). Organization and LocalBusiness add the manual check `review_not_self_serving`. The presence checks in Product snippet and Software app stay as they were |
| Event, Recipe, VideoObject, JobPosting, SoftwareApplication, ProfilePage, CollectionPage, ItemList, Merchant Listing | — | yes | yes |

Since 0.10.0 the package carries an offline snapshot of the schema.org vocabulary
(`SCHEMA_ORG_VERSION`, currently 29.0): the type hierarchy (`is_known_type`,
`parent_types`, `is_subtype_of`), typo suggestions (`suggest_type`,
`suggest_property`) and `validate_vocabulary`, which reports unknown types and
properties, properties outside the domain of the type and values outside the range
as `VocabIssue`. `assess_node` uses the hierarchy: a subtype of `LocalBusiness`,
`WebPage`, `Organization` or `Article` is assessed with the rule of its parent
(a `Restaurant` like a `LocalBusiness`), the result keeps the concrete type.
`extract_entity_summary` condenses a node to `id`, `name`, `url`, `address` and `geo`
for checks across pages. Whether a finding results from this stays with the host.

Two things that used to be sentences became data in the move: the hints
for manual review (`ManualReview` instead of English sentences) and the structural problems
(`StructuralIssue` instead of message text). Labels of the features and
status texts stay with the host.

Comparison with visible content (needs the rendered page), consistency across
all pages of a build, Microdata and RDFa stay out. The one build-wide question is the
site profile below.

#### Site profiles

For a declared kind of website (`SiteProfile`: `company`, `local_business`, `blog`, `shop`,
`software`, `agency`, `docs`, `event`, `association`, `person`, `none`) the package lists the
schema.org types that are standard for it. `assess_site_profile(profile, found_types, ignore)`
returns the expectations no found type satisfies, in the fixed order of the list. The lists are
data in `web-checks`; hosts pass in only the profile, the types and the ignore list.

- **Build-wide only.** The question is "does type X occur on any page?", never which page should
  carry it. No page kinds, URL patterns or heuristics: the same input gives the same output.
- **Hints only.** The result is data; a host reports it as a hint, never as a failure. `none`
  yields nothing.
- **Alternatives and subtypes.** An expectation is a group of alternatives (`Service | Product`),
  satisfied if any of them occurs. A subtype satisfies it (`is_subtype_of`): a
  `ProfessionalService` satisfies `LocalBusiness` and `Organization`. Because every `LocalBusiness`
  is an `Organization`, "Organization or LocalBusiness" is just `Organization`. Supertypes that
  almost every page or list satisfies (`CreativeWork`, `WebPage`, `ItemList`, which `BreadcrumbList`
  is) are not usable as expectations and appear in no list.
- **Opt-out per type.** `ignore` names types; an expectation whose alternatives contain one of
  them is dropped.
- **What counts as "occurs".** `collect_types(blocks)` reads the types of every node `parse_blocks`
  finds (root, root lists, `@graph`) and of every typed object nested in them at any depth (the
  `Person` under `author`, the `Offer` under `offers`). A reference by `@id` alone does not count;
  nothing is read under a foreign `@context`. A nested `publisher` of type `Organization` therefore
  satisfies `Organization`.

Expectations (each with a short reason in the data):

| Profile | Expected (any alternative) |
|---|---|
| `company` | Organization; WebSite; Service or Product; ContactPage; AboutPage; BreadcrumbList; Person |
| `local_business` | LocalBusiness; WebSite; ContactPage; BreadcrumbList |
| `blog` | WebSite; Article (BlogPosting, NewsArticle count); Person; BreadcrumbList |
| `shop` | Organization; WebSite; Product; BreadcrumbList |
| `software` | SoftwareApplication or SoftwareSourceCode; Organization or Person; WebSite |
| `agency` | Organization; WebSite; Service; ContactPage; CollectionPage; Person; BreadcrumbList |
| `docs` | WebSite; Article (TechArticle counts); BreadcrumbList |
| `event` | Event; Organization or Person; WebSite |
| `association` | Organization; WebSite; ContactPage; AboutPage; BreadcrumbList |
| `person` | Person; ProfilePage; WebSite; BreadcrumbList |

Corpus: `tests/fixtures/site_profile_observations.json` holds the types of every JSON-LD block
of the built web-casoon sites (casoon.de, 181 pages; insights.casoon.de, 1194 pages). casoon.de as
`company` lacks only `AboutPage`; as `local_business` and insights as `blog` nothing.

Confirmed as intended (casoon/barrierlab#280): `parse_block` is the validity check for JSON-LD, including `@graph` containers without a top-level `@type`; only text that is not JSON is invalid.

### `hreflang` (0.5.0)

Both tools check `x-default` and the reference to the page itself, only
auditmysite the language code. Comparison case by case:

| Point | astro-post-audit | auditmysite | now |
|---|---|---|---|
| `x-default` present | exactly `x-default` | exactly `x-default` | regardless of capitalization |
| Reference to itself | every entry, also `x-default`; query discarded | every entry, also `x-default`; query kept | excluding `x-default` (Google: each language version names itself); query kept, fragment and trailing slash do not count |
| Language code | — | `xx`, `xxx`, `xx-YY` with uppercase region | language, optional script and region, any capitalization (Google's subset of BCP 47) |
| Return links between pages | yes | — | stays with the host |
| Target exists in the build | yes | — | stays with the host |

What changes: the German home page of heise.de names itself only as
`x-default` and counted as complete in both; now it lacks the reference
to itself. Versions that differ only in the query
(`?lang=de`) counted as references to each other in astro-post-audit. auditmysite
considered `de-de` and `zh-Hant` invalid. The 23 codes on nine of the 48
real pages examined are valid under both the old and the new check.

Confirmed as intended (casoon/barrierlab#280): `has_self_reference` ignores `x-default`, so a page that names itself only as `x-default` has no reference to itself.

### `render_blocking`

`is_blocking_script(type, async, defer)`: a classic script (no `type` or a JavaScript MIME type, any capitalization) without `async` and `defer`. `type="module"` is deferred like `defer` and never blocks, data blocks (`application/ld+json`, `importmap`, …) are not executed. `is_blocking_stylesheet_media(media)`: blocking for no, empty, `all` and `screen` media. The host collects the elements; wording and severity stay with the host.

## Sitemap XML

Reads one sitemap document ([protocol](https://www.sitemaps.org/protocol.html))
from a string. It is behind the feature `sitemap`, off by default, which adds
`quick-xml`. A tree parser does not fit: real sitemaps use prefixes such as
`image:image` without declaring them, and both hosts accept that.

`sitemap::parse` returns the `Kind` (`UrlSet` or `Index`) and the entries in
document order: `loc` (trimmed, entities and CDATA resolved), `lastmod` as
written (`site_structure::Date::parse_w3c` reads it) and the counts of `image`,
`video` and `news` elements under any prefix. Following child sitemaps, limits on
documents and URLs, joining URLs and decompression stay with the host. The module
documentation has the exact reading rules.

| Error | Input |
|---|---|
| `NotASitemap` | first element is not `urlset` or `sitemapindex` (HTML page, RSS), or there is none |
| `Malformed` | not well-formed: mismatched end tag, unescaped `&` |
| `Truncated` | the input ends inside the document |
| `EmptyIndex` | an index without entries; an empty URL set is no error |

How this differs from the hosts' own readers today:

| Input | astro-post-audit | auditmysite | `sitemap::parse` |
|---|---|---|---|
| Cut off between two elements | accepted | complete `loc`s read | `Truncated` |
| Cut off inside a tag | XML error | complete `loc`s read | `Truncated` |
| Unescaped `&` | XML error | read | `Malformed` |
| `&amp;` in `loc` | resolved | kept as `&amp;` | resolved |
| Unknown entity (`&nbsp;`) | dropped | kept | kept |
| CDATA in `lastmod` | resolved | kept with the CDATA markers | resolved |
| Well-formed HTML page or RSS | empty URL set | HTML: error; RSS: empty | `NotASitemap` |
| Index without entries | accepted | error | `EmptyIndex` |
| Prefixed protocol elements (`sm:urlset`) | no URLs | error | read |
| Empty `<loc></loc>` | empty URL | skipped | skipped |
| Image, video, news elements | not read | counted | counted |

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

## Public surface

| Entry | Purpose |
|---|---|
| `robots::parse` | text → `RobotsTxt` with groups and sitemaps |
| `RobotsTxt::wildcard_disallows_all`, `blocks`, `crawl_delays` | the questions both hosts ask |
| `Group::disallows_path` | does a block apply to this path |
| `RobotsTxt::effective_group`, `block_scope`, `Group::block_scope`, `BlockScope` | the group that applies to a bot and how far it blocks (none, partial, full) |
| `classify_bot`, `BotClass` | classification as data, without judgment |
| `path_is_disallowed` | longest-rule evaluation with `*` and `$` |
| `meta::length`, `LengthRange::classify`, `meta::TITLE`, `meta::DESCRIPTION` | length in characters, classification too short / ok / too long |
| `social::is_present`, `is_complete`, `completeness` | presence (empty = missing) and completeness via `*_REQUIRED` / `*_FIELDS` |
| `social::is_valid_twitter_card`, `is_absolute_url` | value checks |
| `structured_data::parse_blocks`, `parse_block` → `Block { nodes, issues, json_error }` | script text → normalized nodes and `StructuralIssue` |
| `render_blocking::is_blocking_script`, `is_blocking_stylesheet_media` | does a head script or stylesheet hold back rendering, from its attributes |
| `structured_data::has_schema_org_context`, `extract_types`, `normalize_schema_type` | the building blocks of normalization |
| `structured_data::assess_node`, `SchemaRuleAssessment`, `ProductRuleContext` | assessment per node and type: missing required and recommended paths, feature, availability, source |
| `structured_data::resolve_references` | the nodes of the blocks with `{"@id": …}` references replaced by the node of the same page they point to (other blocks and `@graph` count; own values win; cycles end); pass the result to `assess_node` so a `mainEntity` that points to a person elsewhere on the page has that person's name |
| `structured_data::inventory_fields` | fields per type for an inventory |
| `structured_data::duplicate_types` | `@type` in more than one block |
| `structured_data::RULESET_VERSION` | version of the rule table |
| `structured_data::is_known_type`, `parent_types`, `is_subtype_of`, `SCHEMA_ORG_VERSION` | bundled schema.org vocabulary: type exists, direct parents, ancestry |
| `structured_data::validate_vocabulary` → `VocabIssue`, `suggest_type`, `suggest_property` | unknown type or property, wrong domain, wrong range, with a suggestion |
| `structured_data::SiteProfile`, `Expectation`, `MissingExpectation`, `assess_site_profile`, `collect_types` | site profiles: which expected types occur nowhere in the whole build (see below) |
| `structured_data::extract_entity_summary` → `EntitySummary` | `id`, `name`, `url`, `address`, `geo` of a node for checks across pages |
| `hreflang::Alternate` | a `link rel=alternate hreflang` with an `href` resolved by the host |
| `hreflang::is_valid_code`, `invalid_codes`, `is_x_default`, `has_x_default` | language code and `x-default` |
| `hreflang::has_self_reference`, `same_page` | reference to the page itself, URL comparison |
| `third_party::classify_host`, `classify_url` | host or URL → `Match { provider, category }`; the URL form applies path rules (`facebook.net` serves both the Like plugin and the ad pixel) |
| `third_party::classify_storage_name` | cookie or web-storage name → provider (exact or prefix, case-sensitive) |
| `third_party::host_of` | host of an absolute or scheme-relative URL; credentials, port and trailing dot stripped |
| `third_party::PROVIDERS`, `RULESET_VERSION` | the provider list, every entry with a `source`; version of the list |
| `tech::detect(&PageSignals)` → `Vec<Detection>` | technologies of one page from generator values (incl. `X-Generator`), asset URLs and response headers, each with `Confidence` and the matching input as `Evidence` |
| `tech::summarize` → `SiteStack` | technologies over several pages (page count, highest confidence, versions) and a `Classification` by `SiteKind`; `None` when nothing determines the kind |
| `tech::TECHNOLOGIES`, `RULESET_VERSION` | the fingerprint list, every fingerprint with a `source`; version of the list |
| `site_structure::analyze(&[Entry], &Options)` → `Structure` | total, duplicates, invalid and foreign entries, sections (`Cluster`), single pages, language prefixes, dated paths, child sitemaps, media, `lastmod` distribution |
| `site_structure::select_sample` → `Sample` | up to N URLs spread over the sections (homepage first), or the first N when there are fewer than two sections; names the `SampleMethod` |
| `site_structure::classify_sitemap_name` → `SitemapKind` | kind of a child sitemap from its file name (WordPress core, Yoast/Rank Math, Jetpack, Shopify) |
| `site_structure::Date` | calendar date of a W3C `lastmod`, day differences |
| `robots::known_bots` | the bot registry as `(name, BotClass)` |
| `sitemap::parse` → `Sitemap { kind, entries }`, `Error` | one sitemap XML document (feature `sitemap`) |

## Limits

The provider list is a documented snapshot, not a census. An unknown host is
`None`; absence from the list says nothing about a host. The seat is the
provider's own statement and says nothing about where data actually flows.
Whether a provider may load before consent is a legal question the package
does not answer.

Technology detection only sees what a site states about itself. A static
generator is evidenced by its generator value; a heavily cached CMS without
fingerprints looks static from outside, so no detection is "not determinable",
never "static". Every fingerprint is backed by an observed site
(`tests/fixtures/tech_observations.json`); unlisted technologies stay unknown.

Sitemap structure is structure, not meaning: a blog shows as dated paths or as
a posts sitemap, not by its content. A two-letter first segment counts as a
language only with pages beneath it and either its own start page or a second
language prefix — `/it/` of an IT service provider or the single page `/ki/`
would otherwise be languages.

The bot registries are a snapshot: vendors rename crawlers and
add new ones. An unknown name is `Unknown`, not "harmless".

Path evaluation follows Google's interpretation (longer rule wins, on a
tie `Allow`). Other search engines interpret the specification differently in places;
anyone who needs that precisely checks against the target, not against this package.
