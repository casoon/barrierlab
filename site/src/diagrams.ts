import { renderChart } from '@casoon/chartlet';

type Spec = Record<string, unknown>;

// Diagrams as chartlet specifications in site/diagrams/, rendered at build time
// (pattern from auditmyvisitors/site).
const specs = import.meta.glob<Spec>('../diagrams/*.json', { import: 'default', eager: true });

/**
 * Each diagram is rendered with chartlet's light and its dark theme, and CSS shows the one
 * matching the page. Overriding a few colour variables is not enough: diagrams fill their
 * nodes from role colours, and light text on a light node is unreadable.
 */
const SURFACE_STYLE = `<style>.cl-surface{padding:16px;border-radius:10px;margin-block:1.5rem}.cl-surface details{overflow-x:auto}.cl-surface>svg{display:block;width:100%;height:auto}.cl-light{background:#fff;color:#172033;color-scheme:light}.cl-dark{display:none;background:#0e131c;color:#e8edf6;color-scheme:dark}:root[data-theme=dark] .cl-light{display:none}:root[data-theme=dark] .cl-dark{display:block}@media (prefers-color-scheme:dark){:root:not([data-theme=light]) .cl-light{display:none}:root:not([data-theme=light]) .cl-dark{display:block}}.cl-narrow{display:none}@media (max-width:640px){.cl-wide{display:none}.cl-narrow{display:revert}}</style>`;

export interface DiagramOptions {
  /**
   * `html` (default): the figure with chartlet's focus control and data table, for the docs.
   * `svg`: the figure alone, for the start page; its title and description stay in the SVG.
   */
  format?: 'html' | 'svg';
  /**
   * Also render a version for narrow screens (≤ 640 px); a flow chart turns portrait. `spec` names
   * a separate, condensed specification in site/diagrams/ for when the full chart does not fit.
   */
  narrow?: { width: number; height: number; spec?: string };
  /**
   * `de` swaps the visible strings (title, description, labels, axis title) for their entries in
   * site/diagrams/de.json, so the German start page keeps one specification per diagram.
   */
  lang?: 'en' | 'de';
}

const de = specs['../diagrams/de.json'] as unknown as Record<string, string>;
const TRANSLATED = new Set(['title', 'description', 'label', 'sublabel', 'categories', 'name', 'group']);

/** A copy of `spec` with every visible string looked up in de.json; unknown strings stay. */
function translate(value: unknown, key = ''): unknown {
  if (typeof value === 'string') {
    if (!TRANSLATED.has(key)) return value;
    const hit = de[value];
    if (hit === undefined && (key === 'title' || key === 'description')) console.warn(`[diagram de] untranslated: ${value}`);
    return hit ?? value;
  }
  if (Array.isArray(value)) return value.map((v) => translate(v, key));
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, translate(v, k)]));
  }
  return value;
}

/** A diagram from site/diagrams/<name>.json. */
export function diagram(name: string, options: DiagramOptions = {}): string {
  const { format = 'html', narrow, lang = 'en' } = options;
  const load = (n: string) => {
    const raw = specs[`../diagrams/${n}.json`];
    if (!raw) throw new Error(`unknown diagram: ${n}`);
    return lang === 'de' ? (translate(raw) as Spec) : raw;
  };
  const spec = load(name);
  const variants = (layout: Spec, id: string) =>
    (['light', 'dark'] as const)
      .map((theme) => {
        const { content, warnings } = renderChart(
          { ...layout, theme },
          { format, table: 'details', idPrefix: `${id}-${theme}` },
        );
        for (const warning of warnings) console.warn(`[diagram ${id}, ${theme}] ${warning.trim()}`);
        return `<div class="cl-surface cl-${theme}">${content}</div>`;
      })
      .join('');
  if (!narrow) return `${SURFACE_STYLE}${variants(spec, name)}`;
  const { spec: narrowName, ...size } = narrow;
  const base = narrowName ? load(narrowName) : spec;
  const portrait = {
    ...base,
    ...size,
    ...(base.type === 'flow' && { flow: { ...(base.flow as Spec), orientation: 'portrait' } }),
  };
  return `${SURFACE_STYLE}<div class="cl-wide">${variants(spec, name)}</div><div class="cl-narrow">${variants(portrait, `${name}-narrow`)}</div>`;
}
