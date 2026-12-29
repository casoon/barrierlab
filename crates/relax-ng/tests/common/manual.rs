//! The manual of `tests/regression/manual/`: a schema in several files and a
//! generator for documents of any length, with or without defects.

use std::fmt::Write as _;
use std::path::PathBuf;

use relax_ng::{
    ExpandedName, ResolveError, Schema, SchemaResolver, SchemaSource, SchemaSyntax,
    ValidationErrorKind,
};

pub const NS: &str = "urn:example:manual";
/// In every seventh chapter: its day count needs more than 64 bits (0.2.9).
pub const FAR_YEAR: &str = "9223372036854775807";

pub fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/regression/manual")
}

/// Reads the files next to `manual.rnc`; `figure.rnc` can be swapped for its
/// twin in the XML syntax.
struct Files {
    figure: SchemaSyntax,
}

impl SchemaResolver for Files {
    fn resolve(&self, href: &str, _base: &str) -> Result<SchemaSource, ResolveError> {
        let (href, syntax) = match (href, self.figure) {
            ("figure.rnc", SchemaSyntax::Xml) => ("figure.rng", SchemaSyntax::Xml),
            _ => (href, SchemaSyntax::Compact),
        };
        let text = std::fs::read_to_string(directory().join(href))
            .map_err(|error| ResolveError::new(format!("{href}: {error}")))?;
        Ok(SchemaSource::new(text, href, syntax))
    }
}

/// Compiles the schema with `figure` in the given syntax.
pub fn schema(figure: SchemaSyntax) -> Schema {
    let text = std::fs::read_to_string(directory().join("manual.rnc")).expect("manual.rnc");
    let source = SchemaSource::new(text, "manual.rnc", SchemaSyntax::Compact);
    Schema::compile(&source, &Files { figure }).expect("schema compiles")
}

/// One defect: in one chapter `from` becomes `to`. Each finding is a kind and
/// the start tag it is on.
pub struct Defect {
    pub name: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub findings: Vec<(ValidationErrorKind, &'static str)>,
}

fn own(local: &str) -> ExpandedName {
    ExpandedName::new(Some(NS), local)
}

fn attribute(local: &str) -> ExpandedName {
    ExpandedName::new(None::<String>, local)
}

fn math(local: &str) -> ExpandedName {
    ExpandedName::new(Some("urn:example:math"), local)
}

/// An attribute with a wrong value is still missing, and an element with the wrong name
/// does not stand in for the right one: hence the second findings.
pub fn defects() -> Vec<Defect> {
    use ValidationErrorKind::{
        InvalidAttributeValue, MissingContent, UnexpectedElement, UnexpectedText,
    };
    vec![
        // 0.2.8: elements of one name keep their order and number.
        Defect {
            name: "second introduction",
            from: "<section class=\"body\" id=\"b0-",
            to: "<section class=\"intro\" id=\"b0-",
            findings: vec![
                (
                    InvalidAttributeValue(attribute("class"), "intro".to_owned()),
                    "<section class=\"intro\" id=\"b0-",
                ),
                (MissingContent, "<section class=\"intro\" id=\"b0-"),
            ],
        },
        Defect {
            name: "body after the notes",
            from: "</chapter>",
            to: "<section class=\"body\" id=\"late\"><break/></section></chapter>",
            findings: vec![(
                UnexpectedElement(own("section")),
                "<section class=\"body\" id=\"late\"",
            )],
        },
        // 0.2.9: `inherit = m` reaches math.rnc.
        Defect {
            name: "formula outside the math namespace",
            from: "<m:times/>",
            to: "<times/>",
            findings: vec![
                (UnexpectedElement(own("times")), "<times/>"),
                (UnexpectedElement(math("cn")), "<m:cn>"),
                (UnexpectedElement(math("ci")), "<m:ci>y"),
                (MissingContent, "<m:apply><times/>"),
            ],
        },
        // 0.2.9: a no-break space is text.
        Defect {
            name: "no-break space in an empty element",
            from: "<break> </break>",
            to: "<break>\u{a0}</break>",
            findings: vec![(UnexpectedText, "<break>\u{a0}")],
        },
        Defect {
            name: "no-break space between list items",
            from: "</item> <item",
            to: "</item>\u{a0}<item",
            findings: vec![(UnexpectedText, "<list>")],
        },
        // 0.2.10: a value one pattern checks and another does not.
        Defect {
            name: "page number on another kind",
            from: "<see kind=\"page\">",
            to: "<see kind=\"index\">",
            findings: vec![(UnexpectedElement(own("page")), "<page/>")],
        },
        // 0.2.7 and 0.2.9: XSD values.
        Defect {
            name: "31 February",
            from: "revised=\"2026-02-28\"",
            to: "revised=\"2026-02-31\"",
            findings: vec![
                (
                    InvalidAttributeValue(attribute("revised"), "2026-02-31".to_owned()),
                    "<chapter",
                ),
                (MissingContent, "<chapter"),
            ],
        },
        Defect {
            name: "byte order mark in a year",
            from: "since=\"1999\"",
            to: "since=\"\u{feff}1999\"",
            findings: vec![
                (
                    InvalidAttributeValue(attribute("since"), "\u{feff}1999".to_owned()),
                    "<chapter",
                ),
                (MissingContent, "<chapter"),
            ],
        },
        Defect {
            name: "five digits",
            from: "edition=\"1.5\"",
            to: "edition=\"12.345\"",
            findings: vec![
                (
                    InvalidAttributeValue(attribute("edition"), "12.345".to_owned()),
                    "<chapter",
                ),
                (MissingContent, "<chapter"),
            ],
        },
        Defect {
            name: "no tags",
            from: "tags=\"photo front\"",
            to: "tags=\"\"",
            findings: vec![
                (
                    InvalidAttributeValue(attribute("tags"), String::new()),
                    "<figure",
                ),
                (MissingContent, "<figure"),
            ],
        },
        Defect {
            name: "part number out of pattern",
            from: "part=\" AB-12 \"",
            to: "part=\"AB-\u{a0}12\"",
            findings: vec![
                (
                    InvalidAttributeValue(attribute("part"), "AB-\u{a0}12".to_owned()),
                    "<figure",
                ),
                (MissingContent, "<figure"),
            ],
        },
        // The end of an element is checked as well.
        Defect {
            name: "figure without caption",
            from: "<caption>Front view</caption>",
            to: "",
            findings: vec![(MissingContent, "<figure")],
        },
    ]
}

/// Chapter `n`: about 90 elements, every id and link unique.
fn chapter(n: usize) -> String {
    let since = if n % 7 == 6 { FAR_YEAR } else { "1999" };
    let mut out = format!(
        "<chapter id=\"c{n}\" revised=\"2026-02-28\" since=\"{since}\" edition=\"1.5\">\
         <title>Chapter {n}</title>\n\
         <section class=\"intro\" id=\"i-{n}\"><para id=\"pi-{n}\">What it is about.</para></section>\n"
    );
    for s in 0..4 {
        write!(
            out,
            "<section class=\"body\" id=\"b{s}-{n}\">\n\
             <para id=\"p{s}-{n}\">See <link href=\"https://example.com/{n}/{s}\">there</link>, \
             <see kind=\"page\"><page/></see> and <see kind=\"k{n}-{s}\"/>\u{a0}or ask.</para>\n\
             <list><item id=\"l{s}-{n}\">plain text</item> <item id=\"m{s}-{n}\">\
             <para id=\"q{s}-{n}\">nested</para><break> </break></item></list>\n\
             <formula><m:apply><m:plus/><m:ci>x</m:ci>\
             <m:apply><m:times/><m:cn>{n}</m:cn><m:ci>y</m:ci></m:apply></m:apply></formula>\n\
             <figure id=\"f{s}-{n}\" part=\" AB-12 \" tags=\"photo front\">\
             <caption>Front view</caption></figure>\n\
             </section>\n"
        )
        .expect("writes to a string");
    }
    write!(
        out,
        "<section class=\"notes\" id=\"n-{n}\"><break/></section>\n</chapter>"
    )
    .expect("writes to a string");
    out
}

/// A document of `chapters` chapters. `defects` go into chapters spread over its whole
/// length, in order; returned with it are the findings and the offsets they belong to.
pub fn document(
    chapters: usize,
    defects: &[Defect],
) -> (String, Vec<(ValidationErrorKind, usize)>) {
    let mut text = format!("<manual xmlns=\"{NS}\" xmlns:m=\"urn:example:math\">\n");
    let mut findings = Vec::new();
    let step = chapters / (defects.len() + 1);
    assert!(step > 0, "one chapter per defect");
    for n in 0..chapters {
        let mut body = chapter(n);
        if n > 0 && n % step == 0 && n / step <= defects.len() {
            let defect = &defects[n / step - 1];
            assert!(
                body.contains(defect.from),
                "{}: nothing to replace",
                defect.name
            );
            body = body.replacen(defect.from, defect.to, 1);
            for (kind, tag) in &defect.findings {
                let at = body.find(tag).expect("the defect is in the chapter");
                findings.push((kind.clone(), text.len() + at));
            }
        }
        text.push_str(&body);
        text.push('\n');
    }
    text.push_str("</manual>\n");
    (text, findings)
}
