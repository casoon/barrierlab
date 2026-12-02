//! Korpus der Sitemap-Auswertung: echte Sitemaps, am 2026-12-02 abgerufen
//! (`tests/fixtures/sitemap_observations.json`): casoon.de vollständig
//! (Astro, flache Bereiche), je 40 Einträge von make.wordpress.org/core
//! (WordPress-Kern, Datums-Permalinks unter `/core/`) und yoast.com (Yoast,
//! Beiträge ohne Pfadpräfix).
//!
//! Die Erwartungen sind unabhängig von `analyze` mit `grep`/`awk` aus den
//! XML-Dateien gezählt.

use serde_json::Value;
use web_checks::site_structure::{
    ClusterKey, Date, Entry, Options, SampleMethod, SitemapKind, analyze, select_sample,
};

fn load(key: &str) -> Vec<(String, Option<String>, Option<String>, u32)> {
    let raw: Value =
        serde_json::from_str(include_str!("fixtures/sitemap_observations.json")).unwrap();
    raw[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["loc"].as_str().unwrap().to_string(),
                e["lastmod"].as_str().map(str::to_string),
                e["sitemap"].as_str().map(str::to_string),
                e["images"].as_u64().unwrap() as u32,
            )
        })
        .collect()
}

fn entries(rows: &[(String, Option<String>, Option<String>, u32)]) -> Vec<Entry<'_>> {
    rows.iter()
        .map(|(loc, lastmod, sitemap, images)| Entry {
            loc,
            lastmod: lastmod.as_deref(),
            sitemap: sitemap.as_deref(),
            images: *images,
            ..Default::default()
        })
        .collect()
}

#[test]
fn casoon_de() {
    let rows = load("casoon");
    let es = entries(&rows);
    let s = analyze(
        &es,
        &Options {
            today: Date::new(2026, 12, 2),
            ..Default::default()
        },
    );
    assert_eq!(s.total, 192);
    assert_eq!(s.urls, 192);
    assert!(s.has_root);
    assert_eq!(s.clusters.len(), 17);
    assert_eq!(
        s.clusters[..4]
            .iter()
            .map(|c| (c.key.clone(), c.urls))
            .collect::<Vec<_>>(),
        [
            (ClusterKey::Segment("referenzen".into()), 55),
            (ClusterKey::Segment("webentwicklung".into()), 26),
            (ClusterKey::Segment("seo-marketing".into()), 15),
            (ClusterKey::Segment("ratgeber".into()), 8),
        ]
    );
    assert_eq!(s.unclustered, 54);
    assert!(s.languages.is_empty());
    assert_eq!(s.dated_paths, 0);
    assert_eq!(s.lastmod.dated, 192);
    assert_eq!(s.lastmod.oldest, Date::new(2026, 5, 3));
    assert_eq!(s.lastmod.newest, Date::new(2026, 11, 29));
    assert_eq!(s.sitemaps.len(), 1);
    assert_eq!(s.sitemaps[0].kind, SitemapKind::Other);

    let sample = select_sample(&es, &Options::default(), 20);
    assert_eq!(sample.method, SampleMethod::ClusterSpread);
    assert_eq!(sample.urls[0], "https://www.casoon.de/");
    assert_eq!(sample.urls.len(), 20);
    // Die ersten 18 Plätze nach der Startseite: je einer aus 17 Bereichen und
    // eine Einzelseite — keine URL aus `referenzen` doppelt.
    let referenzen = sample
        .urls
        .iter()
        .filter(|u| u.contains("/referenzen/"))
        .count();
    assert_eq!(referenzen, 2, "{:?}", sample.urls);
}

#[test]
fn make_wordpress_core() {
    let rows = load("make_wordpress_core");
    let es = entries(&rows);
    let o = Options {
        base_path: "/core/",
        ..Default::default()
    };
    let s = analyze(&es, &o);
    assert_eq!(s.urls, 40);
    assert_eq!(s.clusters.len(), 1);
    assert_eq!(s.clusters[0].key, ClusterKey::Dated);
    assert_eq!(s.dated_paths, 40);
    assert_eq!(s.sitemaps[0].kind, SitemapKind::Posts);
    // Ein Bereich ist keine Gliederung: Rückfall auf die ersten N.
    let sample = select_sample(&es, &o, 3);
    assert_eq!(sample.method, SampleMethod::FirstN);
    assert_eq!(sample.urls[0], rows[0].0);
}

#[test]
fn yoast_posts_without_path_prefix() {
    let rows = load("yoast_posts");
    let es = entries(&rows);
    let s = analyze(&es, &Options::default());
    // Beiträge liegen direkt unter `/`: der Pfad zeigt keinen Blog, die
    // Teil-Sitemap schon.
    assert!(s.clusters.is_empty());
    assert_eq!(s.unclustered, 40);
    assert_eq!(s.sitemaps[0].kind, SitemapKind::Posts);
    assert_eq!(s.sitemaps[0].urls, 40);
}
