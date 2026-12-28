//! Die WASM-Grenze der Ressourcen-Prüfungen von `web-checks`.
//!
//! Dieses Crate enthält **keine eigene Prüfung**. Es ruft `classify_url` aus
//! `web_checks::third_party` sowie `is_blocking_script` und
//! `is_blocking_stylesheet_media` aus `web_checks::render_blocking` auf. Der
//! Host sammelt URLs und Elemente und formuliert den Befund. Ein Anbieter oder
//! eine Regel gehört nach `web-checks`.

#![forbid(unsafe_code)]

use serde::Serialize;
use wasm_bindgen::prelude::*;
use web_checks::render_blocking;
use web_checks::third_party::{Match, RULESET_VERSION, classify_url};

#[wasm_bindgen(typescript_custom_section)]
const _TYPES_TS: &str = include_str!("page_resources.d.ts");

/// Ein erkannter Anbieter, wie er an JavaScript geht.
#[derive(Debug, Serialize)]
pub struct ThirdPartyMatch {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub jurisdiction: &'static str,
    pub source: &'static str,
}

impl From<Match> for ThirdPartyMatch {
    fn from(m: Match) -> Self {
        Self {
            id: m.provider.id,
            name: m.provider.name,
            category: m.category.as_str(),
            jurisdiction: m.provider.jurisdiction.as_str(),
            source: m.provider.source,
        }
    }
}

/// Ordnet jede URL ein; `None` heißt unbekannt.
pub fn classify<S: AsRef<str>>(urls: &[S]) -> Vec<Option<ThirdPartyMatch>> {
    urls.iter()
        .map(|url| classify_url(url.as_ref()).map(Into::into))
        .collect()
}

/// Ordnet URLs Anbietern zu, in der Reihenfolge der Eingabe; `null` heißt
/// unbekannt.
#[wasm_bindgen(js_name = classifyUrls, skip_typescript)]
pub fn classify_urls(urls: Vec<String>) -> Result<JsValue, JsValue> {
    classify(&urls)
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(JsValue::from)
}

/// Hält ein `<script src>` im `<head>` den Aufbau an?
#[wasm_bindgen(js_name = isBlockingScript, skip_typescript)]
pub fn is_blocking_script(type_attr: Option<String>, has_async: bool, has_defer: bool) -> bool {
    render_blocking::is_blocking_script(type_attr.as_deref(), has_async, has_defer)
}

/// Hält ein `<link rel="stylesheet">` im `<head>` den Aufbau an?
#[wasm_bindgen(js_name = isBlockingStylesheetMedia, skip_typescript)]
pub fn is_blocking_stylesheet_media(media: Option<String>) -> bool {
    render_blocking::is_blocking_stylesheet_media(media.as_deref())
}

/// Stand der Anbieterliste (`RULESET_VERSION`).
#[wasm_bindgen(js_name = rulesetVersion, skip_typescript)]
pub fn ruleset_version() -> String {
    RULESET_VERSION.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use web_checks::third_party::PROVIDERS;

    const TYPES_TS: &str = include_str!("page_resources.d.ts");

    #[test]
    fn known_urls_match_and_unknown_ones_stay_none() {
        let got = classify(&[
            "https://www.google-analytics.com/analytics.js",
            "https://cdn.example.org/app.js",
            "/relative.js",
        ]);
        let m = got[0].as_ref().unwrap();
        assert_eq!((m.id, m.category), ("google-analytics", "analytics"));
        assert!(got[1].is_none() && got[2].is_none());
    }

    /// Die handgeschriebenen Typen driften nicht: Felder und Kennungen.
    #[test]
    fn typescript_covers_the_serialisation() {
        let value =
            serde_json::to_value(classify(&["https://www.google-analytics.com/a.js"])).unwrap();
        let felder: BTreeSet<String> = value[0].as_object().unwrap().keys().cloned().collect();
        let block = TYPES_TS
            .split("export interface ThirdPartyMatch {")
            .nth(1)
            .and_then(|rest| rest.split("\n}").next())
            .expect("Interface fehlt");
        let im_typ: BTreeSet<String> = block
            .lines()
            .map(str::trim)
            .filter(|z| !z.is_empty() && !z.starts_with("/**"))
            .filter_map(|z| z.split(':').next())
            .map(str::to_string)
            .collect();
        assert_eq!(felder, im_typ);

        for p in PROVIDERS {
            let kategorien = p
                .domains
                .iter()
                .filter_map(|d| d.category)
                .chain([p.category]);
            for k in kategorien {
                assert!(TYPES_TS.contains(&format!("| \"{}\"", k.as_str())), "{k:?}");
            }
            assert!(TYPES_TS.contains(&format!("\"{}\"", p.jurisdiction.as_str())));
        }
    }
}
