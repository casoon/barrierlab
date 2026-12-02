//! Die Liste der Techniken. Jeder Fingerabdruck nennt seinen Beleg; einer ohne
//! Beleg lässt `tests` scheitern. Die Beobachtungen sind in
//! `tests/fixtures/tech_observations.json` festgehalten und laufen dort als
//! Korpus.
//!
//! Aufnahme: nur Fingerabdrücke, die an einer echten Seite gesehen wurden.
//! Lücken sind besser als geratene Treffer.

use super::{Category as C, Fingerprint, Pattern as P, SiteKind as K, Strength as S, Technology};

/// Stand der Liste (Datum der letzten Änderung). Hosts nennen ihn im Bericht.
pub const RULESET_VERSION: &str = "2026-12-02";

const fn strong(pattern: P, source: &'static str) -> Fingerprint {
    Fingerprint {
        pattern,
        strength: S::Strong,
        source,
    }
}

const fn weak(pattern: P, source: &'static str) -> Fingerprint {
    Fingerprint {
        pattern,
        strength: S::Weak,
        source,
    }
}

const WORDPRESS_ORG: &str = "https://wordpress.org/ (2026-12-02)";
const WOOCOMMERCE_COM: &str = "https://woocommerce.com/ (2026-12-02)";
const DRUPAL_DE: &str = "https://www.drupal.de/ (2026-12-02)";
const UNICEF_ORG: &str = "https://www.unicef.org/ (2026-12-02)";
const JOOMLA_ORG: &str = "https://www.joomla.org/ (2026-12-02)";
const TYPO3_ORG: &str = "https://typo3.org/ (2026-12-02)";
const BLOG_GHOST_ORG: &str = "https://blog.ghost.org/ (2026-12-02)";
const ALLBIRDS_COM: &str = "https://www.allbirds.com/ (2026-12-02)";
const WIX_COM: &str = "https://www.wix.com/ (2026-12-02)";
const SQUARESPACE_COM: &str = "https://www.squarespace.com/ (2026-12-02)";
const WEBFLOW_COM: &str = "https://webflow.com/ (2026-12-02)";
const CASOON_DE: &str = "https://www.casoon.de/ (2026-12-02)";
const ASTRO_BUILD: &str = "https://astro.build/ (2026-12-02)";
const GHOST_ORG: &str = "https://ghost.org/ (2026-12-02)";
const JEKYLLRB_COM: &str = "https://jekyllrb.com/ (2026-12-02)";
const GATSBYJS_COM: &str = "https://www.gatsbyjs.com/ (2026-12-02)";
const VERCEL_COM: &str = "https://vercel.com/ (2026-12-02)";
const NUXT_COM: &str = "https://nuxt.com/ (2026-12-02)";
const GOHUGO_IO: &str = "https://gohugo.io/ (2026-12-02)";
const TESLA_COM: &str = "https://www.tesla.com/ (2026-12-02)";

pub static TECHNOLOGIES: &[Technology] = &[
    // ── CMS ──────────────────────────────────────────────────────────────
    Technology {
        id: "wordpress",
        name: "WordPress",
        category: C::Cms,
        site_kind: Some(K::ContentManagement),
        fingerprints: &[
            strong(P::Generator("WordPress"), WORDPRESS_ORG),
            strong(
                P::HeaderContains("link", "rel=\"https://api.w.org/\""),
                WORDPRESS_ORG,
            ),
            weak(P::AssetPath("/wp-content/"), WORDPRESS_ORG),
            weak(P::AssetPath("/wp-includes/"), WORDPRESS_ORG),
        ],
    },
    Technology {
        id: "drupal",
        name: "Drupal",
        category: C::Cms,
        site_kind: Some(K::ContentManagement),
        fingerprints: &[
            strong(P::Generator("Drupal"), DRUPAL_DE),
            strong(P::HeaderPresent("x-drupal-cache"), DRUPAL_DE),
            strong(P::HeaderPresent("x-drupal-dynamic-cache"), UNICEF_ORG),
            weak(P::AssetPath("/sites/default/files/"), UNICEF_ORG),
        ],
    },
    Technology {
        id: "joomla",
        name: "Joomla",
        category: C::Cms,
        site_kind: Some(K::ContentManagement),
        fingerprints: &[
            strong(P::Generator("Joomla"), JOOMLA_ORG),
            weak(P::AssetPath("/media/system/js/"), JOOMLA_ORG),
            weak(P::AssetPath("/media/templates/site/"), JOOMLA_ORG),
        ],
    },
    Technology {
        id: "typo3",
        name: "TYPO3",
        category: C::Cms,
        site_kind: Some(K::ContentManagement),
        fingerprints: &[
            strong(P::Generator("TYPO3"), TYPO3_ORG),
            weak(P::AssetPath("/typo3temp/"), TYPO3_ORG),
        ],
    },
    Technology {
        id: "ghost",
        name: "Ghost",
        category: C::Cms,
        site_kind: Some(K::ContentManagement),
        fingerprints: &[
            strong(P::Generator("Ghost"), BLOG_GHOST_ORG),
            weak(P::HeaderPresent("ghost-fastly"), BLOG_GHOST_ORG),
            weak(P::AssetPath("/assets/built/"), BLOG_GHOST_ORG),
        ],
    },
    // ── Website-Baukästen ────────────────────────────────────────────────
    Technology {
        id: "wix",
        name: "Wix",
        category: C::SiteBuilder,
        site_kind: Some(K::SiteBuilder),
        fingerprints: &[
            strong(P::Generator("Wix.com"), WIX_COM),
            strong(P::HeaderPresent("x-wix-request-id"), WIX_COM),
            weak(P::AssetHost("parastorage.com"), WIX_COM),
        ],
    },
    Technology {
        id: "squarespace",
        name: "Squarespace",
        category: C::SiteBuilder,
        site_kind: Some(K::SiteBuilder),
        fingerprints: &[
            strong(P::HeaderToken("server", "Squarespace"), SQUARESPACE_COM),
            weak(P::AssetHost("static1.squarespace.com"), SQUARESPACE_COM),
        ],
    },
    Technology {
        id: "webflow",
        name: "Webflow",
        category: C::SiteBuilder,
        site_kind: Some(K::SiteBuilder),
        fingerprints: &[
            strong(P::Generator("Webflow"), WEBFLOW_COM),
            weak(P::AssetHost("website-files.com"), WEBFLOW_COM),
        ],
    },
    // ── Static-Site-Generatoren ──────────────────────────────────────────
    Technology {
        id: "astro",
        name: "Astro",
        category: C::StaticSiteGenerator,
        site_kind: Some(K::StaticallyGenerated),
        fingerprints: &[
            strong(P::Generator("Astro"), CASOON_DE),
            weak(P::AssetPath("/_astro/"), ASTRO_BUILD),
        ],
    },
    Technology {
        id: "hugo",
        name: "Hugo",
        category: C::StaticSiteGenerator,
        site_kind: Some(K::StaticallyGenerated),
        fingerprints: &[strong(P::Generator("Hugo"), GHOST_ORG)],
    },
    Technology {
        id: "jekyll",
        name: "Jekyll",
        category: C::StaticSiteGenerator,
        site_kind: Some(K::StaticallyGenerated),
        fingerprints: &[strong(P::Generator("Jekyll"), JEKYLLRB_COM)],
    },
    Technology {
        id: "gatsby",
        name: "Gatsby",
        category: C::StaticSiteGenerator,
        site_kind: Some(K::StaticallyGenerated),
        fingerprints: &[
            strong(P::Generator("Gatsby"), GATSBYJS_COM),
            weak(P::AssetPath("/webpack-runtime-"), GATSBYJS_COM),
        ],
    },
    // ── Frameworks ───────────────────────────────────────────────────────
    Technology {
        id: "nextjs",
        name: "Next.js",
        category: C::Framework,
        site_kind: Some(K::ApplicationFramework),
        fingerprints: &[
            strong(P::HeaderToken("x-powered-by", "Next.js"), VERCEL_COM),
            weak(P::AssetPath("/_next/static/"), VERCEL_COM),
        ],
    },
    Technology {
        id: "nuxt",
        name: "Nuxt",
        category: C::Framework,
        site_kind: Some(K::ApplicationFramework),
        fingerprints: &[
            strong(P::HeaderToken("x-powered-by", "Nuxt"), NUXT_COM),
            weak(P::AssetPath("/_nuxt/"), NUXT_COM),
        ],
    },
    // ── Shop ─────────────────────────────────────────────────────────────
    Technology {
        id: "shopify",
        name: "Shopify",
        category: C::Ecommerce,
        site_kind: Some(K::HostedShop),
        fingerprints: &[
            strong(P::HeaderToken("powered-by", "Shopify"), ALLBIRDS_COM),
            weak(P::AssetHost("cdn.shopify.com"), ALLBIRDS_COM),
            weak(P::AssetPath("/cdn/shop/"), ALLBIRDS_COM),
        ],
    },
    Technology {
        id: "woocommerce",
        name: "WooCommerce",
        category: C::Ecommerce,
        site_kind: None,
        fingerprints: &[
            strong(P::Generator("WooCommerce"), WOOCOMMERCE_COM),
            strong(
                P::AssetPath("/wp-content/plugins/woocommerce/"),
                WOOCOMMERCE_COM,
            ),
        ],
    },
    // ── Hosting ──────────────────────────────────────────────────────────
    Technology {
        id: "vercel",
        name: "Vercel",
        category: C::Hosting,
        site_kind: None,
        fingerprints: &[
            strong(P::HeaderPresent("x-vercel-id"), VERCEL_COM),
            strong(P::HeaderToken("server", "Vercel"), NUXT_COM),
        ],
    },
    Technology {
        id: "netlify",
        name: "Netlify",
        category: C::Hosting,
        site_kind: None,
        fingerprints: &[
            strong(P::HeaderPresent("x-nf-request-id"), GOHUGO_IO),
            strong(P::HeaderToken("server", "Netlify"), GOHUGO_IO),
        ],
    },
    Technology {
        id: "github-pages",
        name: "GitHub Pages",
        category: C::Hosting,
        site_kind: None,
        fingerprints: &[
            strong(P::HeaderToken("server", "GitHub.com"), JEKYLLRB_COM),
            weak(P::HeaderPresent("x-github-request-id"), JEKYLLRB_COM),
        ],
    },
    // ── CDN ──────────────────────────────────────────────────────────────
    Technology {
        id: "cloudflare",
        name: "Cloudflare",
        category: C::Cdn,
        site_kind: None,
        fingerprints: &[
            strong(P::HeaderPresent("cf-ray"), CASOON_DE),
            strong(P::HeaderToken("server", "cloudflare"), CASOON_DE),
        ],
    },
    Technology {
        id: "fastly",
        name: "Fastly",
        category: C::Cdn,
        site_kind: None,
        fingerprints: &[strong(
            P::HeaderPresent("x-fastly-request-id"),
            JEKYLLRB_COM,
        )],
    },
    Technology {
        id: "akamai",
        name: "Akamai",
        category: C::Cdn,
        site_kind: None,
        fingerprints: &[strong(P::HeaderToken("server", "AkamaiGHost"), TESLA_COM)],
    },
    // ── Webserver ────────────────────────────────────────────────────────
    Technology {
        id: "nginx",
        name: "nginx",
        category: C::Server,
        site_kind: None,
        fingerprints: &[strong(P::HeaderToken("server", "nginx"), WORDPRESS_ORG)],
    },
    Technology {
        id: "apache",
        name: "Apache HTTP Server",
        category: C::Server,
        site_kind: None,
        fingerprints: &[strong(P::HeaderToken("server", "Apache"), TYPO3_ORG)],
    },
];
