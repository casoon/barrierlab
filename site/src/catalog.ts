// Every published package on the start page, grouped by purpose, in both languages.
//
// Sentences state technical scope and concrete use case without marketing superlatives;
// registries are the ones each package is actually published to (crates.io: 25 crates;
// npm: the packages under `packages/`).

import { url } from '@casoon/pages-theme/url';

type Lang = 'en' | 'de';
type Text = Record<Lang, string>;

interface Pkg {
  name: string;
  crate?: boolean;
  /** npm name without the `@casoon/` scope. */
  npm?: string;
  purpose: Text;
  use: Text;
}

interface Group {
  id: string;
  title: Text;
  body: Text;
  packages: Pkg[];
}

const groups: Group[] = [
  {
    id: 'accessibility',
    title: { en: 'Accessibility (WCAG 2.2)', de: 'Barrierefreiheit (WCAG 2.2)' },
    body: {
      en: 'Rule evaluation over static HTML + CSS, live browser DOMs, or accessibility-tree snapshots.',
      de: 'Regelauswertung auf statischem HTML + CSS, im laufenden Browser-DOM oder über Accessibility-Tree-Snapshots.',
    },
    packages: [
      {
        name: 'a11y-static',
        crate: true,
        purpose: {
          en: 'Takes HTML text and fetched stylesheets, wires up HTML5 parsing, accessible names and the CSS cascade, and returns one `a11y-report`.',
          de: 'Nimmt HTML-Text und geladene Stylesheets entgegen, verbindet HTML5-Parser, Namensberechnung und CSS-Kaskade und liefert einen `a11y-report`.',
        },
        use: { en: 'static site builds and CI gates without a browser', de: 'Static-Site-Builds und CI-Prüfungen ohne Browser' },
      },
      {
        name: 'a11y-rules',
        crate: true,
        purpose: {
          en: '212 WCAG 2.2 rule IDs implemented generically over `a11y-dom`, with English and optional German finding texts.',
          de: '212 WCAG-2.2-Regel-IDs, generisch über `a11y-dom` implementiert, mit englischen und optional deutschen Befundtexten.',
        },
        use: { en: 'embedding the rule engine into custom DOM or AX hosts', de: 'Einbettung der Regel-Engine in eigene DOM- oder AX-Hosts' },
      },
      {
        name: 'a11y-wasm',
        crate: true,
        npm: 'a11y-wasm',
        purpose: {
          en: 'WebAssembly build and columnar arena adapter for `a11y-rules` (~203 KiB gzip).',
          de: 'WebAssembly-Paket und spaltenbasierter Arena-Adapter für `a11y-rules` (~203 KiB gzip).',
        },
        use: { en: 'browser extensions, dev overlays and Edge Workers', de: 'Browser-Erweiterungen, Dev-Overlays und Edge Workers' },
      },
      {
        name: 'a11y-browser',
        npm: 'a11y-browser',
        purpose: {
          en: 'TypeScript collector for `@casoon/a11y-wasm`: reads the live DOM read-only, runs the rules and returns the report.',
          de: 'TypeScript-Sammler für `@casoon/a11y-wasm`: liest das Live-DOM rückwirkungsfrei aus, führt die Regeln aus und gibt den Bericht zurück.',
        },
        use: { en: 'in-page checks during interactive development or E2E tests', de: 'Prüfung der geöffneten Seite in Entwicklung oder E2E-Tests' },
      },
      {
        name: 'a11y-perception',
        crate: true,
        purpose: {
          en: 'Builds an accessibility tree from browser data, projects linear reading order and diffs two snapshots.',
          de: 'Baut aus Browserdaten einen Accessibility-Tree auf, projiziert die Lesereihenfolge und vergleicht zwei Snapshots.',
        },
        use: { en: 'regression tests for screen-reader output and reading order', de: 'Regressionstests für Screenreader-Ausgabe und Lesereihenfolge' },
      },
    ],
  },
  {
    id: 'model',
    title: { en: 'Findings, DOM trait and names', de: 'Befundmodell, DOM-Trait und Namen' },
    body: {
      en: 'Shared foundations used across checks, also usable independently in third-party audit tools.',
      de: 'Gemeinsame Bausteine aller Prüfungen, auch einzeln in eigenen Analysewerkzeugen einsetzbar.',
    },
    packages: [
      {
        name: 'a11y-report',
        crate: true,
        purpose: {
          en: 'Report format with four explicit outcomes (`pass`, `fail`, `not_run`, `untested`), WCAG 2.2 mapping, JSON and optional SARIF 2.1.0.',
          de: 'Berichtsformat mit vier expliziten Zuständen (`pass`, `fail`, `not_run`, `untested`), WCAG-2.2-Zuordnung, JSON und optionalem SARIF 2.1.0.',
        },
        use: { en: 'unifying findings from multiple checkers and GitHub Code Scanning', de: 'Zusammenführen mehrerer Prüfwerkzeuge und SARIF-Code-Scanning' },
      },
      {
        name: 'a11y-dom',
        crate: true,
        purpose: {
          en: 'DOM-shaped tree trait with opt-in capability tiers for semantics, computed styles, layout geometry and focus.',
          de: 'DOM-artiges Baum-Trait mit optionalen Fähigkeitsstufen für Semantik, berechnete Stile, Layout-Geometrie und Fokus.',
        },
        use: { en: 'sharing rules across HTML parsers and live browsers', de: 'gemeinsame Regeln über HTML-Parser und echte Browser hinweg' },
      },
      {
        name: 'accname',
        crate: true,
        purpose: {
          en: 'WAI-ARIA 1.2 and HTML-AAM Accessible Name and Description computation, tested against WPT `accname` and Chrome.',
          de: 'Berechnung zugänglicher Namen und Beschreibungen nach WAI-ARIA 1.2 und HTML-AAM, geprüft gegen WPT `accname` und Chrome.',
        },
        use: { en: 'computing accessible labels in linters, test runners or UI tools', de: 'Namensberechnung in Lintern, Test-Runnern oder UI-Werkzeugen' },
      },
      {
        name: 'audit-score',
        crate: true,
        purpose: {
          en: 'Profile-based score and rule-coverage calculation over `a11y-report`, keeping score and coverage strictly separate.',
          de: 'Profilbasierte Berechnung von Punktzahl und Regelabdeckung über `a11y-report`, ohne beide zu einer Zahl zu vermischen.',
        },
        use: { en: 'CI quality thresholds and monitoring dashboards', de: 'CI-Schwellenwerte und Monitoring-Dashboards' },
      },
    ],
  },
  {
    id: 'html',
    title: { en: 'HTML5 parsing and conformance', de: 'HTML5-Parser und Konformität' },
    body: {
      en: 'Dependency-free WHATWG parsing and offline HTML5 specification checking without a Java runtime.',
      de: 'Abhängigkeitsfreies WHATWG-Parsing und Offline-Prüfung gegen den HTML5-Standard ohne Java-Laufzeit.',
    },
    packages: [
      {
        name: 'html-conform',
        crate: true,
        purpose: {
          en: 'Checks HTML5 documents offline: parse errors, RELAX NG content models (HTML5 + SVG 1.1 + MathML 3), 50 attribute datatypes, ARIA/Schematron rules and 2D table grids.',
          de: 'Prüft HTML5-Dokumente offline: Parse-Fehler, RELAX-NG-Inhaltsmodelle (HTML5 + SVG 1.1 + MathML 3), 50 Attribut-Datentypen, ARIA-/Schematron-Regeln und 2D-Tabellengitter.',
        },
        use: { en: 'HTML validation in Rust services, static site builds and CLIs', de: 'HTML-Validierung in Rust-Diensten, Static-Site-Builds und CLIs' },
      },
      {
        name: 'html-conform-wasm',
        crate: true,
        npm: 'html-conform-wasm',
        purpose: {
          en: 'WebAssembly build of `html-conform` (~781 KiB gzip including the precompiled HTML5 + SVG + MathML schema).',
          de: 'WebAssembly-Paket von `html-conform` (~781 KiB gzip inklusive vorkompiliertem HTML5- + SVG- + MathML-Schema).',
        },
        use: { en: 'offline HTML5 validation in browser editors, extensions and Workers', de: 'Offline-HTML5-Validierung in Browser-Editoren, Erweiterungen und Workern' },
      },
      {
        name: 'html5-parser',
        crate: true,
        purpose: {
          en: 'Dependency-free WHATWG HTML5 tokenizer and tree builder in safe Rust, preserving source spans and typed parse errors (1,726 / 1,726 html5lib tree tests).',
          de: 'Abhängigkeitsfreier WHATWG-HTML5-Tokenizer und Tree-Builder in Safe Rust mit Quellpositionen und typisierten Parse-Fehlern (1.726 / 1.726 html5lib-Baumtests).',
        },
        use: { en: 'HTML linters, sanitizers, template analyzers and custom DOM tools', de: 'HTML-Linter, Template-Analysen und eigene DOM-Werkzeuge' },
      },
    ],
  },
  {
    id: 'xml',
    title: { en: 'XML, RELAX NG, Schematron and e-invoicing', de: 'XML, RELAX NG, Schematron und E-Rechnungen' },
    body: {
      en: 'Standalone XML schema and rule engines in safe Rust, without a JVM, XSLT processor or `libxml2`.',
      de: 'Eigenständige XML-Schema- und Regel-Engines in Safe Rust – ohne JVM, XSLT-Prozessor oder `libxml2`.',
    },
    packages: [
      {
        name: 'relax-ng',
        crate: true,
        purpose: {
          en: 'Compiles `.rnc` and `.rng` schemas (optional `.rngc` binary format) and validates trees or event streams with bounded memory (`< 0.1 MiB` heap on 1M streamed elements).',
          de: 'Übersetzt `.rnc`- und `.rng`-Schemas (optionales `.rngc`-Binärformat) und validiert Bäume oder Event-Streams mit begrenztem Speicher (`< 0,1 MiB` Heap bei 1 Mio. Elementen).',
        },
        use: { en: 'streaming XML validation, DocBook/TEI/JATS and custom XML grammars', de: 'Streaming-XML-Validierung, DocBook/TEI/JATS und eigene XML-Grammatiken' },
      },
      {
        name: 'schematron-engine',
        crate: true,
        purpose: {
          en: 'Evaluates ISO Schematron (`.sch`) with XPath 1.0/2.0, `xsl:function`, cached expression pools and SVRL output.',
          de: 'Wertet ISO Schematron (`.sch`) mit XPath 1.0/2.0, `xsl:function`, gecachtem Expression-Pool und SVRL-Ausgabe direkt aus.',
        },
        use: { en: 'EN 16931, Peppol BIS 3.0 and XRechnung 3.0 e-invoice validation', de: 'E-Rechnungsprüfung nach EN 16931, Peppol BIS 3.0 und XRechnung 3.0' },
      },
      {
        name: 'xpath-eval',
        crate: true,
        purpose: {
          en: 'XPath 1.0 and XPath 2.0 subset evaluator over generic document traits, with exact 38-digit `xs:decimal` arithmetic and linear-time Pike-VM regexes.',
          de: 'XPath-1.0- und XPath-2.0-Subset-Auswerter über generische Dokument-Traits mit exakter 38-stelliger `xs:decimal`-Arithmetik und linearer Pike-VM-Regex-Engine.',
        },
        use: { en: 'querying XML or custom ASTs without C bindings', de: 'Abfragen auf XML- oder eigenen AST-Bäumen ohne C-Bindings' },
      },
      {
        name: 'xml-adapters',
        crate: true,
        purpose: {
          en: 'Connects `roxmltree` documents directly to `relax-ng`, `xpath-eval` and `schematron-engine` with byte-offset positions.',
          de: 'Verbindet `roxmltree`-Dokumente samt Quellpositionen direkt mit `relax-ng`, `xpath-eval` und `schematron-engine`.',
        },
        use: { en: 'validating XML files in Rust with minimal boilerplate', de: 'XML-Dateien in Rust mit wenigen Zeilen prüfen' },
      },
    ],
  },
  {
    id: 'css',
    title: { en: 'CSS parsing and cascade without a browser', de: 'CSS-Parsing und Kaskade ohne Browser' },
    body: {
      en: 'Modular CSS Syntax Level 3, Media Queries Level 4, CSS Nesting and static cascade resolution.',
      de: 'Modulares CSS-Parsing (Syntax Level 3, Media Queries Level 4, CSS Nesting) und statische Kaskadenberechnung.',
    },
    packages: [
      {
        name: 'style-cascade',
        crate: true,
        purpose: {
          en: 'Resolves `@layer`, selector specificity, inheritance, `var()`, `@media`, `oklch()` and `color-mix()` over a static DOM; reports layout-dependent values as unknown.',
          de: 'Berechnet `@layer`, Spezifität, Vererbung, `var()`, `@media`, `oklch()` und `color-mix()` auf einem statischen DOM; kennzeichnet Layout-Abhängiges als unbekannt.',
        },
        use: { en: 'static contrast calculation and SSR/HTML style inspection', de: 'statische Kontrastberechnung und SSR-/HTML-Stilanalyse' },
      },
      {
        name: 'stylesheet-parse',
        crate: true,
        purpose: {
          en: 'Parses CSS stylesheets with CSS Nesting into rules, `@keyframes` and declarations flattened with their `@media` context.',
          de: 'Parst CSS-Stylesheets inklusive CSS Nesting in Regeln, `@keyframes` und Deklarationen samt `@media`-Kontext.',
        },
        use: { en: 'extracting rules and declarations from raw CSS files', de: 'Extraktion von Regeln und Deklarationen aus CSS-Dateien' },
      },
      {
        name: 'media-query-parse',
        crate: true,
        purpose: {
          en: 'Parses the CSS Media Queries Level 4 grammar including range syntax (`(400px <= width < 1000px)`).',
          de: 'Parst die Grammatik von CSS Media Queries Level 4 inklusive Bereichssyntax (`(400px <= width < 1000px)`).',
        },
        use: { en: 'validating `@media` conditions and HTML `media` attributes', de: 'Syntaxprüfung von `@media`-Bedingungen und HTML-`media`-Attributen' },
      },
      {
        name: 'css-tokenize',
        crate: true,
        purpose: {
          en: 'Dependency-free CSS Syntax Level 3 tokenizer with byte-offset token spans.',
          de: 'Abhängigkeitsfreier CSS-Tokenizer nach CSS Syntax Level 3 mit Byte-Offsets je Token.',
        },
        use: { en: 'building custom CSS parsers, formatters or linters', de: 'Basis für eigene CSS-Parser, Formatter oder Linter' },
      },
    ],
  },
  {
    id: 'visual',
    title: { en: 'Screenshot diffing and visual checks', de: 'Screenshot-Diffing und visuelle Prüfungen' },
    body: {
      en: 'RGBA8 image comparison, layout-box anomaly checks and deterministic report crops.',
      de: 'RGBA8-Bildvergleich, Geometrieprüfungen auf Layout-Boxen und deterministische Beleg-Ausschnitte.',
    },
    packages: [
      {
        name: 'pixel-diff',
        crate: true,
        purpose: {
          en: 'Dependency-free RGBA8 comparison: YIQ colour delta, anti-aliasing detection, windowed SSIM, ignore regions and change bounding boxes.',
          de: 'Abhängigkeitsfreier RGBA8-Vergleich: YIQ-Farbabstand, Kantenglättungs-Filter, SSIM, Ignoriermasken und Änderungs-Bounding-Boxes.',
        },
        use: { en: 'visual regression tests in Rust, CI or WebAssembly', de: 'visuelle Regressionstests in Rust, CI oder WebAssembly' },
      },
      {
        name: 'visual-audit',
        crate: true,
        purpose: {
          en: 'Audits a screenshot together with DOM layout boxes for text overlap, clipping, horizontal overflow, covering headers and backdrop contrast.',
          de: 'Prüft Screenshot und DOM-Layout-Boxen auf Textüberlappung, Abschneiden, horizontalen Überlauf, verdeckende Header und Hintergrundkontrast.',
        },
        use: { en: 'automated responsive layout checks across viewports', de: 'automatisierte Layout- und Viewport-Prüfungen' },
      },
      {
        name: 'visual-wasm',
        crate: true,
        npm: 'visual-wasm',
        purpose: {
          en: 'WebAssembly package (~97 KiB gzip) running `visual-audit` and `pixel-diff` directly on browser Canvas RGBA buffers.',
          de: 'WebAssembly-Paket (~97 KiB gzip) für `visual-audit` und `pixel-diff` direkt auf Canvas-RGBA-Puffern.',
        },
        use: { en: 'client-side visual checks in Playwright, extensions or Workers', de: 'clientseitige visuelle Prüfungen in Playwright, Erweiterungen oder Workern' },
      },
      {
        name: 'visual-evidence',
        crate: true,
        purpose: {
          en: 'Generates cropped regions, RGBA highlight overlays and SHA-256 manifests from a screenshot and finding coordinates.',
          de: 'Erzeugt Bildausschnitte, RGBA-Markierungs-Overlays und SHA-256-Manifeste aus Screenshot und Befundkoordinaten.',
        },
        use: { en: 'attaching reproducible visual proof to audit reports', de: 'reproduzierbare Belegbilder für Prüfberichte' },
      },
    ],
  },
  {
    id: 'web',
    title: { en: 'SEO, structured data and CSP headers', de: 'SEO, strukturierte Daten und CSP-Header' },
    body: {
      en: 'Pure-computation parsers and evaluators for crawler rules, metadata, JSON-LD and security policies.',
      de: 'I/O-freie Parser und Auswerter für Crawler-Regeln, Metadaten, JSON-LD und Security-Header.',
    },
    packages: [
      {
        name: 'web-checks',
        crate: true,
        purpose: {
          en: 'Evaluates RFC 9309 `robots.txt` and AI crawler rules, XML sitemaps, meta lengths, Open Graph, Twitter Cards, JSON-LD/Schema.org, `hreflang` and third-party hosts.',
          de: 'Wertet `robots.txt` nach RFC 9309 samt KI-Crawler-Regeln, XML-Sitemaps, Meta-Längen, Open Graph, JSON-LD/Schema.org, `hreflang` und Drittanbieter aus.',
        },
        use: { en: 'technical SEO, AI-bot policy and metadata audits', de: 'technische SEO-, KI-Bot-Policy- und Metadaten-Audits' },
      },
      {
        name: 'csp-parse',
        crate: true,
        purpose: {
          en: 'Dependency-free Content Security Policy Level 3 and Subresource Integrity hash parser in safe Rust.',
          de: 'Abhängigkeitsfreier Parser für Content Security Policy Level 3 und Subresource-Integrity-Hashes in Safe Rust.',
        },
        use: { en: 'linting HTTP `Content-Security-Policy` headers and `<meta>` tags', de: 'Syntax- und Direktivenprüfung von CSP-Headern und `<meta>`-Tags' },
      },
      {
        name: 'structured-data-wasm',
        npm: 'structured-data-wasm',
        purpose: {
          en: 'WebAssembly package (~75 KiB gzip) for JSON-LD parsing and Schema.org required/recommended property checks.',
          de: 'WebAssembly-Paket (~75 KiB gzip) für JSON-LD-Parsing und Schema.org-Pflicht-/Empfehlungsprüfungen.',
        },
        use: { en: 'validating structured data in browsers, Node.js or Workers', de: 'Prüfung strukturierter Daten im Browser, in Node.js oder Workern' },
      },
    ],
  },
];

/** The groups for `PackageCatalog`, in one language. */
export function catalogGroups(lang: Lang) {
  return groups.map((g) => ({
    id: g.id,
    title: g.title[lang],
    body: g.body[lang],
    packages: g.packages.map((p) => ({
      name: p.name,
      purpose: p.purpose[lang],
      use: p.use[lang],
      href: url(`docs/packages/${p.name}/`),
      registries: [
        ...(p.crate ? [{ label: 'crates.io', href: `https://crates.io/crates/${p.name}` }] : []),
        ...(p.npm
          ? [{ label: 'npm', href: `https://www.npmjs.com/package/@casoon/${p.npm}` }]
          : []),
      ],
    })),
  }));
}
