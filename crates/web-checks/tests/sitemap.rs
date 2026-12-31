//! Cases of the sitemap parser, including the test inputs of both hosts
//! (astro-post-audit, auditmysite).
#![cfg(feature = "sitemap")]

use web_checks::sitemap::{Entry, Error, Kind, Sitemap, parse};

fn locs(xml: &str) -> Vec<String> {
    parse(xml)
        .expect("a sitemap")
        .entries
        .into_iter()
        .map(|e| e.loc)
        .collect()
}

fn entry(loc: &str) -> Entry {
    Entry {
        loc: loc.to_string(),
        ..Entry::default()
    }
}

#[test]
fn url_entries_carry_lastmod_and_extension_counts() {
    let xml = r#"<?xml version="1.0"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"
        xmlns:image="http://www.google.com/schemas/sitemap-image/1.1"
        xmlns:v="http://www.google.com/schemas/sitemap-video/1.1">
  <url><loc>https://x.test/a/</loc><lastmod> 2026-11-02 </lastmod>
    <image:image><image:loc>https://x.test/1.jpg</image:loc></image:image>
    <image:image><image:loc>https://x.test/2.jpg</image:loc></image:image>
    <v:video><v:content_loc>https://x.test/v.mp4</v:content_loc></v:video>
  </url>
  <url>
    <loc><![CDATA[https://x.test/b/]]></loc>
    <news:news xmlns:news="http://www.google.com/schemas/sitemap-news/0.9"><news:title>t</news:title></news:news>
  </url>
  <url><lastmod>2026-01-01</lastmod></url>
</urlset>"#;
    assert_eq!(
        parse(xml),
        Ok(Sitemap {
            kind: Kind::UrlSet,
            entries: vec![
                Entry {
                    lastmod: Some("2026-11-02".to_string()),
                    images: 2,
                    videos: 1,
                    ..entry("https://x.test/a/")
                },
                Entry {
                    news: 1,
                    ..entry("https://x.test/b/")
                },
            ],
        })
    );
}

#[test]
fn undeclared_prefixes_are_accepted() {
    let xml = "<urlset><url><loc>https://x.test/</loc>\
               <image:image><image:loc>https://x.test/1.jpg</image:loc></image:image></url></urlset>";
    let map = parse(xml).unwrap();
    assert_eq!(map.entries[0].loc, "https://x.test/");
    assert_eq!(map.entries[0].images, 1);
}

#[test]
fn a_prefixed_root_sets_the_prefix_of_the_protocol_elements() {
    let xml = r#"<sm:urlset xmlns:sm="http://www.sitemaps.org/schemas/sitemap/0.9">
  <sm:url><sm:loc>https://x.test/</sm:loc><image:image/></sm:url>
</sm:urlset>"#;
    let map = parse(xml).unwrap();
    assert_eq!(map.entries[0].loc, "https://x.test/");
    assert_eq!(map.entries[0].images, 1);
}

#[test]
fn entities_and_character_references_are_resolved() {
    let xml = "<urlset><url><loc>\n  https://x.test/gone/?a=1&amp;b=&#50;&#x33;&nbsp;\n</loc>\
               </url></urlset>";
    assert_eq!(locs(xml), ["https://x.test/gone/?a=1&b=23&nbsp;"]);
}

#[test]
fn an_index_lists_child_sitemaps_in_order_with_duplicates() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
  <sitemap><loc>https://example.com/sitemap1.xml</loc><lastmod>2026-12-01</lastmod></sitemap>
  <sitemap><loc>https://example.com/sitemap2.xml</loc></sitemap>
  <sitemap><loc>https://example.com/sitemap1.xml</loc></sitemap>
</sitemapindex>"#;
    let map = parse(xml).unwrap();
    assert_eq!(map.kind, Kind::Index);
    assert_eq!(map.entries[0].lastmod.as_deref(), Some("2026-12-01"));
    assert_eq!(
        locs(xml),
        [
            "https://example.com/sitemap1.xml",
            "https://example.com/sitemap2.xml",
            "https://example.com/sitemap1.xml",
        ]
    );
}

#[test]
fn inline_documents_without_declaration() {
    let xml = "<urlset><url><loc>https://example.com/a</loc></url>\
               <url><loc>https://example.com/b</loc></url></urlset>";
    assert_eq!(
        locs(xml),
        ["https://example.com/a", "https://example.com/b"]
    );
}

#[test]
fn bare_locs_are_read_only_without_url_elements() {
    let bare = "<urlset><loc>https://x.test/</loc></urlset>";
    assert_eq!(parse(bare).unwrap().entries, [entry("https://x.test/")]);

    let mixed =
        "<urlset><loc>https://x.test/bare</loc><url><loc>https://x.test/u</loc></url></urlset>";
    assert_eq!(locs(mixed), ["https://x.test/u"]);

    let index = "<sitemapindex><loc>https://x.test/s.xml</loc></sitemapindex>";
    assert_eq!(locs(index), ["https://x.test/s.xml"]);
}

#[test]
fn an_empty_url_set_is_no_error() {
    for xml in [
        r#"<?xml version="1.0"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"></urlset>"#,
        "<urlset/>",
        "<urlset><url><loc> </loc></url></urlset>",
    ] {
        assert_eq!(locs(xml), Vec::<String>::new(), "{xml}");
    }
}

#[test]
fn an_index_without_entries_is_an_error() {
    for xml in [
        r#"<?xml version="1.0"?><sitemapindex></sitemapindex>"#,
        "<sitemapindex/>",
    ] {
        assert_eq!(parse(xml), Err(Error::EmptyIndex), "{xml}");
    }
}

#[test]
fn an_html_page_is_not_a_sitemap() {
    for xml in [
        "<!DOCTYPE html><html><body><h1>404 Not Found</h1></body></html>",
        "<!doctype html>\n<html lang=en><head><meta charset=utf-8><br></html>",
    ] {
        assert_eq!(
            parse(xml),
            Err(Error::NotASitemap {
                root: Some("html".to_string())
            }),
            "{xml}"
        );
    }
    for xml in ["", "404 Not Found"] {
        assert_eq!(parse(xml), Err(Error::NotASitemap { root: None }), "{xml}");
    }
}

#[test]
fn truncated_input_is_reported() {
    for xml in [
        // The input of astro-post-audit's `sitemap_parse_error_reported`.
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset><url><loc>https://example.com/</loc></url"#,
        // Cut between elements and inside text: no syntax error of the reader.
        "<urlset><url><loc>https://example.com/</loc></url>",
        "<urlset><url><loc>https://exam",
        "<urlset><!-- cut",
        "<urlset><url><loc><![CDATA[https://",
    ] {
        assert_eq!(parse(xml), Err(Error::Truncated), "{xml}");
    }
}

#[test]
fn malformed_xml_is_reported() {
    for xml in [
        "<urlset><url><loc>https://x.test/</url></urlset>",
        "<urlset><url><loc>https://x.test/?a=1&b=2</loc></url></urlset>",
        "<?xml version=\"1.0\"?><urlset><!foo><url><loc>https://x.test/</loc></url></urlset>",
        "<urlset><!foo><url><loc>https://x.test/</loc></url></urlset>",
        "<urlset><!foo>",
    ] {
        assert!(
            matches!(parse(xml), Err(Error::Malformed { .. })),
            "{xml}: {:?}",
            parse(xml)
        );
    }
}

#[test]
fn every_truncation_point_with_and_without_bom_is_reported_as_truncated() {
    let base = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<!-- comment -->",
        "<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">",
        "<url><loc>https://example.com/?a=1&amp;b=&#50;&#x33;&uuml;</loc>",
        "<lastmod>2026-12-31</lastmod></url>",
        "<url><loc><![CDATA[https://example.com/ü]]></loc></url>",
        "</urlset>"
    );
    assert!(parse(base).is_ok());

    let with_bom = format!("\u{feff}{base}");
    assert!(parse(&with_bom).is_ok());

    for (label, doc) in [("no_bom", base), ("with_bom", with_bom.as_str())] {
        let root_start = doc.find("<urlset").unwrap();
        for (byte_idx, _) in doc.char_indices() {
            if byte_idx == 0 {
                continue;
            }
            let prefix = &doc[..byte_idx];
            let res = parse(prefix);
            if byte_idx > root_start {
                assert_eq!(
                    res,
                    Err(Error::Truncated),
                    "{label}: cut at byte {byte_idx} ({prefix:?})"
                );
            } else {
                // Before `<urlset`, a complete declaration/comment with no root
                // is `NotASitemap { root: None }`; a cut inside markup is `Truncated`.
                assert!(
                    matches!(
                        res,
                        Err(Error::Truncated | Error::NotASitemap { root: None })
                    ),
                    "{label}: unexpected error before root at byte {byte_idx} ({prefix:?}): {res:?}"
                );
            }
        }
    }
}

#[test]
fn what_follows_the_root_is_ignored() {
    let xml = "\u{feff}<?xml version=\"1.0\"?><urlset><url><loc>https://x.test/</loc></url></urlset>\n<script></b>";
    assert_eq!(locs(xml), ["https://x.test/"]);
}
