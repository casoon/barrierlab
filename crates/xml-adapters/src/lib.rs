#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(
    all(feature = "relax-ng", feature = "xpath"),
    doc = include_str!("../README.md")
)]
#![cfg_attr(
    not(all(feature = "relax-ng", feature = "xpath")),
    doc = "roxmltree adapters connecting XML documents to relax-ng, xpath-eval, and schematron-engine."
)]

#[cfg(any(feature = "relax-ng", feature = "xpath"))]
mod position;
#[cfg(feature = "relax-ng")]
mod rng;
#[cfg(feature = "xpath")]
mod xpath;

#[cfg(any(feature = "relax-ng", feature = "xpath"))]
pub use position::Position;
#[cfg(feature = "relax-ng")]
pub use rng::RngElement;
#[cfg(feature = "xpath")]
pub use xpath::{XmlDoc, XmlNode};
