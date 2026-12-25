/** Ergebnis eines Prüfers: wie sicher die Aussage ist. */
export type Outcome = "fail" | "review" | "pass" | "untested";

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

/** Der Bericht von `Scan.run()`; spiegelt die Serialisierung von `a11y-report`. */
export interface Report {
  /** Version des JSON-Vertrags (`SCHEMA_VERSION`, derzeit 1). */
  schema: number;
  findings: Finding[];
  rule_runs?: RuleRun[];
  inputs?: InputNote[];
  summary: Summary;
}

/** Ergebnis von `diffAgainst`: die Entscheidung und derselbe Bericht wie von `runAudit`. */
export interface BaselineResult {
  outcome: BaselineVerdict;
  /** Eine Regel `visual/regression`; ohne Baseline `not_run: "capability_missing"`. */
  report: Report;
}

/** Die Entscheidung des Baseline-Vergleichs (`verdict` benennt den Fall). */
export type BaselineVerdict =
  | { verdict: "match" }
  | {
      verdict: "regressed";
      diff_ratio: number;
      ssim: number;
      /** Bereiche der Abweichung in Gerätepixeln, nach `y`, dann `x` sortiert. */
      clusters: PixelRect[];
    }
  | {
      verdict: "dimension_changed";
      /** `[Breite, Höhe]` in Gerätepixeln. */
      baseline: [number, number];
      current: [number, number];
    }
  | { verdict: "missing_baseline" };

export interface PixelRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Eine Markierung für `renderOverlay` / `renderOverlayLayer` (JSON-Array davon). */
export interface OverlayAnnotation {
  /** Rechteck in CSS-Pixeln, Koordinatensystem des Screenshots (Ursprung links oben). */
  x: number;
  y: number;
  width: number;
  height: number;
  /** RGBA, Vorgabe `[255, 0, 0, 255]`. */
  stroke?: [number, number, number, number];
  /** Rahmenbreite in Gerätepixeln, Vorgabe 2. */
  stroke_width?: number;
  /** Transparente Füllung als RGBA. */
  fill?: [number, number, number, number];
  /** Laufnummer, als Marke oben links gezeichnet. */
  badge?: number;
}
