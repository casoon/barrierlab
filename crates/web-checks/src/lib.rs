//! Prüfungen über Webseiten, die mehr als ein Werkzeug braucht.
//!
//! Dieses Crate ist die gemeinsame Mitte zweier Auditoren, die dasselbe an
//! derselben Seite prüfen: [auditmysite](https://crates.io/crates/auditmysite)
//! über eine laufende Seite in Chrome, `astro-post-audit` über ein gebautes
//! `dist/`. Was sich unterscheidet, ist die **Erhebung**; was sich gleicht, ist
//! die **Auswertung** — und die steht hier.
//!
//! Zwei Regeln halten das Crate klein:
//!
//! 1. **Nichts wird geholt.** Kein HTTP, kein Dateisystem, kein Browser. Ein
//!    Host übergibt Text oder Daten, dieses Crate rechnet.
//! 2. **Keine Formulierungen.** Kennungen, Schweregrade und Texte für Berichte
//!    bleiben beim Host — sie sind dort verschieden und mehrsprachig. Hier
//!    stehen Daten und Prädikate, aus denen ein Host seine Befunde bildet.
//!
//! # Umfang
//!
//! [`robots`] — Grammatik der robots.txt, Einordnung der Bots, Pfadauswertung
//! nach der Längsten-Regel.
//!
//! [`hreflang`] — Sprachcodes nach BCP 47, `x-default` und der Verweis auf
//! die eigene Seite.
//!
//! [`render_blocking`] — synchrone Skripte und Stylesheets im `<head>`: ob ein
//! Element den Aufbau aufhält, nach seinen Attributen.
//!
//! [`meta`] — Länge von Titel und Meta-Beschreibung, in Zeichen.
//!
//! [`social`] — OpenGraph und Twitter Cards: Tag-Listen, Anwesenheit,
//! Vollständigkeit, zulässige `twitter:card`-Werte, absolute Bild-URLs.
//!
//! [`structured_data`] — JSON-LD lesen und normalisieren (Wurzel-Listen,
//! `@graph`, `@type`-Listen, schema.org-Kontext), Knoten je Typ gegen die von
//! Google dokumentierten Pflicht- und Empfehlungsangaben bewerten, doppelte
//! Typen über Blöcke hinweg finden.
//!
//! [`third_party`] — Drittanbieter einordnen: Host oder URL und Cookie-/Storage-Name
//! → Anbieter, Kategorie, Sitz, jeweils mit Quelle. Daten, kein Urteil.
//!
//! [`tech`] — Technik einer Website aus Generator-Werten, Asset-URLs und
//! Antwort-Headern: CMS, Baukasten, Generator, Framework, Shop, Hosting, CDN,
//! Server, jeweils mit Sicherheit und Beleg; über mehrere Seiten
//! zusammengefasst zu einer Einordnung der Website.
//!
//! [`site_structure`] — Umfang und Aufbau einer Website aus den Einträgen
//! ihrer Sitemap: Gesamtzahl, Bereiche aus den Pfaden, Sprachpräfixe,
//! datierte URLs, Teil-Sitemaps nach Art, Medien, `lastmod`-Verteilung, und
//! eine über die Bereiche verteilte Stichprobe.
//!
//! `sitemap` (feature `sitemap`) — reads sitemap XML: URL set or index,
//! entries with `loc`, `lastmod` and extension counts.
//!
//! Weitere Familien folgen einzeln. Jede wird vorher darauf geprüft, ob sie
//! wirklich dieselbe Frage stellt: bei „Security" etwa sah die Namensgleichheit
//! nach Doppelung aus, tatsächlich prüft ein Werkzeug HTTP-Header und das
//! andere HTML.

#![forbid(unsafe_code)]

pub mod hreflang;
pub mod meta;
pub mod render_blocking;
pub mod robots;
pub mod site_structure;
#[cfg(feature = "sitemap")]
pub mod sitemap;
pub mod social;
pub mod structured_data;
pub mod tech;
pub mod third_party;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
