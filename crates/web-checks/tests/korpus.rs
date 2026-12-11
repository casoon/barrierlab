//! Korpus der Merkmalsprofile für strukturierte Daten: direkte Funktionstests
//! für jedes [`SchemaFeature`] (casoon/auditmysite#783).
//!
//! Jeder Fall läuft wie ein Host: `parse_block` → je Knoten und Typ
//! `assess_node` → die Bewertungen des Merkmals. Je Merkmal verlangt das Gate:
//!
//! - **positiv** — der fehlerhafte Zustand: `MissingRequiredProperties` mit
//!   genau den erwarteten Pfaden. Ein Merkmal ohne Pflichtangaben
//!   (`RecommendationsOnly`) hat keinen fehlerhaften Zustand; positiv ist dort
//!   `RecommendationsOnly` mit fehlenden Empfehlungen.
//! - **negativ** — vollständig: `MeetsRequiredProperties` ohne fehlende
//!   Pflichtpfade, bzw. `RecommendationsOnly` ohne fehlende Empfehlungen.
//! - **nicht anwendbar** — kein Knoten eines Typs mit diesem Merkmal: keine
//!   Bewertung.
//! - **nicht bewertet** — nur bei Merkmalen, die vom Seitenkontext abhängen
//!   (Merchant Listing): `NotEvaluated`. Für alle anderen prüft jeder Fall,
//!   dass jeder `ProductRuleContext` dasselbe ergibt.
//!
//! Die Erwartungen stammen aus Google Search Central (Quelle je Merkmal in
//! `source_url`) und schema.org, nicht aus der Ausgabe der Regeln.
//!
//! `KORPUS_ID=<schlüssel>[,…]` beschränkt `korpus_faelle` auf Merkmale; der
//! Mutationslauf (`xtask/mutate.py`) benutzt das.

mod korpus {
    pub mod katalog;
}

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use web_checks::structured_data::{
    ManualReview, ProductRuleContext, SchemaFeature, SchemaFeatureAvailability,
    SchemaRequirementStatus, SchemaRuleAssessment, assess_node, parse_block,
};

use ManualReview as M;
use SchemaRequirementStatus as S;

/// Ob ein Merkmal Pflichtangaben kennt und ob es vom Seitenkontext abhängt.
/// Beides prüft der Korpus nach, statt es zu glauben.
fn profil(f: SchemaFeature) -> (bool, bool) {
    use SchemaFeature::*;
    match f {
        Article | Organization | WebPage | WebSite | Person | Service | SoftwareSourceCode
        | CreativeWork | CollectionPage | PaywalledContent => (false, false),
        MerchantListing => (true, true),
        _ => (true, false),
    }
}

/// Merkmale, die Google nicht mehr anzeigt: die Bewertung muss das melden.
fn ist_eingestellt(f: SchemaFeature) -> bool {
    f == SchemaFeature::Faq
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Art {
    Positiv,
    Negativ,
    NichtAnwendbar,
    NichtBewertet,
}

struct Fall {
    feature: SchemaFeature,
    art: Art,
    json: &'static str,
    /// `None`: jeder Kontext muss dasselbe ergeben.
    kontext: Option<ProductRuleContext>,
    status: Option<S>,
    /// Genau diese Pflichtpfade fehlen (bei positiven Fällen).
    pflicht: &'static [&'static str],
    /// Diese Empfehlungen fehlen mindestens.
    empfohlen: &'static [&'static str],
    /// Diese Empfehlungen dürfen nicht fehlen.
    nicht_empfohlen: &'static [&'static str],
    manuell: &'static [ManualReview],
    quelle: &'static str,
}

fn fall(feature: SchemaFeature, art: Art, json: &'static str, quelle: &'static str) -> Fall {
    Fall {
        feature,
        art,
        json,
        kontext: None,
        status: None,
        pflicht: &[],
        empfohlen: &[],
        nicht_empfohlen: &[],
        manuell: &[],
        quelle,
    }
}

/// Pflichtangaben fehlen, genau diese.
fn fehlt(
    f: SchemaFeature,
    json: &'static str,
    pflicht: &'static [&'static str],
    quelle: &'static str,
) -> Fall {
    Fall {
        status: Some(S::MissingRequiredProperties),
        pflicht,
        ..fall(f, Art::Positiv, json, quelle)
    }
}

/// Alle Pflichtangaben da.
fn erfuellt(f: SchemaFeature, json: &'static str, quelle: &'static str) -> Fall {
    Fall {
        status: Some(S::MeetsRequiredProperties),
        ..fall(f, Art::Negativ, json, quelle)
    }
}

/// Ohne Pflichtangaben: Empfehlungen fehlen.
fn nur_empfehlung(
    f: SchemaFeature,
    json: &'static str,
    empfohlen: &'static [&'static str],
    quelle: &'static str,
) -> Fall {
    Fall {
        status: Some(S::RecommendationsOnly),
        empfohlen,
        ..fall(f, Art::Positiv, json, quelle)
    }
}

/// Ohne Pflichtangaben und vollständig.
fn vollstaendig(f: SchemaFeature, json: &'static str, quelle: &'static str) -> Fall {
    Fall {
        status: Some(S::RecommendationsOnly),
        ..fall(f, Art::Negativ, json, quelle)
    }
}

fn na(f: SchemaFeature, json: &'static str, quelle: &'static str) -> Fall {
    fall(f, Art::NichtAnwendbar, json, quelle)
}

impl Fall {
    fn kontext(mut self, k: ProductRuleContext) -> Self {
        self.kontext = Some(k);
        self
    }
    fn empfohlen(mut self, e: &'static [&'static str]) -> Self {
        self.empfohlen = e;
        self
    }
    fn nicht_empfohlen(mut self, e: &'static [&'static str]) -> Self {
        self.nicht_empfohlen = e;
        self
    }
    fn manuell(mut self, m: &'static [ManualReview]) -> Self {
        self.manuell = m;
        self
    }
}

const KONTEXTE: [ProductRuleContext; 3] = [
    ProductRuleContext::MerchantProductDetail,
    ProductRuleContext::EditorialProduct,
    ProductRuleContext::Indeterminate,
];

fn bewerte(json: &str, kontext: ProductRuleContext, f: SchemaFeature) -> Vec<SchemaRuleAssessment> {
    let block = parse_block(json);
    block
        .nodes
        .iter()
        .enumerate()
        .flat_map(|(i, n)| {
            n.types
                .iter()
                .flat_map(move |t| assess_node(i, t, &n.content, kontext))
        })
        .filter(|a| a.feature == f)
        .collect()
}

fn pruefe(fall: &Fall) -> Result<(), String> {
    let kontexte: Vec<_> = match fall.kontext {
        Some(k) => vec![k],
        None => KONTEXTE.to_vec(),
    };
    let ergebnisse: Vec<_> = kontexte
        .iter()
        .map(|k| bewerte(fall.json, *k, fall.feature))
        .collect();
    if ergebnisse.windows(2).any(|w| w[0] != w[1]) {
        return Err("Ergebnis hängt vom Produktkontext ab".into());
    }
    let r = &ergebnisse[0];
    if fall.art == Art::NichtAnwendbar {
        return if r.is_empty() {
            Ok(())
        } else {
            Err(format!("keine Bewertung erwartet, erhalten {r:?}"))
        };
    }
    let [a] = r.as_slice() else {
        return Err(format!(
            "genau eine Bewertung erwartet, erhalten {}",
            r.len()
        ));
    };
    if ist_eingestellt(fall.feature) && a.availability != SchemaFeatureAvailability::Retired {
        return Err(format!(
            "Verfügbarkeit Retired erwartet, erhalten {:?}",
            a.availability
        ));
    }
    let status = match fall.art {
        Art::NichtBewertet => S::NotEvaluated,
        _ => fall.status.expect("Status"),
    };
    if a.requirement_status != status {
        return Err(format!(
            "Status {:?} erwartet, erhalten {:?} (fehlend {:?})",
            status, a.requirement_status, a.missing_required
        ));
    }
    let pflicht: Vec<&str> = a.missing_required.iter().map(String::as_str).collect();
    if pflicht != fall.pflicht {
        return Err(format!(
            "fehlende Pflichtpfade {:?} erwartet, erhalten {pflicht:?}",
            fall.pflicht
        ));
    }
    let empfohlen: Vec<&str> = a.missing_recommended.iter().map(String::as_str).collect();
    if fall.art == Art::Negativ && !profil(fall.feature).0 && !empfohlen.is_empty() {
        return Err(format!(
            "keine fehlende Empfehlung erwartet, erhalten {empfohlen:?}"
        ));
    }
    for e in fall.empfohlen {
        if !empfohlen.contains(e) {
            return Err(format!("Empfehlung {e:?} fehlt nicht in {empfohlen:?}"));
        }
    }
    for e in fall.nicht_empfohlen {
        if empfohlen.contains(e) {
            return Err(format!(
                "Empfehlung {e:?} sollte nicht fehlen: {empfohlen:?}"
            ));
        }
    }
    for m in fall.manuell {
        if !a.manual_review.contains(m) {
            return Err(format!("Handprüfung {m:?} fehlt in {:?}", a.manual_review));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn faelle() -> Vec<Fall> {
    use ProductRuleContext as K;
    use SchemaFeature as F;
    const PS: &str = "Google: Product snippet, required properties (name; review | aggregateRating | offers; Offer.price, AggregateOffer.lowPrice + priceCurrency)";
    const ML: &str = "Google: Merchant listing, required properties (name, image, offers: Offer with price and priceCurrency)";
    const AR: &str = "Google: Article — no required properties, only recommended";
    const BC: &str = "Google: Breadcrumb — BreadcrumbList with at least two ListItem; ListItem name, position; item except for the last";
    const OR: &str = "Google: Organization — no required properties";
    const LB: &str = "Google: Local business — required name, address";
    const FQ: &str = "Google: FAQ — FAQPage.mainEntity (Question); Question.name and acceptedAnswer; Answer.text";
    const EV: &str = "Google: Event — required location, name, startDate; previousStartDate for a rescheduled event";
    const RC: &str =
        "Google: Recipe — required image, name; recipeYield when nutrition.calories is given";
    const VD: &str = "Google: Video — required name, thumbnailUrl, uploadDate";
    const JP: &str = "Google: Job posting — required datePosted, description, hiringOrganization, title, jobLocation; applicantLocationRequirements for TELECOMMUTE";
    const SA: &str = "Google: Software app — required name, offers.price, aggregateRating | review";
    const PP: &str = "Google: Profile page — required mainEntity (Person | Organization) with name";
    const IL: &str = "Google: Carousel (ItemList) — itemListElement with ListItem position and url";
    const WP: &str = "schema.org/WebPage — no Google feature, recommendations only";
    const WS: &str = "schema.org/WebSite — no Google feature, recommendations only";
    const PE: &str = "schema.org/Person — no Google feature, recommendations only";
    const SV: &str =
        "schema.org/Service — no Google feature, recommendations only (casoon.de service())";
    const SC: &str = "schema.org/SoftwareSourceCode — no Google feature, recommendations only (casoon insights projektNode)";
    const CW: &str = "schema.org/CreativeWork, CreativeWorkSeries — no Google feature, recommendations only (casoon ReferenzSchema, insights seriesSchema)";
    const IM: &str = "Google: Image metadata — required contentUrl (url as fallback) and one of creator, creditText, copyrightNotice, license; recommended acquireLicensePage (modelled on the Google documentation example)";
    const PW: &str = "Google: Subscription and paywalled content — isAccessibleForFree false; recommended hasPart WebPageElement with isAccessibleForFree false and cssSelector (modelled on the Google documentation examples)";
    const CP: &str = "schema.org/CollectionPage — no Google feature, recommendations only (casoon insights CategorySchema)";
    const DF: &str = "Google: Discussion forum — required author with name, datePublished, one of text, image, video; recommended author.url, comment, commentCount, dateModified, headline, interactionStatistic, isPartOf, url (modelled on the Google documentation examples)";
    const QA: &str = "Google: Q&A page — QAPage.mainEntity Question with name, answerCount, acceptedAnswer or suggestedAnswer; Answer.text (modelled on the Google documentation examples)";
    const CS: &str = "Google: Course list — Course name, description, recommended provider; ItemList carousel with at least three courses (modelled on the Google documentation examples)";
    const ER: &str = "Google: Employer aggregate rating — itemReviewed (Organization), ratingValue, ratingCount | reviewCount; recommended bestRating, worstRating (modelled on the Google documentation example)";
    const RS: &str = "Google: Review snippet — Review author, reviewRating.ratingValue; AggregateRating ratingValue, ratingCount | reviewCount; itemReviewed.name or the parent name (modelled on the Google documentation examples)";
    vec![
        // --- product_snippet ---
        fehlt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget"}"#,
            &["review | aggregateRating | offers"], PS),
        fehlt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":{"@type":"Offer","priceCurrency":"EUR"}}"#,
            &["offers.price | offers.priceSpecification.price"], PS),
        fehlt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":{"@type":"AggregateOffer","priceCurrency":"EUR"}}"#,
            &["offers.lowPrice"], PS),
        fehlt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"","review":{"@type":"Review","author":"A"}}"#,
            &["name"], "Google: name required; an empty string is no value"),
        fehlt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":[{"@type":"Offer","price":"5"},{"@type":"Offer"}]}"#,
            &["offers[1].price | offers[1].priceSpecification.price"], PS),
        erfuellt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":{"@type":"Offer","price":"29.99","priceCurrency":"EUR"}}"#, PS),
        erfuellt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":{"@type":"Offer","priceSpecification":{"price":"29.99"}}}"#, PS),
        erfuellt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","review":{"@type":"Review","author":"A"}}"#, PS),
        erfuellt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","aggregateRating":{"ratingValue":"4"}}"#, PS),
        erfuellt(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":{"@type":"AggregateOffer","lowPrice":"10","priceCurrency":"EUR"}}"#, PS),
        erfuellt(F::ProductSnippet, r#"{"@context":"https://schema.org","@graph":[{"@type":"https://schema.org/Product","name":"Gadget","review":{"@type":"Review"}}]}"#,
            "JSON-LD @graph and full IRI type are the same Product"),
        na(F::ProductSnippet, r#"{"@context":"https://schema.org","@type":"Organization","name":"Shop"}"#, PS),
        na(F::ProductSnippet, r#"{"@context":"https://example.org/vocab","@type":"Product","name":"X"}"#,
            "JSON-LD 1.1 §4.1/§3.5: under a foreign @context Product is not https://schema.org/Product (regression)"),
        // --- merchant_listing ---
        Fall { kontext: Some(K::Indeterminate), manuell: &[M::MerchantListingContext], ..fall(F::MerchantListing, Art::NichtBewertet,
            r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget"}"#, "Google: merchant listings apply only to pages where the product can be bought") },
        Fall { kontext: Some(K::EditorialProduct), ..fall(F::MerchantListing, Art::NichtBewertet,
            r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","image":"https://example.com/a.jpg","offers":{"@type":"Offer","price":"1","priceCurrency":"EUR"}}"#, "Google: an editorial product review page is not a merchant listing") },
        fehlt(F::MerchantListing, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","image":"https://example.com/a.jpg","offers":{"@type":"Offer","price":"19.99"}}"#,
            &["offers.priceCurrency | offers.priceSpecification.priceCurrency"], ML).kontext(K::MerchantProductDetail),
        fehlt(F::MerchantListing, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":{"@type":"Offer","price":"19.99","priceCurrency":"EUR"}}"#,
            &["image"], ML).kontext(K::MerchantProductDetail),
        fehlt(F::MerchantListing, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","image":"https://example.com/a.jpg","offers":{"@type":"AggregateOffer","lowPrice":"1","priceCurrency":"EUR"}}"#,
            &["offers.@type = Offer", "offers.price | offers.priceSpecification.price"], ML).kontext(K::MerchantProductDetail),
        fehlt(F::MerchantListing, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","image":"https://example.com/a.jpg","offers":[{"@type":"Offer","price":"1","priceCurrency":"EUR"},{"@type":"Offer","price":"2"}]}"#,
            &["offers[1].priceCurrency | offers[1].priceSpecification.priceCurrency"], ML).kontext(K::MerchantProductDetail),
        erfuellt(F::MerchantListing, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","image":"https://example.com/a.jpg","offers":{"@type":"Offer","price":"19.99","priceCurrency":"EUR"}}"#, ML).kontext(K::MerchantProductDetail),
        erfuellt(F::MerchantListing, r#"{"@context":"https://schema.org","@type":"Product","name":"Gadget","image":"https://example.com/a.jpg","offers":{"@type":"Offer","priceSpecification":{"price":"19.99","priceCurrency":"EUR"}}}"#, ML).kontext(K::MerchantProductDetail),
        na(F::MerchantListing, r#"{"@context":"https://schema.org","@type":"Article","headline":"H"}"#, ML).kontext(K::MerchantProductDetail),
        // --- article ---
        nur_empfehlung(F::Article, r#"{"@context":"https://schema.org","@type":"Article","headline":"Audit"}"#,
            &["author", "dateModified", "datePublished", "image"], AR),
        nur_empfehlung(F::Article, r#"{"@context":"https://schema.org","@type":"NewsArticle","headline":"Audit","author":"A","dateModified":"2026-01-02","datePublished":"2026-01-01","image":"https://example.com/a.png"}"#,
            &["publisher"], "Google Article: publisher recommended for NewsArticle"),
        vollstaendig(F::Article, r#"{"@context":"https://schema.org","@type":"BlogPosting","headline":"Audit","author":{"@type":"Person","name":"Ada"},"dateModified":"2026-01-02","datePublished":"2026-01-01","image":"https://example.com/a.png"}"#, AR),
        vollstaendig(F::Article, r#"{"@context":"https://schema.org","@type":"Article","headline":"Audit","author":"A","dateModified":"2026-01-02","datePublished":"2026-01-01","image":"https://example.com/a.png"}"#, AR),
        na(F::Article, r#"{"@context":"https://schema.org","@type":"WebPage","name":"P"}"#, AR),
        // --- breadcrumb ---
        fehlt(F::Breadcrumb, r#"{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"name":"Only"}]}"#,
            &["itemListElement (minimum 2 entries)"], "Google Breadcrumb: at least two ListItems (boundary: one)"),
        fehlt(F::Breadcrumb, r#"{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"name":"Home"},{"@type":"ListItem","position":2,"name":"Here"}]}"#,
            &["itemListElement[0].item"], "Google Breadcrumb: item required except for the last ListItem"),
        fehlt(F::Breadcrumb, r#"{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","name":"Home","item":"https://example.com"},{"@type":"ListItem","position":2}]}"#,
            &["itemListElement[0].position", "itemListElement[1].name"], BC),
        fehlt(F::Breadcrumb, r#"{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[]}"#,
            &["itemListElement"], "Google Breadcrumb: itemListElement required; [] is no value"),
        erfuellt(F::Breadcrumb, r#"{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"name":"Home","item":"https://example.com"},{"@type":"ListItem","position":2,"name":"Here"}]}"#,
            "Google Breadcrumb: two items, the last without item (boundary: two)"),
        erfuellt(F::Breadcrumb, r#"{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"item":{"@id":"https://example.com","name":"Home"}},{"@type":"ListItem","position":2,"name":"Here"}]}"#,
            "Google Breadcrumb: name may sit on item"),
        na(F::Breadcrumb, r#"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[]}"#, BC),
        // --- organization ---
        nur_empfehlung(F::Organization, r#"{"@context":"https://schema.org","@type":"Organization","name":"ACME"}"#,
            &["url", "logo", "address", "telephone", "sameAs"], OR).nicht_empfohlen(&["name"]),
        vollstaendig(F::Organization, r#"{"@context":"https://schema.org","@type":"Organization","name":"ACME","url":"https://example.com","logo":"https://example.com/l.png","address":"Main St 1","telephone":"+49 1","sameAs":["https://x.example/acme"]}"#, OR),
        na(F::Organization, r#"{"@context":"https://schema.org","@type":"LocalBusiness","name":"ACME","address":"Main St 1"}"#,
            "LocalBusiness is assessed as local_business, not organization"),
        // --- local_business ---
        fehlt(F::LocalBusiness, r#"{"@context":"https://schema.org","@type":"LocalBusiness","name":"Bakery"}"#, &["address"], LB),
        fehlt(F::LocalBusiness, r#"{"@context":"https://schema.org","@type":"LocalBusiness","address":{"streetAddress":"Main St 1"},"name":null}"#, &["name"], "Google: null is no value"),
        erfuellt(F::LocalBusiness, r#"{"@context":"https://schema.org","@type":"LocalBusiness","name":"Bakery","address":{"@type":"PostalAddress","streetAddress":"Main St 1"}}"#, LB),
        na(F::LocalBusiness, r#"{"@context":"https://schema.org","@type":"Organization","name":"ACME"}"#, LB),
        // --- faq ---
        fehlt(F::Faq, r#"{"@context":"https://schema.org","@type":"FAQPage","mainEntity":[{"@type":"Question","name":"A?","acceptedAnswer":{"@type":"Answer","text":"Yes"}},{"@type":"Question","name":"B?"}]}"#,
            &["mainEntity[1].acceptedAnswer"], FQ),
        fehlt(F::Faq, r#"{"@context":"https://schema.org","@type":"FAQPage","mainEntity":{"@type":"Question","acceptedAnswer":{"@type":"Answer","text":"Yes"}}}"#,
            &["mainEntity[0].name"], "Google FAQ: Question.name required (regression)"),
        fehlt(F::Faq, r#"{"@context":"https://schema.org","@type":"FAQPage","mainEntity":{"@type":"Question","name":"A?","acceptedAnswer":{"@type":"Answer"}}}"#,
            &["mainEntity[0].acceptedAnswer.text"], "Google FAQ: Answer.text required (regression)"),
        fehlt(F::Faq, r#"{"@context":"https://schema.org","@type":"FAQPage"}"#, &["mainEntity"], FQ),
        erfuellt(F::Faq, r#"{"@context":"https://schema.org","@type":"FAQPage","mainEntity":[{"@type":"Question","name":"A?","acceptedAnswer":{"@type":"Answer","text":"Yes"}}]}"#, FQ),
        na(F::Faq, r#"{"@context":"https://schema.org","@type":"WebPage","name":"FAQ"}"#, FQ),
        fehlt(F::Faq, r#"{"@context":"https://schema.org","@type":"FAQPage"}"#, &["mainEntity"],
            "Google: FAQ rich result retired 7 May 2026 (Search Central changelog 8 May and 15 June 2026); availability retired, FAQPage stays valid schema.org"),
        // --- event ---
        fehlt(F::Event, r#"{"@context":"https://schema.org","@type":"Event","name":"Concert","location":{"@type":"Place","name":"Hall"}}"#,
            &["startDate"], EV).manuell(&[M::EventIsSinglePublicEvent]),
        fehlt(F::Event, r#"{"@context":"https://schema.org","@type":"Event","name":"Concert","startDate":"2026-05-01","location":"Hall","eventStatus":"https://schema.org/EventRescheduled"}"#,
            &["previousStartDate (when eventStatus is EventRescheduled)"], EV),
        erfuellt(F::Event, r#"{"@context":"https://schema.org","@type":"Event","name":"Concert","startDate":"2026-05-01","location":"Hall","eventStatus":"https://schema.org/EventRescheduled","previousStartDate":"2026-04-01"}"#, EV),
        erfuellt(F::Event, r#"{"@context":"https://schema.org","@type":"Event","name":"Concert","startDate":"2026-05-01","location":"Hall","eventStatus":"https://schema.org/EventCancelled"}"#,
            "Google Event: a cancelled event keeps its date and place — a manual check").manuell(&[M::CancelledEventKeepsDetails, M::EventIsSinglePublicEvent]),
        na(F::Event, r#"{"@context":"https://schema.org","@type":"Organization","name":"Hall"}"#, EV),
        // --- recipe ---
        fehlt(F::Recipe, r#"{"@context":"https://schema.org","@type":"Recipe","name":"Soup"}"#, &["image"], RC)
            .manuell(&[M::RecipeMatchesVisibleRecipe]),
        fehlt(F::Recipe, r#"{"@context":"https://schema.org","@type":"Recipe","name":"Soup","image":"https://example.com/s.jpg","nutrition":{"calories":"200 kcal"}}"#,
            &["recipeYield (when nutrition.calories is present)"], RC),
        erfuellt(F::Recipe, r#"{"@context":"https://schema.org","@type":"Recipe","name":"Soup","image":"https://example.com/s.jpg","nutrition":{"calories":"200 kcal"},"recipeYield":"4"}"#, RC),
        erfuellt(F::Recipe, r#"{"@context":"https://schema.org","@type":"Recipe","name":"Soup","image":"https://example.com/s.jpg","cookTime":"PT20M"}"#,
            "Google Recipe: cookTime and prepTime together — one alone is a manual check").manuell(&[M::RecipeCookAndPrepTime]),
        na(F::Recipe, r#"{"@context":"https://schema.org","@type":"Article","headline":"Soup"}"#, RC),
        // --- video ---
        fehlt(F::Video, r#"{"@context":"https://schema.org","@type":"VideoObject","name":"Intro","thumbnailUrl":"https://example.com/t.jpg"}"#,
            &["uploadDate"], VD),
        erfuellt(F::Video, r#"{"@context":"https://schema.org","@type":"VideoObject","name":"Intro","thumbnailUrl":"https://example.com/t.jpg","uploadDate":"2026-01-01"}"#, VD)
            .empfohlen(&["contentUrl | embedUrl"]),
        erfuellt(F::Video, r#"{"@context":"https://schema.org","@type":"VideoObject","name":"Intro","thumbnailUrl":"https://example.com/t.jpg","uploadDate":"2026-01-01","embedUrl":"https://example.com/e"}"#,
            "Google Video: contentUrl or embedUrl, either suffices").nicht_empfohlen(&["contentUrl | embedUrl"]),
        na(F::Video, r#"{"@context":"https://schema.org","@type":"WebPage","name":"Intro"}"#, VD),
        // --- job_posting ---
        fehlt(F::JobPosting, r#"{"@context":"https://schema.org","@type":"JobPosting","title":"Dev","datePosted":"2026-01-01","description":"Code","hiringOrganization":"ACME"}"#,
            &["jobLocation | remote-job properties"], JP).manuell(&[M::JobPostingIsOpenPosition]),
        fehlt(F::JobPosting, r#"{"@context":"https://schema.org","@type":"JobPosting","title":"Dev","datePosted":"2026-01-01","description":"Code","hiringOrganization":"ACME","jobLocationType":"TELECOMMUTE"}"#,
            &["applicantLocationRequirements (for a fully remote job)"], JP),
        erfuellt(F::JobPosting, r#"{"@context":"https://schema.org","@type":"JobPosting","title":"Dev","datePosted":"2026-01-01","description":"Code","hiringOrganization":"ACME","jobLocation":{"@type":"Place","address":"Berlin"}}"#, JP),
        erfuellt(F::JobPosting, r#"{"@context":"https://schema.org","@type":"JobPosting","title":"Dev","datePosted":"2026-01-01","description":"Code","hiringOrganization":"ACME","jobLocationType":"TELECOMMUTE","applicantLocationRequirements":{"@type":"Country","name":"DE"}}"#, JP),
        na(F::JobPosting, r#"{"@context":"https://schema.org","@type":"Organization","name":"ACME"}"#, JP),
        // --- software_application ---
        fehlt(F::SoftwareApplication, r#"{"@context":"https://schema.org","@type":"SoftwareApplication","name":"App","offers":{"price":"0"}}"#,
            &["aggregateRating | review"], SA),
        fehlt(F::SoftwareApplication, r#"{"@context":"https://schema.org","@type":"MobileApplication","name":"App","aggregateRating":{"ratingValue":"4"}}"#,
            &["offers.price"], SA),
        erfuellt(F::SoftwareApplication, r#"{"@context":"https://schema.org","@type":"SoftwareApplication","name":"App","offers":{"price":0},"aggregateRating":{"ratingValue":"4"}}"#,
            "Google Software app: price 0 for a free app is a value (boundary 0)")
            .nicht_empfohlen(&["offers.priceCurrency (when price is greater than 0)"]).manuell(&[M::SoftwareRatingIsGenuine]),
        erfuellt(F::SoftwareApplication, r#"{"@context":"https://schema.org","@type":"WebApplication","name":"App","offers":{"price":"0.01"},"review":{"@type":"Review"}}"#,
            "Google Software app: priceCurrency when price > 0 (boundary 0.01)")
            .empfohlen(&["offers.priceCurrency (when price is greater than 0)"]),
        na(F::SoftwareApplication, r#"{"@context":"https://schema.org","@type":"Product","name":"App"}"#, SA),
        // --- profile_page ---
        fehlt(F::ProfilePage, r#"{"@context":"https://schema.org","@type":"ProfilePage","mainEntity":{"@type":"Thing","name":"Ada"}}"#,
            &["mainEntity.@type = Person | Organization"], PP).manuell(&[M::ProfilePageSubject]),
        fehlt(F::ProfilePage, r#"{"@context":"https://schema.org","@type":"ProfilePage","dateCreated":"2026-01-01"}"#,
            &["mainEntity", "mainEntity.name"], PP),
        fehlt(F::ProfilePage, r#"{"@context":"https://schema.org","@type":"ProfilePage","mainEntity":{"@type":"Person"}}"#,
            &["mainEntity.name"], PP),
        erfuellt(F::ProfilePage, r#"{"@context":"https://schema.org","@type":"ProfilePage","mainEntity":{"@type":"Person","name":"Ada"}}"#, PP),
        erfuellt(F::ProfilePage, r#"{"@context":"https://schema.org","@type":"ProfilePage","mainEntity":{"@type":"https://schema.org/Organization","name":"ACME"}}"#, PP),
        na(F::ProfilePage, r#"{"@context":"https://schema.org","@type":"Person","name":"Ada"}"#, PP),
        // --- item_list ---
        fehlt(F::ItemList, r#"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[{"@type":"ListItem","position":1}]}"#,
            &["itemListElement[0].url | itemListElement[0].item.url"], IL).manuell(&[M::ItemListCanonicalUrls]),
        fehlt(F::ItemList, r#"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[{"@type":"ListItem","item":{"@type":"Course","name":"A"}}]}"#,
            &["itemListElement[0].position", "itemListElement[0].url | itemListElement[0].item.url"], IL).manuell(&[M::ItemListCanonicalUrls]),
        erfuellt(F::ItemList, r#"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[{"@type":"ListItem","position":1,"item":{"@type":"SoftwareSourceCode","name":"A","url":"https://example.com/a"}}]}"#,
            "Google carousel on one page: the URL is item.url").manuell(&[M::ItemListCanonicalUrls]),
        fehlt(F::ItemList, r#"{"@context":"https://schema.org","@type":"ItemList","name":"Top"}"#, &["itemListElement"], IL),
        erfuellt(F::ItemList, r#"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[{"@type":"ListItem","position":1,"url":"https://example.com/a"}]}"#, IL),
        Fall { status: Some(S::RecommendationsOnly), ..fall(F::ItemList, Art::Negativ,
            r#"{"@context":"https://schema.org","@type":"CollectionPage","name":"All","url":"https://example.com/all","hasPart":[{"@type":"WebPage"}]}"#,
            "CollectionPage: carousel context only, no required properties") },
        na(F::ItemList, r#"{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[]}"#, IL),
        // --- web_page ---
        nur_empfehlung(F::WebPage, r#"{"@context":"https://schema.org","@type":"WebPage","name":"Home"}"#,
            &["url", "description", "inLanguage", "isPartOf"], WP).nicht_empfohlen(&["name"]),
        vollstaendig(F::WebPage, r#"{"@context":"https://schema.org","@type":"WebPage","name":"Home","url":"https://example.com","description":"D","inLanguage":"en","isPartOf":{"@type":"WebSite"}}"#, WP),
        na(F::WebPage, r#"{"@context":"https://schema.org","@type":"WebSite","name":"Site"}"#, WP),
        // --- web_site ---
        nur_empfehlung(F::WebSite, r#"{"@context":"https://schema.org","@type":"WebSite","name":"Site"}"#,
            &["url", "alternateName", "inLanguage", "publisher"], WS).nicht_empfohlen(&["name"]),
        vollstaendig(F::WebSite, r#"{"@context":"https://schema.org","@type":"WebSite","name":"Site","alternateName":"S","url":"https://example.com","inLanguage":"en","publisher":{"@type":"Organization"}}"#, WS),
        na(F::WebSite, r#"{"@context":"https://schema.org","@type":"WebPage","name":"Home"}"#, WS),
        // --- person ---
        nur_empfehlung(F::Person, r#"{"@context":"https://schema.org","@type":"Person","name":"Ada"}"#,
            &["url", "image", "jobTitle", "worksFor", "sameAs"], PE).nicht_empfohlen(&["name"]),
        vollstaendig(F::Person, r#"{"@context":"https://schema.org","@type":"Person","name":"Ada","url":"https://example.com/ada","image":"https://example.com/a.jpg","jobTitle":"Engineer","worksFor":{"@type":"Organization"},"sameAs":"https://x.example/ada"}"#, PE),
        na(F::Person, r#"{"@context":"https://schema.org","@type":"ProfilePage","mainEntity":{"@type":"Organization","name":"ACME"}}"#,
            "a Person only nested in mainEntity is not a node of its own"),
        // --- service ---
        // Modelliert nach casoon.de `service()` (apps/homepage/src/lib/schema.ts).
        nur_empfehlung(F::Service, r##"{"@context":"https://schema.org","@type":"Service","@id":"https://www.casoon.de/performance-optimierung/#service","name":"Performance-Audit","description":"Messung und Umbau","url":"https://www.casoon.de/performance-optimierung/","mainEntityOfPage":{"@id":"https://www.casoon.de/performance-optimierung/"}}"##,
            &["serviceType", "provider", "areaServed", "offers | hasOfferCatalog", "audience"], SV).nicht_empfohlen(&["name"]),
        nur_empfehlung(F::Service, r##"{"@context":"https://schema.org","@type":"Service","name":"Performance-Audit","serviceType":"Performance-Audit","provider":{"@id":"https://www.casoon.de/#organization"},"areaServed":[{"@type":"City","name":"Rostock"}]}"##,
            &["offers | hasOfferCatalog", "audience"], SV).nicht_empfohlen(&["serviceType", "provider", "areaServed"]),
        vollstaendig(F::Service, r##"{"@context":"https://schema.org","@type":"Service","@id":"https://www.casoon.de/web-entwicklung/#service","name":"Webentwicklung","description":"Websites","serviceType":"Webentwicklung","url":"https://www.casoon.de/web-entwicklung/","provider":{"@id":"https://www.casoon.de/#organization"},"areaServed":[{"@type":"City","name":"Rostock"},{"@type":"Country","name":"Deutschland"}],"audience":{"@type":"Audience","audienceType":"Handwerker"},"offers":{"@type":"Offer","priceCurrency":"EUR","priceSpecification":{"@type":"PriceSpecification","priceCurrency":"EUR","minPrice":"1500","valueAddedTaxIncluded":false}}}"##, SV),
        vollstaendig(F::Service, r##"{"@context":"https://schema.org","@type":"Service","name":"Webentwicklung","serviceType":"Webentwicklung","provider":{"@id":"https://www.casoon.de/#organization"},"areaServed":"DE","audience":"Handwerker","hasOfferCatalog":{"@type":"OfferCatalog","name":"Pakete"}}"##,
            "schema.org/Service: offers | hasOfferCatalog — either one is enough"),
        na(F::Service, r##"{"@context":"https://schema.org","@type":"ProfessionalService","name":"CASOON","address":"Rostock"}"##,
            "ProfessionalService is a LocalBusiness subtype, not a Service node"),
        na(F::Service, r##"{"@context":"https://schema.org","@type":"Offer","price":"10"}"##, SV),
        // --- software_source_code ---
        // Modelliert nach projektNode in apps/insights/src/pages/artikel/[...slug].astro.
        nur_empfehlung(F::SoftwareSourceCode, r##"{"@context":"https://schema.org","@type":"SoftwareSourceCode","@id":"https://insights.casoon.de/projekte/barrierlab/#projekt","name":"barrierlab","description":"Bibliotheken für Web-Audits","url":"https://insights.casoon.de/projekte/barrierlab/","codeRepository":"https://github.com/casoon/barrierlab","author":{"@id":"https://www.casoon.de/#person"},"subjectOf":{"@id":"https://insights.casoon.de/artikel/x/#article"}}"##,
            &["programmingLanguage", "license"], SC).nicht_empfohlen(&["codeRepository", "author"]),
        nur_empfehlung(F::SoftwareSourceCode, r##"{"@context":"https://schema.org","@type":"SoftwareSourceCode","name":"barrierlab","url":"https://insights.casoon.de/projekte/barrierlab/","author":{"@id":"https://www.casoon.de/#person"}}"##,
            &["codeRepository"], "casoon projektNode: codeRepository is only set when the project has a GitHub URL"),
        vollstaendig(F::SoftwareSourceCode, r##"{"@context":"https://schema.org","@type":"SoftwareSourceCode","name":"barrierlab","codeRepository":"https://github.com/casoon/barrierlab","programmingLanguage":"Rust","author":{"@id":"https://www.casoon.de/#person"},"license":"https://spdx.org/licenses/MIT.html"}"##, SC),
        na(F::SoftwareSourceCode, r##"{"@context":"https://schema.org","@type":"SoftwareApplication","name":"App"}"##,
            "SoftwareApplication is a sibling under CreativeWork, not SoftwareSourceCode"),
        // --- creative_work ---
        // Modelliert nach ReferenzSchema.astro (CreativeWork) und series-schema.ts (CreativeWorkSeries).
        nur_empfehlung(F::CreativeWork, r##"{"@context":"https://schema.org","@type":"CreativeWork","@id":"https://www.casoon.de/referenzen/bildplattform/#referenz","name":"Bildplattform","mainEntityOfPage":{"@id":"https://www.casoon.de/referenzen/bildplattform/"},"about":{"@id":"https://www.casoon.de/referenzen/bildplattform/#app"}}"##,
            &["description", "url", "inLanguage"], CW).nicht_empfohlen(&["name", "hasPart"]),
        nur_empfehlung(F::CreativeWork, r##"{"@context":"https://schema.org","@type":"CreativeWorkSeries","@id":"https://insights.casoon.de/serien/web-audits/#series","name":"Web-Audits","description":"Eine Reihe","url":"https://insights.casoon.de/serien/web-audits/","inLanguage":"de"}"##,
            &["hasPart"], CW),
        vollstaendig(F::CreativeWork, r##"{"@context":"https://schema.org","@type":"CreativeWork","@id":"https://www.casoon.de/referenzen/bildplattform/#referenz","name":"Bildplattform","description":"Eine Plattform","url":"https://www.casoon.de/referenzen/bildplattform/","inLanguage":"de","mainEntityOfPage":{"@id":"https://www.casoon.de/referenzen/bildplattform/"},"about":{"@id":"https://www.casoon.de/referenzen/bildplattform/#app"}}"##, CW),
        vollstaendig(F::CreativeWork, r##"{"@context":"https://schema.org","@graph":[{"@type":"CreativeWorkSeries","@id":"https://insights.casoon.de/serien/web-audits/#series","name":"Web-Audits","description":"Eine Reihe","url":"https://insights.casoon.de/serien/web-audits/","inLanguage":"de","hasPart":[{"@type":"BlogPosting","@id":"https://insights.casoon.de/artikel/a/#article","headline":"Teil 1","url":"https://insights.casoon.de/artikel/a/"}]}]}"##,
            "casoon seriesSchema: series with hasPart parts inside a @graph"),
        na(F::CreativeWork, r##"{"@context":"https://schema.org","@type":"BlogPosting","headline":"Teil 1","url":"https://insights.casoon.de/artikel/a/"}"##,
            "BlogPosting is a CreativeWork subtype with its own profile (article), not the creative_work one"),
        na(F::CreativeWork, r##"{"@context":"https://schema.org","@type":"WebPage","name":"Home"}"##,
            "WebPage is a CreativeWork subtype with its own profile"),
        na(F::CreativeWork, r##"{"@context":"https://schema.org","@type":"Book","name":"Buch"}"##,
            "an unprofiled CreativeWork subtype is not matched through subtyping"),
        // --- image_metadata ---
        // Beispiel aus der Google-Dokumentation (Image metadata).
        erfuellt(F::ImageMetadata, r##"{"@context":"https://schema.org/","@type":"ImageObject","contentUrl":"https://example.com/photos/1x1/photo.jpg","license":"https://example.com/license","acquireLicensePage":"https://example.com/how-to-use-my-images","creditText":"Labrador PhotoCo","creator":{"@type":"Person","name":"Brixton Brewer"},"copyrightNotice":"Clara Kent"}"##, IM)
            .nicht_empfohlen(&["contentUrl", "creator", "creditText", "copyrightNotice", "license", "acquireLicensePage"]),
        erfuellt(F::ImageMetadata, r##"{"@context":"https://schema.org","@type":"ImageObject","contentUrl":"https://example.com/a.jpg","creditText":"Labrador PhotoCo"}"##, IM)
            .empfohlen(&["creator", "copyrightNotice", "license", "acquireLicensePage"]),
        erfuellt(F::ImageMetadata, r##"{"@context":"https://schema.org","@type":"ImageObject","url":"https://example.com/a.jpg","license":"https://example.com/license"}"##,
            "Google: url is accepted as fallback for contentUrl").empfohlen(&["contentUrl"]),
        fehlt(F::ImageMetadata, r##"{"@context":"https://schema.org","@type":"ImageObject","contentUrl":"https://example.com/a.jpg"}"##,
            &["creator | creditText | copyrightNotice | license"], IM),
        fehlt(F::ImageMetadata, r##"{"@context":"https://schema.org","@type":"ImageObject","license":"https://example.com/license"}"##,
            &["contentUrl | url"], IM),
        fehlt(F::ImageMetadata, r##"{"@context":"https://schema.org","@type":"ImageObject","contentUrl":"","creator":{"@type":"Person","name":""}}"##,
            &["contentUrl | url"], "Google: an empty contentUrl is no value"),
        na(F::ImageMetadata, r##"{"@context":"https://schema.org","@type":"VideoObject","name":"V","contentUrl":"https://example.com/v.mp4"}"##, IM),
        na(F::ImageMetadata, r##"{"@context":"https://schema.org","@type":"Article","image":{"@type":"ImageObject","contentUrl":"https://example.com/a.jpg"}}"##,
            "a nested ImageObject is assessed only when the host passes it in as a node"),
        // --- paywalled_content ---
        // Beispiele aus der Google-Dokumentation (Subscription and paywalled content).
        vollstaendig(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"NewsArticle","headline":"Article headline","isAccessibleForFree":false,"hasPart":{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".paywall"}}"##, PW),
        vollstaendig(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"NewsArticle","isAccessibleForFree":"False","hasPart":[{"@type":"WebPageElement","isAccessibleForFree":"False","cssSelector":".section1"},{"@type":"WebPageElement","isAccessibleForFree":"False","cssSelector":".section2"}]}"##,
            "Google: the recommended-properties table writes the value as False; strings are accepted"),
        nur_empfehlung(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"NewsArticle","isAccessibleForFree":false}"##,
            &["hasPart"], PW),
        nur_empfehlung(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"BlogPosting","isAccessibleForFree":"false","hasPart":{"@type":"WebPageElement","isAccessibleForFree":false}}"##,
            &["hasPart[0].cssSelector"], PW).nicht_empfohlen(&["hasPart[0].@type", "hasPart[0].isAccessibleForFree"]),
        nur_empfehlung(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"Article","isAccessibleForFree":false,"hasPart":[{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".a"},{"@type":"Thing","cssSelector":".b"}]}"##,
            &["hasPart[1].@type", "hasPart[1].isAccessibleForFree"], PW).nicht_empfohlen(&["hasPart[0].cssSelector"]),
        nur_empfehlung(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"WebPage","isAccessibleForFree":false}"##,
            &["hasPart"], "Google: WebPage is a supported type"),
        na(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"NewsArticle","isAccessibleForFree":true,"hasPart":{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".paywall"}}"##, PW),
        na(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"NewsArticle","headline":"Free"}"##, PW),
        na(F::PaywalledContent, r##"{"@context":"https://schema.org","@type":"Organization","isAccessibleForFree":false}"##,
            "only CreativeWork and its subtypes carry the paywall markup"),
        // --- discussion_forum ---
        // Beispiele nach der Google-Dokumentation (Discussion forum).
        erfuellt(F::DiscussionForum, r##"{"@context":"https://schema.org","@type":"DiscussionForumPosting","@id":"https://example.com/post/1","headline":"I went to the concert","text":"Last night I went to the concert.","author":{"@type":"Person","name":"Anon","url":"https://example.com/user/1"},"datePublished":"2026-03-01T08:00:00Z","dateModified":"2026-03-01T09:00:00Z","url":"https://example.com/post/1","isPartOf":{"@type":"WebPage","url":"https://example.com/forum"},"commentCount":1,"comment":[{"@type":"Comment","author":{"@type":"Person","name":"Bob"},"datePublished":"2026-03-01T10:00:00Z","text":"Me too"}],"interactionStatistic":[{"@type":"InteractionCounter","interactionType":"https://schema.org/LikeAction","userInteractionCount":5}]}"##, DF)
            .nicht_empfohlen(&["author.url", "comment", "commentCount", "dateModified", "headline", "interactionStatistic", "isPartOf", "url"]),
        erfuellt(F::DiscussionForum, r##"{"@context":"https://schema.org","@type":"SocialMediaPosting","author":{"@type":"Person","name":"Anon"},"datePublished":"2026-03-01","image":"https://example.com/p.jpg"}"##,
            "Google: SocialMediaPosting has the same requirements; one of text, image, video is enough").empfohlen(&["headline", "url", "comment"]),
        fehlt(F::DiscussionForum, r##"{"@context":"https://schema.org","@type":"DiscussionForumPosting","headline":"Title","author":{"@type":"Person"},"datePublished":"2026-03-01"}"##,
            &["author.name", "text | image | video"], DF),
        fehlt(F::DiscussionForum, r##"{"@context":"https://schema.org","@type":"DiscussionForumPosting","text":"Hello"}"##,
            &["author", "author.name", "datePublished"], DF),
        na(F::DiscussionForum, r##"{"@context":"https://schema.org","@type":"Article","headline":"Post","text":"Hello","author":{"@type":"Person","name":"Anon"},"datePublished":"2026-03-01"}"##, DF),
        na(F::DiscussionForum, r##"{"@context":"https://schema.org","@type":"Comment","text":"Hello"}"##,
            "a Comment node is not assessed on its own; it is nested in the post"),
        // --- qa_page ---
        // Beispiel nach der Google-Dokumentation (Q&A page).
        erfuellt(F::QaPage, r##"{"@context":"https://schema.org","@type":"QAPage","mainEntity":{"@type":"Question","name":"How many ounces are there in a pound?","text":"I have taken up a new interest in baking.","answerCount":3,"upvoteCount":26,"datePublished":"2026-07-14T21:11Z","author":{"@type":"Person","name":"New Baking User"},"acceptedAnswer":{"@type":"Answer","text":"1 pound = 16 ounces.","upvoteCount":1337,"datePublished":"2026-07-14T21:11Z","url":"https://example.com/question1#acceptedAnswer","author":{"@type":"Person","name":"SomeUser"}},"suggestedAnswer":[{"@type":"Answer","text":"Mixing methods.","upvoteCount":42,"datePublished":"2026-07-15T21:11Z","url":"https://example.com/question1#suggestedAnswer1","author":{"@type":"Person","name":"A"}}]}}"##, QA)
            .nicht_empfohlen(&["mainEntity.author", "mainEntity.datePublished", "mainEntity.text", "mainEntity.upvoteCount", "mainEntity.acceptedAnswer.url"]),
        erfuellt(F::QaPage, r##"{"@context":"https://schema.org","@type":"QAPage","mainEntity":{"@type":"Question","name":"Q?","answerCount":1,"suggestedAnswer":{"@type":"Answer","text":"A."}}}"##, QA)
            .empfohlen(&["mainEntity.author", "mainEntity.upvoteCount", "mainEntity.suggestedAnswer.url"]),
        fehlt(F::QaPage, r##"{"@context":"https://schema.org","@type":"QAPage","name":"Page"}"##, &["mainEntity"], QA),
        fehlt(F::QaPage, r##"{"@context":"https://schema.org","@type":"QAPage","mainEntity":{"@type":"Question","text":"Long form"}}"##,
            &["mainEntity.name", "mainEntity.answerCount", "mainEntity.acceptedAnswer | mainEntity.suggestedAnswer"], QA),
        fehlt(F::QaPage, r##"{"@context":"https://schema.org","@type":"QAPage","mainEntity":{"@type":"Question","name":"Q?","answerCount":0}}"##,
            &["mainEntity.acceptedAnswer | mainEntity.suggestedAnswer"],
            "Google: answerCount 0 is a value, but an eligible page still needs one answer"),
        fehlt(F::QaPage, r##"{"@context":"https://schema.org","@type":"QAPage","mainEntity":{"@type":"Question","name":"Q?","answerCount":2,"acceptedAnswer":{"@type":"Answer","upvoteCount":1},"suggestedAnswer":[{"@type":"Answer","text":"B"},{"@type":"Answer","url":"https://example.com/q#a2"}]}}"##,
            &["mainEntity.acceptedAnswer.text", "mainEntity.suggestedAnswer[1].text"], QA),
        na(F::QaPage, r##"{"@context":"https://schema.org","@type":"FAQPage","mainEntity":[{"@type":"Question","name":"A?","acceptedAnswer":{"@type":"Answer","text":"Yes"}}]}"##, QA),
        // --- course_list ---
        // Beispiele nach der Google-Dokumentation (Course list).
        erfuellt(F::CourseList, r##"{"@context":"https://schema.org","@type":"Course","name":"Introduction to Computer Science and Programming","description":"This is an introductory CS course laying out the basics.","provider":{"@type":"Organization","name":"University of Technology - Eureka","sameAs":"http://www.example.com"}}"##, CS)
            .nicht_empfohlen(&["provider"]),
        fehlt(F::CourseList, r##"{"@context":"https://schema.org","@type":"Course","name":"Intro","provider":{"@type":"Organization","name":"Uni"}}"##, &["description"], CS),
        fehlt(F::CourseList, r##"{"@context":"https://schema.org","@type":"Course","description":"Basics"}"##, &["name"], CS).empfohlen(&["provider"]),
        erfuellt(F::CourseList, r##"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[{"@type":"ListItem","position":1,"url":"https://example.com/courses#intro","item":{"@type":"Course","name":"Intro","description":"Basics","provider":{"@type":"Organization","name":"Uni"}}},{"@type":"ListItem","position":2,"url":"https://example.com/courses#algo","item":{"@type":"Course","name":"Algorithms","description":"Sorting","provider":{"@type":"Organization","name":"Uni"}}},{"@type":"ListItem","position":3,"url":"https://example.com/courses#db","item":{"@type":"Course","name":"Databases","description":"SQL","provider":{"@type":"Organization","name":"Uni"}}}]}"##, CS)
            .nicht_empfohlen(&["itemListElement[0].item.provider"]),
        fehlt(F::CourseList, r##"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[{"@type":"ListItem","position":1,"url":"https://example.com/courses#intro","item":{"@type":"Course","name":"Intro","description":"Basics"}},{"@type":"ListItem","position":2,"url":"https://example.com/courses#algo","item":{"@type":"Course","name":"Algorithms"}}]}"##,
            &["itemListElement (at least 3 courses)", "itemListElement[1].item.description"], CS).empfohlen(&["itemListElement[0].item.provider"]),
        na(F::CourseList, r##"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[{"@type":"ListItem","position":1,"url":"https://example.com/a"}]}"##,
            "an ItemList without Course entries is no course list"),
        na(F::CourseList, r##"{"@context":"https://schema.org","@type":"CourseInstance","name":"Winter term"}"##, CS),
        // --- employer_aggregate_rating ---
        // Beispiel nach der Google-Dokumentation (Employer aggregate rating).
        erfuellt(F::EmployerAggregateRating, r##"{"@context":"https://schema.org","@type":"EmployerAggregateRating","itemReviewed":{"@type":"Organization","name":"Example Employer, Inc.","sameAs":"https://www.example.com"},"ratingValue":"88","bestRating":"100","worstRating":"1","ratingCount":"20"}"##, ER)
            .nicht_empfohlen(&["bestRating", "worstRating"]),
        erfuellt(F::EmployerAggregateRating, r##"{"@context":"https://schema.org","@type":"EmployerAggregateRating","itemReviewed":{"@type":"Organization","name":"Employer"},"ratingValue":4.2,"reviewCount":15}"##, ER)
            .empfohlen(&["bestRating", "worstRating"]),
        fehlt(F::EmployerAggregateRating, r##"{"@context":"https://schema.org","@type":"EmployerAggregateRating","ratingValue":"4","ratingCount":"20"}"##, &["itemReviewed"], ER),
        fehlt(F::EmployerAggregateRating, r##"{"@context":"https://schema.org","@type":"EmployerAggregateRating","itemReviewed":{"@type":"Person","name":"Ada"},"ratingValue":"4"}"##,
            &["ratingCount | reviewCount", "itemReviewed.@type = Organization"], ER),
        na(F::EmployerAggregateRating, r##"{"@context":"https://schema.org","@type":"AggregateRating","itemReviewed":{"@type":"Organization","name":"Employer"},"ratingValue":"4","ratingCount":"20"}"##,
            "a plain AggregateRating is assessed as review_snippet"),
        na(F::EmployerAggregateRating, r##"{"@context":"https://schema.org","@type":"Organization","name":"Employer"}"##, ER),
        // --- review_snippet ---
        // Beispiele nach der Google-Dokumentation (Review snippet).
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Book","name":"A Tale"},"author":{"@type":"Person","name":"Bob"},"reviewRating":{"@type":"Rating","ratingValue":4,"bestRating":5,"worstRating":1},"datePublished":"2026-01-01"}"##, RS)
            .nicht_empfohlen(&["datePublished", "reviewRating.bestRating", "reviewRating.worstRating"]),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Movie","name":"Film"},"author":"Bob","reviewRating":{"@type":"Rating","ratingValue":"3"}}"##, RS)
            .empfohlen(&["datePublished"])
            .nicht_empfohlen(&["reviewRating.bestRating", "reviewRating.worstRating"]),
        // Eine andere Skala als 1–5 (Wert darüber, Prozent, Bruch, 0) behält die Empfehlung.
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Movie","name":"Film"},"author":"Bob","reviewRating":{"@type":"Rating","ratingValue":8}}"##,
            "Google: another scale needs bestRating and worstRating")
            .empfohlen(&["reviewRating.bestRating", "reviewRating.worstRating"]),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Movie","name":"Film"},"author":"Bob","reviewRating":{"@type":"Rating","ratingValue":"60%"}}"##,
            "Google: a percentage is another scale")
            .empfohlen(&["reviewRating.bestRating", "reviewRating.worstRating"]),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Movie","name":"Film"},"author":"Bob","reviewRating":{"@type":"Rating","ratingValue":0}}"##,
            "Google: 0 lies below the default worst rating of 1")
            .empfohlen(&["reviewRating.bestRating", "reviewRating.worstRating"]),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","author":{"@type":"Person","name":"Bob"},"itemReviewed":{"@type":"Book"}}"##,
            &["itemReviewed.name", "reviewRating.ratingValue"], RS),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"AggregateRating","itemReviewed":{"@type":"Book","name":"A Tale"},"ratingValue":4.4,"ratingCount":89,"bestRating":5}"##, RS)
            .nicht_empfohlen(&["bestRating", "worstRating"]),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"AggregateRating","itemReviewed":{"@type":"Book","name":"A Tale"},"ratingValue":88,"ratingCount":89}"##,
            "Google: another scale needs bestRating and worstRating")
            .empfohlen(&["bestRating", "worstRating"]),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"AggregateRating","itemReviewed":{"@type":"Book","name":"A Tale"},"ratingValue":"6/10","ratingCount":89}"##,
            "Google: a fraction is another scale")
            .empfohlen(&["bestRating", "worstRating"]),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"AggregateRating","ratingValue":4.4}"##,
            &["itemReviewed.name", "ratingCount | reviewCount"], RS),
        // itemReviewed muss ein unterstützter Typ sein (Untertypen zählen)
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Person","name":"Ada"},"author":"Bob","reviewRating":{"ratingValue":4}}"##,
            &["itemReviewed.@type = supported type"], "Google: itemReviewed must be one of the supported types"),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"AggregateRating","itemReviewed":{"@type":"Person","name":"Ada"},"ratingValue":4,"ratingCount":3}"##,
            &["itemReviewed.@type = supported type"], "Google: itemReviewed must be one of the supported types"),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"AggregateRating","itemReviewed":{"name":"Thing"},"ratingValue":4,"ratingCount":3}"##,
            &["itemReviewed.@type = supported type"], "an itemReviewed without @type is reported, as in employer_aggregate_rating"),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Restaurant","name":"Diner"},"author":"Bob","reviewRating":{"ratingValue":4}}"##,
            "Google: a subtype of LocalBusiness is a supported item type"),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"AggregateRating","itemReviewed":{"@type":"HowTo","name":"Fix"},"ratingValue":4,"ratingCount":3}"##,
            "Google: HowTo is a supported item type"),
        // Autorenname unter 100 Zeichen
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Book","name":"A Tale"},"author":{"@type":"Person","name":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"},"reviewRating":{"ratingValue":4}}"##,
            &["author.name < 100 characters"], "Google: an author name of 100 characters or more is not eligible"),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Book","name":"A Tale"},"author":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","reviewRating":{"ratingValue":4}}"##,
            &["author.name < 100 characters"], "Google: the author as plain string counts as name"),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Review","itemReviewed":{"@type":"Book","name":"A Tale"},"author":{"@type":"Person","name":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"},"reviewRating":{"ratingValue":4}}"##,
            "Google: 99 characters is shorter than 100"),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Product","name":"Gadget","review":[{"@type":"Review","author":{"@type":"Person","name":"A"},"reviewRating":{"ratingValue":5}},{"@type":"Review","author":{"@type":"Person","name":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"},"reviewRating":{"ratingValue":4}}]}"##,
            &["review[1].author.name < 100 characters"], "Google: applies to nested reviews too"),
        // review/aggregateRating an unterstützten Typen
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Product","name":"Gadget","review":{"@type":"Review","author":{"@type":"Person","name":"Bob"},"reviewRating":{"@type":"Rating","ratingValue":5,"bestRating":5},"datePublished":"2026-01-01"},"aggregateRating":{"@type":"AggregateRating","ratingValue":4.4,"reviewCount":89,"bestRating":5,"worstRating":1}}"##, RS)
            .nicht_empfohlen(&["review.datePublished", "review.reviewRating.bestRating", "review.reviewRating.worstRating", "aggregateRating.bestRating", "aggregateRating.worstRating"]),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Product","name":"Gadget","review":{"@type":"Review","author":{"@type":"Person","name":"Bob"},"reviewRating":{"@type":"Rating","ratingValue":88}},"aggregateRating":{"@type":"AggregateRating","ratingValue":"60%","reviewCount":89}}"##,
            "Google: nested ratings on another scale keep the recommendation")
            .empfohlen(&["review.reviewRating.bestRating", "review.reviewRating.worstRating", "aggregateRating.bestRating", "aggregateRating.worstRating"]),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Recipe","name":"Cake","aggregateRating":{"@type":"AggregateRating","ratingValue":4.5}}"##,
            &["aggregateRating.ratingCount | aggregateRating.reviewCount"], RS),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Product","name":"Gadget","review":[{"@type":"Review","author":{"@type":"Person","name":"A"},"reviewRating":{"ratingValue":5}},{"@type":"Review","reviewRating":{"ratingValue":4}}]}"##,
            &["review[1].author"], RS),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"SoftwareApplication","name":"App","review":{"@type":"Review","author":{"@type":"Person","name":"A"}}}"##,
            &["review.reviewRating.ratingValue"], RS),
        fehlt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Course","aggregateRating":{"@type":"AggregateRating","ratingValue":4,"ratingCount":3}}"##,
            &["name"], "Google: itemReviewed.name or the parent name; a nested rating needs the name of the item"),
        erfuellt(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Hotel","name":"Hotel","aggregateRating":{"@type":"AggregateRating","ratingValue":4,"ratingCount":30}}"##,
            "Google: LocalBusiness subtypes are supported item types").manuell(&[ManualReview::ReviewNotSelfServing]),
        na(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Product","name":"Gadget","offers":{"@type":"Offer","price":"9"}}"##, RS),
        na(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Article","headline":"H","review":{"@type":"Review","author":"A"}}"##,
            "Article is not a supported review snippet item type"),
        na(F::ReviewSnippet, r##"{"@context":"https://schema.org","@type":"Organization","name":"Employer","aggregateRating":{"@type":"EmployerAggregateRating","itemReviewed":{"@type":"Organization","name":"Employer"},"ratingValue":4,"ratingCount":3}}"##,
            "an EmployerAggregateRating is assessed as employer_aggregate_rating, not here"),
        // --- collection_page ---
        // Modelliert nach CategorySchema.astro; dort steht `image`, nicht `primaryImageOfPage`.
        nur_empfehlung(F::CollectionPage, r##"{"@context":"https://schema.org","@type":"CollectionPage","@id":"https://insights.casoon.de/kategorie/web/","name":"Web","description":"Notizen","url":"https://insights.casoon.de/kategorie/web/","image":{"@type":"ImageObject","url":"https://insights.casoon.de/og-notizen.webp"},"inLanguage":"de","isPartOf":{"@id":"https://insights.casoon.de/#website"},"mainEntity":{"@type":"ItemList","numberOfItems":1,"itemListElement":[{"@type":"ListItem","position":1,"url":"https://insights.casoon.de/artikel/a/"}]}}"##,
            &["primaryImageOfPage"], CP).nicht_empfohlen(&["name", "mainEntity", "isPartOf"]),
        nur_empfehlung(F::CollectionPage, r##"{"@context":"https://schema.org","@type":"CollectionPage","url":"https://insights.casoon.de/serien/"}"##,
            &["name", "mainEntity", "primaryImageOfPage", "isPartOf"], CP),
        vollstaendig(F::CollectionPage, r##"{"@context":"https://schema.org","@type":"CollectionPage","name":"Lesepfade","url":"https://insights.casoon.de/serien/","primaryImageOfPage":{"@type":"ImageObject","url":"https://insights.casoon.de/og-homepage1000.webp"},"isPartOf":{"@id":"https://insights.casoon.de/#website"},"mainEntity":{"@type":"ItemList","itemListElement":[]}}"##, CP),
        na(F::CollectionPage, r##"{"@context":"https://schema.org","@type":"WebPage","name":"Home"}"##, CP),
        na(F::CollectionPage, r##"{"@context":"https://schema.org","@type":"ItemList","itemListElement":[]}"##, CP),
        // ContactPage und AboutPage sind WebPage-Untertypen und laufen über das WebPage-Profil.
        nur_empfehlung(F::WebPage, r#"{"@context":"https://schema.org","@type":"ContactPage","name":"Kontakt"}"#,
            &["url", "description", "inLanguage", "isPartOf"], "schema.org/ContactPage is a WebPage subtype, assessed with the web_page profile"),
        nur_empfehlung(F::WebPage, r#"{"@context":"https://schema.org","@type":"AboutPage","name":"Über uns"}"#,
            &["url", "description", "inLanguage", "isPartOf"], "schema.org/AboutPage is a WebPage subtype, assessed with the web_page profile"),
    ]
}

#[test]
fn korpus_faelle() {
    let nur = std::env::var("KORPUS_ID").ok();
    let auswahl: Option<Vec<&str>> = nur.as_deref().map(|s| s.split(',').collect());
    let mut fehler = Vec::new();
    let mut gelaufen = 0;
    for f in faelle() {
        if auswahl
            .as_ref()
            .is_some_and(|ids| !ids.contains(&f.feature.key()))
        {
            continue;
        }
        gelaufen += 1;
        if let Err(grund) = pruefe(&f) {
            fehler.push(format!(
                "{} [{:?}]: {grund}\n    Quelle: {}\n    {}",
                f.feature.key(),
                f.art,
                f.quelle,
                f.json
            ));
        }
    }
    assert!(gelaufen > 0, "keine Fälle gelaufen (KORPUS_ID = {nur:?})");
    assert!(
        fehler.is_empty(),
        "{} von {gelaufen} Fällen scheitern:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}

#[test]
fn gate_jedes_merkmal_hat_alle_arten() {
    let mut arten: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for f in faelle() {
        assert!(!f.quelle.trim().is_empty());
        let art = match (f.art, f.status) {
            (Art::Positiv, Some(S::RecommendationsOnly)) => "positiv (nur Empfehlungen)",
            (Art::Positiv, _) => "positiv",
            (Art::Negativ, _) => "negativ",
            (Art::NichtAnwendbar, _) => "n/a",
            (Art::NichtBewertet, _) => "nicht bewertet",
        };
        arten
            .entry(f.feature.key())
            .or_default()
            .insert(art.to_string());
    }
    let mut luecken = Vec::new();
    for feature in SchemaFeature::ALL {
        let (pflicht, kontext) = profil(feature);
        let mut noetig = vec![
            if pflicht {
                "positiv"
            } else {
                "positiv (nur Empfehlungen)"
            },
            "negativ",
            "n/a",
        ];
        if kontext {
            noetig.push("nicht bewertet");
        }
        let da = arten.get(feature.key()).cloned().unwrap_or_default();
        for n in noetig {
            if !da.contains(n) {
                luecken.push(format!("{}: {n} fehlt", feature.key()));
            }
        }
        // Ein Merkmal ohne Pflichtangaben darf nie als fehlerhaft gelten.
        if !pflicht && da.contains("positiv") {
            luecken.push(format!(
                "{}: ohne Pflichtangaben, aber Fehlerfall",
                feature.key()
            ));
        }
    }
    assert!(luecken.is_empty(), "{}", luecken.join("\n"));
}

/// Was `profil` behauptet, muss stimmen: Ohne Pflichtangaben gibt es keinen
/// fehlerhaften Zustand, und nur kontextabhängige Merkmale bleiben unbewertet.
#[test]
fn gate_profil_stimmt() {
    for f in faelle() {
        let (pflicht, kontext) = profil(f.feature);
        for k in KONTEXTE {
            for a in bewerte(f.json, k, f.feature) {
                if !pflicht {
                    assert_eq!(a.requirement_status, S::RecommendationsOnly, "{}", f.json);
                }
                if !kontext {
                    assert_ne!(a.requirement_status, S::NotEvaluated, "{}", f.json);
                }
            }
        }
    }
}

#[test]
fn gate_mutationskatalog_deckt_jedes_merkmal() {
    let wurzel = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let eintraege = korpus::katalog::lade(&wurzel.join("tests/mutations"));
    let keys: BTreeSet<&str> = SchemaFeature::ALL.iter().map(|f| f.key()).collect();
    let mut fehler = Vec::new();
    for e in &eintraege {
        if !keys.contains(e.id.as_str()) {
            fehler.push(format!("{}: kein Merkmal", e.id));
        }
        let text = std::fs::read_to_string(wurzel.join(&e.file)).unwrap_or_default();
        let n = text.matches(e.find.as_str()).count();
        if n != 1 {
            fehler.push(format!("{}: `find` kommt {n}-mal in {} vor", e.id, e.file));
        }
        if e.find == e.replace {
            fehler.push(format!("{}: `find` und `replace` sind gleich", e.id));
        }
        if e.expect == "equivalent" && e.note.trim().is_empty() {
            fehler.push(format!("{}: äquivalente Mutation ohne Begründung", e.id));
        }
    }
    for k in &keys {
        if !eintraege.iter().any(|e| e.id == *k && e.expect == "killed") {
            fehler.push(format!("{k}: keine Mutation, die ein Test töten muss"));
        }
    }
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
}

/// Die Fälle sind gültiges JSON — sonst prüften sie nur den Parserfehler.
#[test]
fn faelle_sind_json() {
    for f in faelle() {
        serde_json::from_str::<Value>(f.json).unwrap_or_else(|e| panic!("{e}: {}", f.json));
    }
}
