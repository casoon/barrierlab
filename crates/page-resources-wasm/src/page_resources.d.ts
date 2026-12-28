/** Wozu ein Anbieter dient. */
export type ThirdPartyCategory =
  | "analytics"
  | "advertising"
  | "social"
  | "tag_manager"
  | "fonts"
  | "cdn"
  | "video_embed"
  | "maps"
  | "consent_platform";

/** Sitz des Anbieters laut eigener Angabe; sagt nichts über den Datenfluss. */
export type Jurisdiction = "eu" | "us" | "other" | "unknown";

/** Ein erkannter Anbieter. Daten, keine Wertung. */
export interface ThirdPartyMatch {
  /** Stabile Kennung, etwa `google-analytics`. */
  id: string;
  name: string;
  /** Kategorie dieses Treffers; Pfadregeln können sie je URL ändern. */
  category: ThirdPartyCategory;
  jurisdiction: Jurisdiction;
  /** Beleg für die Zuordnung (Dokumentation des Anbieters). */
  source: string;
}

/**
 * Ordnet URLs Anbietern zu, in der Reihenfolge der Eingabe. `null` heißt
 * unbekannt, nicht „kein Drittanbieter".
 */
export function classifyUrls(urls: string[]): (ThirdPartyMatch | null)[];

/** Hält ein `<script src>` im `<head>` den Aufbau an? `type` ist das Attribut oder `null`. */
export function isBlockingScript(
  type: string | null | undefined,
  hasAsync: boolean,
  hasDefer: boolean,
): boolean;

/** Hält ein `<link rel="stylesheet">` im `<head>` den Aufbau an, nach seinem `media`-Attribut? */
export function isBlockingStylesheetMedia(media: string | null | undefined): boolean;

/** Stand der Anbieterliste (Datum). */
export function rulesetVersion(): string;
