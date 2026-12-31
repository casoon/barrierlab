//! Seitenprofile: welche üblichen schema.org-Typen im ganzen Build fehlen.
//!
//! Ein Host benennt die Art der Website ([`SiteProfile`]) und übergibt die
//! Menge der Typen, die im Build vorkommen. [`assess_site_profile`] meldet, was
//! das Profil erwartet und nirgends steht.
//!
//! Festgelegte Grenzen (casoon/astro-structured-data, `plan/21-seitenprofil.md`):
//!
//! - **Nur der ganze Build.** Gefragt wird „kommt Typ X irgendwo vor?“, nie
//!   „welche Seite müsste ihn tragen?“. Keine Seitenarten, keine URL-Muster,
//!   keine Heuristik: dasselbe Eingabe-Set ergibt dasselbe Ergebnis.
//! - **Nur Hinweise.** Das Ergebnis ist Daten; ob und wie es gemeldet wird,
//!   entscheidet der Host. `SiteProfile::None` ergibt nie etwas.
//! - **Abschaltbar je Typ.** `ignore` nimmt bewusste Lücken aus der Meldung.
//! - **Die Listen liegen hier**, nicht in den Hosts.
//!
//! # Was als „vorkommt“ zählt
//!
//! [`collect_types`] liest jeden Typ eines Knotens, der von `parse_block`
//! gefunden wird (Wurzel, Wurzel-Listen, `@graph`), und zusätzlich jeden Typ
//! eines **verschachtelten** Objekts darin, in beliebiger Tiefe (etwa die
//! `Person` unter `author` eines Artikels oder das `Offer` unter `offers`).
//! Ein Verweis nur über `@id` ohne `@type` zählt nicht. Nicht gelesen wird
//! unter einem fremden `@context`, was `parse_block` dort nicht als
//! schema.org-Typ ansieht.
//!
//! Eine Erwartung ist erfüllt, wenn ein vorkommender Typ gleich einer
//! Alternative oder eine Unterart davon ist ([`is_subtype_of`]): eine
//! `ProfessionalService` erfüllt `LocalBusiness` und `Organization`.
//! Umgekehrt ist `BreadcrumbList` eine `ItemList` und jede Seitenart eine
//! `CreativeWork` — solche Obertypen sind deshalb keine tauglichen
//! Erwartungen und stehen in keiner Liste.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::parse::{Block, extract_types, normalize_schema_type};
use super::vocab::is_subtype_of;

/// Die Art einer Website, für die eine Erwartungsliste gilt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteProfile {
    /// Firmenwebsite.
    Company,
    /// Lokaler Betrieb mit Standort.
    LocalBusiness,
    /// Blog oder Magazin.
    Blog,
    /// Online-Shop.
    Shop,
    /// Software- oder Produktseite.
    Software,
    /// Agentur mit Portfolio.
    Agency,
    /// Dokumentation.
    Docs,
    /// Veranstaltung.
    Event,
    /// Verein oder Organisation.
    Association,
    /// Person oder Autor.
    Person,
    /// Keine Angabe: keine Erwartungen.
    None,
}

/// Eine Erwartung: erfüllt, wenn **irgendeine** Alternative im Build vorkommt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Expectation {
    /// schema.org-Typnamen; auch Unterarten erfüllen sie.
    pub alternatives: &'static [&'static str],
    /// Warum das Profil den Typ erwartet; kurz, mit Quelle, wo es eine gibt.
    pub reason: &'static str,
}

/// Eine nicht erfüllte Erwartung: dieselben Angaben wie [`Expectation`].
pub type MissingExpectation = Expectation;

const fn erwartung(alternatives: &'static [&'static str], reason: &'static str) -> Expectation {
    Expectation {
        alternatives,
        reason,
    }
}

// Gemeinsame Bausteine. Jede Erwartung nennt nur Typen, die das Ökosystem
// (astro-structured-data) ausgeben kann und die für die Art der Website
// üblich sind; im Zweifel fehlt sie lieber, als dass sie fälschlich meldet.

/// `LocalBusiness` ist eine Unterart von `Organization` und erfüllt sie mit —
/// „Organization oder LocalBusiness“ ist deshalb nur `Organization`.
const ORGANISATION: Expectation = erwartung(
    &["Organization"],
    "Organization (or a subtype such as LocalBusiness) names the operator; Google Organization structured data",
);
const WEBSITE: Expectation = erwartung(
    &["WebSite"],
    "WebSite carries the site name Google shows in results; Google site names",
);
const BROTKRUMEN: Expectation = erwartung(
    &["BreadcrumbList"],
    "BreadcrumbList describes the page hierarchy; Google Breadcrumb",
);
const KONTAKT: Expectation = erwartung(
    &["ContactPage"],
    "ContactPage marks the page with the contact details; schema.org ContactPage",
);
const UEBER_UNS: Expectation = erwartung(
    &["AboutPage"],
    "AboutPage marks the page that introduces the operator; schema.org AboutPage",
);

// Firmenwebsite: wer (Organization), was (Service oder Product), wie
// erreichbar (ContactPage), wer dahinter steht (AboutPage, Person).
// `Service | Product`: eine Firma bietet Leistungen oder Waren an, beides ist
// üblich. `Person` für die Ansprechpartner oder Gründer (E-E-A-T).
const COMPANY: &[Expectation] = &[
    ORGANISATION,
    WEBSITE,
    erwartung(
        &["Service", "Product"],
        "Service or Product describes what the company offers; schema.org",
    ),
    KONTAKT,
    UEBER_UNS,
    BROTKRUMEN,
    erwartung(
        &["Person"],
        "Person names the people behind the company (founder, contact); schema.org Person",
    ),
];

// Lokaler Betrieb: der Betrieb selbst muss ein `LocalBusiness` sein (nicht nur
// eine Organization), denn nur dessen Profil trägt Adresse und Öffnungszeiten
// (Google Local business). Kontaktseite, weil Kunden den Ort suchen.
const LOCAL_BUSINESS: &[Expectation] = &[
    erwartung(
        &["LocalBusiness"],
        "LocalBusiness carries address and opening hours; Google Local business structured data",
    ),
    WEBSITE,
    KONTAKT,
    BROTKRUMEN,
];

// Blog: Beiträge (Article, `BlogPosting` zählt als Unterart), ihre Autoren
// (Person) und die Seitenhierarchie. Keine Organization: ein persönlicher Blog
// hat keine.
const BLOG: &[Expectation] = &[
    WEBSITE,
    erwartung(
        &["Article"],
        "Article (BlogPosting and NewsArticle count) marks the posts; Google Article",
    ),
    erwartung(
        &["Person"],
        "Person names the author of the posts; Google Article author property",
    ),
    BROTKRUMEN,
];

// Shop: Betreiber, Produkte (mit Angebot; die Offer-Prüfung liegt im
// Product-Profil) und die Kategoriehierarchie.
const SHOP: &[Expectation] = &[
    ORGANISATION,
    WEBSITE,
    erwartung(
        &["Product"],
        "Product marks the goods for sale; Google Product snippet and Merchant listing",
    ),
    BROTKRUMEN,
];

// Softwareseite: die Software selbst (`SoftwareApplication`, bei Open Source
// reicht der Quelltext), wer sie herausgibt (Organization oder Person).
const SOFTWARE: &[Expectation] = &[
    erwartung(
        &["SoftwareApplication", "SoftwareSourceCode"],
        "SoftwareApplication or SoftwareSourceCode describes the software; Google Software app",
    ),
    erwartung(
        &["Organization", "Person"],
        "Organization or Person names the publisher or maintainer; schema.org SoftwareApplication",
    ),
    WEBSITE,
];

// Agentur: wie die Firmenwebsite ohne AboutPage, dafür die Portfolio-Übersicht
// als `CollectionPage` (`CreativeWork` taugt nicht: jede Seitenart ist eine).
// Die unsicherste Erwartung der Liste.
const AGENCY: &[Expectation] = &[
    ORGANISATION,
    WEBSITE,
    erwartung(
        &["Service"],
        "Service describes what the agency offers; schema.org Service",
    ),
    KONTAKT,
    erwartung(
        &["CollectionPage"],
        "CollectionPage marks the portfolio overview; schema.org CollectionPage",
    ),
    erwartung(
        &["Person"],
        "Person names the team or contact; schema.org Person",
    ),
    BROTKRUMEN,
];

// Dokumentation: Seitenhierarchie und Dokumentationsseiten als Article
// (`TechArticle` ist eine Unterart).
const DOCS: &[Expectation] = &[
    WEBSITE,
    erwartung(
        &["Article"],
        "Article (TechArticle counts) marks the documentation pages; schema.org TechArticle",
    ),
    BROTKRUMEN,
];

// Veranstaltung: das Event selbst und wer es ausrichtet (Pflichtfeld
// `organizer` im Google-Profil ist es nicht, aber die übliche Angabe).
const EVENT: &[Expectation] = &[
    erwartung(&["Event"], "Event describes the occasion; Google Event"),
    erwartung(
        &["Organization", "Person"],
        "Organization or Person names the organizer; Google Event organizer",
    ),
    WEBSITE,
];

// Verein: Organisation (NGO und andere Untertypen zählen), Über-uns und
// Kontakt. Event bewusst nicht: nicht jeder Verein veröffentlicht Termine.
const ASSOCIATION: &[Expectation] = &[ORGANISATION, WEBSITE, KONTAKT, UEBER_UNS, BROTKRUMEN];

// Person: die Person selbst und ihre Profilseite (Google Profile page).
const PERSON: &[Expectation] = &[
    erwartung(
        &["Person"],
        "Person describes the individual; schema.org Person",
    ),
    erwartung(
        &["ProfilePage"],
        "ProfilePage marks the page about the individual; Google Profile page",
    ),
    WEBSITE,
    BROTKRUMEN,
];

impl SiteProfile {
    /// Alle Profile in fester Reihenfolge, `None` zuletzt.
    pub const ALL: [SiteProfile; 11] = [
        SiteProfile::Company,
        SiteProfile::LocalBusiness,
        SiteProfile::Blog,
        SiteProfile::Shop,
        SiteProfile::Software,
        SiteProfile::Agency,
        SiteProfile::Docs,
        SiteProfile::Event,
        SiteProfile::Association,
        SiteProfile::Person,
        SiteProfile::None,
    ];

    /// Der Name, wie er serialisiert wird (`local_business`).
    pub const fn name(self) -> &'static str {
        match self {
            SiteProfile::Company => "company",
            SiteProfile::LocalBusiness => "local_business",
            SiteProfile::Blog => "blog",
            SiteProfile::Shop => "shop",
            SiteProfile::Software => "software",
            SiteProfile::Agency => "agency",
            SiteProfile::Docs => "docs",
            SiteProfile::Event => "event",
            SiteProfile::Association => "association",
            SiteProfile::Person => "person",
            SiteProfile::None => "none",
        }
    }

    /// Das Profil zu einem Namen aus [`SiteProfile::name`].
    pub fn from_name(name: &str) -> Option<SiteProfile> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// Die Erwartungen des Profils in fester Reihenfolge; bei `None` leer.
    pub const fn expectations(self) -> &'static [Expectation] {
        match self {
            SiteProfile::Company => COMPANY,
            SiteProfile::LocalBusiness => LOCAL_BUSINESS,
            SiteProfile::Blog => BLOG,
            SiteProfile::Shop => SHOP,
            SiteProfile::Software => SOFTWARE,
            SiteProfile::Agency => AGENCY,
            SiteProfile::Docs => DOCS,
            SiteProfile::Event => EVENT,
            SiteProfile::Association => ASSOCIATION,
            SiteProfile::Person => PERSON,
            SiteProfile::None => &[],
        }
    }
}

/// Alle Typen, die in den Blöcken **einer Seite** vorkommen: die Typen der
/// Knoten und die jedes darin verschachtelten Objekts (siehe Moduldoku),
/// sortiert und ohne Wiederholung. Ein Host vereinigt die Listen aller Seiten
/// des Builds.
pub fn collect_types(blocks: &[Block]) -> Vec<String> {
    let mut found = Vec::new();
    for node in blocks.iter().flat_map(|b| &b.nodes) {
        if node.types.is_empty() {
            continue;
        }
        found.extend(node.types.iter().cloned());
        collect_nested(&node.content, &mut found);
    }
    super::parse::heapsort_by(&mut found, |a, b| a.cmp(b));
    found.dedup();
    found
}

fn collect_nested(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                // Die Knoten eines @graph hat parse_block schon einzeln gelesen.
                if key != "@graph" && key != "@context" {
                    found.extend(extract_types(child));
                    collect_nested(child, found);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                found.extend(extract_types(item));
                collect_nested(item, found);
            }
        }
        _ => {}
    }
}

/// Welche Erwartungen des Profils im Build unerfüllt sind.
///
/// `found_types` sind die Typen aller Seiten (Namen oder volle IRIs; sie
/// werden mit [`normalize_schema_type`] gekürzt). `ignore` nennt Typnamen, die
/// bewusst fehlen: eine Erwartung, deren Alternativen einen davon enthalten,
/// entfällt. Das Ergebnis folgt der Reihenfolge der Profilliste.
pub fn assess_site_profile<'a>(
    profile: SiteProfile,
    found_types: impl IntoIterator<Item = &'a str>,
    ignore: &[&str],
) -> Vec<MissingExpectation> {
    let found: Vec<String> = found_types
        .into_iter()
        .filter_map(normalize_schema_type)
        .collect();
    let ignored: Vec<String> = ignore
        .iter()
        .filter_map(|t| normalize_schema_type(t))
        .collect();
    profile
        .expectations()
        .iter()
        .filter(|e| {
            !e.alternatives
                .iter()
                .any(|a| ignored.iter().any(|i| i == a))
        })
        .filter(|e| {
            !e.alternatives
                .iter()
                .any(|a| found.iter().any(|f| is_subtype_of(f, a)))
        })
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structured_data::{is_known_type, parse_blocks};

    /// Je Erwartung die erste Alternative: erfüllt jede Erwartung des Profils.
    fn voll(profile: SiteProfile) -> Vec<&'static str> {
        profile
            .expectations()
            .iter()
            .map(|e| e.alternatives[0])
            .collect()
    }

    fn fehlend(
        profile: SiteProfile,
        found: &[&str],
        ignore: &[&str],
    ) -> Vec<&'static [&'static str]> {
        assess_site_profile(profile, found.iter().copied(), ignore)
            .into_iter()
            .map(|m| m.alternatives)
            .collect()
    }

    #[test]
    fn empty_build_misses_every_expectation() {
        for profile in SiteProfile::ALL {
            let missing = assess_site_profile(profile, [], &[]);
            assert_eq!(missing.len(), profile.expectations().len(), "{profile:?}");
            for (m, e) in missing.iter().zip(profile.expectations()) {
                assert_eq!((m.alternatives, m.reason), (e.alternatives, e.reason));
            }
        }
    }

    #[test]
    fn full_build_misses_nothing() {
        for profile in SiteProfile::ALL {
            assert!(
                assess_site_profile(profile, voll(profile), &[]).is_empty(),
                "{profile:?}"
            );
        }
    }

    #[test]
    fn none_profile_reports_nothing() {
        assert!(SiteProfile::None.expectations().is_empty());
        assert!(assess_site_profile(SiteProfile::None, [], &[]).is_empty());
    }

    #[test]
    fn every_alternative_alone_satisfies_its_expectation() {
        for profile in SiteProfile::ALL {
            for e in profile.expectations() {
                for alt in e.alternatives {
                    let missing = assess_site_profile(profile, [*alt], &[]);
                    assert!(
                        !missing.iter().any(|m| m.alternatives == e.alternatives),
                        "{profile:?} {alt}"
                    );
                }
            }
        }
    }

    #[test]
    fn expectations_are_known_types_without_blanket_supertypes() {
        for profile in SiteProfile::ALL {
            for e in profile.expectations() {
                assert!(!e.alternatives.is_empty() && !e.reason.is_empty());
                for alt in e.alternatives {
                    assert!(is_known_type(alt), "{alt}");
                    // Ein Obertyp, den jede Seite oder Liste miterfüllt, wäre wirkungslos.
                    assert!(!["Thing", "CreativeWork", "WebPage", "ItemList"].contains(alt));
                }
            }
        }
    }

    #[test]
    fn subtype_satisfies_expectation() {
        // ProfessionalService ist LocalBusiness und Organization.
        let found = ["ProfessionalService"];
        assert!(
            !fehlend(SiteProfile::LocalBusiness, &found, &[]).contains(&&["LocalBusiness"][..])
        );
        assert!(!fehlend(SiteProfile::Company, &found, &[]).contains(&&["Organization"][..]));
        assert!(
            !fehlend(SiteProfile::Shop, &["OnlineStore"], &[]).contains(&&["Organization"][..])
        );
        // BlogPosting und TechArticle sind Article.
        assert!(!fehlend(SiteProfile::Blog, &["BlogPosting"], &[]).contains(&&["Article"][..]));
        assert!(!fehlend(SiteProfile::Docs, &["TechArticle"], &[]).contains(&&["Article"][..]));
        // Ein Obertyp erfüllt die Unterart nicht.
        assert!(
            fehlend(SiteProfile::LocalBusiness, &["Organization"], &[])
                .contains(&&["LocalBusiness"][..])
        );
        assert!(fehlend(SiteProfile::Company, &["WebPage"], &[]).contains(&&["ContactPage"][..]));
    }

    #[test]
    fn found_types_accept_iris_and_whitespace() {
        let missing = fehlend(
            SiteProfile::Person,
            &[
                "https://schema.org/Person",
                " http://schema.org/ProfilePage/ ",
                "WebSite",
            ],
            &[],
        );
        assert_eq!(missing, [&["BreadcrumbList"][..]]);
    }

    #[test]
    fn ignore_drops_expectations_naming_the_type() {
        assert_eq!(fehlend(SiteProfile::Company, &[], &[]).len(), 7);
        assert_eq!(fehlend(SiteProfile::Company, &[], &["Person"]).len(), 6);
        // Ein Name genügt, auch wenn er nur eine von mehreren Alternativen ist.
        let missing = fehlend(SiteProfile::Company, &[], &["Product"]);
        assert!(!missing.contains(&&["Service", "Product"][..]));
        // Unbekannte Namen und Unterarten (LocalBusiness) nehmen nichts aus.
        assert_eq!(
            fehlend(SiteProfile::Company, &[], &["Nope", "LocalBusiness"]).len(),
            7
        );
    }

    #[test]
    fn result_is_deterministic_and_follows_list_order() {
        let a = fehlend(SiteProfile::Company, &["WebSite", "Person"], &[]);
        let b = fehlend(SiteProfile::Company, &["Person", "WebSite", "Person"], &[]);
        assert_eq!(a, b);
        assert_eq!(
            a,
            [
                &["Organization"][..],
                &["Service", "Product"],
                &["ContactPage"],
                &["AboutPage"],
                &["BreadcrumbList"],
            ]
        );
    }

    #[test]
    fn names_round_trip_and_match_serde() {
        assert_eq!(SiteProfile::ALL.len(), 11);
        for profile in SiteProfile::ALL {
            assert_eq!(SiteProfile::from_name(profile.name()), Some(profile));
            assert_eq!(
                serde_json::to_value(profile).unwrap(),
                serde_json::Value::String(profile.name().to_string())
            );
            assert_eq!(
                serde_json::from_str::<SiteProfile>(&format!("\"{}\"", profile.name())).unwrap(),
                profile
            );
        }
        assert_eq!(SiteProfile::from_name("localBusiness"), None);
        assert_eq!(SiteProfile::from_name(""), None);
    }

    fn types(scripts: &[&str]) -> Vec<String> {
        collect_types(&parse_blocks(scripts))
    }

    #[test]
    fn collect_reads_roots_lists_graphs_and_nested_objects() {
        let found = types(&[
            r#"{"@context":"https://schema.org","@type":["WebSite","Thing"],"publisher":{"@type":"Organization","name":"X"}}"#,
            r#"[{"@context":"https://schema.org","@type":"Service"}]"#,
            r#"{"@context":"https://schema.org","@graph":[
                {"@type":"BlogPosting","author":[{"@type":"Person"}],
                 "image":{"@type":"https://schema.org/ImageObject"}},
                {"@type":"Product","offers":{"@type":"Offer"}}]}"#,
        ]);
        assert_eq!(
            found,
            [
                "BlogPosting",
                "ImageObject",
                "Offer",
                "Organization",
                "Person",
                "Product",
                "Service",
                "Thing",
                "WebSite"
            ]
        );
    }

    #[test]
    fn collect_ignores_references_broken_json_and_foreign_vocabularies() {
        assert!(
            types(&[
                "{not json",
                "",
                r#"{"@context":"https://schema.org","@id":"https://x.example/#o"}"#,
                r#"{"@context":"https://schema.org","name":"no type","about":{"@id":"https://x.example/#o"}}"#,
                r#"{"@context":"https://example.com/vocab","@type":"Organization","member":{"@type":"Person"}}"#,
            ])
            .is_empty()
        );
        // Ein @graph-Behälter ohne @type trägt nur seine Knoten bei.
        assert_eq!(
            types(&[r#"{"@context":"https://schema.org","@graph":[{"@type":"Event"}]}"#]),
            ["Event"]
        );
    }
}
