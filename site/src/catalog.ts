// Every published package on the start page, grouped by purpose, in both languages.
//
// Sentences follow the first paragraph of `docs/packages/<name>.md`; registries are the ones
// the package is actually on (crates.io: every crate without `publish = false`; npm: the five
// packages under `packages/`), checked 2026-12-27.

import { url } from '@casoon/pages-theme/url';

type Lang = 'en' | 'de';
type Text = Record<Lang, string>;

interface Pkg {
  name: string;
  crate?: boolean;
  /** npm name without the `@casoon/` scope. */
  npm?: string;
  purpose: Text;
  use?: Text;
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
    title: { en: 'Accessibility', de: 'Barrierefreiheit' },
    body: {
      en: 'The WCAG 2.2 rules and the ways to run them: on page source, in the open page, as a perception snapshot.',
      de: 'Die WCAG-2.2-Regeln und die Wege, sie auszuführen: auf dem Quelltext, in der offenen Seite, als Wahrnehmungs-Snapshot.',
    },
    packages: [
      {
        name: 'a11y-static',
        crate: true,
        purpose: {
          en: 'HTML and the stylesheets your tool fetched in, one report out. Parsing, names, cascade and every rule tier wired up.',
          de: 'HTML und die Stylesheets, die Ihr Werkzeug geholt hat, hinein, ein Bericht heraus. Parser, Namen, Kaskade und alle Regelstufen sind verdrahtet.',
        },
        use: { en: 'a page audit without a browser', de: 'Seitenprüfung ohne Browser' },
      },
      {
        name: 'a11y-rules',
        crate: true,
        purpose: {
          en: 'The rule set itself, generic over the document model: one implementation for build time, CI and the live page.',
          de: 'Das Regelwerk selbst, generisch über das Dokumentmodell: eine Implementierung für Build, CI und laufende Seite.',
        },
        use: { en: 'your own document source', de: 'eigene Dokumentquelle' },
      },
      {
        name: 'a11y-wasm',
        crate: true,
        npm: 'a11y-wasm',
        purpose: {
          en: 'The same rules as WebAssembly, run inside the opened page.',
          de: 'Dieselben Regeln als WebAssembly, ausgeführt in der geöffneten Seite.',
        },
        use: { en: 'extensions, overlays, Workers', de: 'Erweiterungen, Overlays, Workers' },
      },
      {
        name: 'a11y-browser',
        npm: 'a11y-browser',
        purpose: {
          en: 'TypeScript collector for a11y-wasm: reads the live DOM without changing it, runs the rules, returns the report.',
          de: 'TypeScript-Sammler für a11y-wasm: liest das laufende DOM, ohne es zu ändern, führt die Regeln aus, gibt den Bericht zurück.',
        },
        use: { en: 'auditing the page you are on', de: 'Prüfung der aktuellen Seite' },
      },
      {
        name: 'a11y-perception',
        crate: true,
        purpose: {
          en: 'What a page announces: a snapshot, its reading order and the difference between two snapshots.',
          de: 'Was eine Seite ansagt: ein Snapshot, seine Lesereihenfolge und der Unterschied zwischen zwei Snapshots.',
        },
        use: { en: 'regressions in what screen readers hear', de: 'Regressionen in der Screenreader-Ausgabe' },
      },
    ],
  },
  {
    id: 'model',
    title: { en: 'Findings and model', de: 'Befunde und Modell' },
    body: {
      en: 'What every check builds on: the document abstraction, accessible names and one finding format.',
      de: 'Worauf jede Prüfung aufbaut: die Dokument-Abstraktion, zugängliche Namen und ein Befundformat.',
    },
    packages: [
      {
        name: 'a11y-report',
        crate: true,
        purpose: {
          en: 'The finding model all tools share: four outcome states, severity, WCAG mapping, a stable JSON contract.',
          de: 'Das Befundmodell aller Werkzeuge: vier Ergebniszustände, Schweregrad, WCAG-Zuordnung, ein stabiler JSON-Vertrag.',
        },
        use: { en: 'merging reports of different tools', de: 'Berichte verschiedener Werkzeuge zusammenführen' },
      },
      {
        name: 'a11y-dom',
        crate: true,
        purpose: {
          en: 'A DOM-shaped tree as a trait, with capability tiers, so one rule runs over parsed HTML, an AX tree or the live page.',
          de: 'Ein DOM-artiger Baum als Trait, mit Fähigkeitsstufen, damit eine Regel über geparstes HTML, einen AX-Baum oder die laufende Seite läuft.',
        },
      },
      {
        name: 'accname',
        crate: true,
        purpose: {
          en: 'Accessible name and description per accname 1.2 and HTML-AAM, checked differentially against Chrome.',
          de: 'Zugänglicher Name und Beschreibung nach accname 1.2 und HTML-AAM, differentiell gegen Chrome geprüft.',
        },
        use: { en: 'anything that needs a name', de: 'alles, was einen Namen braucht' },
      },
      {
        name: 'audit-score',
        crate: true,
        purpose: {
          en: 'Opt-in score and coverage over a report, never merged into one figure, with a breakdown and a CI gate.',
          de: 'Optionale Punktzahl und Abdeckung über einem Bericht, nie zu einer Zahl verrechnet, mit Aufschlüsselung und CI-Schwelle.',
        },
        use: { en: 'a single number for a dashboard or CI', de: 'eine Kennzahl für Dashboard oder CI' },
      },
    ],
  },
  {
    id: 'html',
    title: { en: 'HTML conformance', de: 'HTML-Konformität' },
    body: {
      en: 'Validation against the HTML standard, measured file by file against the Nu Html Checker.',
      de: 'Validierung gegen den HTML-Standard, Datei für Datei am Nu Html Checker gemessen.',
    },
    packages: [
      {
        name: 'html-conform',
        crate: true,
        purpose: {
          en: 'HTML5 conformance checking as a Rust dependency, without a JVM: parse errors, content models, attributes, ARIA in HTML.',
          de: 'HTML5-Konformitätsprüfung als Rust-Abhängigkeit, ohne JVM: Parse-Fehler, Inhaltsmodelle, Attribute, ARIA in HTML.',
        },
        use: { en: 'validation offline or in CI', de: 'Validierung offline oder in der CI' },
      },
      {
        name: 'html-conform-wasm',
        crate: true,
        npm: 'html-conform-wasm',
        purpose: {
          en: '`check(html)` in the browser, findings in the shared model.',
          de: '`check(html)` im Browser, Befunde im gemeinsamen Modell.',
        },
      },
      {
        name: 'html5-parser',
        crate: true,
        purpose: {
          en: 'WHATWG tokenizer and tree construction with a source position per node and every named parse error.',
          de: 'WHATWG-Tokenizer und Baumaufbau mit Quellposition je Knoten und jedem benannten Parse-Fehler.',
        },
        use: { en: 'a spec-exact HTML tree', de: 'ein spezifikationsgenauer HTML-Baum' },
      },
    ],
  },
  {
    id: 'visual',
    title: { en: 'Visual checks', de: 'Visuelle Prüfungen' },
    body: {
      en: 'What only shows on screen, from a screenshot and the layout boxes.',
      de: 'Was erst auf dem Bildschirm sichtbar wird, aus einem Screenshot und den Layout-Boxen.',
    },
    packages: [
      {
        name: 'visual-audit',
        crate: true,
        purpose: {
          en: 'Overlap, overflow, clipping, fixed layers, blank viewports and a baseline diff policy, as findings.',
          de: 'Überlappung, Überlauf, Abschneiden, fixierte Ebenen, leere Viewports und eine Baseline-Diff-Regel, als Befunde.',
        },
      },
      {
        name: 'visual-wasm',
        crate: true,
        npm: 'visual-wasm',
        purpose: {
          en: 'The visual suite as WebAssembly on raw canvas RGBA.',
          de: 'Die visuelle Suite als WebAssembly auf rohem Canvas-RGBA.',
        },
        use: { en: 'visual checks in the page or a Worker', de: 'visuelle Prüfung in der Seite oder im Worker' },
      },
      {
        name: 'pixel-diff',
        crate: true,
        purpose: {
          en: 'Perceptual comparison of two screenshots: YIQ, anti-aliasing detection, SSIM, ignore masks, change clusters.',
          de: 'Wahrnehmungsnaher Vergleich zweier Screenshots: YIQ, Kantenglättungs-Erkennung, SSIM, Ignoriermasken, Änderungs-Cluster.',
        },
        use: { en: 'screenshot regression tests', de: 'Screenshot-Regressionstests' },
      },
      {
        name: 'visual-evidence',
        crate: true,
        purpose: {
          en: 'Crops, highlight overlays and byte-stable manifests from a screenshot and finding coordinates.',
          de: 'Ausschnitte, Markierungs-Overlays und bytestabile Manifeste aus Screenshot und Befundkoordinaten.',
        },
        use: { en: 'images for a report', de: 'Belegbilder für einen Bericht' },
      },
    ],
  },
  {
    id: 'web',
    title: { en: 'SEO and web', de: 'SEO und Web' },
    body: {
      en: 'Checks beside accessibility that auditmysite and astro-post-audit share.',
      de: 'Prüfungen neben der Barrierefreiheit, die auditmysite und astro-post-audit teilen.',
    },
    packages: [
      {
        name: 'web-checks',
        crate: true,
        purpose: {
          en: 'robots.txt and AI crawler policy, sitemaps, meta lengths, Open Graph and Twitter Cards, structured data, hreflang.',
          de: 'robots.txt und KI-Crawler, Sitemaps, Meta-Längen, Open Graph und Twitter Cards, strukturierte Daten, hreflang.',
        },
      },
      {
        name: 'structured-data-wasm',
        npm: 'structured-data-wasm',
        purpose: {
          en: 'The JSON-LD profiles of web-checks as WebAssembly: issues per block and types a kind of site usually has.',
          de: 'Die JSON-LD-Profile von web-checks als WebAssembly: Probleme je Block und Typen, die eine Art von Website üblicherweise hat.',
        },
      },
      {
        name: 'csp-parse',
        crate: true,
        purpose: {
          en: 'Content Security Policy Level 3 into policies, directives and source lists. Parses, enforces nothing.',
          de: 'Content Security Policy Level 3 in Policies, Direktiven und Quelllisten. Liest, erzwingt nichts.',
        },
      },
    ],
  },
  {
    id: 'css',
    title: { en: 'CSS without a browser', de: 'CSS ohne Browser' },
    body: {
      en: 'From stylesheet text to the computed styles the contrast rules need. No layout, no scripts.',
      de: 'Vom Stylesheet-Text zu den berechneten Stilen, die die Kontrastregeln brauchen. Kein Layout, keine Skripte.',
    },
    packages: [
      {
        name: 'style-cascade',
        crate: true,
        purpose: {
          en: 'Which declaration wins on which element: layers, specificity, inheritance, `var()`, `@media`, the background behind text.',
          de: 'Welche Deklaration auf welchem Element gewinnt: Ebenen, Spezifität, Vererbung, `var()`, `@media`, der Hintergrund hinter Text.',
        },
      },
      {
        name: 'stylesheet-parse',
        crate: true,
        purpose: {
          en: 'CSS text into rules and declarations, flattened through `@media` and nesting.',
          de: 'CSS-Text in Regeln und Deklarationen, durch `@media` und Verschachtelung abgeflacht.',
        },
      },
      {
        name: 'media-query-parse',
        crate: true,
        purpose: {
          en: 'Media Queries Level 4 grammar including range syntax. Parses, does not evaluate.',
          de: 'Grammatik von Media Queries Level 4 einschließlich Bereichssyntax. Liest, wertet nicht aus.',
        },
      },
      {
        name: 'css-tokenize',
        crate: true,
        purpose: {
          en: 'A CSS Syntax Level 3 tokenizer without dependencies.',
          de: 'Ein Tokenizer nach CSS Syntax Level 3, ohne Abhängigkeiten.',
        },
      },
    ],
  },
  {
    id: 'xml',
    title: { en: 'XML and schemas', de: 'XML und Schemas' },
    body: {
      en: 'Validation beyond HTML, generic over the caller’s document model.',
      de: 'Validierung jenseits von HTML, generisch über das Dokumentmodell des Aufrufers.',
    },
    packages: [
      {
        name: 'xpath-eval',
        crate: true,
        purpose: {
          en: 'XPath 1.0 parser and evaluator, with an opt-in XPath 2.0 mode.',
          de: 'XPath-1.0-Parser und -Auswerter, mit zuschaltbarem XPath-2.0-Modus.',
        },
      },
      {
        name: 'relax-ng',
        crate: true,
        purpose: {
          en: 'RELAX NG in compact and XML syntax, validating from a tree or from events.',
          de: 'RELAX NG in kompakter und XML-Syntax, validiert aus einem Baum oder aus Ereignissen.',
        },
      },
      {
        name: 'schematron-engine',
        crate: true,
        purpose: {
          en: 'ISO Schematron with SVRL output, XPath through xpath-eval.',
          de: 'ISO Schematron mit SVRL-Ausgabe, XPath über xpath-eval.',
        },
        use: { en: 'business rules such as EN 16931', de: 'Geschäftsregeln wie EN 16931' },
      },
      {
        name: 'xml-adapters',
        crate: true,
        purpose: {
          en: 'roxmltree adapters for the three above: validate an XML file in a few lines.',
          de: 'roxmltree-Adapter für die drei obigen: eine XML-Datei in wenigen Zeilen validieren.',
        },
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
      use: p.use?.[lang],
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

