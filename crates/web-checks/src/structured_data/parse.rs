//! JSON-LD-Blöcke lesen und in Knoten zerlegen.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Interner Marker auf einem unaufgelösten `@id`-Verweis, der wegen
/// ausgeschöpftem seitenweitem Kopierbudget nicht expandiert wurde.
/// Beginnt mit `@`, damit `validate_vocabulary` und `relative_url_fields`
/// ihn ignorieren; `assess_node` erkennt daran `NotEvaluated`.
pub(crate) const UNRESOLVED_BUDGET_KEY: &str = "@unresolved_reference";

/// Ein `<script type="application/ld+json">`, gelesen und zerlegt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// Die Knoten des Blocks in Dokumentreihenfolge: Wurzel, Einträge einer
    /// Wurzel-Liste, Einträge von `@graph`. Ein Knoten ohne `@type` steht mit
    /// leerer Typliste darin; ein `@graph`-Behälter ohne `@type` nicht.
    pub nodes: Vec<Node>,
    /// Strukturprobleme in der Reihenfolge ihres Auftretens.
    pub issues: Vec<StructuralIssue>,
    /// Meldung des JSON-Parsers, wenn der Text kein JSON ist. Technischer
    /// Parser-Text, keine Formulierung für Berichte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json_error: Option<String>,
}

/// Ein JSON-LD-Knoten mit seinen normalisierten Typen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Alle Einträge von `@type`, volle IRIs auf den Typnamen gekürzt
    /// (`https://schema.org/Product` → `Product`). Unter einem fremden
    /// `@context` nur die als volle schema.org-IRI angegebenen: Dort steht
    /// `Product` für einen Begriff jenes Vokabulars, nicht für
    /// `https://schema.org/Product` (JSON-LD 1.1, 4.1 und 3.5 `@vocab`).
    pub types: Vec<String>,
    /// Der Knoten, wie er im Block steht.
    pub content: Value,
}

/// Was an einem Block strukturell nicht stimmt. **Daten, keine Wertung** —
/// Kennung, Schweregrad und Text bildet der Host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructuralIssue {
    /// Der Script-Text ist leer oder besteht nur aus Leerraum.
    EmptyScript,
    /// Der Text ist kein JSON; die Meldung steht in [`Block::json_error`].
    InvalidJson,
    /// Die Wurzel oder ein Eintrag einer Wurzel-Liste ist kein Objekt.
    InvalidRoot,
    /// Eine leere Wurzel-Liste oder ein leeres `@graph`.
    EmptyDocument,
    /// `@graph` ist keine Liste.
    GraphNotArray,
    /// Ein Knoten hat kein `@context` und erbt keines.
    MissingContext,
    /// Ein `@context` ist angegeben, verweist aber nicht auf schema.org.
    NonSchemaOrgContext,
    /// Ein `@graph`-Behälter ohne `@context`. Seine Einträge erben dann
    /// keines und melden es, wo sie keines haben, einzeln.
    GraphWithoutContext,
    /// Ein Knoten ohne verwertbares `@type`.
    MissingType,
}

/// Liest jeden Script-Text für sich, in Eingabereihenfolge. Der Index eines
/// Blocks ist der Index seines Textes.
pub fn parse_blocks<S: AsRef<str>>(scripts: &[S]) -> Vec<Block> {
    scripts.iter().map(|s| parse_block(s.as_ref())).collect()
}

/// Liest einen Script-Text.
///
/// Eine Wurzel-Liste wird in ihre Einträge aufgelöst, `@graph` in seine
/// Knoten; ein `@context` gilt für die Einträge seines `@graph`. Als
/// Ein `@graph`-Behälter ohne `@type` an der Wurzel ist gültig: Gelesen werden
/// seine Knoten, der Behälter selbst braucht keinen Typ (siehe
/// `graph_nodes_are_normalized_once_without_container`). Ungültig ist nur, was
/// kein JSON ist (`json_error`).
///
/// Als
/// schema.org-Kontext zählt nur `http(s)://schema.org` (Schrägstrich am Ende
/// gleichgültig), auch als Eintrag einer Liste oder als `@vocab`.
pub fn parse_block(text: &str) -> Block {
    let mut block = Block {
        nodes: Vec::new(),
        issues: Vec::new(),
        json_error: None,
    };
    if text.trim().is_empty() {
        block.issues.push(StructuralIssue::EmptyScript);
        return block;
    }
    match serde_json::from_str::<Value>(text) {
        Ok(value) => normalize_document(&value, &mut block),
        Err(error) => {
            block.issues.push(StructuralIssue::InvalidJson);
            block.json_error = Some(error.to_string());
        }
    }
    block
}

fn normalize_document(value: &Value, block: &mut Block) {
    match value {
        Value::Array(items) => {
            if items.is_empty() {
                block.issues.push(StructuralIssue::EmptyDocument);
                return;
            }
            for item in items {
                normalize_root(item, false, block);
            }
        }
        Value::Object(_) => normalize_root(value, false, block),
        _ => block.issues.push(StructuralIssue::InvalidRoot),
    }
}

fn normalize_root(value: &Value, context_inherited: bool, block: &mut Block) {
    let Some(object) = value.as_object() else {
        block.issues.push(StructuralIssue::InvalidRoot);
        return;
    };

    let graph = object.get("@graph");
    let context = object.get("@context");
    let has_context = context_inherited || has_schema_org_context(context);
    if !has_context {
        block.issues.push(match (context, graph) {
            (Some(_), _) => StructuralIssue::NonSchemaOrgContext,
            (None, Some(_)) => StructuralIssue::GraphWithoutContext,
            (None, None) => StructuralIssue::MissingContext,
        });
    }

    let fremd = context.is_some() && !has_context;
    let types = if fremd {
        schema_org_iri_types(value)
    } else {
        extract_types(value)
    };
    if !types.is_empty() {
        block.nodes.push(Node {
            types,
            content: value.clone(),
        });
    } else if fremd && !extract_types(value).is_empty() {
        // Typisiert, aber in einem fremden Vokabular: ein Knoten ohne
        // schema.org-Typ, kein fehlendes `@type`.
        block.nodes.push(Node {
            types: Vec::new(),
            content: value.clone(),
        });
    } else if graph.is_none() {
        block.nodes.push(Node {
            types: Vec::new(),
            content: value.clone(),
        });
        block.issues.push(StructuralIssue::MissingType);
    }

    if let Some(graph) = graph {
        let Some(items) = graph.as_array() else {
            block.issues.push(StructuralIssue::GraphNotArray);
            return;
        };
        if items.is_empty() {
            block.issues.push(StructuralIssue::EmptyDocument);
        }
        for item in items {
            normalize_root(item, has_context, block);
        }
    }
}

/// Verweist dieser `@context` auf schema.org? Zeichenkette, Liste oder Objekt
/// mit `@vocab`; eine Teilzeichenkette wie `example.com/schema.org-ish` zählt
/// nicht.
pub fn has_schema_org_context(context: Option<&Value>) -> bool {
    match context {
        Some(Value::String(value)) => {
            let v = value.trim().trim_end_matches('/');
            v.eq_ignore_ascii_case("https://schema.org")
                || v.eq_ignore_ascii_case("http://schema.org")
        }
        Some(Value::Array(values)) => values
            .iter()
            .any(|value| has_schema_org_context(Some(value))),
        Some(Value::Object(values)) => values
            .get("@vocab")
            .is_some_and(|value| has_schema_org_context(Some(value))),
        _ => false,
    }
}

/// Alle `@type`-Einträge eines Knotens, normalisiert mit
/// [`normalize_schema_type`]. Leere Einträge fallen weg.
pub fn extract_types(node: &Value) -> Vec<String> {
    match node.get("@type") {
        Some(Value::String(value)) => normalize_schema_type(value).into_iter().collect(),
        Some(Value::Array(values)) => values
            .iter()
            .filter_map(Value::as_str)
            .filter_map(normalize_schema_type)
            .collect(),
        _ => Vec::new(),
    }
}

/// Nur die `@type`-Einträge, die als volle schema.org-IRI dastehen.
fn schema_org_iri_types(node: &Value) -> Vec<String> {
    let iri = |v: &&str| {
        let b = v.trim().as_bytes();
        b.get(..19)
            .is_some_and(|p| p.eq_ignore_ascii_case(b"https://schema.org/"))
            || b.get(..18)
                .is_some_and(|p| p.eq_ignore_ascii_case(b"http://schema.org/"))
    };
    match node.get("@type") {
        Some(Value::String(value)) => Some(value.as_str())
            .filter(iri)
            .and_then(normalize_schema_type)
            .into_iter()
            .collect(),
        Some(Value::Array(values)) => values
            .iter()
            .filter_map(Value::as_str)
            .filter(iri)
            .filter_map(normalize_schema_type)
            .collect(),
        _ => Vec::new(),
    }
}

/// Kürzt eine Typangabe auf ihren Namen: `https://schema.org/Product` und
/// `schema:Product#` werden zu `Product`. Leer ergibt `None`.
pub fn normalize_schema_type(value: &str) -> Option<String> {
    let trimmed = value.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    Some(
        trimmed
            .rsplit(['/', '#'])
            .next()
            .unwrap_or(trimmed)
            .to_string(),
    )
}

/// Ein `@type`, der in mehr als einem Block derselben Seite vorkommt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateType {
    pub schema_type: String,
    /// Indizes der Blöcke mit diesem Typ, aufsteigend.
    pub blocks: Vec<usize>,
}

/// Ergebnis von [`resolve_references_checked`]: aufgelöste Knoten je Block
/// sowie Diagnose, ob das seitenweite Kopierbudget für `@id`-Verweise
/// erschöpft wurde.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedReferences {
    /// Aufgelöste Knoten in derselben Gliederung `(Block, Knoten)` wie [`Block::nodes`].
    pub blocks: Vec<Vec<Value>>,
    /// `true`, wenn das seitenweite Kopierbudget erschöpft war und mindestens
    /// ein bekannter `@id`-Verweis unaufgelöst blieb.
    pub budget_exhausted: bool,
    /// Anzahl der bekannten `@id`-Verweise, die wegen des Budgets nicht
    /// aufgelöst wurden.
    pub unresolved_count: usize,
    /// Je `(Block, Knoten)`, ob in diesem Knoten mindestens ein bekannter
    /// `@id`-Verweis wegen des Budgets unaufgelöst blieb.
    pub truncated_nodes: Vec<Vec<bool>>,
}

impl ResolvedReferences {
    /// Blieb im Knoten `(block, node)` ein bekannter `@id`-Verweis wegen des
    /// Budgets unaufgelöst?
    pub fn is_node_truncated(&self, block: usize, node: usize) -> bool {
        self.truncated_nodes
            .get(block)
            .and_then(|nodes| nodes.get(node))
            .copied()
            .unwrap_or(false)
    }
}

/// Maximale Verschachtelung aufgelöster Verweise.
const MAX_REFERENCE_DEPTH: usize = 4;
/// Seitenweites Budget geklonter JSON-Einheiten (Knoten, Objekteinträge und
/// anteilige String-Größe) über alle Blöcke hinweg — erlaubt große flache
/// Listen (z. B. 1.500+ `@id`-Einträge), begrenzt aber exponentielle
/// `@id`-DAGs auf wenige MiB.
const MAX_CLONED_UNITS: usize = 131_072;

/// Schätzt die Kopierkosten eines JSON-Werts in Einheiten (~32–64 Byte/Einheit).
pub(crate) fn value_cost(value: &Value) -> usize {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => 1,
        Value::String(s) => 1usize.saturating_add(s.len() / 32),
        Value::Array(items) => items
            .iter()
            .fold(1usize, |acc, item| acc.saturating_add(value_cost(item))),
        Value::Object(map) => map.iter().fold(1usize, |acc, (k, v)| {
            acc.saturating_add(1)
                .saturating_add(k.len() / 32)
                .saturating_add(value_cost(v))
        }),
    }
}

/// Die Knoten der Blöcke mit aufgelösten Verweisen, in derselben Gliederung
/// (Block, Knoten) wie [`Block::nodes`].
///
/// Ein verschachteltes Objekt mit `@id`, zu dem ein Knoten derselben Seite
/// (irgendein Block, auch ein Eintrag von `@graph`) gehört, bekommt dessen
/// Angaben: `"mainEntity": {"@id": "#person"}` sieht dann den Namen der
/// Person. Was am Verweis selbst steht, hat Vorrang. Die erste Definition
/// einer `@id` gilt. Verweise ohne Knoten bleiben, wie sie sind; ein Knoten
/// wird nie in sich selbst aufgelöst, und Tiefe sowie seitenweites
/// Kopierbudget sind begrenzt, damit Kreise und DAG-Bomben enden. Die Knoten
/// der Blöcke selbst bleiben unverändert.
///
/// Wer wissen muss, ob das seitenweite Kopierbudget erschöpft war, nutzt
/// [`resolve_references_checked`].
pub fn resolve_references(blocks: &[Block]) -> Vec<Vec<Value>> {
    resolve_references_checked(blocks).blocks
}

/// Wie [`resolve_references`], liefert aber zusätzlich zurück, ob das
/// seitenweite Kopierbudget erschöpft wurde ([`ResolvedReferences`]).
///
/// Die Auflösung arbeitet ebenenweise (Breitensuche über alle Knoten der
/// Seite): Direkte Verweise (Tiefe 1) werden überall zuerst aufgelöst, bevor
/// tiefere Verschachtelungen eines DAGs das seitenweite Budget aufbrauchen
/// können. Ein bekannter `@id`-Verweis, für den kein Budget mehr reicht, wird
/// intern markiert, sodass [`assess_node`](super::assess_node) ihn als
/// `NotEvaluated` statt als fehlendes Pflichtfeld wertet.
pub fn resolve_references_checked(blocks: &[Block]) -> ResolvedReferences {
    // Sortierter Vec-Index: erste Definition je `@id` gewinnt (O(N log N)).
    let mut raw_index: Vec<(&str, &Value, usize)> = Vec::new();
    let mut order = 0usize;
    for block in blocks {
        for node in &block.nodes {
            if let Some(id) = node.content.get("@id").and_then(Value::as_str) {
                raw_index.push((id, &node.content, order));
            }
            order += 1;
        }
    }
    heapsort_by(&mut raw_index, |a, b| (a.0, a.2).cmp(&(b.0, b.2)));
    let mut index: Vec<(&str, &Value, usize)> = Vec::new();
    for (id, content, _) in raw_index {
        if index.last().is_none_or(|&(prev, _, _)| prev != id) {
            index.push((id, content, value_cost(content)));
        }
    }

    let mut blocks_out: Vec<Vec<Value>> = blocks
        .iter()
        .map(|block| {
            block
                .nodes
                .iter()
                .map(|node| node.content.clone())
                .collect()
        })
        .collect();
    let mut truncated_nodes: Vec<Vec<bool>> = blocks
        .iter()
        .map(|block| vec![false; block.nodes.len()])
        .collect();

    if index.is_empty() {
        return ResolvedReferences {
            blocks: blocks_out,
            budget_exhausted: false,
            unresolved_count: 0,
            truncated_nodes,
        };
    }

    let mut state = ResolveState {
        index: &index,
        remaining_budget: MAX_CLONED_UNITS,
        budget_exhausted: false,
        unresolved_count: 0,
        expanded_any: false,
    };
    let mut seen: Vec<&str> = Vec::with_capacity(MAX_REFERENCE_DEPTH);

    for target_depth in 0..MAX_REFERENCE_DEPTH {
        state.expanded_any = false;
        for (b_idx, block_nodes) in blocks_out.iter_mut().enumerate() {
            for (n_idx, content) in block_nodes.iter_mut().enumerate() {
                seen.clear();
                if let Some(id) = blocks[b_idx].nodes[n_idx]
                    .content
                    .get("@id")
                    .and_then(Value::as_str)
                {
                    seen.push(id);
                }
                resolve_children_at_level(
                    content,
                    &mut seen,
                    0,
                    target_depth,
                    &mut truncated_nodes[b_idx][n_idx],
                    &mut state,
                );
            }
        }
        if !state.expanded_any {
            break;
        }
    }

    ResolvedReferences {
        blocks: blocks_out,
        budget_exhausted: state.budget_exhausted,
        unresolved_count: state.unresolved_count,
        truncated_nodes,
    }
}

/// Kompakter In-Place-Heapsort (O(N log N) ohne std::slice::sort-Overhead).
pub(crate) fn heapsort_by<T, F: FnMut(&T, &T) -> std::cmp::Ordering>(slice: &mut [T], mut cmp: F) {
    let len = slice.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    let mut end = len;
    while end > 1 {
        if start > 0 {
            start -= 1;
        } else {
            end -= 1;
            slice.swap(end, 0);
        }
        let mut root = start;
        loop {
            let mut child = root * 2 + 1;
            if child >= end {
                break;
            }
            if child + 1 < end && cmp(&slice[child], &slice[child + 1]).is_lt() {
                child += 1;
            }
            if cmp(&slice[root], &slice[child]).is_lt() {
                slice.swap(root, child);
                root = child;
            } else {
                break;
            }
        }
    }
}

fn lookup_id<'a>(
    index: &[(&'a str, &'a Value, usize)],
    id: &str,
) -> Option<(&'a str, &'a Value, usize)> {
    let mut lo = 0;
    let mut hi = index.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match index[mid].0.cmp(id) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => return Some(index[mid]),
        }
    }
    None
}

struct ResolveState<'a> {
    index: &'a [(&'a str, &'a Value, usize)],
    remaining_budget: usize,
    budget_exhausted: bool,
    unresolved_count: usize,
    expanded_any: bool,
}

fn resolve_children_at_level<'a>(
    node: &mut Value,
    seen: &mut Vec<&'a str>,
    depth: usize,
    target_depth: usize,
    truncated: &mut bool,
    state: &mut ResolveState<'a>,
) {
    if let Value::Object(object) = node {
        for (key, value) in object.iter_mut() {
            if key != "@context" && key != "@id" && key != UNRESOLVED_BUDGET_KEY {
                resolve_value_at_level(value, seen, depth, target_depth, truncated, state);
            }
        }
    }
}

fn resolve_value_at_level<'a>(
    value: &mut Value,
    seen: &mut Vec<&'a str>,
    depth: usize,
    target_depth: usize,
    truncated: &mut bool,
    state: &mut ResolveState<'a>,
) {
    match value {
        Value::Array(items) => {
            for item in items {
                resolve_value_at_level(item, seen, depth, target_depth, truncated, state);
            }
        }
        Value::Object(object) => {
            if object.contains_key(UNRESOLVED_BUDGET_KEY) {
                return;
            }
            let raw_target = object
                .get("@id")
                .and_then(Value::as_str)
                .filter(|id| !seen.contains(id))
                .and_then(|id| lookup_id(state.index, id));
            if let Some((id, target, target_cost)) = raw_target {
                if seen.len() >= MAX_REFERENCE_DEPTH {
                    state.budget_exhausted = true;
                    state.unresolved_count += 1;
                    *truncated = true;
                    object.insert(UNRESOLVED_BUDGET_KEY.to_string(), Value::Bool(true));
                    return;
                }
                if depth < target_depth {
                    seen.push(id);
                    resolve_children_at_level(
                        value,
                        seen,
                        depth + 1,
                        target_depth,
                        truncated,
                        state,
                    );
                    seen.pop();
                    return;
                }
                if target_cost > state.remaining_budget {
                    state.budget_exhausted = true;
                    state.unresolved_count += 1;
                    *truncated = true;
                    object.insert(UNRESOLVED_BUDGET_KEY.to_string(), Value::Bool(true));
                    return;
                }
                state.remaining_budget -= target_cost;
                state.expanded_any = true;
                let mut merged = target.clone();
                if let (Value::Object(merged_map), Value::Object(own_map)) =
                    (&mut merged, &mut *value)
                {
                    for (key, own_value) in std::mem::take(own_map) {
                        merged_map.insert(key, own_value);
                    }
                }
                *value = merged;
            } else {
                resolve_children_at_level(value, seen, depth, target_depth, truncated, state);
            }
        }
        _ => {}
    }
}

/// `@type`-Werte, die in mehr als einem Block vorkommen, in der Reihenfolge
/// ihres ersten Auftretens. Gezählt werden alle Typen aller Knoten, auch
/// innerhalb von `@graph`; mehrfach im selben Block zählt einmal — gemeint ist
/// „dieselbe Entität in getrennten Scripts", nicht ein `@graph` mit zwei
/// Personen.
pub fn duplicate_types(blocks: &[Block]) -> Vec<DuplicateType> {
    let mut seen: Vec<DuplicateType> = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        for schema_type in block.nodes.iter().flat_map(|node| &node.types) {
            match seen.iter_mut().find(|d| &d.schema_type == schema_type) {
                Some(entry) => {
                    if entry.blocks.last() != Some(&index) {
                        entry.blocks.push(index);
                    }
                }
                None => seen.push(DuplicateType {
                    schema_type: schema_type.clone(),
                    blocks: vec![index],
                }),
            }
        }
    }
    seen.retain(|entry| entry.blocks.len() > 1);
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(value: Value) -> Block {
        parse_block(&value.to_string())
    }

    #[test]
    fn astro_structured_data_exports_work_inline_and_as_graph() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/astro_structured_data_components.json"
        ))
        .unwrap();
        let components = fixture["components"].as_array().unwrap();
        let inline = fixture["inline"].as_array().unwrap();
        assert_eq!(components.len(), 18);
        assert_eq!(inline.len(), 17); // SchemaGraph ist der Behälter.

        for item in inline {
            let block = parse(item["payload"].clone());
            assert!(!block.nodes.is_empty(), "{} inline", item["component"]);
            assert!(block.issues.is_empty(), "{} inline", item["component"]);
            for (idx, node) in block.nodes.iter().enumerate() {
                for schema_type in &node.types {
                    for assessment in crate::structured_data::assess_node(
                        idx,
                        schema_type,
                        &node.content,
                        crate::structured_data::ProductRuleContext::Indeterminate,
                    ) {
                        assert_ne!(
                            assessment.requirement_status,
                            crate::structured_data::SchemaRequirementStatus::MissingRequiredProperties,
                            "{} ({schema_type}) missing required: {:?}",
                            item["component"],
                            assessment.missing_required
                        );
                    }
                }
            }
        }

        let graph = parse(fixture["useGraph"].clone());
        assert_eq!(graph.nodes.len(), inline.len());
        assert!(graph.issues.is_empty());
    }

    #[test]
    fn graph_nodes_are_normalized_once_without_container() {
        let block = parse(json!({
            "@context": "https://schema.org",
            "@graph": [
                {"@type": "Product", "name": "Gadget"},
                {"@type": "BreadcrumbList", "itemListElement": []}
            ]
        }));
        assert_eq!(block.nodes.len(), 2);
        assert_eq!(block.nodes[0].types, ["Product"]);
        assert_eq!(block.nodes[1].types, ["BreadcrumbList"]);
        assert!(block.issues.is_empty());
    }

    #[test]
    fn top_level_array_is_expanded_into_individual_nodes() {
        let block = parse(json!([
            {"@context": "https://schema.org", "@type": "WebSite", "name": "Example"},
            {"@context": "https://schema.org", "@type": "WebPage", "name": "About"}
        ]));
        assert_eq!(block.nodes.len(), 2);
        assert_eq!(block.nodes[0].types, ["WebSite"]);
        assert_eq!(block.nodes[1].types, ["WebPage"]);
        assert!(block.issues.is_empty());
    }

    #[test]
    fn every_type_entry_is_kept_and_iris_are_normalized() {
        let block = parse(json!({
            "@context": "https://schema.org",
            "@type": ["https://schema.org/Product", "http://schema.org/IndividualProduct/", ""]
        }));
        assert_eq!(block.nodes[0].types, ["Product", "IndividualProduct"]);
    }

    #[test]
    fn invalid_json_is_reported_with_parser_message() {
        let block = parse_block(r#"{"@context":"https://schema.org","@type":"Product""#);
        assert!(block.nodes.is_empty());
        assert_eq!(block.issues, [StructuralIssue::InvalidJson]);
        assert!(block.json_error.is_some());
    }

    #[test]
    fn empty_script_is_its_own_issue() {
        let block = parse_block("  \n ");
        assert_eq!(block.issues, [StructuralIssue::EmptyScript]);
        assert!(block.json_error.is_none());
    }

    #[test]
    fn missing_context_and_type_are_reported_separately() {
        let block = parse(json!({"name": "Untyped node"}));
        assert_eq!(
            block.issues,
            [
                StructuralIssue::MissingContext,
                StructuralIssue::MissingType
            ]
        );
        assert_eq!(block.nodes.len(), 1);
        assert!(block.nodes[0].types.is_empty());
    }

    #[test]
    fn non_schema_org_context_is_not_the_same_as_missing() {
        let block = parse(json!({
            "@context": "https://example.com/schema.org-ish",
            "@type": "Thing"
        }));
        assert_eq!(block.issues, [StructuralIssue::NonSchemaOrgContext]);
    }

    #[test]
    fn context_accepts_arrays_vocab_and_trailing_slash() {
        for context in [
            json!("http://schema.org/"),
            json!(["https://schema.org", {"ex": "https://example.com/"}]),
            json!({"@vocab": "https://schema.org/"}),
        ] {
            let block = parse(json!({"@context": context, "@type": "Thing"}));
            assert!(block.issues.is_empty(), "{context}");
        }
    }

    #[test]
    fn graph_without_context_is_reported_and_not_inherited() {
        let block = parse(json!({
            "@graph": [
                {"@type": "WebSite"},
                {"@context": "https://schema.org", "@type": "WebPage"}
            ]
        }));
        assert_eq!(
            block.issues,
            [
                StructuralIssue::GraphWithoutContext,
                StructuralIssue::MissingContext
            ]
        );
        assert_eq!(block.nodes.len(), 2);
    }

    #[test]
    fn invalid_roots_and_empty_documents() {
        assert_eq!(parse(json!("text")).issues, [StructuralIssue::InvalidRoot]);
        assert_eq!(parse(json!([])).issues, [StructuralIssue::EmptyDocument]);
        assert_eq!(
            parse(json!({"@context": "https://schema.org", "@graph": []})).issues,
            [StructuralIssue::EmptyDocument]
        );
        assert_eq!(
            parse(json!({"@context": "https://schema.org", "@graph": {}})).issues,
            [StructuralIssue::GraphNotArray]
        );
    }

    #[test]
    fn duplicate_types_count_blocks_not_nodes() {
        let blocks = parse_blocks(&[
            json!({"@context": "https://schema.org", "@type": "Organization"}).to_string(),
            json!({"@context": "https://schema.org", "@graph": [
                {"@type": "Organization"}, {"@type": "Person"}, {"@type": "Person"}
            ]})
            .to_string(),
            "{not json".to_string(),
            json!({"@context": "https://schema.org", "@type": ["WebPage", "Organization"]})
                .to_string(),
        ]);
        assert_eq!(
            duplicate_types(&blocks),
            [DuplicateType {
                schema_type: "Organization".to_string(),
                blocks: vec![0, 1, 3],
            }]
        );
    }

    #[test]
    fn single_block_has_no_duplicates() {
        let blocks = parse_blocks(&[json!({"@context": "https://schema.org", "@graph": [
            {"@type": "Person"}, {"@type": "Person"}
        ]})
        .to_string()]);
        assert!(duplicate_types(&blocks).is_empty());
    }

    fn resolved(scripts: &[serde_json::Value]) -> Vec<Vec<Value>> {
        let texts: Vec<String> = scripts.iter().map(|s| s.to_string()).collect();
        resolve_references(&parse_blocks(&texts))
    }

    #[test]
    fn a_reference_takes_the_node_of_the_same_graph() {
        let out = resolved(&[json!({"@context": "https://schema.org", "@graph": [
            {"@type": "ProfilePage", "@id": "#page", "mainEntity": {"@id": "#person"}},
            {"@type": "Person", "@id": "#person", "name": "Ada"}
        ]})]);
        assert_eq!(out[0][0]["mainEntity"]["name"], "Ada");
        assert_eq!(out[0][0]["mainEntity"]["@type"], "Person");
        assert_eq!(out[0][0]["@id"], "#page");
    }

    #[test]
    fn a_reference_takes_a_node_from_another_block_and_the_own_values_win() {
        let out = resolved(&[
            json!({"@context": "https://schema.org", "@type": "Article", "publisher": {"@id": "#org", "name": "Local"}}),
            json!({"@context": "https://schema.org", "@type": "Organization", "@id": "#org", "name": "Global", "url": "https://example.com"}),
        ]);
        assert_eq!(out[0][0]["publisher"]["name"], "Local");
        assert_eq!(out[0][0]["publisher"]["url"], "https://example.com");
    }

    #[test]
    fn references_in_lists_resolve_and_unknown_ones_stay() {
        let out = resolved(&[json!({"@context": "https://schema.org", "@graph": [
            {"@type": "Article", "author": [{"@id": "#a"}, {"@id": "#unknown"}]},
            {"@type": "Person", "@id": "#a", "name": "Ada"}
        ]})]);
        assert_eq!(out[0][0]["author"][0]["name"], "Ada");
        assert_eq!(out[0][0]["author"][1], json!({"@id": "#unknown"}));
    }

    #[test]
    fn cycles_and_self_references_end() {
        let out = resolved(&[json!({"@context": "https://schema.org", "@graph": [
            {"@type": "Person", "@id": "#a", "name": "A", "knows": {"@id": "#b"}, "self": {"@id": "#a"}},
            {"@type": "Person", "@id": "#b", "name": "B", "knows": {"@id": "#a"}}
        ]})]);
        assert_eq!(out[0][0]["knows"]["name"], "B");
        assert_eq!(out[0][0]["self"], json!({"@id": "#a"}));
        assert_eq!(out[0][0]["knows"]["knows"], json!({"@id": "#a"}));
    }

    #[test]
    fn the_blocks_themselves_stay_unchanged() {
        let texts = [json!({"@context": "https://schema.org", "@graph": [
            {"@type": "ProfilePage", "mainEntity": {"@id": "#p"}},
            {"@type": "Person", "@id": "#p", "name": "Ada"}
        ]})
        .to_string()];
        let blocks = parse_blocks(&texts);
        let before = blocks.clone();
        let _ = resolve_references(&blocks);
        assert_eq!(blocks, before);
    }

    #[test]
    fn profile_page_with_over_1024_id_references_resolves_main_entity() {
        let mut graph = Vec::with_capacity(1_030);
        let about: Vec<Value> = (0..1_025)
            .map(|i| json!({"@id": format!("#t{i}")}))
            .collect();
        graph.push(json!({
            "@type": "ProfilePage",
            "about": about,
            "mainEntity": {"@id": "#person"}
        }));
        graph.push(json!({
            "@type": "Person",
            "@id": "#person",
            "name": "Ada Lovelace"
        }));
        for i in 0..1_025 {
            graph.push(json!({"@type": "Thing", "@id": format!("#t{i}"), "name": format!("T{i}")}));
        }
        let text = json!({"@context": "https://schema.org", "@graph": graph}).to_string();
        let blocks = parse_blocks(&[text]);
        let res = resolve_references_checked(&blocks);
        assert!(!res.budget_exhausted);
        assert_eq!(res.unresolved_count, 0);
        assert_eq!(res.blocks[0][0]["mainEntity"]["name"], "Ada Lovelace");

        let assessments = crate::structured_data::assess_node(
            0,
            "ProfilePage",
            &res.blocks[0][0],
            crate::structured_data::ProductRuleContext::Indeterminate,
        );
        assert_eq!(
            assessments[0].requirement_status,
            crate::structured_data::SchemaRequirementStatus::MeetsRequiredProperties
        );
        assert!(assessments[0].missing_required.is_empty());
    }

    #[test]
    fn item_list_with_1500_id_items_resolves_completely() {
        let mut graph = Vec::with_capacity(1_501);
        let refs: Vec<Value> = (0..1_500)
            .map(|i| json!({"@id": format!("#item-{i}")}))
            .collect();
        graph.push(json!({
            "@type": "ItemList",
            "itemListElement": refs
        }));
        for i in 0..1_500 {
            graph.push(json!({
                "@type": "ListItem",
                "@id": format!("#item-{i}"),
                "position": i + 1,
                "url": format!("https://example.com/item/{i}")
            }));
        }
        let text = json!({"@context": "https://schema.org", "@graph": graph}).to_string();
        let blocks = parse_blocks(&[text]);
        let res = resolve_references_checked(&blocks);
        assert!(!res.budget_exhausted);
        assert_eq!(res.unresolved_count, 0);
        let items = res.blocks[0][0]["itemListElement"].as_array().unwrap();
        assert_eq!(items.len(), 1_500);
        assert_eq!(items[1_499]["position"], 1_500);
        assert_eq!(items[1_499]["url"], "https://example.com/item/1499");

        let assessments = crate::structured_data::assess_node(
            0,
            "ItemList",
            &res.blocks[0][0],
            crate::structured_data::ProductRuleContext::Indeterminate,
        );
        assert_eq!(
            assessments[0].requirement_status,
            crate::structured_data::SchemaRequirementStatus::MeetsRequiredProperties
        );
        assert!(assessments[0].missing_required.is_empty());
    }

    #[test]
    fn dag_bomb_stays_bounded_reports_budget_and_avoids_false_positives() {
        // 5 KB DAG bomb (`amp 5 32 2000` style): 5 roots -> 32 refs -> 32 refs -> 2000-element leaf,
        // alongside a ProfilePage with a valid `@id` `mainEntity`.
        let leaf_array: Vec<u8> = vec![0; 2_000];
        let refs_to_leaf: Vec<Value> = (0..32).map(|_| json!({"@id": "#leaf"})).collect();
        let refs_to_n2: Vec<Value> = (0..32).map(|_| json!({"@id": "#n2"})).collect();
        let refs_to_n1: Vec<Value> = (0..32).map(|_| json!({"@id": "#n1"})).collect();

        let mut graph = vec![
            json!({"@type": "Thing", "@id": "#leaf", "data": leaf_array}),
            json!({"@type": "Thing", "@id": "#n2", "items": refs_to_leaf}),
            json!({"@type": "Thing", "@id": "#n1", "items": refs_to_n2}),
        ];
        for i in 0..5 {
            graph.push(json!({"@type": "Thing", "name": format!("root-{i}"), "items": refs_to_n1}));
        }
        let profile_idx = graph.len();
        graph.push(json!({
            "@type": "ProfilePage",
            "mainEntity": {"@id": "#person"}
        }));
        graph.push(json!({
            "@type": "Person",
            "@id": "#person",
            "name": "Ada"
        }));

        let text = json!({"@context": "https://schema.org", "@graph": graph}).to_string();
        assert!(
            text.len() < 12_000,
            "compact bomb input: {} bytes",
            text.len()
        );

        let blocks = parse_blocks(&[text]);
        let input_cost: usize = blocks[0].nodes.iter().map(|n| value_cost(&n.content)).sum();
        let res = resolve_references_checked(&blocks);
        assert!(
            res.budget_exhausted,
            "DAG bomb must trip document-wide budget"
        );
        assert!(res.unresolved_count > 0);

        let total_output_cost: usize = res.blocks[0].iter().map(value_cost).sum();
        assert!(
            total_output_cost <= input_cost + MAX_CLONED_UNITS + 16_384,
            "total resolved JSON cost must stay bounded: {total_output_cost}"
        );

        // Because BFS resolves depth-1 references first, the unrelated ProfilePage
        // still gets its `mainEntity` resolved cleanly.
        let profile_assessments = crate::structured_data::assess_node(
            profile_idx,
            "ProfilePage",
            &res.blocks[0][profile_idx],
            crate::structured_data::ProductRuleContext::Indeterminate,
        );
        assert_eq!(
            profile_assessments[0].requirement_status,
            crate::structured_data::SchemaRequirementStatus::MeetsRequiredProperties
        );
    }

    #[test]
    fn budget_truncated_main_entity_is_not_evaluated_instead_of_false_missing() {
        // Depth-1 budget exhaustion: huge `#huge` (50,000 elements) referenced 4 times
        // before `mainEntity: {"@id": "#person"}` so even `#person` cannot be expanded.
        let huge_payload: Vec<u8> = vec![0; 50_000];
        let text = json!({
            "@context": "https://schema.org",
            "@graph": [
                {"@type": "Thing", "@id": "#huge", "payload": huge_payload},
                {
                    "@type": "ProfilePage",
                    "about": [
                        {"@id": "#huge"},
                        {"@id": "#huge"},
                        {"@id": "#huge"},
                        {"@id": "#huge"}
                    ],
                    "mainEntity": {"@id": "#person"}
                },
                {
                    "@type": "Person",
                    "@id": "#person",
                    "name": "Ada"
                }
            ]
        })
        .to_string();
        let blocks = parse_blocks(&[text]);
        let res = resolve_references_checked(&blocks);
        assert!(res.budget_exhausted);
        assert!(res.is_node_truncated(0, 1));

        let assessments = crate::structured_data::assess_node(
            1,
            "ProfilePage",
            &res.blocks[0][1],
            crate::structured_data::ProductRuleContext::Indeterminate,
        );
        // Must NOT falsely report `mainEntity.name` missing!
        assert_ne!(
            assessments[0].requirement_status,
            crate::structured_data::SchemaRequirementStatus::MissingRequiredProperties
        );
        assert!(assessments[0].missing_required.is_empty());
    }
}
