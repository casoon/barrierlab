//! Umfang und Aufbau einer Website aus ihrer Sitemap — ohne eine einzige
//! Seite abzurufen.
//!
//! Eingabe sind die Einträge der Sitemap, die der Host gelesen hat (`<loc>`,
//! `<lastmod>`, die Datei, aus der der Eintrag stammt, und die Zahl der Bild-,
//! Video- und News-Erweiterungen). Das XML liest der Host; hier wird gerechnet.
//!
//! [`analyze`] liefert Gesamtzahl, Bereiche aus den URL-Pfaden, Sprachpräfixe,
//! datierte URLs, die Teil-Sitemaps nach Art, Medienzahlen und die Verteilung
//! von `lastmod`. [`select_sample`] wählt daraus Seiten für eine Untersuchung
//! im Browser, über die Bereiche verteilt.
//!
//! Alles hier ist Struktur, keine Bedeutung: ein Blog wird an datierten Pfaden
//! oder an einer Teil-Sitemap für Beiträge erkannt, nicht am Inhalt. Ein
//! Bereich `/aktuelles/` ohne Datum bleibt ein Bereich wie jeder andere.

mod date;

pub use date::Date;

use std::collections::BTreeMap;

/// Ein Eintrag der Sitemap.
#[derive(Debug, Default, Clone, Copy)]
pub struct Entry<'a> {
    /// `<loc>`, absolut.
    pub loc: &'a str,
    /// `<lastmod>` im W3C-Datumsformat, wie geliefert.
    pub lastmod: Option<&'a str>,
    /// URL der (Teil-)Sitemap, aus der der Eintrag stammt.
    pub sitemap: Option<&'a str>,
    /// Zahl der `<image:image>`-Einträge.
    pub images: u32,
    /// Zahl der `<video:video>`-Einträge.
    pub videos: u32,
    /// Ob der Eintrag einen `<news:news>`-Eintrag trägt.
    pub news: bool,
}

/// Einstellungen für [`analyze`] und [`select_sample`].
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    /// Pfad, unter dem die Website liegt (`/` oder etwa `/core/`). Einträge
    /// außerhalb zählen als [`Structure::outside_base`].
    pub base_path: &'a str,
    /// Ab so vielen URLs bildet ein erstes Pfadsegment einen Bereich.
    pub min_cluster_size: usize,
    /// Bezugsdatum für „in den letzten 30/365 Tagen". Ohne Datum bleiben
    /// diese Zahlen leer.
    pub today: Option<Date>,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            base_path: "/",
            min_cluster_size: 2,
            today: None,
        }
    }
}

/// Schlüssel eines Bereichs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClusterKey {
    /// Erstes Pfadsegment (nach Basis und Sprachpräfix).
    Segment(String),
    /// Das erste Segment ist eine Jahreszahl (`/2024/05/…`): Datums-Permalinks
    /// werden zu einem Bereich zusammengefasst.
    Dated,
}

/// Ein Bereich der Website.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    pub key: ClusterKey,
    pub urls: usize,
    /// Davon URLs mit Datum im Pfad.
    pub dated: usize,
    /// Neuestes `lastmod` im Bereich.
    pub newest: Option<Date>,
}

/// Art einer Teil-Sitemap nach ihrem Dateinamen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SitemapKind {
    Posts,
    Pages,
    Products,
    /// Kategorien, Schlagwörter, Kollektionen, Blog-Übersichten.
    Archives,
    Authors,
    Images,
    Videos,
    News,
    /// Name ohne bekannte Art (eigene Inhaltstypen, generische Namen).
    Other,
}

impl SitemapKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Posts => "posts",
            Self::Pages => "pages",
            Self::Products => "products",
            Self::Archives => "archives",
            Self::Authors => "authors",
            Self::Images => "images",
            Self::Videos => "videos",
            Self::News => "news",
            Self::Other => "other",
        }
    }
}

/// Eine Teil-Sitemap mit der Zahl ihrer Einträge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitemapFile {
    pub url: String,
    pub kind: SitemapKind,
    pub urls: usize,
}

/// Medien laut Sitemap-Erweiterungen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Media {
    pub images: u64,
    pub videos: u64,
    pub news: usize,
    /// URLs mit mindestens einem Bild.
    pub urls_with_images: usize,
}

/// Verteilung von `lastmod`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lastmod {
    /// Einträge mit lesbarem `lastmod`.
    pub dated: usize,
    /// Einträge mit `lastmod`, das kein W3C-Datum ist.
    pub invalid: usize,
    pub newest: Option<Date>,
    pub oldest: Option<Date>,
    /// Einträge je Jahr.
    pub per_year: BTreeMap<i32, usize>,
    /// Nur mit [`Options::today`]: geändert in den letzten 30 Tagen.
    pub last_30_days: Option<usize>,
    /// Nur mit [`Options::today`]: geändert in den letzten 365 Tagen.
    pub last_365_days: Option<usize>,
}

/// Umfang und Aufbau einer Website laut Sitemap.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Structure {
    /// Alle Einträge.
    pub total: usize,
    /// Einträge mit doppelter URL (gleich nach Entfernen von Fragment).
    pub duplicates: usize,
    /// Einträge, die keine absolute http(s)-URL sind.
    pub invalid: usize,
    /// Einträge außerhalb von [`Options::base_path`] oder auf anderem Host
    /// als dem häufigsten.
    pub outside_base: usize,
    /// Ausgewertete Einträge: `total` ohne Doppelte, Ungültige und Fremde.
    pub urls: usize,
    /// Der häufigste Host.
    pub host: Option<String>,
    /// Ob die Startseite der Basis enthalten ist.
    pub has_root: bool,
    /// Bereiche, nach Größe absteigend, dann nach Schlüssel.
    pub clusters: Vec<Cluster>,
    /// URLs, die keinem Bereich angehören (Einzelseiten). Startseite und
    /// Sprach-Startseiten (`/en/`) zählen nicht dazu.
    pub unclustered: usize,
    /// Sprachpräfixe mit Zahl der URLs, nach Code.
    pub languages: BTreeMap<String, usize>,
    /// URLs mit Datum im Pfad.
    pub dated_paths: usize,
    /// Teil-Sitemaps in der Reihenfolge ihres ersten Auftretens.
    pub sitemaps: Vec<SitemapFile>,
    pub media: Media,
    pub lastmod: Lastmod,
}

impl Structure {
    /// Ob sich die URLs in Bereiche gliedern ließen (mindestens zwei).
    pub fn is_clustered(&self) -> bool {
        self.clusters.len() >= 2
    }
}

/// Eine ausgewertete URL.
struct Parsed<'a> {
    entry: &'a Entry<'a>,
    segments: Vec<&'a str>,
}

/// Wertet die Einträge einer Sitemap aus.
pub fn analyze(entries: &[Entry], options: &Options) -> Structure {
    let mut s = Structure {
        total: entries.len(),
        ..Default::default()
    };
    let parsed = parse_all(entries, options, &mut s);
    s.urls = parsed.len();
    s.has_root = parsed.iter().any(|p| p.segments.is_empty());

    let langs = language_prefixes(&parsed);
    let keyed: Vec<(Option<ClusterKey>, &Parsed)> = parsed
        .iter()
        .map(|p| {
            let rest = strip_language(&p.segments, &langs);
            if rest.len() < p.segments.len() {
                *s.languages
                    .entry(p.segments[0].to_ascii_lowercase())
                    .or_default() += 1;
            }
            (rest.first().map(|seg| cluster_key(seg)), p)
        })
        .collect();

    let mut groups: BTreeMap<ClusterKey, Cluster> = BTreeMap::new();
    for (key, p) in &keyed {
        let Some(key) = key else { continue };
        let c = groups.entry(key.clone()).or_insert_with(|| Cluster {
            key: key.clone(),
            urls: 0,
            dated: 0,
            newest: None,
        });
        c.urls += 1;
        if has_date(&p.segments) {
            c.dated += 1;
        }
        if let Some(d) = p.entry.lastmod.and_then(Date::parse_w3c) {
            c.newest = c.newest.max(Some(d));
        }
    }
    let mut clusters: Vec<Cluster> = groups.into_values().collect();
    s.unclustered = clusters
        .iter()
        .filter(|c| c.urls < options.min_cluster_size)
        .map(|c| c.urls)
        .sum();
    clusters.retain(|c| c.urls >= options.min_cluster_size);
    clusters.sort_by(|a, b| b.urls.cmp(&a.urls).then(a.key.cmp(&b.key)));
    s.clusters = clusters;

    s.dated_paths = parsed.iter().filter(|p| has_date(&p.segments)).count();

    for p in &parsed {
        let e = p.entry;
        s.media.images += u64::from(e.images);
        s.media.videos += u64::from(e.videos);
        s.media.news += usize::from(e.news);
        s.media.urls_with_images += usize::from(e.images > 0);
        if let Some(url) = e.sitemap {
            match s.sitemaps.iter_mut().find(|f| f.url == url) {
                Some(f) => f.urls += 1,
                None => s.sitemaps.push(SitemapFile {
                    url: url.to_string(),
                    kind: classify_sitemap_name(url),
                    urls: 1,
                }),
            }
        }
        match e.lastmod.map(|l| (l, Date::parse_w3c(l))) {
            Some((_, Some(d))) => {
                s.lastmod.dated += 1;
                s.lastmod.newest = s.lastmod.newest.max(Some(d));
                s.lastmod.oldest = Some(s.lastmod.oldest.map_or(d, |o| o.min(d)));
                *s.lastmod.per_year.entry(d.year).or_default() += 1;
            }
            Some((_, None)) => s.lastmod.invalid += 1,
            None => {}
        }
    }
    if let Some(today) = options.today {
        let within = |days: i64| {
            parsed
                .iter()
                .filter_map(|p| p.entry.lastmod.and_then(Date::parse_w3c))
                .filter(|d| (0..=days).contains(&d.days_until(today)))
                .count()
        };
        s.lastmod.last_30_days = Some(within(30));
        s.lastmod.last_365_days = Some(within(365));
    }
    s
}

/// Wie eine Stichprobe gewählt wurde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleMethod {
    /// Über die Bereiche verteilt, Startseite zuerst.
    ClusterSpread,
    /// Keine zwei Bereiche erkennbar: die ersten N Einträge der Sitemap.
    FirstN,
}

impl SampleMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClusterSpread => "cluster_spread",
            Self::FirstN => "first_n",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample<'a> {
    pub method: SampleMethod,
    pub urls: Vec<&'a str>,
}

/// Wählt bis zu `n` URLs für eine Untersuchung.
///
/// Mit mindestens zwei Bereichen: die Startseite, dann reihum je eine URL aus
/// jedem Bereich (größter zuerst, innerhalb in Sitemap-Reihenfolge), die
/// Einzelseiten als eigene Gruppe am Ende der Runde. Sonst die ersten `n`
/// ausgewerteten Einträge in Sitemap-Reihenfolge. Doppelte, ungültige und
/// fremde Einträge werden nie gewählt.
pub fn select_sample<'a>(entries: &'a [Entry<'a>], options: &Options, n: usize) -> Sample<'a> {
    let mut scratch = Structure::default();
    let parsed = parse_all(entries, options, &mut scratch);
    let langs = language_prefixes(&parsed);

    let mut sizes: BTreeMap<ClusterKey, usize> = BTreeMap::new();
    let keys: Vec<Option<ClusterKey>> = parsed
        .iter()
        .map(|p| {
            strip_language(&p.segments, &langs)
                .first()
                .map(|seg| cluster_key(seg))
        })
        .collect();
    for k in keys.iter().flatten() {
        *sizes.entry(k.clone()).or_default() += 1;
    }
    let clustered = sizes
        .values()
        .filter(|&&c| c >= options.min_cluster_size)
        .count()
        >= 2;

    if !clustered {
        return Sample {
            method: SampleMethod::FirstN,
            urls: parsed.iter().take(n).map(|p| p.entry.loc).collect(),
        };
    }

    let mut urls: Vec<&'a str> = Vec::with_capacity(n);
    if let Some(root) = parsed.iter().find(|p| p.segments.is_empty()) {
        if n > 0 {
            urls.push(root.entry.loc);
        }
    }
    // Gruppen: Bereiche nach Größe, dann die Einzelseiten.
    let mut order: Vec<(&ClusterKey, usize)> = sizes
        .iter()
        .filter(|(_, c)| **c >= options.min_cluster_size)
        .map(|(k, c)| (k, *c))
        .collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut groups: Vec<Vec<&'a str>> = order
        .iter()
        .map(|(key, _)| {
            parsed
                .iter()
                .zip(&keys)
                .filter(|(_, k)| k.as_ref() == Some(*key))
                .map(|(p, _)| p.entry.loc)
                .collect()
        })
        .collect();
    groups.push(
        parsed
            .iter()
            .zip(&keys)
            .filter(|(p, k)| {
                !p.segments.is_empty()
                    && k.as_ref()
                        .is_none_or(|k| sizes[k] < options.min_cluster_size)
            })
            .map(|(p, _)| p.entry.loc)
            .collect(),
    );
    let mut round = 0;
    while urls.len() < n && groups.iter().any(|g| round < g.len()) {
        for g in &groups {
            if urls.len() == n {
                break;
            }
            if let Some(u) = g.get(round) {
                urls.push(u);
            }
        }
        round += 1;
    }
    Sample {
        method: SampleMethod::ClusterSpread,
        urls,
    }
}

/// Ordnet eine Teil-Sitemap nach ihrem Dateinamen ein. Bekannt sind die
/// Namen des WordPress-Kerns (`wp-sitemap-posts-post-1.xml`), von Yoast und
/// Rank Math (`post-sitemap.xml`, `post_tag-sitemap.xml`), von Jetpack
/// (`image-sitemap-1.xml`) und von Shopify (`sitemap_products_1.xml`).
pub fn classify_sitemap_name(url: &str) -> SitemapKind {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let file = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    let name = file.strip_suffix(".gz").unwrap_or(&file);
    let name = name.strip_suffix(".xml").unwrap_or(name);
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-' || c == '_');

    // WordPress-Kern: wp-sitemap-posts-<typ>, wp-sitemap-taxonomies-<tax>, wp-sitemap-users
    if let Some(rest) = name.strip_prefix("wp-sitemap-posts-") {
        return content_type(rest);
    }
    if name.starts_with("wp-sitemap-taxonomies-") {
        return SitemapKind::Archives;
    }
    if name.starts_with("wp-sitemap-users") {
        return SitemapKind::Authors;
    }
    // Shopify: sitemap_<typ>
    if let Some(rest) = name.strip_prefix("sitemap_") {
        return match rest {
            "products" => SitemapKind::Products,
            "pages" | "metaobject_pages" => SitemapKind::Pages,
            "articles" => SitemapKind::Posts,
            "collections" | "blogs" => SitemapKind::Archives,
            _ => SitemapKind::Other,
        };
    }
    // Jetpack und allgemein: image-/video-/news-sitemap
    for (prefix, kind) in [
        ("image-sitemap", SitemapKind::Images),
        ("video-sitemap", SitemapKind::Videos),
        ("news-sitemap", SitemapKind::News),
    ] {
        if name.starts_with(prefix) {
            return kind;
        }
    }
    // Yoast / Rank Math: <typ>-sitemap
    if let Some(rest) = name.strip_suffix("-sitemap") {
        if rest == "author" {
            return SitemapKind::Authors;
        }
        if rest == "category" || rest.ends_with("_tag") || rest.ends_with("_cat") {
            return SitemapKind::Archives;
        }
        return content_type(rest);
    }
    SitemapKind::Other
}

fn content_type(name: &str) -> SitemapKind {
    match name {
        "post" => SitemapKind::Posts,
        "page" => SitemapKind::Pages,
        "product" => SitemapKind::Products,
        _ => SitemapKind::Other,
    }
}

/// Zerlegt alle Einträge; zählt Ungültige, Doppelte und Fremde in `s`.
fn parse_all<'a>(
    entries: &'a [Entry<'a>],
    options: &Options,
    s: &mut Structure,
) -> Vec<Parsed<'a>> {
    let mut hosts: BTreeMap<String, usize> = BTreeMap::new();
    let mut split: Vec<(&'a Entry<'a>, String, &'a str)> = Vec::new();
    for e in entries {
        let loc = e.loc.trim();
        let http = loc
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
            || loc
                .get(..7)
                .is_some_and(|p| p.eq_ignore_ascii_case("http://"));
        match crate::third_party::split_url(loc).filter(|_| http) {
            Some((host, rest)) => {
                *hosts.entry(host.clone()).or_default() += 1;
                split.push((e, host, rest));
            }
            None => s.invalid += 1,
        }
    }
    s.host = hosts
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(h, _)| h.clone());

    let base: Vec<&str> = options
        .base_path
        .split('/')
        .filter(|x| !x.is_empty())
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (e, host, rest) in split {
        let path = rest.split(['?', '#']).next().unwrap_or("");
        let path_and_query = rest.split('#').next().unwrap_or("");
        if !seen.insert((host.clone(), path_and_query)) {
            s.duplicates += 1;
            continue;
        }
        let segments: Vec<&str> = path.split('/').filter(|x| !x.is_empty()).collect();
        if Some(&host) != s.host.as_ref() || !segments.starts_with(&base) {
            s.outside_base += 1;
            continue;
        }
        out.push(Parsed {
            entry: e,
            segments: segments[base.len()..].to_vec(),
        });
    }
    out
}

/// Sprachpräfixe: ein erstes Segment aus zwei Buchstaben, optional mit
/// Region (`de`, `en-us`), unter dem weitere Seiten liegen. Es zählt nur,
/// wenn zusätzlich die Sprach-Startseite (`/en/`) selbst in der Sitemap steht
/// oder mindestens zwei verschiedene solche Präfixe vorkommen. Ohne diese
/// Bedingungen wäre `/it/` eines IT-Dienstleisters eine Sprache, und ohne
/// Unterseiten die Einzelseite `/ki/` auf casoon.de (Kikuyu).
fn language_prefixes(parsed: &[Parsed]) -> Vec<String> {
    // Code → (Startseite vorhanden, Unterseiten vorhanden)
    let mut codes: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for p in parsed {
        if let Some(first) = p.segments.first().filter(|s| is_language_segment(s)) {
            let (home, children) = codes.entry(first.to_ascii_lowercase()).or_default();
            *home |= p.segments.len() == 1;
            *children |= p.segments.len() > 1;
        }
    }
    codes.retain(|_, (_, children)| *children);
    let several = codes.len() >= 2;
    codes
        .into_iter()
        .filter(|(_, (home, _))| several || *home)
        .map(|(c, _)| c)
        .collect()
}

fn is_language_segment(seg: &str) -> bool {
    let mut parts = seg.split('-');
    let lang = parts.next().unwrap_or("");
    let region = parts.next();
    parts.next().is_none()
        && lang.len() == 2
        && lang.bytes().all(|b| b.is_ascii_alphabetic())
        && region.is_none_or(|r| r.len() == 2 && r.bytes().all(|b| b.is_ascii_alphabetic()))
}

fn strip_language<'s, 'a>(segments: &'s [&'a str], langs: &[String]) -> &'s [&'a str] {
    match segments.first() {
        Some(first) if langs.iter().any(|l| l.eq_ignore_ascii_case(first)) => &segments[1..],
        _ => segments,
    }
}

fn cluster_key(segment: &str) -> ClusterKey {
    if is_year(segment) {
        ClusterKey::Dated
    } else {
        ClusterKey::Segment(segment.to_string())
    }
}

fn is_year(seg: &str) -> bool {
    seg.len() == 4
        && seg.bytes().all(|b| b.is_ascii_digit())
        && (1990..=2100).contains(&seg.parse::<i32>().unwrap_or(0))
}

/// Datum im Pfad: ein Jahr, gefolgt von einem Monat (`/2024/05/`), oder ein
/// Segment, das mit `JJJJ-MM-TT` beginnt.
fn has_date(segments: &[&str]) -> bool {
    segments.windows(2).any(|w| {
        is_year(w[0])
            && (1..=2).contains(&w[1].len())
            && w[1].parse::<u32>().is_ok_and(|m| (1..=12).contains(&m))
    }) || segments.iter().any(|s| {
        s.get(..10).and_then(Date::parse_w3c).is_some() && s.as_bytes().get(4) == Some(&b'-')
    })
}

#[cfg(test)]
mod tests;
