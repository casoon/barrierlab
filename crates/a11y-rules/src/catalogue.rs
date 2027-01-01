//! Der Regelkatalog: alle Deklarationen in einer festen Reihenfolge.
//!
//! Die vier `*_metas()`-Funktionen liefern je Tier einen Slice. Wer „was
//! bedeutet Kennung X, welches Kriterium, welche Schwere“ beantworten will,
//! braucht dagegen eine Liste und eine Suche über alle Tiers. Beides steht
//! hier, ohne Regellogik und ohne Host.

use std::sync::OnceLock;

use crate::registry::Meta;
use crate::{rendering_metas, semantics_metas, structure_metas, stylesheet_metas};

/// Alle Regeldeklarationen: Tier 1, Tier 2, Tier 3, Stylesheets, innerhalb
/// eines Tiers in Deklarationsreihenfolge. Die Reihenfolge ist stabil, solange
/// keine Regel hinzukommt oder wegfällt.
///
/// Mit dem Feature `serde` ist jeder Eintrag serialisierbar (`ids`, `tier`,
/// `scope`, `wcag`, `severity`, `help`, `help_de`).
pub fn catalogue() -> &'static [Meta] {
    static ALL: OnceLock<Vec<Meta>> = OnceLock::new();
    ALL.get_or_init(|| {
        [
            structure_metas(),
            semantics_metas(),
            rendering_metas(),
            stylesheet_metas(),
        ]
        .concat()
    })
}

/// Die Deklaration, die die Befund-Kennung `id` (einen Eintrag aus
/// [`Meta::ids`]) erzeugen kann.
pub fn meta_for(id: &str) -> Option<&'static Meta> {
    catalogue().iter().find(|m| m.ids.contains(&id))
}

/// Primäres WCAG-Erfolgskriterium für die einzelne Befund-Kennung `id`.
///
/// Löst Sammelregeln (`headings/*`, `landmarks/*`, `manual/*`) kennungsgenau auf
/// und fällt ansonsten auf [`Meta::primary_wcag`] zurück. `None` für Best-Practice-
/// und Abdeckungs-Kennungen ohne Erfolgskriterium sowie unbekannte Kennungen.
pub fn primary_wcag_of(id: &str) -> Option<&'static str> {
    match id {
        "headings/empty" => return Some("2.4.6"),
        "headings/none" => return Some("2.4.1"),
        "landmarks/main-missing" => return Some("2.4.1"),
        "text/small-font" => return Some("1.4.4"),
        "keyboard/accesskey-used" => return Some("2.1.4"),
        "keyboard/blur-trap" => return Some("2.1.2"),
        "links/image-alt-duplicates-text" => return Some("1.1.1"),
        "links/invalid-href" => return Some("4.1.2"),
        "links/role-button" => return Some("2.1.1"),
        "buttons/generic-name" => return Some("2.4.6"),
        "links/file-format-unannounced" => return Some("2.4.4"),
        _ => {}
    }
    if let Some(c) = crate::checklist::primary_wcag_of(id) {
        return Some(c);
    }
    meta_for(id)?.primary_wcag
}

/// Konformitätsstufe (A/AA/AAA) für die einzelne Befund-Kennung `id`,
/// abgeleitet aus [`primary_wcag_of`] über [`a11y_report::WcagLevel::of_criterion`].
pub fn wcag_level_of(id: &str) -> Option<a11y_report::WcagLevel> {
    primary_wcag_of(id).and_then(a11y_report::WcagLevel::of_criterion)
}
