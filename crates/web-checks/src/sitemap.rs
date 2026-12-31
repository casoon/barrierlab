//! Sitemap XML (<https://www.sitemaps.org/protocol.html>): URL sets and
//! sitemap indexes.
//!
//! [`parse`] reads one document from a string and returns what it says. It
//! fetches nothing: following the child sitemaps of an index, limits on the
//! number of documents and URLs, resolving relative URLs and decompressing or
//! decoding the response stay with the host.
//!
//! # What is read
//!
//! - The root element decides the [`Kind`]: `urlset` or `sitemapindex`, with
//!   or without a namespace prefix. The protocol elements below it (`url`,
//!   `sitemap`, `loc`, `lastmod`) carry the same prefix as the root, so
//!   `image:loc` is never taken for the `loc` of an entry.
//! - Entries come in document order, duplicates included. An entry without a
//!   non-empty `loc` is left out.
//! - `loc` and `lastmod` are trimmed, with entities, character references and
//!   CDATA resolved. An entity that XML does not predefine stays as written.
//!   Nothing else is checked: `loc` need not be an absolute URL, and
//!   [`Date::parse_w3c`](crate::site_structure::Date::parse_w3c) reads
//!   `lastmod`.
//! - `image`, `video` and `news` elements inside an entry are counted under
//!   any prefix. Namespace declarations are not checked, so an undeclared
//!   prefix is accepted. An extension written without a prefix is not counted.
//! - A document whose root holds bare `loc` elements and no `url` (or
//!   `sitemap`) element at all yields those URLs without metadata.
//! - Reading stops at the end tag of the root; what follows is not looked at.
//!
//! # Example
//!
//! ```
//! use web_checks::sitemap::{self, Kind};
//! use web_checks::site_structure::Date;
//!
//! let xml = r#"<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
//!   <url>
//!     <loc>https://example.com/?a=1&amp;b=2</loc>
//!     <lastmod>2026-12-02</lastmod>
//!     <image:image><image:loc>https://example.com/a.jpg</image:loc></image:image>
//!   </url>
//! </urlset>"#;
//!
//! let map = sitemap::parse(xml)?;
//! assert_eq!(map.kind, Kind::UrlSet);
//! let entry = &map.entries[0];
//! assert_eq!(entry.loc, "https://example.com/?a=1&b=2");
//! assert_eq!(entry.images, 1);
//! assert!(entry.lastmod.as_deref().and_then(Date::parse_w3c).is_some());
//! # Ok::<(), sitemap::Error>(())
//! ```

use std::fmt;

use quick_xml::errors::Error as XmlError;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use serde::{Deserialize, Serialize};

/// What a sitemap document is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// `<urlset>`: the entries are pages.
    UrlSet,
    /// `<sitemapindex>`: the entries are child sitemaps.
    Index,
}

/// One parsed sitemap document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sitemap {
    pub kind: Kind,
    /// `<url>` or `<sitemap>` entries in document order.
    pub entries: Vec<Entry>,
}

/// One entry of a URL set or an index.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// `<loc>`, never empty.
    pub loc: String,
    /// `<lastmod>` as written; `None` when absent or empty.
    pub lastmod: Option<String>,
    /// Number of `image` extension elements (`<image:image>`).
    pub images: u32,
    /// Number of `video` extension elements (`<video:video>`).
    pub videos: u32,
    /// Number of `news` extension elements (`<news:news>`).
    pub news: u32,
}

/// Why a document could not be read as a sitemap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Error {
    /// The first element is neither `urlset` nor `sitemapindex`, as in an HTML
    /// error page, or there is no element at all.
    NotASitemap {
        /// Name of the first element, `None` without one.
        root: Option<String>,
    },
    /// The XML is not well-formed: mismatched end tag, unescaped `&`, etc.
    Malformed {
        /// Byte offset in the input.
        position: u64,
        /// Description of the XML parser.
        message: String,
    },
    /// The input ends inside the document.
    Truncated,
    /// A sitemap index without a single entry. An empty URL set is no error.
    EmptyIndex,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotASitemap { root: Some(root) } => {
                write!(f, "not a sitemap: root element is <{root}>")
            }
            Self::NotASitemap { root: None } => f.write_str("not a sitemap: no XML element"),
            Self::Malformed { position, message } => {
                write!(f, "malformed XML at byte {position}: {message}")
            }
            Self::Truncated => f.write_str("truncated XML: the input ends inside the document"),
            Self::EmptyIndex => f.write_str("sitemap index without entries"),
        }
    }
}

impl std::error::Error for Error {}

/// Which text is being collected.
enum Field {
    Loc,
    Lastmod,
}

/// An open `loc` or `lastmod` element.
struct Capture {
    field: Field,
    /// Number of elements open around it.
    depth: usize,
    text: String,
}

#[derive(Default)]
struct State {
    kind: Option<Kind>,
    root_prefix: Vec<u8>,
    depth: usize,
    /// The open `url` or `sitemap` element.
    entry: Option<Entry>,
    has_entry_elements: bool,
    capture: Option<Capture>,
    entries: Vec<Entry>,
    /// `loc` values outside of any entry element.
    bare: Vec<Entry>,
}

impl State {
    fn open(&mut self, element: &BytesStart<'_>) -> Result<(), Error> {
        let name = element.name();
        let local = name.local_name();
        let prefix = name.prefix().map_or(&[][..], |p| p.into_inner());
        let depth = self.depth;
        self.depth += 1;

        let Some(kind) = self.kind else {
            self.kind = Some(match local.as_ref() {
                b"urlset" => Kind::UrlSet,
                b"sitemapindex" => Kind::Index,
                _ => {
                    return Err(Error::NotASitemap {
                        root: Some(String::from_utf8_lossy(name.as_ref()).into_owned()),
                    });
                }
            });
            self.root_prefix = prefix.to_vec();
            return Ok(());
        };

        if prefix != self.root_prefix {
            if let Some(entry) = self.entry.as_mut().filter(|_| !prefix.is_empty()) {
                match local.as_ref() {
                    b"image" => entry.images += 1,
                    b"video" => entry.videos += 1,
                    b"news" => entry.news += 1,
                    _ => {}
                }
            }
            return Ok(());
        }

        let entry_name: &[u8] = match kind {
            Kind::UrlSet => b"url",
            Kind::Index => b"sitemap",
        };
        let field = match local.as_ref() {
            n if n == entry_name && depth == 1 => {
                self.has_entry_elements = true;
                self.entry = Some(Entry::default());
                return Ok(());
            }
            b"loc" if self.entry.is_none() || depth == 2 => Field::Loc,
            b"lastmod" if self.entry.is_some() && depth == 2 => Field::Lastmod,
            _ => return Ok(()),
        };
        if self.capture.is_none() {
            self.capture = Some(Capture {
                field,
                depth,
                text: String::new(),
            });
        }
        Ok(())
    }

    fn close(&mut self) {
        self.depth -= 1;
        if let Some(capture) = self.capture.take_if(|c| c.depth == self.depth) {
            let text = capture.text.trim().to_string();
            if !text.is_empty() {
                match (capture.field, self.entry.as_mut()) {
                    // The first value of an entry wins.
                    (Field::Loc, Some(entry)) if entry.loc.is_empty() => entry.loc = text,
                    (Field::Loc, Some(_)) => {}
                    (Field::Loc, None) => self.bare.push(Entry {
                        loc: text,
                        ..Entry::default()
                    }),
                    (Field::Lastmod, Some(entry)) => {
                        entry.lastmod.get_or_insert(text);
                    }
                    (Field::Lastmod, None) => {}
                }
            }
        }
        if self.depth == 1 {
            let entry = self.entry.take().filter(|e| !e.loc.is_empty());
            self.entries.extend(entry);
        }
    }

    fn text(&mut self, text: &str) {
        if let Some(capture) = self.capture.as_mut() {
            capture.text.push_str(text);
        }
    }

    fn finish(self) -> Result<Sitemap, Error> {
        let Some(kind) = self.kind else {
            return Err(Error::NotASitemap { root: None });
        };
        if self.depth > 0 {
            return Err(Error::Truncated);
        }
        let entries = if self.has_entry_elements {
            self.entries
        } else {
            self.bare
        };
        if kind == Kind::Index && entries.is_empty() {
            return Err(Error::EmptyIndex);
        }
        Ok(Sitemap { kind, entries })
    }
}

/// Parses one sitemap document.
///
/// # Errors
///
/// See [`Error`]. A document with an error yields no entries.
pub fn parse(xml: &str) -> Result<Sitemap, Error> {
    let mut reader = Reader::from_str(xml);
    let mut state = State::default();
    loop {
        let event = match reader.read_event() {
            Ok(event) => event,
            // Input ending inside markup reaches the end of the buffer; a syntax
            // error earlier in the stream is malformed XML.
            Err(XmlError::Syntax(_)) if reader.buffer_position() as usize >= xml.len() => {
                return Err(Error::Truncated);
            }
            Err(error) => return Err(malformed(&reader, error)),
        };
        match event {
            Event::Start(element) => state.open(&element)?,
            Event::Empty(element) => {
                state.open(&element)?;
                state.close();
            }
            Event::End(_) => state.close(),
            Event::Text(text) => {
                state.text(&text.xml10_content().map_err(|e| malformed(&reader, e))?);
            }
            Event::CData(data) => {
                state.text(&data.xml10_content().map_err(|e| malformed(&reader, e))?);
            }
            Event::GeneralRef(reference) => {
                let name = reference.decode().map_err(|e| malformed(&reader, e))?;
                match reference
                    .resolve_char_ref()
                    .map_err(|e| malformed(&reader, e))?
                {
                    Some(c) => state.text(c.encode_utf8(&mut [0; 4])),
                    None => match resolve_predefined_entity(&name) {
                        Some(value) => state.text(value),
                        None => state.text(&format!("&{name};")),
                    },
                }
            }
            Event::Eof => break,
            _ => {}
        }
        // The end of the root element ends the document.
        if state.kind.is_some() && state.depth == 0 {
            break;
        }
    }
    state.finish()
}

fn malformed(reader: &Reader<&[u8]>, error: impl fmt::Display) -> Error {
    Error::Malformed {
        position: reader.error_position(),
        message: error.to_string(),
    }
}
