//! Technik einer Website erkennen: CMS, Website-Baukasten, Generator,
//! Framework, Shop, Hosting, CDN und Webserver — aus dem, was eine Seite
//! ohnehin mitbringt.
//!
//! Eingabe sind drei Signalquellen, die ein Host ohne Browser erheben kann:
//! die Werte von `<meta name="generator">`, die URLs eingebundener Skripte,
//! Stylesheets und Links, und die Antwort-Header des Dokuments. Was nur im
//! laufenden Browser sichtbar ist (JS-Globals wie `window.__NEXT_DATA__`),
//! bleibt beim Host.
//!
//! Wie bei [`third_party`](crate::third_party) gilt: Daten, kein Urteil. Ein
//! unbekannter Stack liefert keine Erkennung, nie eine Vermutung. Ob eine
//! Website „statisch" ist, lässt sich nur über einen Generator belegen; ein
//! stark gecachtes CMS ohne Fingerabdruck sieht von außen genauso aus. Deshalb
//! trägt jede Erkennung eine [`Confidence`], und [`summarize`] liefert ohne
//! Erkennung keine Einordnung statt „statisch".
//!
//! # Stärke der Fingerabdrücke
//!
//! Ein [`Strength::Strong`]-Fingerabdruck nennt die Technik selbst (Generator,
//! eigener Header). Ein [`Strength::Weak`]-Fingerabdruck ist eine Konvention,
//! die auch anders entstehen kann (ein Pfad wie `/sites/default/files/`). Eine
//! Erkennung ist [`Confidence::High`], wenn ein starker oder mindestens zwei
//! verschiedene schwache Fingerabdrücke treffen, sonst [`Confidence::Medium`].

mod data;

use std::collections::BTreeSet;

pub use data::{RULESET_VERSION, TECHNOLOGIES};

/// Wozu eine Technik dient.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    /// Selbst betriebenes Content-Management-System.
    Cms,
    /// Gehosteter Website-Baukasten (Pflege im Editor des Anbieters).
    SiteBuilder,
    /// Erzeugt die Seiten vorab als Dateien.
    StaticSiteGenerator,
    /// Anwendungs-Framework; Auslieferung statisch oder serverseitig.
    Framework,
    /// Shop-System oder Shop-Erweiterung.
    Ecommerce,
    /// Hosting-Plattform.
    Hosting,
    Cdn,
    /// Webserver-Software.
    Server,
}

impl Category {
    /// Stabile Kennung für JSON und Tests.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cms => "cms",
            Self::SiteBuilder => "site_builder",
            Self::StaticSiteGenerator => "static_site_generator",
            Self::Framework => "framework",
            Self::Ecommerce => "ecommerce",
            Self::Hosting => "hosting",
            Self::Cdn => "cdn",
            Self::Server => "server",
        }
    }
}

/// Wie eine Website gepflegt und erzeugt wird. Nur Techniken, die das
/// bestimmen, tragen eine Art; Hosting, CDN, Server und Shop-Erweiterungen
/// nicht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SiteKind {
    /// Inhalte werden in einem selbst betriebenen CMS gepflegt.
    ContentManagement,
    /// Inhalte werden im Editor eines gehosteten Baukastens gepflegt.
    SiteBuilder,
    /// Gehosteter Shop.
    HostedShop,
    /// Seiten werden vorab als Dateien erzeugt.
    StaticallyGenerated,
    /// Anwendungs-Framework; ob statisch oder serverseitig, zeigt die Seite nicht.
    ApplicationFramework,
}

impl SiteKind {
    /// Stabile Kennung für JSON und Tests.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ContentManagement => "content_management",
            Self::SiteBuilder => "site_builder",
            Self::HostedShop => "hosted_shop",
            Self::StaticallyGenerated => "statically_generated",
            Self::ApplicationFramework => "application_framework",
        }
    }
}

/// Wie sicher eine Erkennung oder Einordnung ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Wie viel ein Fingerabdruck allein belegt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// Nennt die Technik selbst.
    Strong,
    /// Konvention, die auch anders entstehen kann.
    Weak,
}

/// Woran ein Fingerabdruck erkannt wird.
#[derive(Debug)]
pub enum Pattern {
    /// Ein Generator-Wert beginnt mit diesem Text (ohne Rücksicht auf
    /// Groß-/Kleinschreibung). Eine folgende Versionsnummer wird übernommen.
    Generator(&'static str),
    /// Der Pfad einer Asset-URL enthält diesen Text.
    AssetPath(&'static str),
    /// Der Host einer Asset-URL ist diese Domain oder eine Subdomain davon.
    AssetHost(&'static str),
    /// Der Header ist vorhanden.
    HeaderPresent(&'static str),
    /// Ein durch Komma getrenntes Element des Headers beginnt mit diesem Text
    /// (ohne Rücksicht auf Groß-/Kleinschreibung).
    HeaderToken(&'static str, &'static str),
    /// Der Header-Wert enthält diesen Text (ohne Rücksicht auf Groß-/Kleinschreibung).
    HeaderContains(&'static str, &'static str),
}

/// Aus welcher Signalquelle ein Treffer stammt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignalSource {
    Generator,
    AssetUrl,
    Header,
}

impl Pattern {
    pub fn source(&self) -> SignalSource {
        match self {
            Self::Generator(_) => SignalSource::Generator,
            Self::AssetPath(_) | Self::AssetHost(_) => SignalSource::AssetUrl,
            Self::HeaderPresent(_) | Self::HeaderToken(..) | Self::HeaderContains(..) => {
                SignalSource::Header
            }
        }
    }
}

#[derive(Debug)]
pub struct Fingerprint {
    pub pattern: Pattern,
    pub strength: Strength,
    /// Beleg: beobachtete Seite mit Datum oder Dokumentation des Herstellers.
    pub source: &'static str,
}

#[derive(Debug)]
pub struct Technology {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    /// Art der Website, wenn diese Technik sie bestimmt.
    pub site_kind: Option<SiteKind>,
    pub fingerprints: &'static [Fingerprint],
}

/// Was eine Seite an Signalen mitbringt. Der Host erhebt, dieses Modul rechnet.
#[derive(Debug, Default, Clone, Copy)]
pub struct PageSignals<'a> {
    /// Inhalte aller `<meta name="generator">` der Seite. Der Header
    /// `X-Generator` wird zusätzlich aus `headers` gelesen.
    pub generators: &'a [&'a str],
    /// URLs eingebundener Skripte, Stylesheets, Bilder und Links, absolut,
    /// schemarelativ oder wurzelrelativ.
    pub asset_urls: &'a [&'a str],
    /// Antwort-Header des Dokuments als Name und Wert; ein mehrfach
    /// gesendeter Header steht mehrfach da.
    pub headers: &'a [(&'a str, &'a str)],
}

/// Ein getroffener Fingerabdruck mit dem Eingabewert, der ihn ausgelöst hat.
#[derive(Debug, Clone)]
pub struct Evidence {
    pub fingerprint: &'static Fingerprint,
    /// Der Generator-Wert, die URL oder `name: wert` des Headers.
    pub input: String,
}

/// Eine auf einer Seite erkannte Technik.
#[derive(Debug, Clone)]
pub struct Detection {
    pub technology: &'static Technology,
    /// Version aus dem Generator-Wert, wenn sie dort steht.
    pub version: Option<String>,
    pub confidence: Confidence,
    pub evidence: Vec<Evidence>,
}

/// Erkennt die Techniken einer Seite, in der Reihenfolge von [`TECHNOLOGIES`].
pub fn detect(signals: &PageSignals) -> Vec<Detection> {
    let mut generators: Vec<&str> = signals.generators.iter().map(|g| g.trim()).collect();
    generators.extend(
        signals
            .headers
            .iter()
            .filter(|(n, _)| n.trim().eq_ignore_ascii_case("x-generator"))
            .map(|(_, v)| v.trim()),
    );

    TECHNOLOGIES
        .iter()
        .filter_map(|technology| {
            let mut version = None;
            let evidence: Vec<Evidence> = technology
                .fingerprints
                .iter()
                .filter_map(|fp| {
                    let input = match &fp.pattern {
                        Pattern::Generator(prefix) => {
                            let g = generators.iter().find(|g| starts_with_ci(g, prefix))?;
                            if version.is_none() {
                                version = version_after(g, prefix.len());
                            }
                            g.to_string()
                        }
                        Pattern::AssetPath(needle) => signals
                            .asset_urls
                            .iter()
                            .find(|u| path_of(u).is_some_and(|p| p.contains(needle)))?
                            .to_string(),
                        Pattern::AssetHost(domain) => signals
                            .asset_urls
                            .iter()
                            .find(|u| {
                                crate::third_party::host_of(u).is_some_and(|h| host_in(&h, domain))
                            })?
                            .to_string(),
                        Pattern::HeaderPresent(name) => header(signals, name, |_| true)?,
                        Pattern::HeaderToken(name, token) => header(signals, name, |v| {
                            v.split(',').any(|t| starts_with_ci(t.trim(), token))
                        })?,
                        Pattern::HeaderContains(name, needle) => header(signals, name, |v| {
                            v.to_ascii_lowercase()
                                .contains(&needle.to_ascii_lowercase())
                        })?,
                    };
                    Some(Evidence {
                        fingerprint: fp,
                        input,
                    })
                })
                .collect();
            if evidence.is_empty() {
                return None;
            }
            let strong = evidence
                .iter()
                .any(|e| e.fingerprint.strength == Strength::Strong);
            let confidence = if strong || evidence.len() >= 2 {
                Confidence::High
            } else {
                Confidence::Medium
            };
            Some(Detection {
                technology,
                version,
                confidence,
                evidence,
            })
        })
        .collect()
}

/// Eine Technik über alle untersuchten Seiten.
#[derive(Debug, Clone)]
pub struct SiteTechnology {
    pub technology: &'static Technology,
    /// Auf wie vielen Seiten sie erkannt wurde.
    pub pages: usize,
    /// Höchste Sicherheit über alle Seiten.
    pub confidence: Confidence,
    /// Alle gesehenen Versionen.
    pub versions: BTreeSet<String>,
}

/// Einordnung der Website nach ihrer Art.
#[derive(Debug, Clone)]
pub struct Classification {
    pub kind: SiteKind,
    /// Die Technik, aus der die Art folgt.
    pub technology: &'static Technology,
    /// [`Confidence::Low`], wenn die Technik auf weniger als der Hälfte der
    /// Seiten erkannt wurde; sonst die Sicherheit der Technik.
    pub confidence: Confidence,
}

/// Der Stack einer Website aus den Erkennungen mehrerer Seiten.
#[derive(Debug, Clone)]
pub struct SiteStack {
    /// Zahl der untersuchten Seiten.
    pub pages: usize,
    /// Nach Kategorie, dann nach Seitenzahl absteigend, dann nach Kennung.
    pub technologies: Vec<SiteTechnology>,
    /// `None`, wenn keine Technik die Art bestimmt — das heißt „nicht
    /// erkennbar", nicht „statisch".
    pub classification: Option<Classification>,
}

/// Fasst die Erkennungen mehrerer Seiten (je Seite das Ergebnis von
/// [`detect`]) zu einem Stack zusammen.
///
/// Bestimmen mehrere Techniken die Art (etwa ein Framework vor einem
/// Headless-CMS), gewinnt die auf mehr Seiten erkannte, dann die sicherere,
/// dann die Reihenfolge von [`SiteKind`].
pub fn summarize(pages: &[Vec<Detection>]) -> SiteStack {
    let mut technologies: Vec<SiteTechnology> = Vec::new();
    for page in pages {
        let mut seen = BTreeSet::new();
        for d in page {
            if !seen.insert(d.technology.id) {
                continue;
            }
            let entry = match technologies
                .iter_mut()
                .find(|t| t.technology.id == d.technology.id)
            {
                Some(t) => t,
                None => {
                    technologies.push(SiteTechnology {
                        technology: d.technology,
                        pages: 0,
                        confidence: d.confidence,
                        versions: BTreeSet::new(),
                    });
                    technologies.last_mut().expect("eben eingefügt")
                }
            };
            entry.pages += 1;
            entry.confidence = entry.confidence.max(d.confidence);
            entry.versions.extend(d.version.iter().cloned());
        }
    }
    technologies.sort_by(|a, b| {
        a.technology
            .category
            .cmp(&b.technology.category)
            .then(b.pages.cmp(&a.pages))
            .then(a.technology.id.cmp(b.technology.id))
    });

    let classification = technologies
        .iter()
        .filter_map(|t| t.technology.site_kind.map(|k| (k, t)))
        .min_by(|(ka, a), (kb, b)| {
            b.pages
                .cmp(&a.pages)
                .then(b.confidence.cmp(&a.confidence))
                .then(ka.cmp(kb))
        })
        .map(|(kind, t)| Classification {
            kind,
            technology: t.technology,
            confidence: if t.pages * 2 < pages.len() {
                Confidence::Low
            } else {
                t.confidence
            },
        });

    SiteStack {
        pages: pages.len(),
        technologies,
        classification,
    }
}

fn header(signals: &PageSignals, name: &str, matches: impl Fn(&str) -> bool) -> Option<String> {
    signals
        .headers
        .iter()
        .find(|(n, v)| n.trim().eq_ignore_ascii_case(name) && matches(v.trim()))
        .map(|(n, v)| format!("{}: {}", n.trim().to_ascii_lowercase(), v.trim()))
}

fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

/// Versionsnummer nach dem Namen: `WordPress 7.3-alpha` → `7.3-alpha`,
/// `Astro v7.4.13` → `7.4.13`, `Drupal 11 (https://…)` → `11`. Ohne Ziffer
/// direkt nach Leerraum und optionalem `v` keine Version.
fn version_after(generator: &str, prefix_len: usize) -> Option<String> {
    let rest = generator.get(prefix_len..)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let token = rest.split_whitespace().next()?;
    let token = token
        .strip_prefix(['v', 'V'])
        .filter(|t| t.starts_with(|c: char| c.is_ascii_digit()))
        .unwrap_or(token);
    token
        .starts_with(|c: char| c.is_ascii_digit())
        .then(|| token.to_string())
}

/// Pfad einer absoluten, schemarelativen oder wurzelrelativen URL, ohne Query
/// und Fragment.
fn path_of(url: &str) -> Option<&str> {
    let url = url.trim();
    let rest = match crate::third_party::split_url(url) {
        Some((_, rest)) => rest,
        None if url.starts_with('/') => url,
        None => return None,
    };
    rest.split(['?', '#']).next()
}

fn host_in(host: &str, domain: &str) -> bool {
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

#[cfg(test)]
mod tests;
