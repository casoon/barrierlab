//! Korpus der Technik-Erkennung: echte Seiten, am 2026-12-02 abgerufen, mit
//! Generator-Werten, Asset-URLs und Antwort-Headern so, wie sie geliefert
//! wurden (`tests/fixtures/tech_observations.json`).
//!
//! Die Erwartung je Seite folgt aus dem, was die Seite über sich sagt
//! (Generator, Header des Herstellers), nicht aus der Ausgabe von `detect`.
//! Zusätzlich muss jeder Fingerabdruck der Liste an mindestens einer
//! Beobachtung treffen: ohne Beleg kommt keiner hinein.

use std::collections::{BTreeSet, HashSet};

use serde_json::Value;
use web_checks::tech::{PageSignals, TECHNOLOGIES, detect};

fn strings(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect()
}

#[test]
fn observations_match_and_every_fingerprint_is_evidenced() {
    let raw = include_str!("fixtures/tech_observations.json");
    let observations: Vec<Value> = serde_json::from_str(raw).unwrap();
    let mut hit: HashSet<*const web_checks::tech::Fingerprint> = HashSet::new();

    for o in &observations {
        let url = o["url"].as_str().unwrap();
        let generators = strings(&o["generators"]);
        let asset_urls = strings(&o["asset_urls"]);
        let headers: Vec<(&str, &str)> = o["headers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| (h[0].as_str().unwrap(), h[1].as_str().unwrap()))
            .collect();
        let detections = detect(&PageSignals {
            generators: &generators,
            asset_urls: &asset_urls,
            headers: &headers,
        });
        for d in &detections {
            for e in &d.evidence {
                hit.insert(e.fingerprint as *const _);
            }
        }
        let got: BTreeSet<&str> = detections.iter().map(|d| d.technology.id).collect();
        let expected: BTreeSet<&str> = strings(&o["expected"]).into_iter().collect();
        assert_eq!(got, expected, "{url}");
    }

    for t in TECHNOLOGIES {
        for fp in t.fingerprints {
            assert!(
                hit.contains(&(fp as *const _)),
                "{}: Fingerabdruck {:?} trifft an keiner Beobachtung",
                t.id,
                fp.pattern
            );
        }
    }
}
