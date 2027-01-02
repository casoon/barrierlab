# Changelog

Alle nennenswerten Änderungen an `web-checks` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.15.2] - 2027-01-02

### Fixed

- **structured_data:** `resolve_value_at_level` meldet bei erreichtem `MAX_REFERENCE_DEPTH` nun ausdrücklich `budget_exhausted`, `unresolved_count`, `truncated` und `UNRESOLVED_BUDGET_KEY` statt still zu überspringen (casoon/barrierlab#440).

## [0.15.1] - 2026-12-31

### Added

- **structured_data:** `resolve_references_checked` (mit `ResolvedReferences`) meldet ausdrücklich, ob das seitenweite Kopierbudget für `@id`-Verweise erschöpft war (`budget_exhausted`, `unresolved_count`, `truncated_nodes`).

### Changed

- **Performance:** `structured_data::resolve_references` nutzt einen sortierten `Vec`-Index ($O(N \log N)$) und löst Verweise ebenenweise (Breitensuche) mit einem seitenweiten Kopierbudget auf (Schutz gegen exponentielle `@id`-DAGs bei gleichzeitig vollständiger Auflösung großer flacher Listen); die Tippfehler-Suche in `vocab` arbeitet mit allokationsfreier, längen- und schwellwertbegrenzter Levenshtein-Distanz auf dem Stack.

### Fixed

- **structured_data:** Berührt eine fehlende Pflicht- oder Empfehlungsangabe einen wegen ausgeschöpftem Budget unaufgelösten `@id`-Verweis, meldet `assess_node` `NotEvaluated` statt eines fehlenden Pflichtfelds.
- **robots, URLs & Sitemap:** `effective_group` normalisiert `User-agent`-Tokens mit `/version` oder angehängtem `*` (nach Googles `robots.txt`-Spezifikation, nicht RFC 9309 §2.2.1); `robots::parse` dedupliziert doppelte Regeln/Agenten im Block und begrenzt Regelkopien in Mehr-Agenten-Blöcken gegen quadratische Speicherverstärkung; `third_party::split_url` behandelt `\` nach WHATWG-URL-Standard wie `/` als Authority-Trenner; URL-Schemaprüfungen in `social::is_absolute_url`, `structured_data::relative_url_fields` und `@context` vergleichen `http(s)://` unabhängig von Groß-/Kleinschreibung; `sitemap::parse` trennt ein führendes UTF-8-BOM vor dem Lesen ab, erkennt am Eingabeende abgeschnittene Markup-/Referenzpräfixe als `Error::Truncated` und meldet echte Syntaxfehler vor dem Eingabeende (wie `<!foo>`) als `Error::Malformed`.

## [0.15.0] - 2026-12-29

### Breaking

- **structured_data:** `SchemaFeatureAvailability::Limited` entfällt; seit `FAQPage` als `Retired` gilt, vergab es keine Bewertung mehr. Gespeicherte Bewertungen mit `"limited"` lassen sich nicht mehr einlesen.

### Fixed

- **robots:** `Crawl-delay` beendet keine Regelgruppe mehr (RFC 9309 2.2.4): Die `User-agent`-Zeilen davor und dahinter teilen sich die folgenden Regeln. Bisher galt der Bot vor dem `Crawl-delay` als nicht gesperrt; die Verzögerung selbst gilt weiter nur für ihn.
- **robots:** Ein Byte Order Mark am Dateianfang wird überlesen. Bisher ging damit die erste Regelgruppe verloren, und `User-agent: *` mit `Disallow: /` galt als nicht gesperrt.

## [0.14.0] - 2026-12-25

### Added

- **sitemap:** Modul `sitemap` hinter dem Feature `sitemap` (ohne Voreinstellung, zieht `quick-xml`): `parse` liest ein Sitemap-XML (URL-Menge oder Index) mit `loc`, `lastmod` und den Zahlen der Bild-, Video- und News-Erweiterungen und unterscheidet in `Error` „keine Sitemap“, fehlerhaftes und abgeschnittenes XML und einen Index ohne Einträge.
- **robots:** `known_bots()` liefert die Bot-Liste mit ihrer Einordnung; Beispiel `ai_crawlers` und Abschnitt zur KI-Crawler-Regelung in README und Paketseite.

### Fixed

- **robots:** Leerzeilen beenden keine Regelgruppe mehr (RFC 9309 2.1); `User-agent`-Zeilen, die nur eine Leerzeile trennt, teilen sich die folgenden Regeln.
- **robots:** `block_scope` meldet für `Disallow: /$` und für `Disallow: /` mit `Allow: /$` eine Teilsperre statt `Full` bzw. `None`.
- **robots:** `disallows_all` und `wildcard_disallows_all` sind falsch, wenn ein gleich langes `Allow: /` die Sperre aufhebt, und zählen auch `Disallow: /*`; `wildcard_disallows_all` wertet alle `*`-Gruppen zusammen aus.
- **structured_data:** `publishingPrinciples` auf `Person` ist kein `InvalidPropertyDomain` mehr; `WebDesignCompany`, kein schema.org-Typ, hat kein Feldinventar mehr.
- **site_structure:** `Date::parse_w3c` liest keinen Wert mehr, dessen Uhrzeit nicht wohlgeformt ist.
- **third_party:** Ein IPv6-Literal ohne schließende Klammer ist kein Host.

## [0.13.1] - 2026-12-24

### Fixed

- **robots:** Ein mit `$` verankertes Muster trifft auch dann, wenn erst eine spätere Fundstelle das Pfadende erreicht (`/*.php$` sperrt `/a.php.php`).
- **robots:** Bei „die längere Regel gewinnt“ zählt die ganze Regel einschließlich `*` und `$`, wie in RFC 9309 und Googles robotstxt-Parser. `Disallow: /a*b` schlägt damit `Allow: /ab`.

## [0.13.0] - 2026-12-11

### Added

- **structured_data:** `resolve_references(blocks)` löst `{"@id": …}`-Verweise auf Knoten derselben Seite (auch anderer Blöcke und `@graph`) in deren Angaben auf, damit ein `mainEntity`, das auf eine Person im selben `@graph` zeigt, deren Namen hat. Die Blöcke bleiben unverändert; Hosts, die `assess_node` selbst aufrufen, übergeben den aufgelösten Inhalt.

### Changed

- **structured_data:** `item_list` verlangt je Eintrag `position` und `url` oder `item.url`: Google nennt bei allen Einträgen auf einer Seite die URL im eingebetteten `item`.

- **structured_data:** `review_snippet` empfiehlt `bestRating` und `worstRating` nicht mehr, wenn `ratingValue` eine Zahl von 1 bis 5 ist; Google nimmt dann die 5-Punkte-Skala an. Prozent, Brüche und Werte außerhalb von 1–5 behalten die Empfehlung.

## [0.12.0] - 2026-12-11

### Breaking

- **structured_data:** `SchemaFeatureAvailability` hat die neue Variante `Retired` und `SchemaFeature` die neuen Varianten `ImageMetadata`, `PaywalledContent`, `DiscussionForum`, `QaPage`, `CourseList`, `EmployerAggregateRating` und `ReviewSnippet` (`SchemaFeature::ALL` hat 28 Einträge); `ManualReview` hat die neue Variante `ReviewNotSelfServing`. Die Enums sind nicht `#[non_exhaustive]`, ein erschöpfendes `match` muss sie behandeln. `FAQPage` meldet jetzt `Retired` statt `Limited`.

### Changed

- **structured_data:** FAQ gilt als eingestellt: Google zeigt seit dem 7. Mai 2026 keine FAQ-Rich-Ergebnisse mehr und hat die Dokumentation entfernt (Search Central, 8. Mai und 15. Juni 2026). Die Pflichtprüfung bleibt, `FAQPage` ist weiter gültiges schema.org. `RULESET_VERSION` ist `2026-12-11`.

### Added

- **structured_data:** `review_snippet` prüft zusätzlich `itemReviewed.@type` (ein unterstützter Typ oder Untertyp; ein `itemReviewed` ohne `@type` zählt wie im Employer-Profil als Verstoß; Pfad `itemReviewed.@type = supported type`) bei eigenständigem `Review` und `AggregateRating` sowie die Länge des Autorennamens (unter 100 Zeichen; Pfad `author.name < 100 characters`, bei eingebetteten Rezensionen `review[i].author.name < 100 characters`) in `missing_required`.
- **structured_data:** Seitenprofile: `SiteProfile` (`Company`, `LocalBusiness`, `Blog`, `Shop`, `Software`, `Agency`, `Docs`, `Event`, `Association`, `Person`, `None`; serde `snake_case`) mit je einer Liste von `Expectation` (Alternativen und Grund). `assess_site_profile(profile, found_types, ignore)` meldet als `MissingExpectation`, welche üblichen Typen im ganzen Build nirgends vorkommen; eine Unterart erfüllt (`ProfessionalService` erfüllt `LocalBusiness` und `Organization`), `ignore` nimmt Typen je Name aus, `None` ergibt nichts, die Reihenfolge ist die der Liste. `collect_types(blocks)` liefert die Typen einer Seite, auch die verschachtelter Objekte. Nur Hinweise, nur der ganze Build, keine Erkennung je Seite.
- **structured_data:** Neues Profil `SchemaFeature::ImageMetadata` für `ImageObject` (Google Image metadata): Pflicht `contentUrl` (`url` als Rückfall) und eines von `creator`, `creditText`, `copyrightNotice`, `license`; empfohlen diese vier, `contentUrl` und `acquireLicensePage`.
- **structured_data:** Neues Profil `SchemaFeature::PaywalledContent` (Google Subscription and paywalled content): `assess_node` liefert für jedes Werk (`CreativeWork` und Untertypen) mit `isAccessibleForFree` `false` bzw. `"False"` eine zweite Bewertung neben dem Profil des Typs; empfohlen je `hasPart`-Eintrag `@type` `WebPageElement`, `isAccessibleForFree` false und `cssSelector`.

- **structured_data:** Neues Profil `SchemaFeature::DiscussionForum` für `DiscussionForumPosting` und `SocialMediaPosting` (Google Discussion forum): Pflicht `author`, `author.name`, `datePublished` und eines von `text`, `image`, `video`; empfohlen `author.url`, `comment`, `commentCount`, `dateModified`, `headline`, `interactionStatistic`, `isPartOf`, `url`. Beide Typen behalten daneben das Artikel-Profil.
- **structured_data:** Neues Profil `SchemaFeature::QaPage` für `QAPage` (Google Q&A page): Pflicht `mainEntity` mit `name`, `answerCount` (auch `0`) und `acceptedAnswer` oder `suggestedAnswer`, je Antwort `text`; empfohlen `author`, `datePublished`, `text`, `upvoteCount` an der Frage und `url`, `author`, `datePublished`, `upvoteCount` an jeder Antwort. `QAPage` behält daneben das WebPage-Profil.
- **structured_data:** Neues Profil `SchemaFeature::CourseList` (Google Course list, `ContextDependent`): `Course` verlangt `name` und `description`, empfohlen `provider`; ein `ItemList` mit `Course`-Einträgen liefert neben dem `ItemList`-Profil dieselbe Bewertung mit mindestens drei Kursen und je Kurs `name` und `description`. Die eingestellte Kursinfo ist nicht modelliert.
- **structured_data:** Neues Profil `SchemaFeature::EmployerAggregateRating` (Google Employer aggregate rating): Pflicht `itemReviewed` (eine `Organization`), `ratingValue` und `ratingCount` oder `reviewCount`; empfohlen `bestRating`, `worstRating`.
- **structured_data:** Neues Profil `SchemaFeature::ReviewSnippet` (Google Review snippet): ein eigenständiger `Review` (Pflicht `author`, `itemReviewed.name`, `reviewRating.ratingValue`) oder `AggregateRating` (Pflicht `itemReviewed.name`, `ratingValue`, `ratingCount` oder `reviewCount`) wird bewertet; zusätzlich `assess_node` für jeden Knoten eines unterstützten Typs (Book, Course, Event, LocalBusiness, Movie, Product, Recipe, SoftwareApplication, CreativeWorkSeason, CreativeWorkSeries, Episode, Game, HowTo, MediaObject, MusicPlaylist, MusicRecording, Organization und Untertypen) mit `review` oder `aggregateRating` eine Bewertung der eingebetteten Angaben (`author`, `reviewRating.ratingValue`, `ratingCount | reviewCount`, `name` des Knotens; empfohlen `datePublished`, `bestRating`, `worstRating`). Für Organisationen und lokale Unternehmen kommt `ManualReview::ReviewNotSelfServing` dazu. Ein eingebettetes `EmployerAggregateRating` zählt nicht mit. Die bestehende Prüfung auf Vorhandensein von `review`/`aggregateRating` in Product Snippet und Software App bleibt unverändert.
- **structured_data:** Das gebündelte schema.org-Vokabular kennt `DiscussionForumPosting` und `EmployerAggregateRating`; `validate_vocabulary` meldet sie nicht mehr als unbekannten Typ.

- **structured_data:** Neue Merkmalsprofile `SchemaFeature::{Service, SoftwareSourceCode, CreativeWork, CollectionPage}` (nur Empfehlungen, Quelle schema.org; `SchemaFeature::ALL` hat jetzt 21 Einträge). `CreativeWork` gilt nur für Knoten mit genau dem `@type` `CreativeWork` oder `CreativeWorkSeries` (bei der Serie zusätzlich `hasPart`), nicht für Untertypen wie Article oder WebPage. `CollectionPage` liefert die zweite Bewertung neben dem bestehenden `ItemList`-Profil (Name, `mainEntity`, `primaryImageOfPage`, `isPartOf`).

## [0.11.0] - 2026-12-02

### Added

- **tech:** Technik-Erkennung ohne Browser: `detect(&PageSignals)` erkennt aus Generator-Werten (auch `X-Generator`), Asset-URLs und Antwort-Headern CMS, Baukästen, Static-Site-Generatoren, Frameworks, Shops, Hosting, CDN und Webserver mit `Confidence` und Beleg je Treffer; `summarize` fasst mehrere Seiten zu `SiteStack` mit Einordnung (`SiteKind`) zusammen. Jeder Fingerabdruck ist an einer beobachteten Seite belegt (`tests/fixtures/tech_observations.json`) (casoon/barrierlab#295).
- **site_structure:** Sitemap-Auswertung ohne Abruf: `analyze` liefert Gesamtzahl, Bereiche aus den Pfaden, Sprachpräfixe, datierte URLs, Teil-Sitemaps nach Art (`classify_sitemap_name`), Medienzahlen und `lastmod`-Verteilung; `select_sample` wählt eine über die Bereiche verteilte Stichprobe, sonst die ersten N (casoon/barrierlab#295).

## [0.10.0] - 2026-11-28

### Breaking

- **robots:** `BotClass` hat die neuen Varianten `UserFetch` (vom Nutzer ausgelöster Live-Abruf) und `Archive` (Web-Archive); ein erschöpfendes `match` muss sie behandeln. Nutzer-Abrufer wie `ChatGPT-User`, `Claude-User`, `Perplexity-User`, `DuckAssistBot` und `MistralAI-User` gelten nicht mehr als `AiCitation`, sondern als `UserFetch`; `ia_archiver` und `archive.org_bot` als `Archive` (casoon/barrierlab#286).

### Added

- **robots:** `block_scope()` / `Group::block_scope()` liefern den Sperrumfang einer Gruppe als `BlockScope` (`None`, `Partial`, `Full`) unter Berücksichtigung von `Allow`-Ausnahmen (RFC 9309) (casoon/barrierlab#286).
- **robots:** `RobotsTxt::effective_group(user_agent)` ermittelt die für einen Bot tatsächlich geltende Gruppe: spezifischster Treffer, gleiche Agenten zusammengeführt, sonst `*` (casoon/barrierlab#286).
- **structured_data:** Gebündeltes schema.org-Vokabular (`SCHEMA_ORG_VERSION`) mit `is_known_type`, `parent_types`, `is_subtype_of`, `suggest_type`, `suggest_property` und `validate_vocabulary` (`VocabIssue`: unbekannter Typ oder Property, falsche Domain, falsche Range) (casoon/barrierlab#287).
- **structured_data:** `extract_entity_summary()` fasst einen Knoten als `EntitySummary` (`id`, `name`, `url`, `address`, `geo`) für seitenübergreifende Prüfungen zusammen (casoon/barrierlab#287).

### Changed

- **structured_data:** `assess_node` bewertet Untertypen von `LocalBusiness`, `WebPage`, `Organization` und `Article` nach der Regel des Obertyps, etwa `Restaurant` wie `LocalBusiness`; `schema_type` im Ergebnis bleibt der konkrete Typ (casoon/barrierlab#287).

## [0.9.0] - 2026-11-28

### Breaking

- **robots:** `RobotsTxt` hat das neue öffentliche Feld `content_signals`; wer die Struktur selbst baut, ergänzt es oder nutzt `..Default::default()` (casoon/barrierlab#288).
- **robots:** Die Bot-Liste folgt der aktuellen Doku der Betreiber: `ClaudeBot` gilt als `AiTraining`, `ChatGPT-User` als `AiCitation`, `Google-Extended` als `AiMixed`, `Applebot` und `GoogleOther` als `SearchEngine`. Dazu kommen `Perplexity-User` und KI-Crawler aus 2025/2026. Bestehende Robots-Befunde können sich dadurch ändern (casoon/barrierlab#288).

### Added

- **robots:** `Content-Signal:`-Zeilen landen in `RobotsTxt::content_signals` (casoon/barrierlab#288).
- **structured_data:** `relative_url_fields()` findet URL-Eigenschaften in JSON-LD, deren Wert nicht absolut ist (casoon/barrierlab#289).

### Changed

- **structured_data:** Das Profil `WebSite` empfiehlt `potentialAction` nicht mehr, weil Google die Sitelinks-Suchbox im November 2024 eingestellt hat. Stattdessen wird `alternateName` empfohlen, das Google für Website-Namen auswertet (casoon/barrierlab#289).

### Fixed

- **robots:** Eine reine Kommentarzeile beendet keine `User-agent`-Gruppe mehr, und Kommentare am Zeilenende werden abgeschnitten (RFC 9309) (casoon/barrierlab#288).
- **robots:** Ein leeres `Disallow:` sperrt in `RobotsTxt::blocks()` nichts mehr, die Gruppen bleiben trotzdem getrennt (casoon/barrierlab#288).

## [0.8.0] - 2026-11-26

### Added

- **render_blocking:** `is_blocking_script(type, async, defer)` und `is_blocking_stylesheet_media(media)`: das Urteil, ob ein `<script src>` oder `<link rel=stylesheet>` im `<head>` den Aufbau aufhält; der Host sammelt die Elemente (casoon/barrierlab#279).

### Changed

- **Doku:** `hreflang::has_self_reference` (ohne `x-default`) und `structured_data::parse_block` (`@graph` ohne `@type` an der Wurzel ist gültig) sind als die gemeinte Auswertung festgehalten, mit Tests (casoon/barrierlab#280).

## [0.7.0] - 2026-11-03

### Added

- **third_party:** Anbieter `fathom` (cookielos, Host `usefathom.com`), `carbon-ads` (`carbonads.net`, `syndicateads.net`, Werbung) und `mapp-intelligence` (Track-Domains `wt-eu02.net`/`webtrekk.net`, Cookies `wt3_eid`, `wt3_sid`, `wt_rla`, `wteid_*`, `wtsid_*`, `wtstp_*` u. a.), je mit Quelle der Anbieter-Doku. Anbieterliste `RULESET_VERSION` 2026-11-04. Nicht aufgenommen: Google Analytics über Cloudflare Zaraz — Zaraz sendet serverseitig, der Browser sieht nur den First-Party-Pfad `/cdn-cgi/zaraz/i.js`, die Cookie-Namen sind nicht dokumentiert (casoon/auditmysite#873).

## [0.6.1] - 2026-11-03

### Fixed

- **third_party:** Die Meta-Cookies `_fbp` und `_fbc` gelten als Werbung, nicht als Social: Der Werbe-Pixel ist ein eigener Anbieter `meta-pixel` (Pfadregeln `fbevents.js`, `/tr`), das Plugin bleibt `meta`. Entdeckt am Korpus von auditmysite (casoon/auditmysite#873).

## [0.6.0] - 2026-11-03
### Added

- **third_party:** Familie `third_party` (casoon/barrierlab#91): `classify_host`, `classify_url` und `classify_storage_name` ordnen Host, URL und Cookie-/Storage-Name einem Anbieter mit Kategorie (Analytics, Werbung, Social, Tag-Manager, Schriften, CDN, Video, Karten, Consent-Plattform) und Sitz zu. 23 Anbieter, jeder mit Quelle; Pfadregeln trennen etwa Like-Plugin und Werbe-Pixel auf `facebook.net`. Host-Abgleich an der Punktgrenze, Zugangsdaten-Trick (`https://google-analytics.com@evil.example/`) geht an den echten Host. Daten, kein Urteil; unbekannt ist `None`.

## [0.5.1] - 2026-10-27

### Added

- **structured_data:** `tests/korpus.rs` prüft jedes `SchemaFeature` direkt: Pflichtangaben erfüllt und fehlend (bei Merkmalen ohne Pflichtangaben `RecommendationsOnly` mit und ohne fehlende Empfehlungen), nicht anwendbar, `NotEvaluated` beim kontextabhängigen Merchant Listing; dazu ein Mutationskatalog `tests/mutations/` (casoon/auditmysite#783).

### Fixed

- **structured_data:** Unter einem fremden `@context` trägt ein Knoten nur noch die als volle schema.org-IRI angegebenen Typen; `Product` aus einem anderen Vokabular wird nicht mehr als schema.org-Produkt bewertet (JSON-LD 1.1).
- **structured_data:** FAQ verlangt je Frage `name` und je Antwort `text` (Google FAQ), nicht nur `acceptedAnswer`.

## [0.5.0] - 2026-10-03

### Added

- **hreflang:** Familie `hreflang` (casoon/barrierlab#32), zusammengeführt aus auditmysite
  (`seo/technical.rs`: x-default und Verweis auf sich selbst; `page_health`: `hreflang_invalid`)
  und astro-post-audit (`checks/hreflang.rs`: x-default und Verweis auf sich selbst).
  Details: [hreflang](https://casoon.github.io/barrierlab/docs/packages/web-checks/#hreflang-050).
- **hreflang:** `Alternate`, `is_x_default`, `has_x_default`.
- **hreflang:** `is_valid_code`, `invalid_codes`: Sprache (ISO 639), optional Schrift (ISO 15924)
  und Region (ISO 3166-1 Alpha-2), Schreibung beliebig.
- **hreflang:** `has_self_reference`, `same_page`.
- **hreflang:** Gegenüber beiden Hosts geändert: `x-default` zählt nicht als Verweis auf sich
  selbst (Beleg: heise.de nennt seine deutsche Startseite nur so) und gilt ohne Rücksicht auf
  Schreibung. Gegenüber auditmysite sind `de-de` und Schrift-Subtags wie `zh-Hant` gültig,
  gegenüber astro-post-audit unterscheidet die Abfrage Seiten.
- **hreflang:** Beim Host bleiben Rückverweise zwischen Seiten und ob ein Ziel im Build existiert
  (beides nur astro-post-audit, braucht den ganzen Build).

## [0.4.0] - 2026-09-28

### Added

- **structured_data:** Familie `structured_data`, zusammengeführt aus auditmysite
  (`schema_rules.rs` und der JSON-LD-Normalisierung aus `schema.rs`) und den Zusatzregeln aus
  astro-post-audit. Details: [structured_data](https://casoon.github.io/barrierlab/docs/packages/web-checks/#structured_data-040).
- **structured_data:** `parse_blocks` / `parse_block`: je Script-Text die normalisierten Knoten
  (Wurzel-Listen und `@graph` aufgelöst, jeder `@type`-Eintrag, volle IRIs gekürzt).
- **structured_data:** Strukturprobleme als `StructuralIssue`: `EmptyScript`, `InvalidJson`,
  `InvalidRoot`, `EmptyDocument`, `GraphNotArray`, `MissingContext`, `NonSchemaOrgContext`,
  `GraphWithoutContext`, `MissingType`.
- **structured_data:** Als schema.org-Kontext zählt nur `http(s)://schema.org`, auch in Listen und
  als `@vocab`; ein `@graph` vererbt ihn.
- **structured_data:** `assess_node`, `inventory_fields`, `SchemaRuleAssessment` samt Merkmal,
  Verfügbarkeit, Status und Quelle; `RULESET_VERSION` = `2026-09-28`. Vorhanden heißt nicht
  leer: `""`, `null`, `[]` und `{}` fehlen.
- **structured_data:** `duplicate_types`: `@type`-Werte, die in mehr als einem Block derselben
  Seite stehen, mit den Block-Indizes.
- **structured_data:** `ManualReview`: was nur von Hand zu prüfen ist, als Daten statt als Satz.
- **structured_data:** Gegenüber auditmysite geändert: Breadcrumb-Einträge dürfen ihren Namen an
  `item.name` tragen; FAQPage verlangt `acceptedAnswer` je Frage (`mainEntity[i].acceptedAnswer`);
  NewsArticle empfiehlt zusätzlich `publisher`, WebSite zusätzlich `potentialAction`.
- **structured_data:** `SchemaFeature::ALL`: alle Merkmale als Liste, für Inventare und Abdeckung beim Host.

## [0.3.0] - 2026-09-28

### Added

- **meta:** Familie `meta`: `length` zählt Zeichen nach browserüblicher Leerraum-Zusammenfassung,
  `LengthRange::classify` ordnet zu kurz / ok / zu lang ein; `TITLE` (30–60) und `DESCRIPTION`
  (120–160) als gemeinsame Empfehlung. Beide Hosts maßen vorher in Bytes, Umlaute zählten doppelt.
  Details: [meta und social](https://casoon.github.io/barrierlab/docs/packages/web-checks/#meta-und-social-030).
- **social:** Familie `social`: Tag-Listen für OpenGraph und Twitter Cards (`*_REQUIRED`,
  `*_FIELDS`), `is_present` (leerer Inhalt gilt als fehlend), `is_complete`, `completeness` in
  Prozent, `is_valid_twitter_card`, `is_absolute_url`.

## [0.2.0] - 2026-09-25

### Added

- **robots:** `RobotsTxt::wildcard_disallows_path`: ist ein Pfad für einen Bot ohne eigene Gruppe
  gesperrt? Mehrere `*`-Gruppen gelten dabei zusammen. Beide Hosts hatten sich genau das selbst
  gebaut; astro-post-audit kann seine `wildcard_rules` damit ablegen.

## [0.1.0] - 2026-09-24

### Added

- **robots:** Erster Release mit der Familie `robots`: Grammatik der robots.txt, Bot-Einordnung als
  Daten und Pfadauswertung nach der Längsten-Regel. Holt nichts und formuliert nichts.
