use super::*;
use std::collections::HashSet;

fn ids(signals: &PageSignals) -> Vec<&'static str> {
    detect(signals).iter().map(|d| d.technology.id).collect()
}

fn find<'a>(ds: &'a [Detection], id: &str) -> &'a Detection {
    ds.iter()
        .find(|d| d.technology.id == id)
        .unwrap_or_else(|| panic!("{id} nicht erkannt"))
}

#[test]
fn every_fingerprint_names_its_source_and_ids_are_unique() {
    let mut seen = HashSet::new();
    for t in TECHNOLOGIES {
        assert!(seen.insert(t.id), "doppelte Kennung {}", t.id);
        assert!(!t.fingerprints.is_empty(), "{} ohne Fingerabdruck", t.id);
        for fp in t.fingerprints {
            assert!(fp.source.starts_with("https://"), "{}: {:?}", t.id, fp);
        }
    }
}

#[test]
fn nothing_in_nothing_out() {
    assert!(detect(&PageSignals::default()).is_empty());
    assert!(
        summarize(&[vec![], vec![]]).classification.is_none(),
        "keine Erkennung heißt nicht erkennbar, nicht statisch"
    );
}

#[test]
fn generator_gives_version_and_high_confidence() {
    let ds = detect(&PageSignals {
        generators: &["WordPress 7.3-alpha-65859"],
        ..Default::default()
    });
    let wp = find(&ds, "wordpress");
    assert_eq!(wp.version.as_deref(), Some("7.3-alpha-65859"));
    assert_eq!(wp.confidence, Confidence::High);
    assert_eq!(wp.evidence[0].input, "WordPress 7.3-alpha-65859");
}

#[test]
fn version_forms() {
    for (generator, id, version) in [
        ("Astro v7.4.13", "astro", Some("7.4.13")),
        ("Jekyll v4.4.1", "jekyll", Some("4.4.1")),
        ("Drupal 11 (https://www.drupal.org)", "drupal", Some("11")),
        ("Joomla! - Open Source Content Management", "joomla", None),
        ("TYPO3 CMS", "typo3", None),
        ("Wix.com Website Builder", "wix", None),
        ("webflow", "webflow", None),
    ] {
        let ds = detect(&PageSignals {
            generators: &[generator],
            ..Default::default()
        });
        assert_eq!(find(&ds, id).version.as_deref(), version, "{generator}");
    }
}

#[test]
fn generator_prefix_must_be_at_the_start() {
    assert!(
        ids(&PageSignals {
            generators: &["Built without WordPress"],
            ..Default::default()
        })
        .is_empty()
    );
}

#[test]
fn x_generator_header_counts_as_generator() {
    let ds = detect(&PageSignals {
        headers: &[("X-Generator", "Drupal 11 (https://www.drupal.org)")],
        ..Default::default()
    });
    let d = find(&ds, "drupal");
    assert_eq!(d.version.as_deref(), Some("11"));
    assert_eq!(d.confidence, Confidence::High);
}

#[test]
fn one_weak_fingerprint_is_medium_two_are_high() {
    let one = detect(&PageSignals {
        asset_urls: &["/wp-content/themes/x/style.css"],
        ..Default::default()
    });
    assert_eq!(find(&one, "wordpress").confidence, Confidence::Medium);

    let two = detect(&PageSignals {
        asset_urls: &["/wp-content/themes/x/style.css", "/wp-includes/js/a.js"],
        ..Default::default()
    });
    assert_eq!(find(&two, "wordpress").confidence, Confidence::High);
    assert_eq!(find(&two, "wordpress").evidence.len(), 2);
}

#[test]
fn asset_path_ignores_query_and_host() {
    // Pfad in der Query (Concatenation auf woocommerce.com) zählt nicht.
    assert!(
        ids(&PageSignals {
            asset_urls: &["https://woocommerce.com/_static/??/wp-includes/blocks/a.css"],
            ..Default::default()
        })
        .is_empty()
    );
    // Der Name in der Domain ist kein Pfad.
    assert!(
        ids(&PageSignals {
            asset_urls: &["https://_astro.example/x.js"],
            ..Default::default()
        })
        .is_empty()
    );
    // Schemarelativ und wurzelrelativ.
    assert_eq!(
        ids(&PageSignals {
            asset_urls: &["//www.allbirds.com/cdn/shop/t/1/assets/theme.css"],
            ..Default::default()
        }),
        ["shopify"]
    );
    assert_eq!(
        ids(&PageSignals {
            asset_urls: &["/_astro/index.css"],
            ..Default::default()
        }),
        ["astro"]
    );
}

#[test]
fn asset_host_matches_at_label_boundary() {
    assert_eq!(
        ids(&PageSignals {
            asset_urls: &["https://static.parastorage.com/a.js"],
            ..Default::default()
        }),
        ["wix"]
    );
    assert!(
        ids(&PageSignals {
            asset_urls: &[
                "https://notparastorage.com/a.js",
                "https://parastorage.com.evil.example/a.js"
            ],
            ..Default::default()
        })
        .is_empty()
    );
}

#[test]
fn header_names_ignore_case_and_tokens_split_on_comma() {
    let ds = detect(&PageSignals {
        headers: &[("X-Powered-By", "Next.js, Payload"), ("Server", "VERCEL")],
        ..Default::default()
    });
    assert_eq!(
        ds.iter().map(|d| d.technology.id).collect::<Vec<_>>(),
        ["nextjs", "vercel"]
    );
    assert_eq!(
        find(&ds, "nextjs").evidence[0].input,
        "x-powered-by: Next.js, Payload"
    );
    // Ein Token muss mit dem Namen beginnen.
    assert!(
        ids(&PageSignals {
            headers: &[("x-powered-by", "NotNext.js")],
            ..Default::default()
        })
        .is_empty()
    );
}

#[test]
fn summarize_counts_pages_and_merges_versions() {
    let page = |g: &str| {
        detect(&PageSignals {
            generators: &[g],
            headers: &[("cf-ray", "x")],
            ..Default::default()
        })
    };
    let stack = summarize(&[page("Astro v7.3.3"), page("Astro v7.4.13"), vec![]]);
    assert_eq!(stack.pages, 3);
    let astro = &stack.technologies[0];
    assert_eq!(astro.technology.id, "astro");
    assert_eq!(astro.pages, 2);
    assert_eq!(
        astro
            .versions
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["7.3.3", "7.4.13"]
    );
    // Sortiert nach Kategorie: Generator vor CDN.
    assert_eq!(stack.technologies[1].technology.id, "cloudflare");
    let c = stack.classification.expect("Astro bestimmt die Art");
    assert_eq!(c.kind, SiteKind::StaticallyGenerated);
    assert_eq!(c.confidence, Confidence::High);
}

#[test]
fn classification_prefers_the_technology_seen_on_more_pages() {
    // Headless: Next.js auf allen Seiten, WordPress-Bilder auf einer.
    let next = || {
        detect(&PageSignals {
            headers: &[("x-powered-by", "Next.js")],
            ..Default::default()
        })
    };
    let mut mixed = next();
    mixed.extend(detect(&PageSignals {
        asset_urls: &["https://cms.example/wp-content/uploads/a.jpg"],
        ..Default::default()
    }));
    let stack = summarize(&[next(), next(), mixed]);
    let c = stack.classification.unwrap();
    assert_eq!(c.technology.id, "nextjs");
    assert_eq!(c.kind, SiteKind::ApplicationFramework);
}

#[test]
fn classification_is_low_when_seen_on_less_than_half_the_pages() {
    let wp = detect(&PageSignals {
        generators: &["WordPress 6.5"],
        ..Default::default()
    });
    let stack = summarize(&[wp, vec![], vec![]]);
    let c = stack.classification.unwrap();
    assert_eq!(c.kind, SiteKind::ContentManagement);
    assert_eq!(c.confidence, Confidence::Low);
}

#[test]
fn hosting_alone_does_not_classify() {
    let stack = summarize(&[detect(&PageSignals {
        headers: &[("server", "Netlify")],
        ..Default::default()
    })]);
    assert_eq!(stack.technologies.len(), 1);
    assert!(stack.classification.is_none());
}
