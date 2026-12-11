//! Korpus der Seitenprofile: die Typen der echten Websites casoon.de und
//! insights.casoon.de, gelesen aus den gebauten Seiten
//! (`tests/fixtures/site_profile_observations.json`, Herkunft dort).
//!
//! Die Erwartung folgt aus dem, was die Seiten ausgeben, nicht aus der Ausgabe
//! von `assess_site_profile`: casoon.de hat eine Kontaktseite (`ContactPage`),
//! eine Profilseite, Leistungen, einen Betrieb als `ProfessionalService` und
//! die Brotkrumen — aber keine `AboutPage`.

use serde_json::Value;
use web_checks::structured_data::{SiteProfile, assess_site_profile};

fn types(site: &str) -> Vec<String> {
    let raw = include_str!("fixtures/site_profile_observations.json");
    let doc: Value = serde_json::from_str(raw).unwrap();
    doc["sites"][site]["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_string())
        .collect()
}

fn missing(profile: SiteProfile, site: &str, ignore: &[&str]) -> Vec<Vec<&'static str>> {
    let found = types(site);
    assess_site_profile(profile, found.iter().map(String::as_str), ignore)
        .into_iter()
        .map(|m| m.alternatives.to_vec())
        .collect()
}

#[test]
fn casoon_homepage_as_company_lacks_only_about_page() {
    assert_eq!(
        missing(SiteProfile::Company, "homepage", &[]),
        [["AboutPage"]]
    );
    assert!(missing(SiteProfile::Company, "homepage", &["AboutPage"]).is_empty());
}

#[test]
fn casoon_homepage_as_local_business_lacks_nothing() {
    // ProfessionalService ist ein LocalBusiness.
    assert!(missing(SiteProfile::LocalBusiness, "homepage", &[]).is_empty());
}

#[test]
fn casoon_insights_as_blog_lacks_nothing() {
    assert!(missing(SiteProfile::Blog, "insights", &[]).is_empty());
}

#[test]
fn casoon_insights_as_company_lacks_contact_and_about_page() {
    assert_eq!(
        missing(SiteProfile::Company, "insights", &[]),
        [vec!["ContactPage"], vec!["AboutPage"]]
    );
}
