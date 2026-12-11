export type ProductRuleContext = "merchant_product_detail" | "editorial_product" | "indeterminate";

/** Strukturproblem eines Blocks; Daten, keine Wertung. */
export type StructuralIssue =
  | "empty_script"
  | "invalid_json"
  | "invalid_root"
  | "empty_document"
  | "graph_not_array"
  | "missing_context"
  | "non_schema_org_context"
  | "graph_without_context"
  | "missing_type";

/** Das Suchmerkmal, für das ein Knoten bewertet wird. */
export type SchemaFeature =
  | "product_snippet"
  | "merchant_listing"
  | "article"
  | "breadcrumb"
  | "organization"
  | "local_business"
  | "faq"
  | "event"
  | "recipe"
  | "video"
  | "job_posting"
  | "software_application"
  | "profile_page"
  | "item_list"
  | "web_page"
  | "web_site"
  | "person"
  | "service"
  | "software_source_code"
  | "creative_work"
  | "collection_page"
  | "image_metadata"
  | "paywalled_content"
  | "discussion_forum"
  | "qa_page"
  | "course_list"
  | "employer_aggregate_rating"
  | "review_snippet";

/** `retired`: Google zeigt kein Rich-Ergebnis mehr (z. B. FAQ seit 7. Mai 2026); das Schema bleibt gültig. */
export type SchemaFeatureAvailability = "general" | "limited" | "retired" | "context_dependent";

export type SchemaRequirementStatus =
  | "meets_required_properties"
  | "missing_required_properties"
  | "recommendations_only"
  | "not_evaluated";

/** Was nur von Hand zu prüfen ist. */
export type ManualReview =
  | "merchant_listing_context"
  | "cancelled_event_keeps_details"
  | "event_is_single_public_event"
  | "recipe_cook_and_prep_time"
  | "recipe_matches_visible_recipe"
  | "job_posting_is_open_position"
  | "software_rating_is_genuine"
  | "profile_page_subject"
  | "item_list_canonical_urls"
  | "review_not_self_serving";

/**
 * Bewertung eines Knotens für ein Merkmal. Pfade: `a.b` steigt ab, `a | b` heißt „eines von
 * beiden", `liste[i].feld` benennt einen Eintrag.
 */
export interface SchemaRuleAssessment {
  node_index: number;
  schema_type: string;
  feature: SchemaFeature;
  availability: SchemaFeatureAvailability;
  requirement_status: SchemaRequirementStatus;
  missing_required?: string[];
  missing_recommended?: string[];
  manual_review?: ManualReview[];
  /** Anteil vorhandener Empfehlungen in Prozent, abgerundet. */
  quality_score?: number;
  source_url: string;
  reviewed_at: string;
}

export type VocabIssue =
  | { kind: "unknown_type"; schema_type: string; suggestion?: string }
  | { kind: "unknown_property"; property: string; suggestion?: string }
  | {
      kind: "invalid_property_domain";
      property: string;
      schema_type: string;
      expected_domain: string;
    }
  | { kind: "invalid_range"; property: string; expected: string };

/** Ein Vokabularproblem, dem Typ zugeordnet, gegen den der Knoten geprüft wurde. */
export type TypedVocabIssue = VocabIssue & { schema_type: string };

export interface NodeAssessment {
  /** Position des Knotens im Block. */
  index: number;
  id?: string;
  /** Normalisierte `@type`-Einträge. */
  types: string[];
  assessments: SchemaRuleAssessment[];
  vocab_issues: TypedVocabIssue[];
}

export interface BlockAssessment {
  /** Position des Scripts in der Eingabe. */
  index: number;
  issues: StructuralIssue[];
  /** Meldung des JSON-Parsers; technischer Text. */
  json_error?: string;
  nodes: NodeAssessment[];
}

export interface DuplicateType {
  schema_type: string;
  /** Indizes der Blöcke mit diesem Typ, aufsteigend. */
  blocks: number[];
}

export interface PageAssessment {
  ruleset_version: string;
  schema_org_version: string;
  blocks: BlockAssessment[];
  duplicate_types: DuplicateType[];
}

/**
 * Liest und bewertet die JSON-LD-Blöcke einer Seite (Text jedes
 * `<script type="application/ld+json">`). Wirft bei einem unbekannten
 * `productContext`.
 */
export function assess(scripts: string[], productContext?: ProductRuleContext): PageAssessment;

/** Stand der Regeltabelle (`RULESET_VERSION`). */
export function rulesetVersion(): string;

/** Version des gebündelten schema.org-Vokabulars (`SCHEMA_ORG_VERSION`). */
export function schemaOrgVersion(): string;
