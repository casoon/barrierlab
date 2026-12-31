//! CSS-Kaskade ohne Browser.
//!
//! Aus einem Dokument ([`a11y_dom::Document`]) und den Stylesheets der Seite
//! ([`stylesheet_parse`]) entstehen die berechneten Stile, die Regeln des
//! Darstellungs-Tiers brauchen — ohne Layout, ohne Skripte.
//!
//! Was nicht sicher bestimmt werden kann, bleibt unbestimmt: ein Wert, der von
//! einer Regel mit unbekanntem Selektor oder unbekannter Medienbedingung
//! abhängt, ist kein geratener Wert, sondern keiner.

#![forbid(unsafe_code)]

mod media;
pub mod selector;
pub use media::Environment;
mod color;
#[allow(deprecated)]
pub use color::{luminance, over, parse_color};
mod cascade;
mod generated;
mod imports;
mod layers;
mod shorthand;
mod ua;
mod value;
pub use cascade::{Cascade, FocusIndicator, RuleSet, Specified};
pub use imports::{
    ExpandedImports, Import, ImportLayer, Resolution, expand_imports, imports_in, wrap_media,
};
mod pairs;
pub use pairs::{PaintLayer, compose_color_pairs, gradient_stops, shadow_colors};
mod style;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
