use super::*;

fn e(loc: &str) -> Entry<'_> {
    Entry {
        loc,
        ..Default::default()
    }
}

fn opts() -> Options<'static> {
    Options::default()
}

#[test]
fn empty_sitemap() {
    let s = analyze(&[], &opts());
    assert_eq!(s, Structure::default());
    assert!(!s.is_clustered());
    let sample = select_sample(&[], &opts(), 5);
    assert_eq!(sample.method, SampleMethod::FirstN);
    assert!(sample.urls.is_empty());
}

#[test]
fn counts_invalid_duplicate_and_foreign_entries() {
    let entries = [
        e("https://a.example/"),
        e("https://a.example/x/"),
        e("https://a.example/x/#top"),
        e("/relative/"),
        e("ftp://a.example/file"),
        e("https://b.example/y/"),
    ];
    let s = analyze(&entries, &opts());
    assert_eq!(s.total, 6);
    assert_eq!(s.invalid, 2);
    assert_eq!(s.duplicates, 1);
    assert_eq!(s.outside_base, 1);
    assert_eq!(s.urls, 2);
    assert_eq!(s.host.as_deref(), Some("a.example"));
    assert!(s.has_root);
}

#[test]
fn clusters_need_min_size_and_singles_are_counted() {
    let entries = [
        e("https://a.example/"),
        e("https://a.example/blog/"),
        e("https://a.example/blog/one/"),
        e("https://a.example/blog/two/"),
        e("https://a.example/shop/a/"),
        e("https://a.example/shop/b/"),
        e("https://a.example/about/"),
        e("https://a.example/contact/"),
    ];
    let s = analyze(&entries, &opts());
    assert_eq!(
        s.clusters
            .iter()
            .map(|c| (c.key.clone(), c.urls))
            .collect::<Vec<_>>(),
        [
            (ClusterKey::Segment("blog".into()), 3),
            (ClusterKey::Segment("shop".into()), 2),
        ]
    );
    assert_eq!(s.unclustered, 2);
    assert!(s.is_clustered());
}

#[test]
fn base_path_is_stripped_and_dated_permalinks_form_one_cluster() {
    let entries = [
        e("https://make.example/core/2008/02/08/a/"),
        e("https://make.example/core/2024/05/01/b/"),
        e("https://make.example/core/handbook/x/"),
        e("https://make.example/other/y/"),
    ];
    let o = Options {
        base_path: "/core/",
        ..opts()
    };
    let s = analyze(&entries, &o);
    assert_eq!(s.outside_base, 1);
    assert_eq!(s.clusters.len(), 1);
    assert_eq!(s.clusters[0].key, ClusterKey::Dated);
    assert_eq!(s.clusters[0].dated, 2);
    assert_eq!(s.dated_paths, 2);
    assert_eq!(s.unclustered, 1);
}

#[test]
fn date_in_slug_counts_as_dated() {
    let entries = [
        e("https://a.example/news/2024-05-01-launch/"),
        e("https://a.example/news/2024/"),
        e("https://a.example/news/2024/13/"),
    ];
    assert_eq!(analyze(&entries, &opts()).dated_paths, 1);
}

#[test]
fn language_prefix_needs_home_or_a_second_language() {
    // `/it/` eines IT-Dienstleisters ohne `/it/`-Startseite: keine Sprache.
    let it = [
        e("https://a.example/it/security/"),
        e("https://a.example/it/cloud/"),
    ];
    let s = analyze(&it, &opts());
    assert!(s.languages.is_empty());
    assert_eq!(s.clusters[0].key, ClusterKey::Segment("it".into()));

    // Deutsche Wurzel, englische Fassung mit eigener Startseite.
    let de_en = [
        e("https://a.example/"),
        e("https://a.example/blog/a/"),
        e("https://a.example/blog/b/"),
        e("https://a.example/en/"),
        e("https://a.example/en/blog/a/"),
    ];
    let s = analyze(&de_en, &opts());
    assert_eq!(
        s.languages.into_iter().collect::<Vec<_>>(),
        [("en".to_string(), 2)]
    );
    assert_eq!(s.clusters[0].key, ClusterKey::Segment("blog".into()));
    assert_eq!(s.clusters[0].urls, 3);
    assert_eq!(s.unclustered, 0);

    // Zwei Präfixe ohne Startseiten.
    let two = [
        e("https://a.example/de-de/x/"),
        e("https://a.example/en-US/x/"),
    ];
    assert_eq!(analyze(&two, &opts()).languages.len(), 2);

    // Einzelseiten mit Sprachcode-Namen (`/ki/` auf casoon.de) sind keine
    // Sprachen, auch zu zweit nicht.
    let singles = [
        e("https://a.example/ki/"),
        e("https://a.example/ux/"),
        e("https://a.example/blog/a/"),
    ];
    let s = analyze(&singles, &opts());
    assert!(s.languages.is_empty());
    assert_eq!(s.unclustered, 3);
}

#[test]
fn media_and_sitemap_files() {
    let entries = [
        Entry {
            loc: "https://a.example/p/1/",
            sitemap: Some("https://a.example/post-sitemap.xml"),
            images: 3,
            ..Default::default()
        },
        Entry {
            loc: "https://a.example/p/2/",
            sitemap: Some("https://a.example/post-sitemap.xml"),
            videos: 1,
            news: true,
            ..Default::default()
        },
        Entry {
            loc: "https://a.example/shop/x/",
            sitemap: Some("https://a.example/product-sitemap.xml"),
            images: 1,
            ..Default::default()
        },
    ];
    let s = analyze(&entries, &opts());
    assert_eq!(
        s.media,
        Media {
            images: 4,
            videos: 1,
            news: 1,
            urls_with_images: 2
        }
    );
    assert_eq!(
        s.sitemaps
            .iter()
            .map(|f| (f.kind, f.urls))
            .collect::<Vec<_>>(),
        [(SitemapKind::Posts, 2), (SitemapKind::Products, 1)]
    );
}

#[test]
fn lastmod_distribution() {
    let entries = [
        Entry {
            loc: "https://a.example/a/",
            lastmod: Some("2026-11-30T10:00:00+01:00"),
            ..Default::default()
        },
        Entry {
            loc: "https://a.example/b/",
            lastmod: Some("2026-03-01"),
            ..Default::default()
        },
        Entry {
            loc: "https://a.example/c/",
            lastmod: Some("2019-01-01"),
            ..Default::default()
        },
        Entry {
            loc: "https://a.example/d/",
            lastmod: Some("gestern"),
            ..Default::default()
        },
        e("https://a.example/e/"),
    ];
    let without = analyze(&entries, &opts());
    assert_eq!(without.lastmod.dated, 3);
    assert_eq!(without.lastmod.invalid, 1);
    assert_eq!(without.lastmod.newest, Date::new(2026, 11, 30));
    assert_eq!(without.lastmod.oldest, Date::new(2019, 1, 1));
    assert_eq!(
        without.lastmod.per_year.into_iter().collect::<Vec<_>>(),
        [(2019, 1), (2026, 2)]
    );
    assert_eq!(without.lastmod.last_30_days, None);

    let with = analyze(
        &entries,
        &Options {
            today: Date::new(2026, 12, 2),
            ..opts()
        },
    );
    assert_eq!(with.lastmod.last_30_days, Some(1));
    assert_eq!(with.lastmod.last_365_days, Some(2));
}

#[test]
fn sample_spreads_over_clusters_root_first() {
    let entries = [
        e("https://a.example/blog/1/"),
        e("https://a.example/blog/2/"),
        e("https://a.example/blog/3/"),
        e("https://a.example/shop/1/"),
        e("https://a.example/shop/2/"),
        e("https://a.example/about/"),
        e("https://a.example/"),
    ];
    let s = select_sample(&entries, &opts(), 5);
    assert_eq!(s.method, SampleMethod::ClusterSpread);
    assert_eq!(
        s.urls,
        [
            "https://a.example/",
            "https://a.example/blog/1/",
            "https://a.example/shop/1/",
            "https://a.example/about/",
            "https://a.example/blog/2/",
        ]
    );
    // Mehr verlangt als vorhanden: alle, jede einmal.
    let all = select_sample(&entries, &opts(), 100);
    assert_eq!(all.urls.len(), 7);
    assert_eq!(select_sample(&entries, &opts(), 0).urls.len(), 0);
}

#[test]
fn sample_falls_back_to_first_n_without_two_clusters() {
    let entries = [
        e("https://a.example/x/"),
        e("https://a.example/x/"),
        e("https://a.example/y/"),
        e("https://a.example/z/"),
    ];
    let s = select_sample(&entries, &opts(), 2);
    assert_eq!(s.method, SampleMethod::FirstN);
    assert_eq!(s.urls, ["https://a.example/x/", "https://a.example/y/"]);
}

#[test]
fn sitemap_names() {
    use SitemapKind::*;
    for (url, kind) in [
        // WordPress-Kern (make.wordpress.org/core, 2026-12-02)
        (
            "https://make.wordpress.org/core/wp-sitemap-posts-post-1.xml",
            Posts,
        ),
        (
            "https://make.wordpress.org/core/wp-sitemap-posts-page-1.xml",
            Pages,
        ),
        (
            "https://make.wordpress.org/core/wp-sitemap-posts-handbook-1.xml",
            Other,
        ),
        (
            "https://a.example/wp-sitemap-taxonomies-category-1.xml",
            Archives,
        ),
        ("https://a.example/wp-sitemap-users-1.xml", Authors),
        // Yoast (yoast.com/sitemap_index.xml, 2026-12-02)
        ("https://yoast.com/post-sitemap.xml", Posts),
        ("https://yoast.com/post-sitemap2.xml", Posts),
        ("https://yoast.com/page-sitemap.xml", Pages),
        ("https://yoast.com/product-sitemap.xml", Products),
        ("https://yoast.com/post_tag-sitemap.xml", Archives),
        ("https://yoast.com/yoast_employees-sitemap.xml", Other),
        ("https://a.example/category-sitemap.xml", Archives),
        ("https://a.example/product_cat-sitemap.xml", Archives),
        ("https://a.example/author-sitemap.xml", Authors),
        // Jetpack (wordpress.org/news/sitemap.xml, 2026-12-02)
        ("https://wordpress.org/news/sitemap-index-1.xml", Other),
        (
            "https://wordpress.org/news/image-sitemap-index-1.xml",
            Images,
        ),
        ("https://wordpress.org/news/video-sitemap-1.xml", Videos),
        ("https://a.example/news-sitemap.xml", News),
        // Shopify (allbirds.com/sitemap.xml, 2026-12-02)
        (
            "https://www.allbirds.com/sitemap_products_1.xml?from=1&to=2",
            Products,
        ),
        (
            "https://www.allbirds.com/sitemap_pages_1.xml?from=1&to=2",
            Pages,
        ),
        (
            "https://www.allbirds.com/sitemap_collections_2.xml?from=1&to=2",
            Archives,
        ),
        ("https://www.allbirds.com/sitemap_blogs_1.xml", Archives),
        ("https://www.allbirds.com/sitemap_articles_1.xml", Posts),
        (
            "https://www.allbirds.com/sitemap_metaobject_pages_1.xml",
            Pages,
        ),
        (
            "https://www.allbirds.com/sitemap_agentic_discovery.xml",
            Other,
        ),
        // Generisch (casoon.de, Astro)
        ("https://www.casoon.de/sitemap.xml", Other),
        ("https://a.example/sitemap-0.xml.gz", Other),
        ("https://a.example/post-sitemap.xml.gz", Posts),
    ] {
        assert_eq!(classify_sitemap_name(url), kind, "{url}");
    }
}
