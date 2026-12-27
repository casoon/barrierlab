// Shared material of the English and the German start page.
//
// The audit output is real: a11y_static::audit over `pageHtml` with a11y-static 0.7.0,
// one line per finding (`outcome`, `rule_id`, `wcag`), untested manual checks left out,
// the summary from `Report::summary`, the not-run rules from `Report::rule_runs`.

const RED = '\x1b[31m';
const YELLOW = '\x1b[33m';
const DIM = '\x1b[2m';
const BOLD = '\x1b[1m';
const RESET = '\x1b[0m';

export const pageHtml = `<!doctype html>
<html>
<body>
  <img src="logo.png">
  <a href="/kontakt"></a>
</body>
</html>`;

const findings: [outcome: 'fail' | 'review', rule: string, wcag: string][] = [
  ['fail', 'document/lang-missing', '3.1.1'],
  ['fail', 'document/title-missing', '2.4.2'],
  ['review', 'zoom/viewport-missing', ''],
  ['review', 'headings/none', '2.4.1'],
  ['fail', 'images/alt-missing', '1.1.1'],
  ['review', 'landmarks/main-missing', ''],
  ['review', 'landmarks/navigation-missing', '1.3.1 2.4.1'],
  ['review', 'landmarks/banner-missing', '1.3.1 2.4.1'],
  ['review', 'landmarks/contentinfo-missing', '1.3.1 2.4.1'],
  ['review', 'keyboard/skip-link-missing', '2.4.1'],
  ['fail', 'links/name-missing', '2.4.4 4.1.2'],
];

/** The rules that came back `NotRun::CapabilityMissing`: they need a rendered page. */
export const notRun = [
  'reflow/min-width',
  'focus/obscured',
  'focus/obscured-enhanced',
  'targets/size',
  'targets/size-enhanced',
  'keyboard/scrollable-region-not-focusable',
  'orientation/root-rotated',
];

/** Terminal scene for the hero: the page, then the audit of it. */
export function heroScene(lang: 'en' | 'de'): string {
  const summary =
    lang === 'de'
      ? ['4 Fehler · 7 prüfen', '6 von Hand · 7 nicht gelaufen']
      : ['4 fail · 7 review · 6 by hand · 7 not run'];
  const lines = [
    `${DIM}$${RESET} cat page.html`,
    ...pageHtml.split('\n'),
    `${DIM}$${RESET} cargo run  ${DIM}# a11y_static::audit${RESET}`,
    ...findings.map(([o, rule, wcag]) => {
      const colour = o === 'fail' ? RED : YELLOW;
      // First WCAG criterion only, `+` when there are more: keeps the scene at 43 columns.
      const [first = '', ...more] = wcag.split(' ').filter(Boolean);
      return `${colour}${o.padEnd(7)}${RESET}${rule.padEnd(30)}${DIM}${first}${more.length ? '+' : ''}${RESET}`;
    }),
    ...summary.map((line) => `${BOLD}${line}${RESET}`),
  ];
  return lines.join('\n');
}

/** Terminal scene for the "not run" section. */
export function notRunScene(lang: 'en' | 'de'): string {
  const note =
    lang === 'de'
      ? '# braucht Layout und Fokus aus einem Browser'
      : '# needs layout and focus from a browser';
  return [
    ...notRun,
    `${YELLOW}→ capability_missing${RESET}`,
    `${DIM}${note}${RESET}`,
  ].join('\n');
}
