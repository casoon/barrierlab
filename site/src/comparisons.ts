// Structured overview cards (`Bento`) and neutral, equal-footing technical comparisons (`Compare`)
// for the English and German start pages.
//
// Tone rule: strictly factual. No column is highlighted as a "winner"; every entry states
// runtime, execution/memory model, explicit scope boundaries, and when each tool is the right fit.

type Lang = 'en' | 'de';
type Text = Record<Lang, string>;

export interface BentoCard {
  icon: string;
  label: string;
  href: string;
  title: string;
  body: string;
  meta: string[];
  visual: { type: 'tags'; items: string[] };
}

export interface CompareTab {
  id: string;
  label: string;
  topicLabel: string;
  lead: string;
  columns: { title: string; label?: string }[];
  rows: { topic: string; cells: string[] }[];
}

const libraryFamiliesData: {
  icon: string;
  label: Text;
  href: string;
  title: Text;
  body: Text;
  tags: Record<Lang, string[]>;
  meta: Record<Lang, string[]>;
}[] = [
  {
    icon: 'a11y',
    label: { en: 'WCAG 2.2', de: 'WCAG 2.2' },
    href: '#accessibility',
    title: {
      en: 'Accessibility rules & accessible names',
      de: 'Barrierefreiheitsregeln & zugängliche Namen',
    },
    body: {
      en: '`a11y-static`, `a11y-rules`, `accname` and `@casoon/a11y-wasm` evaluate 188 WCAG 2.2 rule IDs and WAI-ARIA 1.2 names on static HTML + CSS or a live DOM, marking missing layout inputs explicitly as `not_run`.',
      de: '`a11y-static`, `a11y-rules`, `accname` und `@casoon/a11y-wasm` werten 188 WCAG-2.2-Regeln und WAI-ARIA-1.2-Namen auf statischem HTML + CSS oder im Live-DOM aus und kennzeichnen fehlende Layoutdaten explizit als `not_run`.',
    },
    tags: {
      en: ['Static builds & CI', 'Browser extensions', 'Edge Workers', 'Screen-reader diffs'],
      de: ['Static-Site-Builds & CI', 'Browser-Erweiterungen', 'Edge Workers', 'Screenreader-Diffs'],
    },
    meta: {
      en: ['5 crates · 2 npm packages', 'EN & DE findings'],
      de: ['5 Crates · 2 npm-Pakete', 'Befunde auf DE & EN'],
    },
  },
  {
    icon: 'html',
    label: { en: 'WHATWG', de: 'WHATWG' },
    href: '#html',
    title: {
      en: 'HTML5 parsing & specification conformance',
      de: 'HTML5-Parser & Standard-Konformität',
    },
    body: {
      en: '`html5-parser` builds a WHATWG tree with source spans and typed parse errors (zero dependencies). `html-conform` adds RELAX NG content models, 50 attribute microsyntaxes, ARIA rules and 2D table checks offline.',
      de: '`html5-parser` baut einen WHATWG-Baum mit Quellpositionen und typisierten Parse-Fehlern (ohne Abhängigkeiten). `html-conform` ergänzt RELAX-NG-Inhaltsmodelle, 50 Attribut-Datentypen, ARIA-Regeln und 2D-Tabellenprüfung offline.',
    },
    tags: {
      en: ['Offline HTML validator', 'CI & static site gates', 'Linters & editors', 'Browser WASM'],
      de: ['Offline-HTML-Validator', 'CI & Build-Gates', 'Linter & Editoren', 'Browser-WASM'],
    },
    meta: {
      en: ['Zero-dep parser', '4,976 / 4,977 vnu fixtures'],
      de: ['Zero-Dep-Parser', '4.976 / 4.977 vnu-Fälle'],
    },
  },
  {
    icon: 'xml',
    label: { en: 'ISO 19757', de: 'ISO 19757' },
    href: '#xml',
    title: {
      en: 'XML, RELAX NG, Schematron & e-invoicing',
      de: 'XML, RELAX NG, Schematron & E-Rechnungen',
    },
    body: {
      en: '`relax-ng` validates `.rnc`/`.rng` schemas over trees or bounded-memory event streams. `schematron-engine` and `xpath-eval` run ISO Schematron (XPath 1.0/2.0, `xsl:function`, 38-digit `xs:decimal`, SVRL) in pure Rust.',
      de: '`relax-ng` validiert `.rnc`- und `.rng`-Schemas auf Bäumen oder Event-Streams mit begrenztem Speicher. `schematron-engine` und `xpath-eval` führen ISO Schematron (XPath 1.0/2.0, `xsl:function`, 38-stelliges `xs:decimal`, SVRL) in reinem Rust aus.',
    },
    tags: {
      en: ['EN 16931 / Peppol / XRechnung', 'Large XML streams', 'DocBook / TEI / JATS', 'Custom ASTs'],
      de: ['EN 16931 / Peppol / XRechnung', 'Große XML-Streams', 'DocBook / TEI / JATS', 'Eigene ASTs'],
    },
    meta: {
      en: ['4 crates · no JVM / libxml2', '< 0.1 MiB stream heap'],
      de: ['4 Crates · ohne JVM / libxml2', '< 0,1 MiB Stream-Heap'],
    },
  },
  {
    icon: 'css',
    label: { en: 'CSS L3 / L4', de: 'CSS L3 / L4' },
    href: '#css',
    title: {
      en: 'CSS parsing & cascade without a browser',
      de: 'CSS-Parsing & Kaskade ohne Browser',
    },
    body: {
      en: '`css-tokenize`, `media-query-parse`, `stylesheet-parse` and `style-cascade` tokenize CSS, validate Media Queries Level 4, flatten CSS Nesting and compute cascaded styles (`@layer`, `var()`, `oklch`, `color-mix`).',
      de: '`css-tokenize`, `media-query-parse`, `stylesheet-parse` und `style-cascade` tokenisieren CSS, prüfen Media Queries Level 4, lösen CSS Nesting auf und berechnen Stile (`@layer`, `var()`, `oklch`, `color-mix`).',
    },
    tags: {
      en: ['Static contrast checks', 'CSS & media-query linters', 'SSR / HTML inspection'],
      de: ['Statische Kontrastprüfung', 'CSS- & Media-Query-Linter', 'SSR- / HTML-Analyse'],
    },
    meta: {
      en: ['4 modular crates', 'Zero-dep tokenizer'],
      de: ['4 modulare Crates', 'Zero-Dep-Tokenizer'],
    },
  },
  {
    icon: 'vis',
    label: { en: 'RGBA8', de: 'RGBA8' },
    href: '#visual',
    title: {
      en: 'Screenshot diffing & visual layout checks',
      de: 'Screenshot-Diffing & visuelle Layoutprüfung',
    },
    body: {
      en: '`pixel-diff` compares RGBA8 images (YIQ delta, anti-aliasing filter, windowed SSIM, ignore masks, change clusters). `visual-audit` and `visual-evidence` inspect layout boxes and render cropped overlays.',
      de: '`pixel-diff` vergleicht RGBA8-Bilder (YIQ-Delta, Kantenglättungs-Filter, SSIM, Ignoriermasken, Änderungs-Cluster). `visual-audit` und `visual-evidence` prüfen Layout-Boxen und erzeugen Beleg-Ausschnitte.',
    },
    tags: {
      en: ['Screenshot regression tests', 'Responsive layout checks', 'Audit report crops'],
      de: ['Screenshot-Regressionstests', 'Responsive Layoutprüfung', 'Belegbilder für Berichte'],
    },
    meta: {
      en: ['Zero-dep pixel-diff core', '~97 KiB gzip WASM'],
      de: ['Zero-Dep-Kern in pixel-diff', '~97 KiB gzip WASM'],
    },
  },
  {
    icon: 'web',
    label: { en: 'RFC 9309 · CSP3', de: 'RFC 9309 · CSP3' },
    href: '#web',
    title: {
      en: 'SEO, structured data & CSP headers',
      de: 'SEO, strukturierte Daten & CSP-Header',
    },
    body: {
      en: '`web-checks` evaluates `robots.txt` and AI crawler rules, sitemaps, Open Graph, `hreflang` and JSON-LD / Schema.org profiles. `csp-parse` parses Content Security Policy Level 3 headers and SRI hashes.',
      de: '`web-checks` wertet `robots.txt` und KI-Crawler-Regeln, Sitemaps, Open Graph, `hreflang` sowie JSON-LD / Schema.org aus. `csp-parse` parst Content Security Policy Level 3 und SRI-Hashes.',
    },
    tags: {
      en: ['CSP header inspection', 'JSON-LD / Schema.org checks', 'AI crawler & SEO audits'],
      de: ['CSP-Header-Prüfung', 'JSON-LD / Schema.org', 'KI-Crawler- & SEO-Audits'],
    },
    meta: {
      en: ['Zero-dep csp-parse', 'Pure computation, no I/O'],
      de: ['Zero-Dep csp-parse', 'Reine Auswertung ohne I/O'],
    },
  },
];

export function libraryFamilies(lang: Lang): BentoCard[] {
  return libraryFamiliesData.map((item) => ({
    icon: item.icon,
    label: item.label[lang],
    href: item.href,
    title: item.title[lang],
    body: item.body[lang],
    meta: item.meta[lang],
    visual: { type: 'tags', items: item.tags[lang] },
  }));
}

export function technicalComparisons(lang: Lang): CompareTab[] {
  if (lang === 'de') {
    return [
      {
        id: 'relaxng',
        label: 'RELAX NG & XML',
        topicLabel: 'Merkmal',
        lead: 'Gegenüberstellung von `relax-ng` mit dem DOM-basierten C-Validator `xmllint` (`libxml2`) und dem Java-Referenzvalidator `jing`.',
        columns: [
          { title: 'relax-ng', label: 'Rust-Crate' },
          { title: 'xmllint --relaxng', label: 'libxml2 (C)' },
          { title: 'jing', label: 'Java (JVM)' },
        ],
        rows: [
          {
            topic: 'Laufzeit & Einbindung',
            cells: [
              'Safe-Rust-Bibliothek (`#![forbid(unsafe_code)]`), direkt einbettbar oder als WASM kompilierbar; keine C- oder JVM-Abhängigkeit.',
              'Systemweite C-Bibliothek und CLI; in vielen Betriebssystemen und C/Python-Stacks vorinstalliert.',
              'Java-Anwendung und -Bibliothek (`jing.jar`); Referenzimplementierung von James Clark.',
            ],
          },
          {
            topic: 'Schemata & Formate',
            cells: [
              'RELAX NG XML (`.rng`) und Kompaktsyntax (`.rnc`) nativ, optional vorkompiliertes Binärformat (`.rngc`).',
              'RELAX NG XML (`.rng`); zudem DTD, XInclude und W3C XML Schema (`.xsd`), keine native `.rnc`-Syntax.',
              'RELAX NG `.rng` und `.rnc` nativ; zudem NVDL, Schematron 1.5 und Dispatch für DTD/W3C-XSD.',
            ],
          },
          {
            topic: 'Speicher- & Ausführungsmodell',
            cells: [
              'Push-`StreamValidator` in `O(Tiefe)`-Speicher (**< 0,1 MiB Heap**, ~89–114 ms für 1 Mio. `<item>`-Elemente) oder Baum-Trait `Element`.',
              'Baut ein vollständiges `xmlDoc`-DOM im Speicher auf (**461,5 MiB RSS**, 338 ms bei derselben 35,1-MiB-XML-Datei mit 1 Mio. Elementen).',
              'Streaming-SAX-Validierung auf der JVM (konstanter Dokument-Durchlauf zuzüglich JVM-Basis-Speicher und Kaltstart).',
            ],
          },
          {
            topic: 'Abgrenzung',
            cells: [
              'Enthält keinen eigenen XML-Parser (Kombination mit `quick-xml`, `roxmltree` über `xml-adapters` oder eigenem AST); kein DTD oder `.xsd`.',
              'Kein nativer `.rnc`-Parser; der Speicherbedarf wächst linear mit der Dokumentgröße.',
              'Setzt eine installierte Java-Laufzeitumgebung voraus.',
            ],
          },
          {
            topic: 'Typischer Einsatzzweck',
            cells: [
              '**Rust-Dienste, CLIs, WASM-Pakete und große XML-Streams**, die `.rng`/`.rnc` ohne C-FFI oder JVM mit festem Speicherbudget prüfen.',
              '**Shell-Pipelines und Systemumgebungen**, die `libxml2` bereits für DOM, DTD, XInclude oder W3C `.xsd` nutzen.',
              '**XML-Publishing-Toolchains auf der JVM** (TEI, DocBook, EPUB) mit Bedarf an NVDL oder gemischten Schema-Sprachen.',
            ],
          },
        ],
      },
      {
        id: 'schematron',
        label: 'Schematron & E-Rechnung',
        topicLabel: 'Merkmal',
        lead: 'Direkte Auswertung in Rust (`schematron-engine` + `xpath-eval`) im Vergleich zu klassischen XSLT-Pipelines (`SchXslt` / `Saxon` / `KoSIT`).',
        columns: [
          { title: 'schematron-engine + xpath-eval', label: 'Rust-Crates' },
          { title: 'SchXslt + Saxon / KoSIT', label: 'XSLT-Pipeline (JVM)' },
        ],
        rows: [
          {
            topic: 'Ausführungsweg',
            cells: [
              'Parst `.sch` direkt und wertet Regeln in-process über `xpath_eval::Document` aus (mit gecachtem XPath-Pool je `Schema`).',
              'Übersetzt `.sch` in ein XSLT-Stylesheet und führt dieses in einem XSLT-2.0/3.0-Prozessor (meist `Saxon` auf der JVM) aus.',
            ],
          },
          {
            topic: 'XPath- & XSLT-Abdeckung',
            cells: [
              'XPath 1.0 vollständig + gezieltes XPath-2.0-Subset (`queryBinding="xslt2"`, `xsl:function`, exaktes 38-stelliges `xs:decimal`, lineare Pike-VM-Regexes).',
              'Vollständiger Sprachumfang von XPath 2.0/3.1 und XSLT 2.0/3.0 einschließlich externer `document()`-Abfragen.',
            ],
          },
          {
            topic: 'Verhalten bei Lücken',
            cells: [
              'Nicht implementierte XPath-2.0-/XSLT-Konstrukte liefern explizit `SchematronEvalError::Query { unsupported: true }` – nie ein stilles „bestanden“.',
              'Referenzumgebung für beliebige XSLT-Erweiterungen, Rendering-Stylesheets (HTML/PDF) und benutzerdefinierte Java-Hooks.',
            ],
          },
          {
            topic: 'Geprüfte Regelwerke',
            cells: [
              'SchXslt-Testsuite sowie **EN 16931** (981 Prüfungen), **Peppol BIS Billing 3.0** und **XRechnung 3.0** (UBL & CII); SVRL-Ausgabe.',
              'Offizielle Referenzlaufzeit des KoSIT-Validators und der europäischen E-Invoicing-Verteilungen.',
            ],
          },
          {
            topic: 'Typischer Einsatzzweck',
            cells: [
              '**In-Process-Prüfung in Rust-Backends, Buchhaltungs-APIs und Batch-Diensten** ohne JVM-Subprozess.',
              '**Offizielle Konformitäts-Gateways**, die vollständiges XSLT 3.0 oder die KoSIT-Visualisierungs-Stylesheets benötigen.',
            ],
          },
        ],
      },
      {
        id: 'html',
        label: 'HTML5-Konformität',
        topicLabel: 'Merkmal',
        lead: 'Technischer Vergleich zwischen `html-conform` und dem offiziellen W3C Nu Html Checker (`vnu`).',
        columns: [
          { title: 'html-conform', label: 'Rust & WASM' },
          { title: 'Nu Html Checker (vnu)', label: 'W3C-Referenz (Java)' },
        ],
        rows: [
          {
            topic: 'Bereitstellung',
            cells: [
              'Rust-Bibliothek, einzelnes CLI-Binary (mit JSON/SARIF/JUnit) und `@casoon/html-conform-wasm` (~781 KiB gzip) für Browser und Worker.',
              'Java-Anwendung (`vnu.jar`), lokaler HTTP-Dienst und Docker-Container; offizieller Validator des W3C.',
            ],
          },
          {
            topic: 'Prüfschichten',
            cells: [
              'WHATWG-HTML5-Parser, RELAX-NG-Schema (HTML5 + SVG 1.1 + MathML 3), 50 `w:*`-Datentypen, ARIA-/Schematron-Regeln, `<meta>`-CSP, 2D-Tabellengitter, Unicode-NFC.',
              'Dieselbe HTML5-/SVG-/MathML-Schemafamilie, ergänzt um den eingebetteten W3C-CSS-Validator, HTTP-Header-Prüfungen und Netzwerk-Lader.',
            ],
          },
          {
            topic: 'Korpus-Übereinstimmung',
            cells: [
              'Gleiche Bestanden/Fehler-Entscheidung bei **4.976 von 4.977** Testdateien aus `vnu` (`0` Fehlalarme; Meldungstexte und Spalten können abweichen).',
              'Definiert den Referenzkorpus (4.977 Testdateien).',
            ],
          },
          {
            topic: 'Abgrenzung',
            cells: [
              'Prüft keine CSS-Eigenschaftsnamen innerhalb von `<style>`-Blöcken (der 1 offene Korpusfall) und lässt 11 seltene `html5lib`-Parse-Fehlercodes aus.',
              'Setzt eine JVM voraus und läuft nicht clientseitig als WebAssembly im Browser.',
            ],
          },
          {
            topic: 'Typischer Einsatzzweck',
            cells: [
              '**Einbettung in Rust-Anwendungen, schnelle Static-Site-CI-Checks, Editoren und Offline-Browser-Werkzeuge.**',
              '**Vollständige W3C-Referenzvalidierung** einschließlich eingebettetem CSS in `<style>`.',
            ],
          },
        ],
      },
      {
        id: 'a11y',
        label: 'WCAG & Visuelle Checks',
        topicLabel: 'Merkmal',
        lead: 'Einordnung von `a11y-static` / `a11y-wasm` / `pixel-diff` gegenüber Browser-JS-Prüfern (`axe-core`, `Pa11y`) und `pixelmatch`.',
        columns: [
          { title: 'a11y-static · a11y-wasm · pixel-diff', label: 'Rust & WASM' },
          { title: 'axe-core · Pa11y · pixelmatch', label: 'JavaScript / Browser' },
        ],
        rows: [
          {
            topic: 'Ausführungsumgebung',
            cells: [
              'Direkt auf HTML- und CSS-Quelltext in Rust (`a11y-static`) oder als WASM im Live-DOM bzw. auf Canvas-RGBA (`@casoon/a11y-wasm`, `@casoon/visual-wasm`).',
              '`axe-core` und `Pa11y` laufen als JavaScript innerhalb einer echten oder Headless-Browser-Instanz (`Chromium`, `Playwright`, `Puppeteer`).',
            ],
          },
          {
            topic: 'Umgang mit fehlendem Layout',
            cells: [
              'Fähigkeitsstufen: Regeln, die echtes Layout oder Fokus benötigen, melden auf reinem Quelltext explizit `not_run` mit Begründung; manuelle Prüfungen `untested`.',
              'Greift direkt auf `getComputedStyle` und Browser-Layout zu; setzt dafür einen gestarteten Browser voraus.',
            ],
          },
          {
            topic: 'Screenshot- & Geometrieprüfung',
            cells: [
              '`pixel-diff` bündelt YIQ-Delta, Anti-Aliasing-Erkennung, SSIM, Ignoriermasken und Änderungs-Cluster ohne Core-Dependencies; `visual-audit` prüft Überlappung und Clipping.',
              '`pixelmatch` liefert YIQ- und Anti-Aliasing-Pixelvergleich in JS; SSIM, Masken und DOM-Box-Überlappungen erfordern separate Zusatzpakete.',
            ],
          },
          {
            topic: 'Abgrenzung',
            cells: [
              'Führt im statischen Modus kein Seiten-JavaScript aus und berechnet kein Box-Layout.',
              'Höherer Ressourcen- und Zeitbedarf in CI durch Headless-Browser-Start je Lauf; keine native Rust-Einbettung.',
            ],
          },
          {
            topic: 'Typischer Einsatzzweck',
            cells: [
              '**Browserfreie Build- und CI-Gates, mehrstufige Pipelines mit identischen `a11y-report`-IDs sowie schlanke Browser-Extensions und Edge Worker.**',
              '**End-to-End-Browsertests** (`Playwright`, `Cypress`) für clientseitig gerenderte Single-Page-Applikationen.',
            ],
          },
        ],
      },
    ];
  }

  return [
    {
      id: 'relaxng',
      label: 'RELAX NG & XML',
      topicLabel: 'Aspect',
      lead: 'Side-by-side comparison of `relax-ng` with the DOM-based C validator `xmllint` (`libxml2`) and James Clark’s Java reference validator `jing`.',
      columns: [
        { title: 'relax-ng', label: 'Rust crate' },
        { title: 'xmllint --relaxng', label: 'libxml2 (C)' },
        { title: 'jing', label: 'Java (JVM)' },
      ],
      rows: [
        {
          topic: 'Runtime & embedding',
          cells: [
            'Safe Rust library (`#![forbid(unsafe_code)]`), embeddable in-process and compilable to WebAssembly; no C or JVM dependency.',
            'System C library and CLI; preinstalled across many operating systems and C/Python toolchains.',
            'Java application and library (`jing.jar`); reference implementation by the authors of RELAX NG.',
          ],
        },
        {
          topic: 'Schema formats',
          cells: [
            'RELAX NG XML (`.rng`) and Compact syntax (`.rnc`) natively, plus optional precompiled binary schemas (`.rngc`).',
            'RELAX NG XML (`.rng`), alongside DTD, XInclude and W3C XML Schema (`.xsd`); no native `.rnc` parser.',
            'RELAX NG `.rng` and `.rnc` natively, plus NVDL, Schematron 1.5 and DTD / W3C `.xsd` dispatch.',
          ],
        },
        {
          topic: 'Execution & memory model',
          cells: [
            'Push `StreamValidator` in `O(depth)` memory (**< 0.1 MiB heap**, ~89–114 ms on 1,000,000 `<item>` elements) or `Element` tree trait.',
            'Materializes a full `xmlDoc` DOM in memory (**461.5 MiB RSS**, 338 ms on the same 35.1 MiB / 1M-element XML file).',
            'Streaming SAX validation on the JVM (bounded document walk on top of the JVM heap and startup cost).',
          ],
        },
        {
          topic: 'Scope boundary',
          cells: [
            'Includes no XML parser of its own (pair with `quick-xml`, `roxmltree` via `xml-adapters`, or a custom AST); no DTD or W3C `.xsd`.',
            'No `.rnc` compact syntax; memory scales linearly with XML document size.',
            'Requires a Java runtime environment.',
          ],
        },
        {
          topic: 'Typical use case',
          cells: [
            '**Rust backends, CLIs, WASM modules and large XML streams** needing `.rng`/`.rnc` validation without C FFI or a JVM.',
            '**Shell pipelines and system stacks** already relying on `libxml2` for DOM parsing, DTDs, XInclude or W3C `.xsd`.',
            '**JVM publishing toolchains** (TEI, DocBook, EPUB) requiring NVDL or multi-schema dispatch.',
          ],
        },
      ],
    },
    {
      id: 'schematron',
      label: 'Schematron & e-invoicing',
      topicLabel: 'Aspect',
      lead: 'Direct evaluation in Rust (`schematron-engine` + `xpath-eval`) compared with traditional XSLT compilation pipelines (`SchXslt` / `Saxon` / `KoSIT`).',
      columns: [
        { title: 'schematron-engine + xpath-eval', label: 'Rust crates' },
        { title: 'SchXslt + Saxon / KoSIT', label: 'XSLT pipeline (JVM)' },
      ],
      rows: [
        {
          topic: 'Execution pipeline',
          cells: [
            'Parses `.sch` directly and evaluates assertions in-process over `xpath_eval::Document`, caching compiled XPath expressions on `Schema`.',
            'Compiles `.sch` into an XSLT 1.0/2.0/3.0 stylesheet and executes it in an XSLT processor (typically `Saxon` on the JVM).',
          ],
        },
        {
          topic: 'XPath & XSLT coverage',
          cells: [
            'Complete XPath 1.0 plus a targeted XPath 2.0 subset (`queryBinding="xslt2"`, `xsl:function`, exact 38-digit `xs:decimal`, linear-time Pike-VM regexes).',
            'Full XPath 2.0 / 3.1 and XSLT 2.0 / 3.0 specifications, including external `document()` lookups.',
          ],
        },
        {
          topic: 'Unsupported features',
          cells: [
            'Returns `SchematronEvalError::Query { unsupported: true }` whenever a schema uses an unimplemented construct — never a silent pass.',
            'Reference runtime supporting arbitrary XSLT instructions, HTML/PDF rendering stylesheets and custom Java extensions.',
          ],
        },
        {
          topic: 'Tested rule sets',
          cells: [
            'SchXslt corpus plus **EN 16931** (981 checks), **Peppol BIS Billing 3.0** and **XRechnung 3.0** (UBL & CII); SVRL output.',
            'Official reference execution stack of the KoSIT Validator and European e-invoicing distributions.',
          ],
        },
        {
          topic: 'Typical use case',
          cells: [
            '**In-process validation inside Rust services, accounting APIs and batch jobs** without spawning a JVM subprocess.',
            '**Reference conformity gateways** requiring 100% XSLT 3.0 coverage or official KoSIT HTML/PDF visualization stylesheets.',
          ],
        },
      ],
    },
    {
      id: 'html',
      label: 'HTML5 conformance',
      topicLabel: 'Aspect',
      lead: 'Technical comparison between `html-conform` and the W3C Nu Html Checker (`vnu`).',
      columns: [
        { title: 'html-conform', label: 'Rust & WASM' },
        { title: 'Nu Html Checker (vnu)', label: 'W3C reference (Java)' },
      ],
      rows: [
        {
          topic: 'Deployment',
          cells: [
            'Embeddable Rust crate, single-binary CLI (text/JSON/SARIF/JUnit) and `@casoon/html-conform-wasm` (~781 KiB gzip) for browsers and Workers.',
            'Java CLI (`vnu.jar`), local HTTP server and Docker container; official W3C HTML validator.',
          ],
        },
        {
          topic: 'Checks performed',
          cells: [
            'WHATWG HTML5 parser, RELAX NG (HTML5 + SVG 1.1 + MathML 3), 50 `w:*` datatypes, ARIA/Schematron rules, `<meta>` CSP, 2D table cell grid, Unicode NFC.',
            'Same HTML5 + SVG + MathML schema family, plus an embedded W3C CSS validator, HTTP response header checks and URL fetching.',
          ],
        },
        {
          topic: 'Corpus agreement',
          cells: [
            'Agrees with `vnu` on pass/fail across **4,976 of 4,977** vendored `vnu` test files (`0` false positives; wording and exact spans can differ).',
            'Defines the reference test corpus (4,977 files).',
          ],
        },
        {
          topic: 'Scope boundary',
          cells: [
            'Does not validate CSS property names inside `<style>` blocks (the 1 remaining corpus fixture) and omits 11 rare `html5lib` tree-construction error codes.',
            'Requires a Java runtime and cannot run client-side in WebAssembly.',
          ],
        },
        {
          topic: 'Typical use case',
          cells: [
            '**Embedding into Rust tools, fast static-site CI gates, IDE diagnostics and offline browser validators.**',
            '**Official W3C conformance verification**, including embedded `<style>` CSS checking.',
          ],
        },
      ],
    },
    {
      id: 'a11y',
      label: 'WCAG & visual checks',
      topicLabel: 'Aspect',
      lead: 'How `a11y-static`, `a11y-wasm` and `pixel-diff` compare technically with browser JS engines (`axe-core`, `Pa11y`) and `pixelmatch`.',
      columns: [
        { title: 'a11y-static · a11y-wasm · pixel-diff', label: 'Rust & WASM' },
        { title: 'axe-core · Pa11y · pixelmatch', label: 'JavaScript / Browser' },
      ],
      rows: [
        {
          topic: 'Execution surface',
          cells: [
            'Runs directly on HTML + CSS source in Rust (`a11y-static`), or on live DOM / Canvas RGBA via WebAssembly (`@casoon/a11y-wasm`, `@casoon/visual-wasm`).',
            '`axe-core` and `Pa11y` execute JavaScript inside a real or headless browser instance (`Chromium`, `Playwright`, `Puppeteer`).',
          ],
        },
        {
          topic: 'Missing layout data',
          cells: [
            'Capability tiers: rules requiring layout geometry or focus report `not_run` with a reason on source-only runs; human-only checks report `untested`.',
            'Queries `getComputedStyle` and live browser layout directly; requires booting a browser to run.',
          ],
        },
        {
          topic: 'Screenshot & layout checks',
          cells: [
            '`pixel-diff` combines YIQ delta, anti-aliasing filter, SSIM, ignore masks and change bounding boxes in zero-dep Rust; `visual-audit` checks box overlap and clipping.',
            '`pixelmatch` computes YIQ + anti-aliasing pixel counts in JS; SSIM, ignore regions and DOM layout-box checks require separate packages.',
          ],
        },
        {
          topic: 'Scope boundary',
          cells: [
            'Static mode executes no page JavaScript and performs no CSS box layout.',
            'Higher CI latency and resource footprint from launching headless browsers; not natively embeddable in Rust.',
          ],
        },
        {
          topic: 'Typical use case',
          cells: [
            '**Browser-free build/CI checks, pipelines sharing one `a11y-report` finding format across build and live pages, and lightweight extensions / Workers.**',
            '**End-to-end browser test suites** (`Playwright`, `Cypress`) auditing client-rendered single-page applications.',
          ],
        },
      ],
    },
  ];
}
