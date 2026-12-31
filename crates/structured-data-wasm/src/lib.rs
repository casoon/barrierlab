//! Die WASM-Grenze der strukturierten Daten von `web-checks`.
//!
//! Dieses Crate enthält **keine eigene Prüfung**. Es ruft `parse_blocks`,
//! `assess_node`, `validate_vocabulary`, `duplicate_types`, `collect_types` und
//! `assess_site_profile` aus
//! `web_checks::structured_data` auf und gibt deren Ergebnis als einfache
//! Objekte an JavaScript zurück. Befundkennungen, Schweregrade und Texte bildet
//! der Host. Eine Regel gehört nach `web-checks`.

#![forbid(unsafe_code)]

use serde::Serialize;
use wasm_bindgen::prelude::*;
use web_checks::structured_data::{
    DuplicateType, Expectation, MissingExpectation, ProductRuleContext, RULESET_VERSION,
    SCHEMA_ORG_VERSION, SchemaRuleAssessment, SiteProfile, StructuralIssue, VocabIssue,
    assess_node, assess_site_profile, collect_types, duplicate_types, parse_blocks,
    resolve_references_checked, validate_vocabulary,
};

#[wasm_bindgen(typescript_custom_section)]
const _TYPES_TS: &str = include_str!("structured_data.d.ts");

/// Ein Vokabularproblem, dem Typ zugeordnet, gegen den der Knoten geprüft wurde.
#[derive(Debug, Serialize)]
pub struct TypedVocabIssue {
    pub schema_type: String,
    #[serde(flatten)]
    pub issue: VocabIssue,
}

/// Ein Knoten eines Blocks mit seinen Bewertungen.
#[derive(Debug, Serialize)]
pub struct NodeAssessment {
    /// Position des Knotens im Block, wie in `SchemaRuleAssessment::node_index`.
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub types: Vec<String>,
    pub assessments: Vec<SchemaRuleAssessment>,
    pub vocab_issues: Vec<TypedVocabIssue>,
}

/// Ein `<script type="application/ld+json">`, gelesen und bewertet.
#[derive(Debug, Serialize)]
pub struct BlockAssessment {
    pub index: usize,
    pub issues: Vec<StructuralIssue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json_error: Option<String>,
    pub nodes: Vec<NodeAssessment>,
}

/// Alle Blöcke einer Seite.
#[derive(Debug, Serialize)]
pub struct PageAssessment {
    pub ruleset_version: &'static str,
    pub schema_org_version: &'static str,
    pub blocks: Vec<BlockAssessment>,
    pub duplicate_types: Vec<DuplicateType>,
    /// `true`, wenn das seitenweite Kopierbudget für `@id`-Verweise erschöpft war.
    pub reference_budget_exhausted: bool,
}

/// Liest jeden Script-Text und bewertet jeden Knoten für jeden seiner Typen.
pub fn assess_page<S: AsRef<str>>(scripts: &[S], context: ProductRuleContext) -> PageAssessment {
    let parsed = parse_blocks(scripts);
    // References to other nodes of the page (`{"@id": …}`) are read as the node they point to, so
    // a `mainEntity` that refers to a Person elsewhere on the page has that person's name.
    let resolved = resolve_references_checked(&parsed);
    let blocks = parsed
        .iter()
        .enumerate()
        .map(|(index, block)| BlockAssessment {
            index,
            issues: block.issues.clone(),
            json_error: block.json_error.clone(),
            nodes: block
                .nodes
                .iter()
                .enumerate()
                .map(|(node_index, node)| NodeAssessment {
                    index: node_index,
                    id: node
                        .content
                        .get("@id")
                        .and_then(|id| id.as_str())
                        .map(str::to_string),
                    types: node.types.clone(),
                    assessments: node
                        .types
                        .iter()
                        .flat_map(|t| {
                            assess_node(node_index, t, &resolved.blocks[index][node_index], context)
                        })
                        .collect(),
                    vocab_issues: node
                        .types
                        .iter()
                        .flat_map(|t| {
                            validate_vocabulary(t, &node.content)
                                .into_iter()
                                .map(|issue| TypedVocabIssue {
                                    schema_type: t.clone(),
                                    issue,
                                })
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    PageAssessment {
        ruleset_version: RULESET_VERSION,
        schema_org_version: SCHEMA_ORG_VERSION,
        blocks,
        duplicate_types: duplicate_types(&parsed),
        reference_budget_exhausted: resolved.budget_exhausted,
    }
}

/// Der Seitenkontext eines Produkts als Text; `None` ist `indeterminate`.
pub fn parse_context(name: Option<&str>) -> Result<ProductRuleContext, String> {
    match name {
        None | Some("indeterminate") => Ok(ProductRuleContext::Indeterminate),
        Some("merchant_product_detail") => Ok(ProductRuleContext::MerchantProductDetail),
        Some("editorial_product") => Ok(ProductRuleContext::EditorialProduct),
        Some(other) => Err(format!(
            "unknown product context {other:?} (merchant_product_detail, editorial_product, indeterminate)"
        )),
    }
}

/// Liest und bewertet die JSON-LD-Blöcke einer Seite.
///
/// `scripts` ist der Text jedes `<script type="application/ld+json">`.
/// `product_context` ist `"merchant_product_detail"`, `"editorial_product"` oder
/// `"indeterminate"` (Vorgabe). Wirft einen `Error` bei einem unbekannten Wert.
#[wasm_bindgen(skip_typescript)]
pub fn assess(scripts: Vec<String>, product_context: Option<String>) -> Result<JsValue, JsValue> {
    let context = parse_context(product_context.as_deref()).map_err(|m| JsError::new(&m))?;
    let page = assess_page(&scripts, context);
    page.serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(JsValue::from)
}

/// Stand der Regeltabelle (`RULESET_VERSION`).
#[wasm_bindgen(js_name = rulesetVersion, skip_typescript)]
pub fn ruleset_version() -> String {
    RULESET_VERSION.to_string()
}

/// Version des gebündelten schema.org-Vokabulars (`SCHEMA_ORG_VERSION`).
#[wasm_bindgen(js_name = schemaOrgVersion, skip_typescript)]
pub fn schema_org_version() -> String {
    SCHEMA_ORG_VERSION.to_string()
}

/// Ein Seitenprofil mit seinen Erwartungen.
#[derive(Debug, Serialize)]
pub struct ProfileInfo {
    pub profile: SiteProfile,
    pub expectations: Vec<Expectation>,
}

/// Das Profil zu einem Namen; ein unbekannter Name ist ein Fehlertext.
pub fn parse_profile(name: &str) -> Result<SiteProfile, String> {
    SiteProfile::from_name(name).ok_or_else(|| {
        format!(
            "unknown site profile {name:?} (company, local_business, blog, shop, software, agency, docs, event, association, person, none)"
        )
    })
}

/// Welche Erwartungen des Profils die Typen des ganzen Builds nicht erfüllen.
pub fn missing_for_profile(
    profile: SiteProfile,
    found_types: &[String],
    ignore: &[String],
) -> Vec<MissingExpectation> {
    let ignore: Vec<&str> = ignore.iter().map(String::as_str).collect();
    assess_site_profile(profile, found_types.iter().map(String::as_str), &ignore)
}

/// Die Typen, die in den JSON-LD-Blöcken **einer Seite** vorkommen, sortiert
/// und ohne Wiederholung; ein Host vereinigt sie über alle Seiten.
#[wasm_bindgen(js_name = collectTypes, skip_typescript)]
pub fn collect_types_js(scripts: Vec<String>) -> Vec<String> {
    collect_types(&parse_blocks(&scripts))
}

/// Welche üblichen Typen des Profils im ganzen Build fehlen.
///
/// `profile` ist `"company"`, `"local_business"`, `"blog"`, `"shop"`,
/// `"software"`, `"agency"`, `"docs"`, `"event"`, `"association"`, `"person"`
/// oder `"none"`; `found_types` die Typen aller Seiten, `ignore` die bewusst
/// fehlenden. Wirft einen `Error` bei einem unbekannten Profil.
#[wasm_bindgen(js_name = assessSiteProfile, skip_typescript)]
pub fn assess_site_profile_js(
    profile: String,
    found_types: Vec<String>,
    ignore: Option<Vec<String>>,
) -> Result<JsValue, JsValue> {
    let profile = parse_profile(&profile).map_err(|m| JsError::new(&m))?;
    missing_for_profile(profile, &found_types, &ignore.unwrap_or_default())
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(JsValue::from)
}

/// Alle Profile mit ihren Erwartungen, in fester Reihenfolge.
#[wasm_bindgen(js_name = siteProfiles, skip_typescript)]
pub fn site_profiles() -> Result<JsValue, JsValue> {
    SiteProfile::ALL
        .iter()
        .map(|&profile| ProfileInfo {
            profile,
            expectations: profile.expectations().to_vec(),
        })
        .collect::<Vec<_>>()
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(JsValue::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const TYPES_TS: &str = include_str!("structured_data.d.ts");

    fn ts_felder(name: &str) -> BTreeSet<String> {
        let kopf = format!("export interface {name} {{");
        let rest = TYPES_TS.split(&kopf).nth(1).expect("Interface fehlt");
        rest.split("\n}")
            .next()
            .unwrap()
            .lines()
            .filter_map(|z| z.trim().split(':').next())
            .filter(|f| !f.is_empty() && !f.starts_with("/**"))
            .map(|f| f.trim_end_matches('?').to_string())
            .collect()
    }

    fn json_felder(v: &serde_json::Value) -> BTreeSet<String> {
        v.as_object().unwrap().keys().cloned().collect()
    }

    fn page(scripts: &[&str]) -> serde_json::Value {
        serde_json::to_value(assess_page(scripts, ProductRuleContext::Indeterminate)).unwrap()
    }

    #[test]
    fn a_reference_to_a_node_of_the_page_counts_as_that_node() {
        let graph = |main_entity: &str| {
            page(&[&format!(
                r#"{{"@context":"https://schema.org","@graph":[{{"@type":"ProfilePage","name":"P","mainEntity":{main_entity}}},{{"@type":"Person","@id":"https://x.example/#person","name":"Ada"}}]}}"#
            )])
        };
        let missing = |p: &serde_json::Value| {
            p["blocks"][0]["nodes"][0]["assessments"][0]["missing_required"].clone()
        };
        // Pointing at the person: their name and type count.
        assert!(missing(&graph(r##"{"@id":"https://x.example/#person"}"##)).is_null());
        // Pointing at nothing on the page: still missing.
        assert_eq!(
            missing(&graph(r##"{"@id":"https://x.example/#nobody"}"##)),
            serde_json::json!([
                "mainEntity.name",
                "mainEntity.@type = Person | Organization"
            ])
        );
    }

    #[test]
    fn assesses_nodes_per_type_with_missing_paths() {
        let p = page(&[
            r#"{"@context":"https://schema.org","@type":"Service","@id":"https://x.example/#s","name":"S"}"#,
        ]);
        let node = &p["blocks"][0]["nodes"][0];
        assert_eq!(node["id"], "https://x.example/#s");
        let a = &node["assessments"][0];
        assert_eq!(a["feature"], "service");
        assert_eq!(a["requirement_status"], "recommendations_only");
        assert!(
            a["missing_recommended"]
                .as_array()
                .unwrap()
                .contains(&"provider".into())
        );
        assert_eq!(p["ruleset_version"], RULESET_VERSION);
        assert_eq!(p["schema_org_version"], SCHEMA_ORG_VERSION);
    }

    #[test]
    fn structural_vocab_and_duplicate_findings_are_data() {
        let p = page(&[
            "{not json",
            r#"{"@context":"https://schema.org","@type":"Persn","name":"A"}"#,
            r#"{"@context":"https://schema.org","@type":"Person","name":"A","adress":"x"}"#,
            r#"{"@context":"https://schema.org","@type":"Person","name":"B"}"#,
        ]);
        assert_eq!(p["blocks"][0]["issues"][0], "invalid_json");
        assert!(p["blocks"][0]["json_error"].is_string());
        let v = &p["blocks"][1]["nodes"][0]["vocab_issues"][0];
        assert_eq!(v["kind"], "unknown_type");
        assert_eq!(v["schema_type"], "Persn");
        assert_eq!(
            p["blocks"][2]["nodes"][0]["vocab_issues"][0]["property"],
            "adress"
        );
        assert_eq!(p["duplicate_types"][0]["schema_type"], "Person");
        assert_eq!(p["duplicate_types"][0]["blocks"], serde_json::json!([2, 3]));
    }

    #[test]
    fn product_context_decides_merchant_listing() {
        let script = r#"{"@context":"https://schema.org","@type":"Product","name":"G"}"#;
        let features = |c| {
            let p = serde_json::to_value(assess_page(&[script], c)).unwrap();
            p["blocks"][0]["nodes"][0]["assessments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["requirement_status"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        assert!(features(ProductRuleContext::Indeterminate).contains(&"not_evaluated".to_string()));
        assert!(
            features(ProductRuleContext::MerchantProductDetail)
                .contains(&"missing_required_properties".to_string())
        );
        assert!(parse_context(Some("nope")).is_err());
        assert_eq!(
            parse_context(None).unwrap(),
            ProductRuleContext::Indeterminate
        );
    }

    /// Die Typen driften nicht: jedes Interface nennt die Felder der Serialisierung.
    #[test]
    fn typescript_interfaces_cover_the_serialisation() {
        let p = page(&[
            r#"{"@context":"https://schema.org","@type":"Persn","@id":"x","name":"A"}"#,
            r#"{"@context":"https://schema.org","@type":"Persn"}"#,
            "{",
        ]);
        assert_eq!(json_felder(&p), ts_felder("PageAssessment"));
        let block = &p["blocks"][2];
        assert!(json_felder(block).is_subset(&ts_felder("BlockAssessment")));
        let node = &p["blocks"][0]["nodes"][0];
        assert_eq!(json_felder(node), ts_felder("NodeAssessment"));
        assert_eq!(
            json_felder(&p["blocks"][0]["nodes"][0]["vocab_issues"][0]),
            ["kind", "schema_type", "suggestion"]
                .iter()
                .map(|s| s.to_string())
                .collect()
        );
        let a = serde_json::to_value(
            assess_node(
                0,
                "Service",
                &serde_json::json!({"name":"S"}),
                ProductRuleContext::Indeterminate,
            )
            .remove(0),
        )
        .unwrap();
        assert!(json_felder(&a).is_subset(&ts_felder("SchemaRuleAssessment")));
    }

    #[test]
    fn site_profile_boundary_serialises_plain_data() {
        let found = vec!["ProfessionalService".to_string(), "WebSite".to_string()];
        let missing = missing_for_profile(SiteProfile::LocalBusiness, &found, &[]);
        let v = serde_json::to_value(&missing).unwrap();
        assert_eq!(
            v,
            serde_json::json!([
                {"alternatives": ["ContactPage"], "reason": missing[0].reason},
                {"alternatives": ["BreadcrumbList"], "reason": missing[1].reason},
            ])
        );
        let ignored =
            missing_for_profile(SiteProfile::LocalBusiness, &found, &["ContactPage".into()]);
        assert_eq!(ignored.len(), 1);
        assert_eq!(
            parse_profile("local_business").unwrap(),
            SiteProfile::LocalBusiness
        );
        assert!(
            parse_profile("localBusiness")
                .unwrap_err()
                .contains("company")
        );
        let info = serde_json::to_value(ProfileInfo {
            profile: SiteProfile::None,
            expectations: vec![],
        })
        .unwrap();
        assert_eq!(
            info,
            serde_json::json!({"profile": "none", "expectations": []})
        );
        assert_eq!(
            collect_types_js(vec![
                r#"{"@context":"https://schema.org","@type":"Event","organizer":{"@type":"Person"}}"#.into()
            ]),
            ["Event", "Person"]
        );
    }

    /// Die Typen der Profile driften nicht: Feldnamen der Interfaces.
    #[test]
    fn typescript_interfaces_cover_the_profile_serialisation() {
        let missing =
            serde_json::to_value(missing_for_profile(SiteProfile::Company, &[], &[])).unwrap();
        assert_eq!(json_felder(&missing[0]), ts_felder("Expectation"));
        let info = serde_json::to_value(ProfileInfo {
            profile: SiteProfile::Company,
            expectations: SiteProfile::Company.expectations().to_vec(),
        })
        .unwrap();
        assert_eq!(json_felder(&info), ts_felder("SiteProfileInfo"));
        assert_eq!(
            json_felder(&info["expectations"][0]),
            ts_felder("Expectation")
        );
        for p in SiteProfile::ALL {
            assert!(
                TYPES_TS.contains(&format!("\"{}\"", p.name())),
                "{}",
                p.name()
            );
        }
    }
}
