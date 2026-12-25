/**
 * Das Berichtsmodell, wie `a11y-report` es über die WASM-Grenze liefert.
 *
 * Die Feldnamen sind die des Rust-Modells — der JSON-Vertrag ist über alle drei
 * Oberflächen derselbe und wird hier nicht umbenannt.
 */

/** Wie sicher die Aussage ist. Kein Score: `untested` ist nicht `pass`. */
export type Outcome = "fail" | "review" | "pass" | "untested";

/** Wie schwer das Problem wiegt — eine eigene Achse neben [`Outcome`]. */
export type Severity = "low" | "medium" | "high" | "critical";

export type WcagLevel = "A" | "AA" | "AAA";

/** Warum eine Regel nicht gelaufen ist. */
export type NotRun = "capability_missing" | "disabled" | "not_applicable" | "errored";

/** Kriterium oder Empfehlung ohne Erfolgskriterium. */
export type Basis = "criterion" | "best_practice";

export interface Location {
  file?: string;
  url?: string;
  selector?: string;
  /** Arena-Index als Text. TypeScript löst darüber auf das reale Element auf. */
  node?: string;
  source_hint?: string;
  /** Stelle im geprüften Quelltext: Zeile und Spalte ab 1, Byte-Versatz ab 0. */
  position?: SourcePosition;
  /** Ende der Stelle, exklusiv; nur wo die Prüfschicht eines kennt. */
  end?: SourcePosition;
}

export interface SourcePosition {
  line: number;
  column: number;
  byte_offset: number;
}

export interface Evidence {
  source: string;
  field?: string;
  value?: string;
}

export interface Finding {
  rule_id: string;
  rule_name?: string;
  outcome: Outcome;
  severity: Severity;
  /** Fehlt, wenn es ein Kriterium ist. */
  basis?: Basis;
  message: string;
  location?: Location;
  role?: string;
  name?: string;
  wcag?: string[];
  wcag_level?: WcagLevel;
  tags?: string[];
  help?: string;
  help_url?: string;
  suggestion?: string;
  suggested_code?: string;
  snippet?: string;
  evidence?: Evidence[];
}

/** Beantwortet „lief das überhaupt?", während [`Finding`] beantwortet, was
 * dabei herauskam. */
export interface RuleRun {
  rule_id: string;
  viewport?: string;
  wcag?: string[];
  not_run?: NotRun;
  findings: number;
  reason?: string;
}

export interface Summary {
  fail: number;
  review: number;
  pass: number;
  untested: number;
  critical: number;
  high: number;
  medium: number;
  low: number;
  rules_not_run: number;
}

export type InputKind =
  | "stylesheet_unavailable"
  | "stylesheet_unresolved"
  | "document_incomplete"
  | "other";

/** Vermerk über unvollständige Eingaben; vom Host eingetragen, von keiner Regel gelesen. */
export interface InputNote {
  kind: InputKind;
  subject?: string;
  detail?: string;
}

export interface Report {
  /** Version des JSON-Vertrags (`SCHEMA_VERSION`, derzeit 1). */
  schema: number;
  findings: Finding[];
  rule_runs?: RuleRun[];
  inputs?: InputNote[];
  summary: Summary;
}
