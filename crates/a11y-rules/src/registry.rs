//! Regeln als Funktionszeiger, nach Tier getrennt registriert.
//!
//! Keine Trait-Objekte: Eine Regel ist ein `fn`, die Registry ist ein Slice.
//! Das monomorphisiert pro Host, allokiert nichts pro Regel und hält die
//! Tier-Grenze im Typsystem — eine Tier-2-Regel kann gar nicht erst mit einem
//! Host aufgerufen werden, der [`Semantics`] nicht erfüllt.
//!
//! [`Semantics`]: a11y_dom::Semantics

use a11y_dom::{Document, Rendering, Semantics, Tier};
use a11y_report::{Finding, Severity, WcagLevel};

use crate::locale::{Locale, pick};
use crate::visibility::Scope;

/// Was über eine Regel unabhängig vom Host feststeht.
///
/// `ids` listet **alle** Befund-Kennungen, die diese Regel erzeugen kann.
/// Das ist kein Beiwerk: [`RuleRun`] wird je Kennung geführt, damit
/// `rule_runs` und `findings` dieselbe Namensmenge benutzen und sich
/// verbinden lassen. Eine Regel, die `images/alt` hieße, aber
/// `images/alt-missing` meldete, wäre für einen Auswerter nicht zuordenbar.
///
/// [`RuleRun`]: a11y_report::RuleRun
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Meta {
    /// Alle Befund-Kennungen dieser Regel, stabil über alle Oberflächen.
    pub ids: &'static [&'static str],
    /// Welche Datenschicht die Regel braucht.
    #[cfg_attr(feature = "serde", serde(serialize_with = "serialize_tier"))]
    pub tier: Tier,
    /// Welche Knoten die Regel sieht. Versteckte Teilbäume fehlen in ihrer
    /// Sicht auf das Dokument, statt dass jede Regel sie einzeln ausnimmt.
    pub scope: Scope,
    /// WCAG-Erfolgskriterien, z. B. `["1.1.1"]`.
    pub wcag: &'static [&'static str],
    /// Primäres WCAG-Erfolgskriterium dieser Regel (`None` bei Best-Practice-Regeln
    /// oder Sammelregeln ohne einzelnes Hauptkriterium; für die kennungsgenaue
    /// Zuordnung siehe [`crate::primary_wcag_of`]).
    pub primary_wcag: Option<&'static str>,
    /// Vorgabeschwere. Einzelne Befunde dürfen davon abweichen.
    pub severity: Severity,
    /// Hinweis zur Regel, englisch. Für andere Sprachen [`Meta::help_in`].
    pub help: &'static str,
    /// Derselbe Hinweis auf Deutsch. Ohne das Feature `de` leer.
    pub help_de: &'static str,
}

#[cfg(feature = "serde")]
fn serialize_tier<S: serde::Serializer>(tier: &Tier, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(tier.as_str())
}

impl Meta {
    /// Der Hinweis in der gewählten Sprache.
    pub fn help_in(&self, locale: Locale) -> &'static str {
        pick!(locale, self.help, self.help_de)
    }

    /// Konformitätsstufe (A/AA/AAA) des primären WCAG-Kriteriums dieser Regel.
    pub fn level(&self) -> Option<WcagLevel> {
        self.primary_wcag.and_then(WcagLevel::of_criterion)
    }
}

/// Laufzeit-Metadaten ohne Hilfetexte: erlaubt LTO/DCE, unbenutzte
/// `Meta::help`-Strings in Hosts wie `a11y-wasm` zu entfernen, die nur
/// `run_*` aufrufen.
#[derive(Clone, Copy)]
pub(crate) struct RunMeta {
    pub ids: &'static [&'static str],
    pub scope: Scope,
    pub wcag: &'static [&'static str],
}

pub(crate) const fn run_metas<const N: usize>(metas: &'static [Meta]) -> [RunMeta; N] {
    assert!(metas.len() == N);
    let mut out = [RunMeta {
        ids: &[],
        scope: Scope::Markup,
        wcag: &[],
    }; N];
    let mut i = 0;
    while i < N {
        let m = metas[i];
        out[i] = RunMeta {
            ids: m.ids,
            scope: m.scope,
            wcag: m.wcag,
        };
        i += 1;
    }
    out
}

/// Eine Regel auf [`Tier::Structure`] — Tags, Attribute, Text, Hierarchie.
pub struct StructureRule<D: Document> {
    pub meta: Meta,
    pub run: fn(&D, Locale, &mut Vec<Finding>),
}

impl<D: Document> Clone for StructureRule<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Document> Copy for StructureRule<D> {}

/// Eine Regel auf [`Tier::Semantics`] — braucht Rolle und Accessible Name.
pub struct SemanticsRule<D: Semantics> {
    pub meta: Meta,
    pub run: fn(&D, Locale, &mut Vec<Finding>),
}

impl<D: Semantics> Clone for SemanticsRule<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Semantics> Copy for SemanticsRule<D> {}

/// Eine Regel auf [`Tier::Rendering`] — braucht berechnete Stile und Geometrie.
pub struct RenderingRule<D: Rendering> {
    pub meta: Meta,
    pub run: fn(&D, Locale, &mut Vec<Finding>),
}

impl<D: Rendering> Clone for RenderingRule<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Rendering> Copy for RenderingRule<D> {}

/// Eine Regel auf [`Tier::Stylesheets`] — braucht die Stylesheets der Seite
/// und gleicht deren Selektoren mit dem Dokument ab.
pub struct StylesheetRule<D: Document> {
    pub meta: Meta,
    pub run: fn(&D, &[stylesheet_parse::Stylesheet], Locale, &mut Vec<Finding>),
}

impl<D: Document> Clone for StylesheetRule<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Document> Copy for StylesheetRule<D> {}
