//! Eigenschaftsprofile je Typ: was ein Knoten für ein Suchmerkmal braucht.
//!
//! Grundlage ist, was Google Search Central je Merkmal als erforderlich und
//! empfohlen dokumentiert; jede Bewertung trägt ihre Quelle und
//! [`RULESET_VERSION`]. Typen ohne Google-Merkmal (WebPage, WebSite, Person)
//! verweisen auf schema.org und haben nur Empfehlungen; ebenso Service,
//! SoftwareSourceCode, CreativeWork und CollectionPage. CreativeWork gilt nur
//! für Knoten, deren `@type` genau `CreativeWork` oder `CreativeWorkSeries`
//! ist — Untertypen mit eigenem Profil (Article, WebPage …) bleiben dort.
//!
//! Pfade in `missing_required` und `missing_recommended` sind Daten: `a.b`
//! steigt in Objekte und Listen ab, `a | b` heißt „eines von beiden",
//! `liste[i].feld` benennt einen Eintrag. Vorhanden ist ein Wert erst, wenn er
//! nicht leer ist — `""`, `null`, `[]` und `{}` fehlen.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Stand der Regeltabelle; steht in jeder Bewertung als `reviewed_at`.
pub const RULESET_VERSION: &str = "2026-12-11";

const PRODUCT_SNIPPET_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/product-snippet";
const MERCHANT_LISTING_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/merchant-listing";
const ARTICLE_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/article";
const BREADCRUMB_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/breadcrumb";
const ORGANIZATION_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/organization";
const LOCAL_BUSINESS_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/local-business";
const FAQ_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/faqpage";
const EVENT_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/event";
const RECIPE_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/recipe";
const VIDEO_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/video";
const JOB_POSTING_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/job-posting";
const SOFTWARE_APP_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/software-app";
const PROFILE_PAGE_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/profile-page";
const CAROUSEL_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/carousel";
const IMAGE_METADATA_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/image-license-metadata";
const PAYWALLED_CONTENT_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/paywalled-content";
const DISCUSSION_FORUM_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/discussion-forum";
const QA_PAGE_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/qapage";
const COURSE_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/course";
const EMPLOYER_RATING_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/employer-rating";
const REVIEW_SNIPPET_SOURCE: &str =
    "https://developers.google.com/search/docs/appearance/structured-data/review-snippet";
const WEBPAGE_SOURCE: &str = "https://schema.org/WebPage";
const WEBSITE_SOURCE: &str = "https://schema.org/WebSite";
const PERSON_SOURCE: &str = "https://schema.org/Person";
const SERVICE_SOURCE: &str = "https://schema.org/Service";
const SOFTWARE_SOURCE_CODE_SOURCE: &str = "https://schema.org/SoftwareSourceCode";
const CREATIVE_WORK_SOURCE: &str = "https://schema.org/CreativeWork";
const COLLECTION_PAGE_SOURCE: &str = "https://schema.org/CollectionPage";

/// Das Suchmerkmal, für das ein Knoten bewertet wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemaFeature {
    ProductSnippet,
    MerchantListing,
    Article,
    Breadcrumb,
    Organization,
    LocalBusiness,
    Faq,
    Event,
    Recipe,
    Video,
    JobPosting,
    SoftwareApplication,
    ProfilePage,
    ItemList,
    WebPage,
    WebSite,
    Person,
    Service,
    SoftwareSourceCode,
    CreativeWork,
    CollectionPage,
    ImageMetadata,
    PaywalledContent,
    DiscussionForum,
    QaPage,
    CourseList,
    EmployerAggregateRating,
    ReviewSnippet,
}

impl SchemaFeature {
    /// Alle Merkmale in Deklarationsreihenfolge — für Hosts, die ein Inventar
    /// oder eine Abdeckung darüber führen.
    pub const ALL: [SchemaFeature; 28] = [
        Self::ProductSnippet,
        Self::MerchantListing,
        Self::Article,
        Self::Breadcrumb,
        Self::Organization,
        Self::LocalBusiness,
        Self::Faq,
        Self::Event,
        Self::Recipe,
        Self::Video,
        Self::JobPosting,
        Self::SoftwareApplication,
        Self::ProfilePage,
        Self::ItemList,
        Self::WebPage,
        Self::WebSite,
        Self::Person,
        Self::Service,
        Self::SoftwareSourceCode,
        Self::CreativeWork,
        Self::CollectionPage,
        Self::ImageMetadata,
        Self::PaywalledContent,
        Self::DiscussionForum,
        Self::QaPage,
        Self::CourseList,
        Self::EmployerAggregateRating,
        Self::ReviewSnippet,
    ];

    /// Stabiler Schlüssel, gleich der serde-Form.
    pub fn key(self) -> &'static str {
        match self {
            Self::ProductSnippet => "product_snippet",
            Self::MerchantListing => "merchant_listing",
            Self::Article => "article",
            Self::Breadcrumb => "breadcrumb",
            Self::Organization => "organization",
            Self::LocalBusiness => "local_business",
            Self::Faq => "faq",
            Self::Event => "event",
            Self::Recipe => "recipe",
            Self::Video => "video",
            Self::JobPosting => "job_posting",
            Self::SoftwareApplication => "software_application",
            Self::ProfilePage => "profile_page",
            Self::ItemList => "item_list",
            Self::WebPage => "web_page",
            Self::WebSite => "web_site",
            Self::Person => "person",
            Self::Service => "service",
            Self::SoftwareSourceCode => "software_source_code",
            Self::CreativeWork => "creative_work",
            Self::CollectionPage => "collection_page",
            Self::ImageMetadata => "image_metadata",
            Self::PaywalledContent => "paywalled_content",
            Self::DiscussionForum => "discussion_forum",
            Self::QaPage => "qa_page",
            Self::CourseList => "course_list",
            Self::EmployerAggregateRating => "employer_aggregate_rating",
            Self::ReviewSnippet => "review_snippet",
        }
    }
}

/// Wie verfügbar das Merkmal bei Google ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemaFeatureAvailability {
    General,
    /// Google zeigt für das Merkmal kein Rich-Ergebnis mehr und hat die
    /// Dokumentation entfernt. Das Schema bleibt gültig schema.org.
    Retired,
    ContextDependent,
}

/// Ergebnis der Pflichtprüfung einer Bewertung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemaRequirementStatus {
    MeetsRequiredProperties,
    MissingRequiredProperties,
    RecommendationsOnly,
    NotEvaluated,
}

/// Bewertung eines Knotens für ein Merkmal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaRuleAssessment {
    pub node_index: usize,
    pub schema_type: String,
    pub feature: SchemaFeature,
    pub availability: SchemaFeatureAvailability,
    pub requirement_status: SchemaRequirementStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_required: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_recommended: Vec<String>,
    /// Bedingungen, die sich aus dem Knoten allein nicht feststellen lassen.
    /// Sie zählen nie als fehlendes Feld.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_review: Vec<ManualReview>,
    /// Anteil vorhandener Empfehlungen in Prozent, abgerundet; `None`, wenn
    /// das Profil keine Empfehlungen kennt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_score: Option<u32>,
    pub source_url: String,
    pub reviewed_at: String,
}

/// Was nur von Hand zu prüfen ist. **Daten, keine Formulierung** — den Text
/// dazu bildet der Host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManualReview {
    /// Ist die Seite eine kaufbare Produktdetailseite? Erst dann gelten die
    /// Merchant-Listing-Anforderungen.
    MerchantListingContext,
    /// Behält die abgesagte Veranstaltung `startDate` und Ort?
    CancelledEventKeepsDetails,
    /// Eine einzelne, buchbare, öffentliche Veranstaltung, alle Angaben
    /// sichtbar?
    EventIsSinglePublicEvent,
    /// Nur eines von `cookTime` und `prepTime` angegeben; Google empfiehlt
    /// beide gemeinsam.
    RecipeCookAndPrepTime,
    /// Ein Gericht, Zutaten und Anleitung wie im sichtbaren Rezept?
    RecipeMatchesVisibleRecipe,
    /// Genau eine offene Stelle mit sichtbarem Bewerbungsweg?
    JobPostingIsOpenPosition,
    /// Bewertung sichtbar, echt und auf diese Anwendung bezogen?
    SoftwareRatingIsGenuine,
    /// Geht es auf der Seite hauptsächlich um eine Person oder Organisation?
    ProfilePageSubject,
    /// Jede URL eindeutig und kanonisch, in der sichtbaren Liste enthalten?
    ItemListCanonicalUrls,
    /// Organisation oder lokales Unternehmen mit eigener Bewertung: Google
    /// schließt selbst gesteuerte Bewertungen vom Sterne-Ergebnis aus.
    ReviewNotSelfServing,
}

/// Ob ein Produkt auf einer kaufbaren Detailseite steht. Nur dann bewertet
/// [`assess_node`] das Merchant Listing; sonst `NotEvaluated`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProductRuleContext {
    MerchantProductDetail,
    EditorialProduct,
    #[default]
    Indeterminate,
}

/// Bewertet einen Knoten für einen seiner Typen. Ein Typ ohne Profil ergibt
/// nichts; ein Produkt ergibt zwei Bewertungen (Product Snippet und Merchant
/// Listing). Ein Werk mit `isAccessibleForFree: false` ergibt zusätzlich die
/// Bewertung für Paywall-Inhalte, neben dem Profil seines Typs. Ein Knoten
/// eines von Googles Rezensions-Snippet unterstützten Typs mit `review` oder
/// `aggregateRating` ergibt zusätzlich die Bewertung dieser Angaben.
/// `node_index` wird unverändert übernommen.
pub fn assess_node(
    node_index: usize,
    schema_type: &str,
    content: &Value,
    product_context: ProductRuleContext,
) -> Vec<SchemaRuleAssessment> {
    let mut results = assess_profile(node_index, schema_type, content, product_context);
    if super::vocab::is_subtype_of(schema_type, "CreativeWork") && is_paywalled(content) {
        results.push(assess_paywalled_content(node_index, schema_type, content));
    }
    if REVIEW_SNIPPET_ITEM_TYPES
        .iter()
        .any(|item_type| super::vocab::is_subtype_of(schema_type, item_type))
    {
        results.extend(assess_review_snippet_host(node_index, schema_type, content));
    }
    if has_unresolved_reference(content) {
        for result in &mut results {
            reconcile_unresolved_references(content, result);
        }
    }
    results
}

fn has_unresolved_reference(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(has_unresolved_reference),
        Value::Object(map) => {
            map.get(super::parse::UNRESOLVED_BUDGET_KEY)
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || map.values().any(has_unresolved_reference)
        }
        _ => false,
    }
}

fn requirement_hits_unresolved(content: &Value, requirement: &str) -> bool {
    requirement.split('|').any(|branch| {
        let trimmed = branch.trim();
        let end = trimmed
            .as_bytes()
            .iter()
            .position(|&b| matches!(b, b'.' | b'[' | b' ' | b'='))
            .unwrap_or(trimmed.len());
        content
            .get(&trimmed[..end])
            .is_some_and(has_unresolved_reference)
    })
}

/// „Lief nicht" ist nicht „bestanden" — und auch kein Fehlalarm: berührt eine
/// fehlende Pflicht- oder Empfehlungsangabe einen wegen des Budgets
/// unaufgelösten `@id`-Verweis, lässt sich die Bewertung nicht abschließen
/// (`NotEvaluated`).
fn reconcile_unresolved_references(content: &Value, result: &mut SchemaRuleAssessment) {
    if result.requirement_status == SchemaRequirementStatus::MissingRequiredProperties
        && result
            .missing_required
            .iter()
            .any(|req| requirement_hits_unresolved(content, req))
    {
        result.requirement_status = SchemaRequirementStatus::NotEvaluated;
        result.missing_required.clear();
        result.missing_recommended.clear();
        result.quality_score = None;
        return;
    }
    if result
        .missing_recommended
        .iter()
        .any(|req| requirement_hits_unresolved(content, req))
    {
        if result.requirement_status == SchemaRequirementStatus::RecommendationsOnly {
            result.requirement_status = SchemaRequirementStatus::NotEvaluated;
            result.missing_recommended.clear();
            result.quality_score = None;
        } else {
            result
                .missing_recommended
                .retain(|req| !requirement_hits_unresolved(content, req));
            result.quality_score = None;
        }
    }
}

fn assess_profile(
    node_index: usize,
    schema_type: &str,
    content: &Value,
    product_context: ProductRuleContext,
) -> Vec<SchemaRuleAssessment> {
    match schema_type {
        "Product" => assess_product(node_index, content, product_context),
        "Article" | "BlogPosting" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::Article,
            SchemaFeatureAvailability::General,
            &[],
            &[
                "author",
                "dateModified",
                "datePublished",
                "headline",
                "image",
            ],
            content,
            ARTICLE_SOURCE,
        )],
        "NewsArticle" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::Article,
            SchemaFeatureAvailability::General,
            &[],
            &[
                "author",
                "dateModified",
                "datePublished",
                "headline",
                "image",
                "publisher",
            ],
            content,
            ARTICLE_SOURCE,
        )],
        "BreadcrumbList" => vec![assess_breadcrumb(node_index, content)],
        "Organization" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::Organization,
            SchemaFeatureAvailability::General,
            &[],
            &["name", "url", "logo", "address", "telephone", "sameAs"],
            content,
            ORGANIZATION_SOURCE,
        )],
        "LocalBusiness" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::LocalBusiness,
            SchemaFeatureAvailability::General,
            &["name", "address"],
            &[
                "telephone",
                "url",
                "openingHoursSpecification",
                "image",
                "priceRange",
                "geo",
            ],
            content,
            LOCAL_BUSINESS_SOURCE,
        )],
        "FAQPage" => vec![assess_faq(node_index, content)],
        "Event" => vec![assess_event(node_index, content)],
        "Recipe" => vec![assess_recipe(node_index, content)],
        "VideoObject" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::Video,
            SchemaFeatureAvailability::General,
            &["name", "thumbnailUrl", "uploadDate"],
            &[
                "contentUrl | embedUrl",
                "description",
                "duration",
                "interactionStatistic",
                "regionsAllowed",
            ],
            content,
            VIDEO_SOURCE,
        )],
        "JobPosting" => vec![assess_job_posting(node_index, content)],
        "SoftwareApplication" | "WebApplication" | "MobileApplication" => {
            vec![assess_software_application(
                node_index,
                schema_type,
                content,
            )]
        }
        "ProfilePage" => vec![assess_profile_page(node_index, content)],
        "CollectionPage" => vec![
            assessment(
                node_index,
                schema_type,
                SchemaFeature::ItemList,
                SchemaFeatureAvailability::ContextDependent,
                &[],
                &["name", "url", "mainEntity | hasPart"],
                content,
                CAROUSEL_SOURCE,
            ),
            assessment(
                node_index,
                schema_type,
                SchemaFeature::CollectionPage,
                SchemaFeatureAvailability::ContextDependent,
                &[],
                &["name", "mainEntity", "primaryImageOfPage", "isPartOf"],
                content,
                COLLECTION_PAGE_SOURCE,
            ),
        ],
        "ItemList" => {
            let mut results = vec![assess_item_list(node_index, content)];
            results.extend(assess_course_list(node_index, content));
            results
        }
        "ImageObject" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::ImageMetadata,
            SchemaFeatureAvailability::General,
            // Google: `url` ist Rückfall, `contentUrl` wird empfohlen.
            &[
                "contentUrl | url",
                "creator | creditText | copyrightNotice | license",
            ],
            &[
                "contentUrl",
                "creator",
                "creditText",
                "copyrightNotice",
                "license",
                "acquireLicensePage",
            ],
            content,
            IMAGE_METADATA_SOURCE,
        )],
        "DiscussionForumPosting" | "SocialMediaPosting" => {
            // Beide waren bisher Artikel (schema.org: SocialMediaPosting ⊂ Article).
            let mut results = vec![assess_discussion_forum(node_index, schema_type, content)];
            results.extend(assess_as_parent(
                node_index,
                schema_type,
                "Article",
                content,
                product_context,
            ));
            results
        }
        "QAPage" => {
            let mut results = vec![assess_qa_page(node_index, content)];
            results.extend(assess_as_parent(
                node_index,
                schema_type,
                "WebPage",
                content,
                product_context,
            ));
            results
        }
        "Course" => vec![assess_course(node_index, content)],
        "EmployerAggregateRating" => vec![assess_employer_rating(node_index, content)],
        "Review" => {
            let mut result = assessment(
                node_index,
                schema_type,
                SchemaFeature::ReviewSnippet,
                SchemaFeatureAvailability::General,
                &["author", "itemReviewed.name", "reviewRating.ratingValue"],
                if on_default_scale(content, "reviewRating.ratingValue") {
                    &["datePublished"]
                } else {
                    &[
                        "datePublished",
                        "reviewRating.bestRating",
                        "reviewRating.worstRating",
                    ]
                },
                content,
                REVIEW_SNIPPET_SOURCE,
            );
            check_reviewed_type(&mut result, content);
            check_author_name_length(&mut result, content, "");
            finalize_required_status(&mut result);
            vec![result]
        }
        "AggregateRating" => {
            let mut result = assessment(
                node_index,
                schema_type,
                SchemaFeature::ReviewSnippet,
                SchemaFeatureAvailability::General,
                &[
                    "itemReviewed.name",
                    "ratingValue",
                    "ratingCount | reviewCount",
                ],
                if on_default_scale(content, "ratingValue") {
                    &[]
                } else {
                    &["bestRating", "worstRating"]
                },
                content,
                REVIEW_SNIPPET_SOURCE,
            );
            check_reviewed_type(&mut result, content);
            finalize_required_status(&mut result);
            vec![result]
        }
        "WebPage" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::WebPage,
            SchemaFeatureAvailability::ContextDependent,
            &[],
            &["name", "url", "description", "inLanguage", "isPartOf"],
            content,
            WEBPAGE_SOURCE,
        )],
        "WebSite" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::WebSite,
            SchemaFeatureAvailability::ContextDependent,
            &[],
            &["name", "url", "alternateName", "inLanguage", "publisher"],
            content,
            WEBSITE_SOURCE,
        )],
        "Person" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::Person,
            SchemaFeatureAvailability::ContextDependent,
            &[],
            &["name", "url", "image", "jobTitle", "worksFor", "sameAs"],
            content,
            PERSON_SOURCE,
        )],
        "Service" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::Service,
            SchemaFeatureAvailability::ContextDependent,
            &[],
            &[
                "serviceType",
                "provider",
                "areaServed",
                "offers | hasOfferCatalog",
                "audience",
            ],
            content,
            SERVICE_SOURCE,
        )],
        "SoftwareSourceCode" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::SoftwareSourceCode,
            SchemaFeatureAvailability::ContextDependent,
            &[],
            &["codeRepository", "programmingLanguage", "author", "license"],
            content,
            SOFTWARE_SOURCE_CODE_SOURCE,
        )],
        "CreativeWork" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::CreativeWork,
            SchemaFeatureAvailability::ContextDependent,
            &[],
            &["name", "description", "url", "inLanguage"],
            content,
            CREATIVE_WORK_SOURCE,
        )],
        "CreativeWorkSeries" => vec![assessment(
            node_index,
            schema_type,
            SchemaFeature::CreativeWork,
            SchemaFeatureAvailability::ContextDependent,
            &[],
            &["name", "description", "url", "inLanguage", "hasPart"],
            content,
            CREATIVE_WORK_SOURCE,
        )],
        other if super::vocab::is_subtype_of(other, "LocalBusiness") => assess_as_parent(
            node_index,
            schema_type,
            "LocalBusiness",
            content,
            product_context,
        ),
        other if super::vocab::is_subtype_of(other, "WebPage") => {
            assess_as_parent(node_index, schema_type, "WebPage", content, product_context)
        }
        other if super::vocab::is_subtype_of(other, "Organization") => assess_as_parent(
            node_index,
            schema_type,
            "Organization",
            content,
            product_context,
        ),
        other if super::vocab::is_subtype_of(other, "Article") => {
            assess_as_parent(node_index, schema_type, "Article", content, product_context)
        }
        _ => Vec::new(),
    }
}

fn assess_as_parent(
    node_index: usize,
    concrete_type: &str,
    parent_type: &str,
    content: &Value,
    product_context: ProductRuleContext,
) -> Vec<SchemaRuleAssessment> {
    let mut results = assess_profile(node_index, parent_type, content, product_context);
    for result in &mut results {
        result.schema_type = concrete_type.to_string();
    }
    results
}

/// Die Felder, die ein Host für einen Typ im Inventar zeigt — unabhängig
/// davon, ob der Typ ein Bewertungsprofil hat.
pub fn inventory_fields(schema_type: &str) -> &'static [&'static str] {
    match schema_type {
        "Product" => &["name", "offers", "review", "aggregateRating", "image"],
        "Article" | "BlogPosting" | "NewsArticle" => &[
            "headline",
            "author",
            "datePublished",
            "dateModified",
            "image",
        ],
        "BreadcrumbList" => &["itemListElement"],
        "Organization" => &["name", "url", "logo", "address", "telephone", "sameAs"],
        "LocalBusiness" => &[
            "name",
            "address",
            "telephone",
            "openingHoursSpecification",
            "image",
            "priceRange",
            "geo",
            "url",
        ],
        "FAQPage" => &["mainEntity"],
        "Event" => &[
            "name",
            "startDate",
            "endDate",
            "location",
            "eventStatus",
            "image",
            "offers",
            "performer",
            "organizer",
        ],
        "Recipe" => &[
            "name",
            "image",
            "author",
            "datePublished",
            "description",
            "recipeIngredient",
            "recipeInstructions",
            "recipeYield",
            "prepTime",
            "cookTime",
            "totalTime",
            "nutrition",
        ],
        "VideoObject" => &[
            "name",
            "thumbnailUrl",
            "uploadDate",
            "contentUrl",
            "embedUrl",
            "description",
            "duration",
            "interactionStatistic",
        ],
        "JobPosting" => &[
            "title",
            "datePosted",
            "description",
            "hiringOrganization",
            "jobLocation",
            "jobLocationType",
            "applicantLocationRequirements",
            "validThrough",
            "baseSalary",
        ],
        "SoftwareApplication" | "WebApplication" | "MobileApplication" => &[
            "name",
            "offers",
            "aggregateRating",
            "review",
            "applicationCategory",
            "operatingSystem",
        ],
        "ProfilePage" => &["mainEntity", "dateCreated", "dateModified"],
        "CollectionPage" => &["name", "url", "mainEntity", "hasPart"],
        "ItemList" => &["name", "itemListElement", "numberOfItems"],
        "Person" => &["name", "url", "image", "jobTitle", "worksFor", "sameAs"],
        "WebSite" => &["name", "url", "alternateName"],
        "WebPage" => &[
            "name",
            "description",
            "url",
            "image",
            "inLanguage",
            "author",
            "publisher",
        ],
        "ProfessionalService"
        | "Service"
        | "LegalService"
        | "AccountingService"
        | "FinancialService"
        | "HVACBusiness"
        | "Dentist"
        | "Physician"
        | "Attorney" => &[
            "name",
            "description",
            "url",
            "telephone",
            "address",
            "serviceType",
            "areaServed",
            "priceRange",
        ],
        _ => &[],
    }
}

fn assess_product(
    node_index: usize,
    content: &Value,
    product_context: ProductRuleContext,
) -> Vec<SchemaRuleAssessment> {
    let mut product_snippet = assessment(
        node_index,
        "Product",
        SchemaFeature::ProductSnippet,
        SchemaFeatureAvailability::General,
        &["name"],
        &[],
        content,
        PRODUCT_SNIPPET_SOURCE,
    );
    if !any_present(content, &["review", "aggregateRating", "offers"]) {
        product_snippet
            .missing_required
            .push("review | aggregateRating | offers".to_string());
        product_snippet.requirement_status = SchemaRequirementStatus::MissingRequiredProperties;
    }

    if is_present_at(content, "offers") {
        validate_product_snippet_offers(content, &mut product_snippet);
    }

    let merchant_listing = if product_context == ProductRuleContext::MerchantProductDetail {
        assess_merchant_listing(node_index, content)
    } else {
        SchemaRuleAssessment {
            node_index,
            schema_type: "Product".to_string(),
            feature: SchemaFeature::MerchantListing,
            availability: SchemaFeatureAvailability::ContextDependent,
            requirement_status: SchemaRequirementStatus::NotEvaluated,
            missing_required: Vec::new(),
            missing_recommended: Vec::new(),
            manual_review: vec![ManualReview::MerchantListingContext],
            quality_score: None,
            source_url: MERCHANT_LISTING_SOURCE.to_string(),
            reviewed_at: RULESET_VERSION.to_string(),
        }
    };

    vec![product_snippet, merchant_listing]
}

fn assess_event(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "Event",
        SchemaFeature::Event,
        SchemaFeatureAvailability::General,
        &["location", "name", "startDate"],
        &[
            "description",
            "endDate",
            "eventStatus",
            "image",
            "offers",
            "organizer",
            "performer",
        ],
        content,
        EVENT_SOURCE,
    );

    if is_value_ending_with(content, "eventStatus", "EventRescheduled")
        && !is_present_at(content, "previousStartDate")
    {
        result
            .missing_required
            .push("previousStartDate (when eventStatus is EventRescheduled)".to_string());
    }
    if is_value_ending_with(content, "eventStatus", "EventCancelled") {
        result
            .manual_review
            .push(ManualReview::CancelledEventKeepsDetails);
    }
    result
        .manual_review
        .push(ManualReview::EventIsSinglePublicEvent);
    finalize_required_status(&mut result);
    result
}

fn assess_recipe(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "Recipe",
        SchemaFeature::Recipe,
        SchemaFeatureAvailability::General,
        &["image", "name"],
        &[
            "author",
            "datePublished",
            "description",
            "recipeIngredient",
            "recipeInstructions",
            "recipeYield",
            "totalTime",
        ],
        content,
        RECIPE_SOURCE,
    );

    if is_present_at(content, "nutrition.calories") && !is_present_at(content, "recipeYield") {
        result
            .missing_required
            .push("recipeYield (when nutrition.calories is present)".to_string());
    }
    if is_present_at(content, "cookTime") != is_present_at(content, "prepTime") {
        result
            .manual_review
            .push(ManualReview::RecipeCookAndPrepTime);
    }
    result
        .manual_review
        .push(ManualReview::RecipeMatchesVisibleRecipe);
    finalize_required_status(&mut result);
    result
}

fn assess_job_posting(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "JobPosting",
        SchemaFeature::JobPosting,
        SchemaFeatureAvailability::General,
        &["datePosted", "description", "hiringOrganization", "title"],
        &["baseSalary", "employmentType", "identifier", "validThrough"],
        content,
        JOB_POSTING_SOURCE,
    );

    let remote = is_value_ending_with(content, "jobLocationType", "TELECOMMUTE");
    if remote {
        if !is_present_at(content, "applicantLocationRequirements") {
            result
                .missing_required
                .push("applicantLocationRequirements (for a fully remote job)".to_string());
        }
    } else if !is_present_at(content, "jobLocation") {
        result
            .missing_required
            .push("jobLocation | remote-job properties".to_string());
    }
    result
        .manual_review
        .push(ManualReview::JobPostingIsOpenPosition);
    finalize_required_status(&mut result);
    result
}

fn assess_software_application(
    node_index: usize,
    schema_type: &str,
    content: &Value,
) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        schema_type,
        SchemaFeature::SoftwareApplication,
        SchemaFeatureAvailability::General,
        &["name", "offers.price", "aggregateRating | review"],
        &["applicationCategory", "operatingSystem"],
        content,
        SOFTWARE_APP_SOURCE,
    );

    if number_at(content, "offers.price").is_some_and(|price| price > 0.0)
        && !is_present_at(content, "offers.priceCurrency")
    {
        result
            .missing_recommended
            .push("offers.priceCurrency (when price is greater than 0)".to_string());
    }
    result
        .manual_review
        .push(ManualReview::SoftwareRatingIsGenuine);
    result
}

fn assess_profile_page(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "ProfilePage",
        SchemaFeature::ProfilePage,
        SchemaFeatureAvailability::General,
        &["mainEntity", "mainEntity.name"],
        &["dateCreated", "dateModified"],
        content,
        PROFILE_PAGE_SOURCE,
    );
    if is_present_at(content, "mainEntity")
        && !any_value_ending_with(content, "mainEntity.@type", &["Person", "Organization"])
    {
        result
            .missing_required
            .push("mainEntity.@type = Person | Organization".to_string());
    }
    result.manual_review.push(ManualReview::ProfilePageSubject);
    finalize_required_status(&mut result);
    result
}

fn assess_item_list(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "ItemList",
        SchemaFeature::ItemList,
        SchemaFeatureAvailability::ContextDependent,
        &["itemListElement"],
        &["name", "numberOfItems"],
        content,
        CAROUSEL_SOURCE,
    );
    for (index, item) in values_at(content, "itemListElement").iter().enumerate() {
        if !is_present_at(item, "position") {
            result
                .missing_required
                .push(format!("itemListElement[{index}].position"));
        }
        // Google, Carousel: auf der Übersichtsseite trägt der Eintrag `url`, bei allen
        // Einträgen auf einer Seite steht die URL im eingebetteten `item` (`item.url`).
        if !any_present(item, &["url", "item.url"]) {
            result.missing_required.push(format!(
                "itemListElement[{index}].url | itemListElement[{index}].item.url"
            ));
        }
    }
    result
        .manual_review
        .push(ManualReview::ItemListCanonicalUrls);
    finalize_required_status(&mut result);
    result
}

fn assess_merchant_listing(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "Product",
        SchemaFeature::MerchantListing,
        SchemaFeatureAvailability::ContextDependent,
        &["name", "image", "offers"],
        &["description", "sku", "brand.name", "offers.availability"],
        content,
        MERCHANT_LISTING_SOURCE,
    );

    let offers = values_at(content, "offers");
    if !offers.is_empty() {
        for (index, offer) in offers.iter().enumerate() {
            let prefix = if offers.len() == 1 {
                "offers".to_string()
            } else {
                format!("offers[{index}]")
            };
            let offer_types = string_values(offer.get("@type"));
            if !offer_types.contains(&"Offer") {
                result
                    .missing_required
                    .push(format!("{prefix}.@type = Offer"));
            }
            if !any_present(offer, &["price", "priceSpecification.price"]) {
                result.missing_required.push(format!(
                    "{prefix}.price | {prefix}.priceSpecification.price"
                ));
            }
            if !any_present(
                offer,
                &["priceCurrency", "priceSpecification.priceCurrency"],
            ) {
                result.missing_required.push(format!(
                    "{prefix}.priceCurrency | {prefix}.priceSpecification.priceCurrency"
                ));
            }
        }
    }
    finalize_required_status(&mut result);
    result
}

fn validate_product_snippet_offers(content: &Value, result: &mut SchemaRuleAssessment) {
    for (index, offer) in values_at(content, "offers").iter().enumerate() {
        let prefix = if values_at(content, "offers").len() == 1 {
            "offers".to_string()
        } else {
            format!("offers[{index}]")
        };
        let offer_types = string_values(offer.get("@type"));
        if offer_types.contains(&"AggregateOffer") {
            for property in ["lowPrice", "priceCurrency"] {
                if !is_present_at(offer, property) {
                    result.missing_required.push(format!("{prefix}.{property}"));
                }
            }
        } else if !any_present(offer, &["price", "priceSpecification.price"]) {
            result.missing_required.push(format!(
                "{prefix}.price | {prefix}.priceSpecification.price"
            ));
        }
    }
    finalize_required_status(result);
}

fn assess_faq(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "FAQPage",
        SchemaFeature::Faq,
        SchemaFeatureAvailability::Retired,
        &["mainEntity"],
        &[],
        content,
        FAQ_SOURCE,
    );
    // Google verlangt je `Question` den Fragetext (`name`) und
    // `acceptedAnswer`, je `Answer` den Antworttext (`text`).
    for (index, question) in values_at(content, "mainEntity").iter().enumerate() {
        if !is_present_at(question, "name") {
            result
                .missing_required
                .push(format!("mainEntity[{index}].name"));
        }
        if !is_present_at(question, "acceptedAnswer") {
            result
                .missing_required
                .push(format!("mainEntity[{index}].acceptedAnswer"));
        } else if !is_present_at(question, "acceptedAnswer.text") {
            result
                .missing_required
                .push(format!("mainEntity[{index}].acceptedAnswer.text"));
        }
    }
    finalize_required_status(&mut result);
    result
}

/// `isAccessibleForFree` ist `false`, auch als Zeichenkette (`"False"`) wie in
/// Googles Beispielen.
fn is_paywalled(content: &Value) -> bool {
    values_at_path(content, "isAccessibleForFree")
        .iter()
        .any(|value| is_false(value))
}

fn is_false(value: &Value) -> bool {
    match value {
        Value::Bool(value) => !value,
        Value::String(value) => value.trim().eq_ignore_ascii_case("false"),
        _ => false,
    }
}

/// Google: Pflicht ist `isAccessibleForFree`, hier die Bedingung der
/// Bewertung. `hasPart` mit `WebPageElement`, `isAccessibleForFree` und
/// `cssSelector` führt Google als empfohlen — je Eintrag geprüft, damit ein
/// vollständiger Abschnitt einen unvollständigen nicht verdeckt.
fn assess_paywalled_content(
    node_index: usize,
    schema_type: &str,
    content: &Value,
) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        schema_type,
        SchemaFeature::PaywalledContent,
        SchemaFeatureAvailability::General,
        &[],
        &[],
        content,
        PAYWALLED_CONTENT_SOURCE,
    );
    let parts = values_at(content, "hasPart");
    let mut recommended = 0usize;
    if parts.is_empty() {
        result.missing_recommended.push("hasPart".to_string());
        recommended = 1;
    }
    for (index, part) in parts.iter().enumerate() {
        let is_element = super::parse::extract_types(part)
            .iter()
            .any(|t| t == "WebPageElement");
        let paywalled_part = values_at_path(part, "isAccessibleForFree")
            .iter()
            .any(|value| is_false(value));
        for (ok, path) in [
            (is_element, "@type"),
            (paywalled_part, "isAccessibleForFree"),
            (is_present_at(part, "cssSelector"), "cssSelector"),
        ] {
            recommended += 1;
            if !ok {
                result
                    .missing_recommended
                    .push(format!("hasPart[{index}].{path}"));
            }
        }
    }
    result.quality_score =
        Some(((recommended - result.missing_recommended.len()) * 100 / recommended) as u32);
    result
}

/// Typen, für die Google Rezensions-Snippets dokumentiert (Review snippet,
/// „Supported types“). Untertypen zählen mit.
const REVIEW_SNIPPET_ITEM_TYPES: &[&str] = &[
    "Book",
    "Course",
    "CreativeWorkSeason",
    "CreativeWorkSeries",
    "Episode",
    "Event",
    "Game",
    "HowTo",
    "LocalBusiness",
    "MediaObject",
    "Movie",
    "MusicPlaylist",
    "MusicRecording",
    "Organization",
    "Product",
    "Recipe",
    "SoftwareApplication",
];

/// Google, Review snippet: ein eigenständiger `Review` oder `AggregateRating`
/// braucht ein `itemReviewed` eines unterstützten Typs (oder Untertyps). Wie
/// beim Employer-Profil zählt auch ein `itemReviewed` ohne `@type` als
/// Verstoß; fehlt `itemReviewed` ganz, meldet das schon `itemReviewed.name`.
fn check_reviewed_type(result: &mut SchemaRuleAssessment, content: &Value) {
    let reviewed = values_at(content, "itemReviewed");
    if !reviewed.is_empty()
        && !reviewed.iter().any(|node| {
            super::parse::extract_types(node).iter().any(|t| {
                REVIEW_SNIPPET_ITEM_TYPES
                    .iter()
                    .any(|supported| super::vocab::is_subtype_of(t, supported))
            })
        })
    {
        result
            .missing_required
            .push("itemReviewed.@type = supported type".to_string());
    }
}

/// Google, Review snippet: der Autorenname eines `Review` muss kürzer als 100
/// Zeichen sein, sonst ist die Seite für das autorenbasierte Snippet nicht
/// zulässig. `prefix` ist `""` oder `"review[i]."`.
fn check_author_name_length(result: &mut SchemaRuleAssessment, review: &Value, prefix: &str) {
    let too_long = values_at(review, "author").into_iter().any(|author| {
        let name = match author {
            Value::String(name) => Some(name.as_str()),
            _ => author.get("name").and_then(Value::as_str),
        };
        name.is_some_and(|name| name.chars().count() >= 100)
    });
    if too_long {
        result
            .missing_required
            .push(format!("{prefix}author.name < 100 characters"));
    }
}

/// Google, Review snippet: `Review` braucht `author` und
/// `reviewRating.ratingValue`, `AggregateRating` `ratingValue` und
/// `ratingCount` oder `reviewCount`; `itemReviewed` entfällt, wenn die Angabe
/// im bewerteten Knoten steckt — dann zählt dessen `name`. Ohne `review` und
/// `aggregateRating` gibt es nichts zu bewerten. Googles
/// `EmployerAggregateRating` hat ein eigenes Profil.
fn assess_review_snippet_host(
    node_index: usize,
    schema_type: &str,
    content: &Value,
) -> Option<SchemaRuleAssessment> {
    let reviews = values_at(content, "review");
    let ratings: Vec<&Value> = values_at(content, "aggregateRating")
        .into_iter()
        .filter(|rating| {
            !super::parse::extract_types(rating)
                .iter()
                .any(|t| t == "EmployerAggregateRating")
        })
        .collect();
    if reviews.is_empty() && ratings.is_empty() {
        return None;
    }
    let mut result = assessment(
        node_index,
        schema_type,
        SchemaFeature::ReviewSnippet,
        SchemaFeatureAvailability::General,
        &["name"],
        &[],
        content,
        REVIEW_SNIPPET_SOURCE,
    );
    let mut recommended = 0usize;
    for (index, review) in reviews.iter().enumerate() {
        let prefix = indexed("review", reviews.len(), index);
        for property in ["author", "reviewRating.ratingValue"] {
            if !is_present_at(review, property) {
                result.missing_required.push(format!("{prefix}.{property}"));
            }
        }
        check_author_name_length(&mut result, review, &format!("{prefix}."));
        let scale_properties: &[&str] = if on_default_scale(review, "reviewRating.ratingValue") {
            &["datePublished"]
        } else {
            &[
                "datePublished",
                "reviewRating.bestRating",
                "reviewRating.worstRating",
            ]
        };
        for &property in scale_properties {
            recommended += 1;
            if !is_present_at(review, property) {
                result
                    .missing_recommended
                    .push(format!("{prefix}.{property}"));
            }
        }
    }
    for (index, rating) in ratings.iter().enumerate() {
        let prefix = indexed("aggregateRating", ratings.len(), index);
        if !is_present_at(rating, "ratingValue") {
            result
                .missing_required
                .push(format!("{prefix}.ratingValue"));
        }
        if !any_present(rating, &["ratingCount", "reviewCount"]) {
            result
                .missing_required
                .push(format!("{prefix}.ratingCount | {prefix}.reviewCount"));
        }
        let scale_properties: &[&str] = if on_default_scale(rating, "ratingValue") {
            &[]
        } else {
            &["bestRating", "worstRating"]
        };
        for &property in scale_properties {
            recommended += 1;
            if !is_present_at(rating, property) {
                result
                    .missing_recommended
                    .push(format!("{prefix}.{property}"));
            }
        }
    }
    result.quality_score = ((recommended - result.missing_recommended.len()) * 100)
        .checked_div(recommended)
        .map(|score| score as u32);
    if super::vocab::is_subtype_of(schema_type, "Organization") {
        result
            .manual_review
            .push(ManualReview::ReviewNotSelfServing);
    }
    finalize_required_status(&mut result);
    Some(result)
}

/// Google, Discussion forum: Pflicht sind `author` mit `author.name`,
/// `datePublished` und eines von `text`, `image`, `video`. Google nimmt die
/// Angabe aus, wenn der Beitrag eine andere Seite mit eigener `url` abbildet
/// (spätere Seiten eines Threads, Kategorieseiten); das lässt sich im Markup
/// nicht erkennen und bleibt Sache des Hosts.
fn assess_discussion_forum(
    node_index: usize,
    schema_type: &str,
    content: &Value,
) -> SchemaRuleAssessment {
    assessment(
        node_index,
        schema_type,
        SchemaFeature::DiscussionForum,
        SchemaFeatureAvailability::General,
        &[
            "author",
            "author.name",
            "datePublished",
            "text | image | video",
        ],
        &[
            "author.url",
            "comment",
            "commentCount",
            "dateModified",
            "headline",
            "interactionStatistic",
            "isPartOf",
            "url",
        ],
        content,
        DISCUSSION_FORUM_SOURCE,
    )
}

/// Google, Q&A page: `QAPage.mainEntity` ist die `Question` mit `name`,
/// `answerCount` (auch 0) und `acceptedAnswer` oder `suggestedAnswer`; jede
/// `Answer` braucht `text`. Empfohlen am Fragenden und an den Antworten.
fn assess_qa_page(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "QAPage",
        SchemaFeature::QaPage,
        SchemaFeatureAvailability::General,
        &["mainEntity"],
        &[],
        content,
        QA_PAGE_SOURCE,
    );
    let questions = values_at(content, "mainEntity");
    let mut recommended = 0usize;
    for (index, question) in questions.iter().enumerate() {
        let prefix = indexed("mainEntity", questions.len(), index);
        for property in ["name", "answerCount"] {
            if !is_present_at(question, property) {
                result.missing_required.push(format!("{prefix}.{property}"));
            }
        }
        if !any_present(question, &["acceptedAnswer", "suggestedAnswer"]) {
            result.missing_required.push(format!(
                "{prefix}.acceptedAnswer | {prefix}.suggestedAnswer"
            ));
        }
        for property in ["author", "datePublished", "text", "upvoteCount"] {
            recommended += 1;
            if !is_present_at(question, property) {
                result
                    .missing_recommended
                    .push(format!("{prefix}.{property}"));
            }
        }
        for key in ["acceptedAnswer", "suggestedAnswer"] {
            let answers = values_at(question, key);
            for (answer_index, answer) in answers.iter().enumerate() {
                let answer_prefix =
                    indexed(&format!("{prefix}.{key}"), answers.len(), answer_index);
                if !is_present_at(answer, "text") {
                    result
                        .missing_required
                        .push(format!("{answer_prefix}.text"));
                }
                for property in ["url", "author", "datePublished", "upvoteCount"] {
                    recommended += 1;
                    if !is_present_at(answer, property) {
                        result
                            .missing_recommended
                            .push(format!("{answer_prefix}.{property}"));
                    }
                }
            }
        }
    }
    result.quality_score = ((recommended - result.missing_recommended.len()) * 100)
        .checked_div(recommended)
        .map(|score| score as u32);
    finalize_required_status(&mut result);
    result
}

/// Google, Course list: Pflicht je Kurs `name` und `description`, empfohlen
/// `provider`. Die Kursinfo (einzelne Kursseite) hat Google eingestellt; die
/// Kursliste gilt nur im Karussell einer Übersichtsseite, deshalb
/// `ContextDependent`.
fn assess_course(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    assessment(
        node_index,
        "Course",
        SchemaFeature::CourseList,
        SchemaFeatureAvailability::ContextDependent,
        &["name", "description"],
        &["provider"],
        content,
        COURSE_SOURCE,
    )
}

/// Google, Course list: ein Karussell aus `ItemList` mit `Course`-Einträgen,
/// mindestens drei, je mit `name` und `description` (empfohlen `provider`).
/// `position` und `url` prüft das `ItemList`-Profil. Eine Liste ohne
/// `Course`-Eintrag ist keine Kursliste.
fn assess_course_list(node_index: usize, content: &Value) -> Option<SchemaRuleAssessment> {
    let courses: Vec<(usize, &Value)> = values_at(content, "itemListElement")
        .into_iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let course = entry.get("item").unwrap_or(entry);
            super::parse::extract_types(course)
                .iter()
                .any(|t| t == "Course")
                .then_some((index, course))
        })
        .collect();
    if courses.is_empty() {
        return None;
    }
    let mut result = assessment(
        node_index,
        "ItemList",
        SchemaFeature::CourseList,
        SchemaFeatureAvailability::ContextDependent,
        &[],
        &[],
        content,
        COURSE_SOURCE,
    );
    if courses.len() < 3 {
        result
            .missing_required
            .push("itemListElement (at least 3 courses)".to_string());
    }
    for &(index, course) in &courses {
        for property in ["name", "description"] {
            if !is_present_at(course, property) {
                result
                    .missing_required
                    .push(format!("itemListElement[{index}].item.{property}"));
            }
        }
        if !is_present_at(course, "provider") {
            result
                .missing_recommended
                .push(format!("itemListElement[{index}].item.provider"));
        }
    }
    result.quality_score =
        Some(((courses.len() - result.missing_recommended.len()) * 100 / courses.len()) as u32);
    finalize_required_status(&mut result);
    Some(result)
}

/// Google, Employer aggregate rating: Pflicht sind `itemReviewed` (eine
/// bestimmte `Organization`), `ratingValue` und `ratingCount` oder
/// `reviewCount`; empfohlen `bestRating` und `worstRating`.
fn assess_employer_rating(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "EmployerAggregateRating",
        SchemaFeature::EmployerAggregateRating,
        SchemaFeatureAvailability::General,
        &["itemReviewed", "ratingValue", "ratingCount | reviewCount"],
        &["bestRating", "worstRating"],
        content,
        EMPLOYER_RATING_SOURCE,
    );
    let reviewed = values_at(content, "itemReviewed");
    if !reviewed.is_empty()
        && !reviewed.iter().any(|item| {
            super::parse::extract_types(item)
                .iter()
                .any(|t| super::vocab::is_subtype_of(t, "Organization"))
        })
    {
        result
            .missing_required
            .push("itemReviewed.@type = Organization".to_string());
    }
    finalize_required_status(&mut result);
    result
}

/// Pfad eines Eintrags: ohne Index, wenn es nur einen gibt.
fn indexed(base: &str, len: usize, index: usize) -> String {
    if len == 1 {
        base.to_string()
    } else {
        format!("{base}[{index}]")
    }
}

fn assess_breadcrumb(node_index: usize, content: &Value) -> SchemaRuleAssessment {
    let mut result = assessment(
        node_index,
        "BreadcrumbList",
        SchemaFeature::Breadcrumb,
        SchemaFeatureAvailability::General,
        &["itemListElement"],
        &[],
        content,
        BREADCRUMB_SOURCE,
    );

    let items = content
        .get("itemListElement")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !items.is_empty() && items.len() < 2 {
        result
            .missing_required
            .push("itemListElement (minimum 2 entries)".to_string());
    }
    for (index, item) in items.iter().enumerate() {
        // Der Name darf auch am verlinkten Element stehen (`item.name`).
        if !any_present(item, &["name", "item.name"]) {
            result
                .missing_required
                .push(format!("itemListElement[{index}].name"));
        }
        if !is_present_at(item, "position") {
            result
                .missing_required
                .push(format!("itemListElement[{index}].position"));
        }
        if index + 1 < items.len() && !is_present_at(item, "item") {
            result
                .missing_required
                .push(format!("itemListElement[{index}].item"));
        }
    }
    finalize_required_status(&mut result);
    result
}

#[allow(clippy::too_many_arguments)]
fn assessment(
    node_index: usize,
    schema_type: &str,
    feature: SchemaFeature,
    availability: SchemaFeatureAvailability,
    required: &[&str],
    recommended: &[&str],
    content: &Value,
    source_url: &str,
) -> SchemaRuleAssessment {
    let missing_required = required
        .iter()
        .filter(|property| !is_requirement_present(content, property))
        .map(|property| (*property).to_string())
        .collect::<Vec<_>>();
    let missing_recommended = recommended
        .iter()
        .filter(|property| !is_requirement_present(content, property))
        .map(|property| (*property).to_string())
        .collect::<Vec<_>>();
    let requirement_status = if required.is_empty() {
        SchemaRequirementStatus::RecommendationsOnly
    } else if missing_required.is_empty() {
        SchemaRequirementStatus::MeetsRequiredProperties
    } else {
        SchemaRequirementStatus::MissingRequiredProperties
    };
    let quality_score = if recommended.is_empty() {
        None
    } else {
        Some(((recommended.len() - missing_recommended.len()) * 100 / recommended.len()) as u32)
    };

    SchemaRuleAssessment {
        node_index,
        schema_type: schema_type.to_string(),
        feature,
        availability,
        requirement_status,
        missing_required,
        missing_recommended,
        manual_review: Vec::new(),
        quality_score,
        source_url: source_url.to_string(),
        reviewed_at: RULESET_VERSION.to_string(),
    }
}

fn finalize_required_status(result: &mut SchemaRuleAssessment) {
    result.requirement_status = if result.missing_required.is_empty() {
        SchemaRequirementStatus::MeetsRequiredProperties
    } else {
        SchemaRequirementStatus::MissingRequiredProperties
    };
}

fn any_present(value: &Value, paths: &[&str]) -> bool {
    paths.iter().any(|path| is_present_at(value, path))
}

fn is_requirement_present(value: &Value, requirement: &str) -> bool {
    requirement
        .split('|')
        .map(str::trim)
        .any(|path| is_present_at(value, path))
}

fn is_value_ending_with(value: &Value, path: &str, suffix: &str) -> bool {
    values_at_path(value, path)
        .iter()
        .filter_map(|value| value.as_str())
        .any(|value| value.trim_end_matches('/').ends_with(suffix))
}

fn any_value_ending_with(value: &Value, path: &str, suffixes: &[&str]) -> bool {
    suffixes
        .iter()
        .any(|suffix| is_value_ending_with(value, path, suffix))
}

fn values_at_path<'a>(value: &'a Value, path: &str) -> Vec<&'a Value> {
    fn collect<'a>(value: &'a Value, parts: &[&str], output: &mut Vec<&'a Value>) {
        if parts.is_empty() {
            match value {
                Value::Array(values) => output.extend(values),
                _ => output.push(value),
            }
            return;
        }
        match value {
            Value::Array(values) => {
                for value in values {
                    collect(value, parts, output);
                }
            }
            Value::Object(values) => {
                if let Some(value) = values.get(parts[0]) {
                    collect(value, &parts[1..], output);
                }
            }
            _ => {}
        }
    }

    let mut output = Vec::new();
    collect(value, &path.split('.').collect::<Vec<_>>(), &mut output);
    output
}

/// Google, Review snippet: ohne `bestRating`/`worstRating` gilt die 5-Punkte-Skala von 1 bis 5.
/// Liegt der Wert darin, sind beide Angaben nichts, was fehlt. Prozent, Brüche und Werte
/// außerhalb von 1–5 deuten auf eine andere Skala und behalten die Empfehlung.
fn on_default_scale(value: &Value, rating_path: &str) -> bool {
    number_at(value, rating_path).is_some_and(|rating| (1.0..=5.0).contains(&rating))
}

fn number_at(value: &Value, path: &str) -> Option<f64> {
    values_at_path(value, path).into_iter().find_map(|value| {
        value
            .as_f64()
            .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
    })
}

fn is_present_at(value: &Value, path: &str) -> bool {
    is_present_parts(value, &path.split('.').collect::<Vec<_>>())
}

fn is_present_parts(value: &Value, parts: &[&str]) -> bool {
    if parts.is_empty() {
        return is_non_empty(value);
    }
    match value {
        Value::Array(values) => values.iter().any(|value| is_present_parts(value, parts)),
        Value::Object(values) => values
            .get(parts[0])
            .is_some_and(|value| is_present_parts(value, &parts[1..])),
        _ => false,
    }
}

fn is_non_empty(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(value) => !value.trim().is_empty(),
        Value::Array(values) => !values.is_empty(),
        Value::Object(values) => !values.is_empty(),
        _ => true,
    }
}

/// URL-Eigenschaften, für die Google Search Central absolute `http(s)://`-URLs verlangt.
const URL_FIELDS: &[&str] = &[
    "url",
    "image",
    "logo",
    "thumbnailUrl",
    "contentUrl",
    "embedUrl",
    "item",
    "sameAs",
    "publishingPrinciples",
];

/// Findet relative (nicht mit `http://` oder `https://` beginnende) URL-Werte in
/// bekannten schema.org-URL-Eigenschaften eines JSON-LD-Knotens.
///
/// Gibt `(pfad, wert)`-Paare zurück, z. B. `("image.url", "/img/hero.jpg")` oder
/// `("itemListElement[0].item", "/blog/")`.
pub fn relative_url_fields(content: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    collect_relative_urls(content, "", false, &mut out);
    out
}

fn collect_relative_urls(
    value: &Value,
    prefix: &str,
    expect_url: bool,
    out: &mut Vec<(String, String)>,
) {
    match value {
        Value::String(s) if expect_url => {
            let trimmed = s.trim();
            let b = trimmed.as_bytes();
            let is_http = b
                .get(..8)
                .is_some_and(|p| p.eq_ignore_ascii_case(b"https://"))
                || b.get(..7)
                    .is_some_and(|p| p.eq_ignore_ascii_case(b"http://"));
            if !trimmed.is_empty() && !is_http {
                out.push((prefix.to_string(), trimmed.to_string()));
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let path = if prefix.is_empty() {
                    format!("[{idx}]")
                } else {
                    format!("{prefix}[{idx}]")
                };
                collect_relative_urls(item, &path, expect_url, out);
            }
        }
        Value::Object(map) => {
            for (key, val) in map {
                if key.starts_with('@') {
                    continue;
                }
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                let is_url_field = URL_FIELDS.contains(&key.as_str());
                collect_relative_urls(val, &path, is_url_field, out);
            }
        }
        _ => {}
    }
}

fn values_at<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    match value.get(key) {
        Some(Value::Array(values)) => values.iter().collect(),
        Some(value) if is_non_empty(value) => vec![value],
        _ => Vec::new(),
    }
}

fn string_values(value: Option<&Value>) -> Vec<&str> {
    match value {
        Some(Value::String(value)) => vec![value.as_str()],
        Some(Value::Array(values)) => values.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_has_recommendations_but_no_required_properties() {
        let result = assess_node(
            0,
            "Article",
            &serde_json::json!({"@type": "Article", "headline": "Example"}),
            ProductRuleContext::Indeterminate,
        );

        assert_eq!(
            result[0].requirement_status,
            SchemaRequirementStatus::RecommendationsOnly
        );
        assert!(result[0].missing_required.is_empty());
        assert!(
            result[0]
                .missing_recommended
                .contains(&"author".to_string())
        );
    }

    #[test]
    fn product_snippet_accepts_review_instead_of_offer() {
        let result = assess_node(
            0,
            "Product",
            &serde_json::json!({
                "@type": "Product",
                "name": "Reviewed product",
                "review": {"@type": "Review"}
            }),
            ProductRuleContext::EditorialProduct,
        );

        assert_eq!(
            result[0].requirement_status,
            SchemaRequirementStatus::MeetsRequiredProperties
        );
        assert_eq!(
            result[1].requirement_status,
            SchemaRequirementStatus::NotEvaluated
        );
    }

    #[test]
    fn merchant_listing_validates_nested_offer_price_and_currency() {
        let result = assess_node(
            0,
            "Product",
            &serde_json::json!({
                "@type": "Product",
                "name": "Buyable product",
                "image": "https://example.com/product.jpg",
                "offers": {"@type": "Offer", "price": "19.99"}
            }),
            ProductRuleContext::MerchantProductDetail,
        );

        assert_eq!(
            result[1].requirement_status,
            SchemaRequirementStatus::MissingRequiredProperties
        );
        assert!(result[1].missing_required.contains(
            &"offers.priceCurrency | offers.priceSpecification.priceCurrency".to_string()
        ));
    }

    #[test]
    fn breadcrumb_requires_two_complete_items_but_last_item_may_omit_url() {
        let valid = serde_json::json!({
            "@type": "BreadcrumbList",
            "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": "Home", "item": "https://example.com"},
                {"@type": "ListItem", "position": 2, "name": "Current"}
            ]
        });
        let result = assess_node(
            0,
            "BreadcrumbList",
            &valid,
            ProductRuleContext::Indeterminate,
        );
        assert_eq!(
            result[0].requirement_status,
            SchemaRequirementStatus::MeetsRequiredProperties
        );

        let incomplete = serde_json::json!({
            "@type": "BreadcrumbList",
            "itemListElement": [{"@type": "ListItem", "position": 1, "name": "Only"}]
        });
        let result = assess_node(
            0,
            "BreadcrumbList",
            &incomplete,
            ProductRuleContext::Indeterminate,
        );
        assert!(
            result[0]
                .missing_required
                .contains(&"itemListElement (minimum 2 entries)".to_string())
        );
    }

    #[test]
    fn all_lists_every_feature_once() {
        let mut keys: Vec<_> = SchemaFeature::ALL.iter().map(|f| f.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), SchemaFeature::ALL.len());
    }

    #[test]
    fn feature_key_matches_serde_form() {
        for feature in SchemaFeature::ALL {
            assert_eq!(
                serde_json::to_value(feature).unwrap(),
                serde_json::json!(feature.key())
            );
        }
    }

    #[test]
    fn new_rich_result_profiles_distinguish_minimal_complete_and_conditional_data() {
        let cases = [
            (
                "Event",
                serde_json::json!({"name":"Conference","startDate":"2026-09-01","location":{"@type":"Place","name":"Hall","address":"Main Street 1"}}),
                serde_json::json!({"name":"Conference","startDate":"2026-09-01","endDate":"2026-09-02","location":{"@type":"Place","name":"Hall","address":"Main Street 1"},"description":"Annual conference","eventStatus":"https://schema.org/EventScheduled","image":"https://example.com/event.jpg","offers":{"@type":"Offer","price":0},"organizer":{"@type":"Organization","name":"Example"},"performer":{"@type":"Person","name":"Speaker"}}),
            ),
            (
                "Recipe",
                serde_json::json!({"name":"Soup","image":"https://example.com/soup.jpg"}),
                serde_json::json!({"name":"Soup","image":"https://example.com/soup.jpg","author":{"name":"Cook"},"datePublished":"2026-01-01","description":"A soup","recipeIngredient":["water"],"recipeInstructions":["Cook"],"recipeYield":"2 servings","totalTime":"PT30M"}),
            ),
            (
                "VideoObject",
                serde_json::json!({"name":"Demo","thumbnailUrl":"https://example.com/thumb.jpg","uploadDate":"2026-01-01"}),
                serde_json::json!({"name":"Demo","thumbnailUrl":"https://example.com/thumb.jpg","uploadDate":"2026-01-01","contentUrl":"https://example.com/video.mp4","description":"Demo video","duration":"PT1M","interactionStatistic":{"userInteractionCount":1},"regionsAllowed":"DE"}),
            ),
            (
                "JobPosting",
                serde_json::json!({"title":"Engineer","datePosted":"2026-01-01","description":"<p>Role</p>","hiringOrganization":{"name":"Example"},"jobLocation":{"address":{"addressCountry":"DE"}}}),
                serde_json::json!({"title":"Engineer","datePosted":"2026-01-01","description":"<p>Role</p>","hiringOrganization":{"name":"Example"},"jobLocation":{"address":{"addressCountry":"DE"}},"baseSalary":{"value":50000},"employmentType":"FULL_TIME","identifier":"job-1","validThrough":"2026-12-31"}),
            ),
            (
                "SoftwareApplication",
                serde_json::json!({"name":"App","offers":{"price":0},"review":{"reviewRating":{"ratingValue":5}}}),
                serde_json::json!({"name":"App","offers":{"price":0},"review":{"reviewRating":{"ratingValue":5}},"applicationCategory":"BusinessApplication","operatingSystem":"Web"}),
            ),
            (
                "ProfilePage",
                serde_json::json!({"mainEntity":{"@type":"Person","name":"Ada"}}),
                serde_json::json!({"mainEntity":{"@type":"Person","name":"Ada"},"dateCreated":"2026-01-01","dateModified":"2026-02-01"}),
            ),
            (
                "ItemList",
                serde_json::json!({"itemListElement":[{"position":1,"url":"https://example.com/1"}]}),
                serde_json::json!({"name":"Items","numberOfItems":1,"itemListElement":[{"position":1,"url":"https://example.com/1"}]}),
            ),
        ];

        for (schema_type, minimal, complete) in cases {
            let minimal = assess_node(0, schema_type, &minimal, ProductRuleContext::Indeterminate);
            assert_eq!(
                minimal[0].requirement_status,
                SchemaRequirementStatus::MeetsRequiredProperties,
                "minimal {schema_type}"
            );
            let complete =
                assess_node(0, schema_type, &complete, ProductRuleContext::Indeterminate);
            assert!(
                complete[0].missing_required.is_empty(),
                "complete {schema_type}"
            );
            assert!(
                complete[0].missing_recommended.is_empty(),
                "complete {schema_type}: {:?}",
                complete[0].missing_recommended
            );
        }

        let rescheduled = assess_node(
            0,
            "Event",
            &serde_json::json!({"name":"Conference","startDate":"2026-09-01","location":{"name":"Hall"},"eventStatus":"https://schema.org/EventRescheduled"}),
            ProductRuleContext::Indeterminate,
        );
        assert!(
            rescheduled[0]
                .missing_required
                .iter()
                .any(|property| property.starts_with("previousStartDate"))
        );

        let remote = assess_node(
            0,
            "JobPosting",
            &serde_json::json!({"title":"Engineer","datePosted":"2026-01-01","description":"Role","hiringOrganization":{"name":"Example"},"jobLocationType":"TELECOMMUTE"}),
            ProductRuleContext::Indeterminate,
        );
        assert!(
            remote[0]
                .missing_required
                .iter()
                .any(|property| property.starts_with("applicantLocationRequirements"))
        );
    }

    #[test]
    fn forum_and_qa_types_keep_their_article_and_web_page_profiles() {
        let features = |schema_type: &str| -> Vec<SchemaFeature> {
            assess_node(
                0,
                schema_type,
                &serde_json::json!({}),
                ProductRuleContext::Indeterminate,
            )
            .iter()
            .map(|a| a.feature)
            .collect()
        };
        assert_eq!(
            features("DiscussionForumPosting"),
            [SchemaFeature::DiscussionForum, SchemaFeature::Article]
        );
        assert_eq!(
            features("SocialMediaPosting"),
            [SchemaFeature::DiscussionForum, SchemaFeature::Article]
        );
        assert_eq!(
            features("QAPage"),
            [SchemaFeature::QaPage, SchemaFeature::WebPage]
        );
    }

    #[test]
    fn unknown_schema_types_are_inventory_only() {
        assert!(
            assess_node(
                0,
                "FutureSchemaType",
                &serde_json::json!({"name":"Example"}),
                ProductRuleContext::Indeterminate,
            )
            .is_empty()
        );
        assert!(inventory_fields("FutureSchemaType").is_empty());
        // Kein schema.org-Typ, also auch kein Feldinventar.
        assert!(inventory_fields("WebDesignCompany").is_empty());
    }

    #[test]
    fn general_schema_profiles_distinguish_sparse_and_complete_data() {
        let cases = [
            (
                "CollectionPage",
                serde_json::json!({}),
                serde_json::json!({
                    "name": "Jobs",
                    "url": "https://example.com/jobs",
                    "mainEntity": {"@type": "ItemList"}
                }),
            ),
            (
                "WebPage",
                serde_json::json!({}),
                serde_json::json!({
                    "name": "About",
                    "url": "https://example.com/about",
                    "description": "About Example",
                    "inLanguage": "en",
                    "isPartOf": {"@type": "WebSite"}
                }),
            ),
            (
                "WebSite",
                serde_json::json!({}),
                serde_json::json!({
                    "name": "Example",
                    "alternateName": "Ex",
                    "url": "https://example.com",
                    "inLanguage": "en",
                    "publisher": {"@type": "Organization", "name": "Example"}
                }),
            ),
            (
                "Person",
                serde_json::json!({}),
                serde_json::json!({
                    "name": "Ada Example",
                    "url": "https://example.com/team/ada",
                    "image": "https://example.com/ada.jpg",
                    "jobTitle": "Engineer",
                    "worksFor": {"@type": "Organization", "name": "Example"},
                    "sameAs": ["https://social.example/ada"]
                }),
            ),
        ];

        for (schema_type, sparse, complete) in cases {
            let sparse = assess_node(0, schema_type, &sparse, ProductRuleContext::Indeterminate);
            assert_eq!(
                sparse[0].requirement_status,
                SchemaRequirementStatus::RecommendationsOnly,
                "sparse {schema_type}"
            );
            assert!(!sparse[0].missing_recommended.is_empty(), "{schema_type}");

            let complete =
                assess_node(0, schema_type, &complete, ProductRuleContext::Indeterminate);
            assert!(
                complete[0].missing_recommended.is_empty(),
                "complete {schema_type}: {:?}",
                complete[0].missing_recommended
            );
        }
    }

    #[test]
    fn paid_software_offer_requires_currency_as_conditional_guidance() {
        let assessment = assess_node(
            0,
            "WebApplication",
            &serde_json::json!({
                "name": "Paid app",
                "offers": {"price": 19},
                "review": {"reviewRating": {"ratingValue": 5}}
            }),
            ProductRuleContext::Indeterminate,
        );

        assert!(
            assessment[0]
                .missing_recommended
                .iter()
                .any(|property| property.contains("priceCurrency"))
        );
    }

    fn assess(schema_type: &str, content: serde_json::Value) -> Vec<SchemaRuleAssessment> {
        assess_node(0, schema_type, &content, ProductRuleContext::Indeterminate)
    }

    #[test]
    fn empty_values_count_as_missing() {
        for empty in [
            serde_json::json!(""),
            serde_json::json!("  "),
            serde_json::Value::Null,
            serde_json::json!([]),
            serde_json::json!({}),
        ] {
            let result = assess(
                "LocalBusiness",
                serde_json::json!({"name": empty, "address": "Main Street 1"}),
            );
            assert_eq!(result[0].missing_required, ["name"], "{empty}");
        }
        let result = assess(
            "LocalBusiness",
            serde_json::json!({"name": 0, "address": false}),
        );
        assert!(result[0].missing_required.is_empty());
    }

    #[test]
    fn empty_item_list_element_is_missing_for_breadcrumb() {
        let result = assess(
            "BreadcrumbList",
            serde_json::json!({"@type": "BreadcrumbList", "itemListElement": []}),
        );
        assert_eq!(result[0].missing_required, ["itemListElement"]);
    }

    /// D5: Der Name eines Breadcrumb-Eintrags darf an `item.name` stehen.
    /// Vorher verlangte auditmysite `name` direkt am `ListItem`.
    #[test]
    fn breadcrumb_name_may_come_from_item_name() {
        let result = assess(
            "BreadcrumbList",
            serde_json::json!({"itemListElement": [
                {"position": 1, "item": {"@id": "https://example.com", "name": "Home"}},
                {"position": 2, "item": {"name": "Current"}}
            ]}),
        );
        assert_eq!(
            result[0].requirement_status,
            SchemaRequirementStatus::MeetsRequiredProperties
        );

        let result = assess(
            "BreadcrumbList",
            serde_json::json!({"itemListElement": [
                {"position": 1, "item": "https://example.com"},
                {"position": 2, "name": "Current"}
            ]}),
        );
        assert_eq!(result[0].missing_required, ["itemListElement[0].name"]);
    }

    /// D6: Jede Frage einer FAQPage braucht `acceptedAnswer`. Vorher prüfte
    /// auditmysite nur, ob `mainEntity` vorhanden ist.
    #[test]
    fn faq_question_without_accepted_answer_is_missing_required() {
        let result = assess(
            "FAQPage",
            serde_json::json!({"mainEntity": [
                {"@type": "Question", "name": "A?", "acceptedAnswer": {"@type": "Answer", "text": "Yes"}},
                {"@type": "Question", "name": "B?"},
                {"@type": "Question", "name": "C?", "acceptedAnswer": {}}
            ]}),
        );
        assert_eq!(
            result[0].requirement_status,
            SchemaRequirementStatus::MissingRequiredProperties
        );
        assert_eq!(
            result[0].missing_required,
            [
                "mainEntity[1].acceptedAnswer",
                "mainEntity[2].acceptedAnswer"
            ]
        );

        let single = assess(
            "FAQPage",
            serde_json::json!({"mainEntity": {"@type": "Question", "name": "A?"}}),
        );
        assert_eq!(single[0].missing_required, ["mainEntity[0].acceptedAnswer"]);

        let complete = assess(
            "FAQPage",
            serde_json::json!({"mainEntity": {"@type": "Question", "name": "A?", "acceptedAnswer": {"text": "Yes"}}}),
        );
        assert_eq!(
            complete[0].requirement_status,
            SchemaRequirementStatus::MeetsRequiredProperties
        );
    }

    /// D6: `publisher` ist für NewsArticle empfohlen, nicht erforderlich, und
    /// nur für NewsArticle.
    #[test]
    fn news_article_recommends_publisher_other_articles_do_not() {
        let news = assess("NewsArticle", serde_json::json!({"headline": "News"}));
        assert_eq!(
            news[0].requirement_status,
            SchemaRequirementStatus::RecommendationsOnly
        );
        assert!(
            news[0]
                .missing_recommended
                .contains(&"publisher".to_string())
        );

        for schema_type in ["Article", "BlogPosting"] {
            let result = assess(schema_type, serde_json::json!({"headline": "Post"}));
            assert!(
                !result[0]
                    .missing_recommended
                    .contains(&"publisher".to_string()),
                "{schema_type}"
            );
        }
    }

    /// D6: Google hat die Sitelinks-Suchbox im November 2024 eingestellt; `potentialAction`
    /// wird nicht mehr empfohlen, stattdessen `alternateName` (Google Site Names).
    #[test]
    fn website_recommends_alternate_name_not_potential_action() {
        let result = assess(
            "WebSite",
            serde_json::json!({
                "name": "Example",
                "url": "https://example.com",
                "inLanguage": "en",
                "publisher": {"name": "Example"}
            }),
        );
        assert_eq!(result[0].missing_recommended, ["alternateName"]);
        assert_eq!(result[0].quality_score, Some(80));
    }

    #[test]
    fn detects_relative_urls_in_json_ld() {
        let node = serde_json::json!({
            "@type": "Article",
            "image": {"@type": "ImageObject", "url": "/images/hero.jpg"},
            "publisher": {"@type": "Organization", "logo": {"@type": "ImageObject", "url": "https://example.com/logo.png"}},
            "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": "Blog", "item": "/blog/"}
            ]
        });
        let rel = relative_url_fields(&node);
        assert_eq!(
            rel,
            vec![
                ("image.url".to_string(), "/images/hero.jpg".to_string()),
                ("itemListElement[0].item".to_string(), "/blog/".to_string()),
            ]
        );
    }

    #[test]
    fn manual_review_is_data() {
        let result = assess(
            "Product",
            serde_json::json!({"name": "Thing", "offers": {"price": 1}}),
        );
        assert_eq!(
            result[1].manual_review,
            [ManualReview::MerchantListingContext]
        );
        assert_eq!(
            serde_json::to_value(&result[1]).unwrap()["manual_review"],
            serde_json::json!(["merchant_listing_context"])
        );
    }
}
