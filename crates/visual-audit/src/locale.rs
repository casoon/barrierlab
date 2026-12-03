//! Die Sprache der Befundtexte.
//!
//! Wie in `a11y-rules`: Übersetzt wird nur, was ein Mensch liest — `message`,
//! Hinweise und der Grund eines nicht gelaufenen Vermerks. Kennungen,
//! Outcomes und WCAG-Bezüge hängen nicht von der Sprache ab. Die deutschen
//! Texte hängen am Feature `de` und gelangen ohne es nicht in den Binärcode.

/// Sprache der Befundtexte. Vorgabe ist Englisch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Locale {
    #[default]
    En,
    /// Nur mit dem Feature `de`.
    #[cfg(feature = "de")]
    De,
}

/// Ein fester Text je Sprache: erst Englisch, dann Deutsch.
#[cfg(feature = "de")]
macro_rules! pick {
    ($locale:expr, $en:expr, $de:expr $(,)?) => {
        match $locale {
            $crate::locale::Locale::En => $en,
            $crate::locale::Locale::De => $de,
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
            $crate::locale::Locale::En => format!($en $(, $arg)*),
            $crate::locale::Locale::De => format!($de $(, $arg)*),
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
