#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![doc = "A pure-Rust implementation of RELAX NG."]

mod datatypes;
mod derive;
mod grammar;
mod resolver;
mod schema;
#[cfg(feature = "serialize")]
mod serialize;
mod simplify;
mod syntax;
mod validator;

pub use datatypes::{
    DatatypeContext, DatatypeError, DatatypeLibrary, DatatypeRegistry, XSD_DATATYPE_LIBRARY,
};
pub use grammar::SchemaDocument;
pub use resolver::{ResolveError, SchemaResolver, SchemaSource, SchemaSyntax};
pub use schema::{CompileError, Schema};
#[cfg(feature = "serialize")]
pub use serialize::{FORMAT_VERSION, LoadError, SerializeError};
pub use simplify::{CompiledSchema, SchemaError, simplify};
pub use syntax::{ParseError, parse};
pub use validator::{
    Content, Element, ExpandedName, StreamError, StreamValidator, ValidationError,
    ValidationErrorKind, ValidationOptions, Validator, validate, validate_with_options,
};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
