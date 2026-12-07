//! Die Sprache der Befundtexte.
//!
//! Wie in `a11y-rules`, dessen `Locale` hier wiederverwendet wird: Übersetzt wird nur, was ein Mensch liest — `message`,
//! Hinweise und der Grund eines nicht gelaufenen Vermerks. Kennungen,
//! Outcomes und WCAG-Bezüge hängen nicht von der Sprache ab. Die deutschen
//! Texte hängen am Feature `de` und gelangen ohne es nicht in den Binärcode.

/// Sprache der Befundtexte. Vorgabe ist Englisch.
///
/// Derselbe Typ wie `a11y_rules::Locale`. Das Feature `de` dieses Crates
/// schaltet `a11y-rules/de` mit ein, `Locale::De` gibt es dann immer mit
/// deutschen Texten. Umgekehrt gilt das nicht: Ohne `de` hier kann `De`
/// trotzdem existieren, wenn ein anderes Crate im Graphen `a11y-rules/de`
/// einschaltet (Feature-Vereinigung); dieses Crate beantwortet es dann auf
/// Englisch.
pub use a11y_rules::Locale;

/// Ein fester Text je Sprache: erst Englisch, dann Deutsch.
#[cfg(feature = "de")]
macro_rules! pick {
    ($locale:expr, $en:expr, $de:expr $(,)?) => {
        match $locale {
            $crate::locale::Locale::De => $de,
            _ => $en,
        }
    };
}

#[cfg(not(feature = "de"))]
macro_rules! pick {
    ($locale:expr, $en:expr, $de:expr $(,)?) => {{
        let _ = $locale;
        $en
    }};
}

/// `format!` je Sprache: englische, dann deutsche Vorlage, danach die Argumente.
#[cfg(feature = "de")]
macro_rules! tr {
    ($locale:expr, $en:literal, $de:literal $(, $arg:expr)* $(,)?) => {
        match $locale {
            $crate::locale::Locale::De => format!($de $(, $arg)*),
            _ => format!($en $(, $arg)*),
        }
    };
}

#[cfg(not(feature = "de"))]
macro_rules! tr {
    ($locale:expr, $en:literal, $de:literal $(, $arg:expr)* $(,)?) => {{
        let _ = $locale;
        format!($en $(, $arg)*)
    }};
}

/// Ein deutscher Text, der ohne Feature `de` zu `""` wird.
#[cfg(feature = "de")]
macro_rules! de_text {
    ($de:expr $(,)?) => {
        $de
    };
}

#[cfg(not(feature = "de"))]
macro_rules! de_text {
    ($de:expr $(,)?) => {
        ""
    };
}

pub(crate) use {de_text, pick, tr};
