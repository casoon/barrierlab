//! Random schemas and documents, compared with [jing](https://github.com/relaxng/jing-trang),
//! the reference validator by the authors of RELAX NG.
//!
//! `tests/spectest.rs` covers what the authors of the suite thought of. This
//! test looks for the rest: it makes up a schema, documents that fit it and
//! documents that nearly do, and asks both validators. It also has jing read
//! the long documents of `large_documents.rs`.
//!
//! Not part of CI, since it needs Java and jing:
//!
//! ```sh
//! xtask/fetch-jing.sh        # into xtask/.cache/, checksum pinned
//! cargo test --release -p relax-ng --test jing -- --ignored --nocapture
//! ```
//!
//! `JING_JAR` and `JAVA` name other copies, `JING_SEED` and `JING_SCHEMAS` another run.
//! Every disagreement prints its schema and document.

mod common;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{RoxmlElement, manual};
use relax_ng::{
    DatatypeRegistry, ResolveError, Schema, SchemaResolver, SchemaSource, SchemaSyntax,
};

// --- jing ---

fn jing_jar() -> PathBuf {
    std::env::var_os("JING_JAR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("xtask/.cache/jing/bin/jing.jar"),
        PathBuf::from,
    )
}

/// What jing says: the schema is wrong, or the numbers of the invalid documents.
#[derive(Debug, Eq, PartialEq)]
enum Verdict {
    SchemaRejected(String),
    Invalid(BTreeSet<usize>),
}

/// Runs jing once for all of `documents`. `-i` turns off the ID/IDREF check of the DTD
/// compatibility specification, which is not part of RELAX NG.
fn jing(schema: &Path, documents: &[PathBuf]) -> Verdict {
    let java = std::env::var("JAVA").unwrap_or_else(|_| "java".to_owned());
    let output = Command::new(java)
        .args(["-Dfile.encoding=UTF-8", "-jar"])
        .arg(jing_jar())
        .args(["-i", "-c"])
        .arg(schema)
        .args(documents)
        .output()
        .expect("java starts");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut invalid = BTreeSet::new();
    let mut schema_errors = String::new();
    for line in text.lines() {
        match documents
            .iter()
            .position(|path| line.starts_with(&format!("{}:", path.display())))
        {
            Some(index) => {
                invalid.insert(index);
            }
            None if line.contains(".rnc:") => {
                schema_errors.push_str(line);
                schema_errors.push('\n');
            }
            None => panic!("jing: {line}"),
        }
    }
    assert_eq!(
        output.status.success(),
        text.is_empty(),
        "jing: {text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    if schema_errors.is_empty() {
        Verdict::Invalid(invalid)
    } else {
        Verdict::SchemaRejected(schema_errors)
    }
}

struct NoResolver;

impl SchemaResolver for NoResolver {
    fn resolve(&self, href: &str, _base: &str) -> Result<SchemaSource, ResolveError> {
        Err(ResolveError::new(format!("unexpected reference to {href}")))
    }
}

fn is_valid(schema: &Schema, registry: &DatatypeRegistry, text: &str) -> bool {
    let document = roxmltree::Document::parse(text).expect("well-formed");
    schema
        .validate(registry, &RoxmlElement(document.root_element()))
        .expect("known datatypes")
        .is_empty()
}

fn relax_ng(schema: &str, documents: &[String]) -> Verdict {
    let source = SchemaSource::new(schema, "", SchemaSyntax::Compact);
    let schema = match Schema::compile(&source, &NoResolver) {
        Ok(schema) => schema,
        Err(error) => return Verdict::SchemaRejected(error.to_string()),
    };
    let registry = DatatypeRegistry::new();
    Verdict::Invalid(
        (0..documents.len())
            .filter(|&index| !is_valid(&schema, &registry, &documents[index]))
            .collect(),
    )
}

// --- random schemas ---

/// SplitMix64: the same seed gives the same run everywhere.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

/// Few names, so that elements of one name with different content are common.
/// `list` and `text` are keywords and have to be quoted in a schema.
const ELEMENTS: [&str; 5] = ["a", "b", "c", "list", "text"];
const ATTRIBUTES: [&str; 3] = ["x", "y", "start"];
/// As written in the schema, with values that fit and values that do not.
const TYPES: [(&str, &[&str]); 9] = [
    ("\"on\"", &["on", " on ", "off", "\u{a0}on"]),
    ("string \"on\"", &["on", " on"]),
    ("xsd:integer", &["7", " 7 ", "-1", "7.5", "", "\u{a0}7"]),
    (
        "xsd:decimal { totalDigits = \"3\" }",
        // Not "12.50": jing counts the trailing zero, XSD (4.3.11) the digits of the value.
        &["1.5", "0012.5", "12.345", "1234"],
    ),
    (
        "xsd:date",
        &[
            "2024-02-29",
            "2026-02-29",
            "2026-02-31Z",
            "2026-04-30+01:00",
            "\u{feff}2026-01-01",
        ],
    ),
    ("xsd:NMTOKENS", &["p q", "", " ", "p,q"]),
    (
        "xsd:token { pattern = \"[a-c]+\" }",
        &["abc", " abc ", "abd", ""],
    ),
    ("xsd:boolean", &["true", "0", "yes"]),
    (
        "list { (\"p\" | \"q\"), xsd:integer* }",
        &["p", " q 1 2", "p q", "1", ""],
    ),
];
const TEXTS: [&str; 5] = [" ", "\n\t", "word", "\u{a0}", "7"];

#[derive(Clone)]
enum P {
    Element(&'static str, Box<P>),
    Ref(usize),
    Attribute(&'static str, Option<usize>),
    Data(usize),
    Text,
    Empty,
    NotAllowed,
    Many(&'static str, Vec<P>),
    Repeat(char, Box<P>),
    Mixed(Box<P>),
}

const DEFINITIONS: usize = 3;

fn pattern(rng: &mut Rng, depth: usize) -> P {
    let leaf = depth == 0;
    match rng.below(if leaf { 10 } else { 22 }) {
        0 | 1 => P::Ref(rng.below(DEFINITIONS)),
        2 | 3 => P::Attribute(
            rng.pick(&ATTRIBUTES),
            (!rng.one_in(3)).then(|| rng.below(TYPES.len())),
        ),
        4 | 5 => P::Text,
        6 | 7 => P::Empty,
        8 => P::Data(rng.below(TYPES.len())),
        9 if rng.one_in(4) => P::NotAllowed,
        9 => P::Element(rng.pick(&ELEMENTS), Box::new(P::Empty)),
        10..=12 => P::Element(rng.pick(&ELEMENTS), Box::new(pattern(rng, depth - 1))),
        13..=18 => {
            let operator = rng.pick(&[", ", ", ", " | ", " | ", " & "]);
            let count = 2 + rng.below(2);
            P::Many(
                operator,
                (0..count).map(|_| pattern(rng, depth - 1)).collect(),
            )
        }
        19 | 20 => P::Repeat(
            rng.pick(&['?', '*', '+']),
            Box::new(pattern(rng, depth - 1)),
        ),
        _ => P::Mixed(Box::new(pattern(rng, depth - 1))),
    }
}

/// `start` and the definitions. Every definition is an element, so recursion is legal.
fn grammar(rng: &mut Rng) -> Vec<P> {
    (0..=DEFINITIONS)
        .map(|_| P::Element(rng.pick(&ELEMENTS), Box::new(pattern(rng, 3))))
        .collect()
}

fn quoted(name: &str) -> String {
    match name {
        "list" | "text" | "start" => format!("\\{name}"),
        _ => name.to_owned(),
    }
}

fn write_pattern(out: &mut String, pattern: &P) {
    match pattern {
        P::Element(name, body) => {
            write!(out, "element {} {{ ", quoted(name)).unwrap();
            write_pattern(out, body);
            out.push_str(" }");
        }
        P::Ref(index) => write!(out, "d{index}").unwrap(),
        P::Attribute(name, value) => {
            let value = value.map_or("text", |index| TYPES[index].0);
            write!(out, "attribute {} {{ {value} }}", quoted(name)).unwrap();
        }
        P::Data(index) => out.push_str(TYPES[*index].0),
        P::Text => out.push_str("text"),
        P::Empty => out.push_str("empty"),
        P::NotAllowed => out.push_str("notAllowed"),
        P::Many(operator, parts) => {
            out.push('(');
            for (index, part) in parts.iter().enumerate() {
                if index > 0 {
                    out.push_str(operator);
                }
                write_pattern(out, part);
            }
            out.push(')');
        }
        P::Repeat(sign, body) => {
            out.push('(');
            write_pattern(out, body);
            write!(out, "){sign}").unwrap();
        }
        P::Mixed(body) => {
            out.push_str("mixed { ");
            write_pattern(out, body);
            out.push_str(" }");
        }
    }
}

const XSD: &str = "datatypes xsd = \"http://www.w3.org/2001/XMLSchema-datatypes\"\n";

fn schema_text(grammar: &[P]) -> String {
    let mut out = XSD.to_owned();
    for (index, pattern) in grammar.iter().enumerate() {
        match index {
            0 => out.push_str("start = "),
            _ => write!(out, "d{} = ", index - 1).unwrap(),
        }
        write_pattern(&mut out, pattern);
        out.push('\n');
    }
    out
}

/// What is left of `grammar` after 4.19 and 4.20: `notAllowed` takes the patterns around it
/// along, and a definition `start` does not reach becomes `element a { empty }`, which is
/// as good as removing it. The restrictions of section 7 apply to the result.
fn simple_form(grammar: &[P]) -> Vec<P> {
    fn reduce(pattern: &P) -> P {
        match pattern {
            P::Element(name, body) => P::Element(name, Box::new(reduce(body))),
            P::Many(" | ", parts) => {
                let mut kept: Vec<P> = parts
                    .iter()
                    .map(reduce)
                    .filter(|part| !matches!(part, P::NotAllowed))
                    .collect();
                match kept.len() {
                    0 => P::NotAllowed,
                    1 => kept.remove(0),
                    _ => P::Many(" | ", kept),
                }
            }
            P::Many(operator, parts) => {
                let parts: Vec<P> = parts.iter().map(reduce).collect();
                if parts.iter().any(|part| matches!(part, P::NotAllowed)) {
                    P::NotAllowed
                } else {
                    P::Many(operator, parts)
                }
            }
            P::Repeat(sign, body) => match reduce(body) {
                P::NotAllowed if *sign == '+' => P::NotAllowed,
                P::NotAllowed => P::Empty,
                body => P::Repeat(*sign, Box::new(body)),
            },
            P::Mixed(body) => match reduce(body) {
                P::NotAllowed => P::NotAllowed,
                body => P::Mixed(Box::new(body)),
            },
            P::Ref(_) | P::Attribute(..) | P::Data(_) | P::Text | P::Empty | P::NotAllowed => {
                pattern.clone()
            }
        }
    }
    fn visit(grammar: &[P], pattern: &P, reached: &mut BTreeSet<usize>) {
        match pattern {
            P::Ref(index) => {
                if reached.insert(index + 1) {
                    visit(grammar, &grammar[index + 1], reached);
                }
            }
            P::Element(_, body) | P::Repeat(_, body) | P::Mixed(body) => {
                visit(grammar, body, reached);
            }
            P::Many(_, parts) => {
                for part in parts {
                    visit(grammar, part, reached);
                }
            }
            P::Attribute(..) | P::Data(_) | P::Text | P::Empty | P::NotAllowed => {}
        }
    }
    let reduced: Vec<P> = grammar.iter().map(reduce).collect();
    let mut reached = BTreeSet::from([0]);
    visit(&reduced, &reduced[0], &mut reached);
    reduced
        .into_iter()
        .enumerate()
        .map(|(index, pattern)| {
            if reached.contains(&index) {
                pattern
            } else {
                P::Element("a", Box::new(P::Empty))
            }
        })
        .collect()
}

/// Whether some choice offers an attribute in one of its alternatives.
fn offers_attributes(pattern: &P) -> bool {
    fn has_attribute(pattern: &P) -> bool {
        match pattern {
            P::Attribute(..) => true,
            P::Many(_, parts) => parts.iter().any(has_attribute),
            P::Repeat(_, body) | P::Mixed(body) => has_attribute(body),
            _ => false,
        }
    }
    match pattern {
        P::Many(" | ", parts) if parts.iter().any(has_attribute) => true,
        P::Many(_, parts) => parts.iter().any(offers_attributes),
        P::Element(_, body) | P::Repeat(_, body) | P::Mixed(body) => offers_attributes(body),
        _ => false,
    }
}

// --- random documents ---

#[derive(Clone)]
enum Node {
    Text(String),
    Element {
        name: &'static str,
        attributes: Vec<(&'static str, String)>,
        children: Vec<Node>,
    },
}

/// Adds to `attributes` and `children` something `pattern` describes. Text that has to
/// be alone in its element may end up next to other content, and recursion is cut off
/// when `budget` is used up: whether the result is valid is for the validators to say.
fn sample(
    rng: &mut Rng,
    grammar: &[P],
    pattern: &P,
    budget: &mut usize,
    attributes: &mut Vec<(&'static str, String)>,
    children: &mut Vec<Node>,
) {
    if *budget == 0 {
        return;
    }
    match pattern {
        P::Element(name, body) => {
            *budget -= 1;
            let (mut own, mut content) = (Vec::new(), Vec::new());
            sample(rng, grammar, body, budget, &mut own, &mut content);
            if rng.one_in(4) {
                let at = rng.below(content.len() + 1);
                content.insert(at, Node::Text(" ".to_owned()));
            }
            children.push(Node::Element {
                name,
                attributes: own,
                children: content,
            });
        }
        P::Ref(index) => sample(
            rng,
            grammar,
            &grammar[index + 1],
            budget,
            attributes,
            children,
        ),
        P::Attribute(name, value) => {
            if !attributes.iter().any(|(known, _)| known == name) {
                let value = value.map_or("any", |index| typed(rng, index));
                attributes.push((name, value.to_owned()));
            }
        }
        P::Data(index) => children.push(Node::Text(typed(rng, *index).to_owned())),
        P::Text => {
            if rng.one_in(2) {
                children.push(Node::Text(rng.pick(&TEXTS).to_owned()));
            }
        }
        P::Empty | P::NotAllowed => {}
        P::Many(" | ", parts) => {
            let index = rng.below(parts.len());
            sample(rng, grammar, &parts[index], budget, attributes, children);
        }
        P::Many(operator, parts) => {
            let mut order: Vec<usize> = (0..parts.len()).collect();
            if *operator == " & " {
                for index in (1..order.len()).rev() {
                    order.swap(index, rng.below(index + 1));
                }
            }
            for index in order {
                sample(rng, grammar, &parts[index], budget, attributes, children);
            }
        }
        P::Repeat(sign, body) => {
            let count = match sign {
                '?' => rng.below(2),
                '*' => rng.below(4),
                _ => 1 + rng.below(3),
            };
            for _ in 0..count {
                sample(rng, grammar, body, budget, attributes, children);
            }
        }
        P::Mixed(body) => {
            children.push(Node::Text(rng.pick(&TEXTS).to_owned()));
            sample(rng, grammar, body, budget, attributes, children);
        }
    }
}

/// Mostly the first value, which fits.
fn typed(rng: &mut Rng, index: usize) -> &'static str {
    let values = TYPES[index].1;
    if rng.one_in(5) {
        rng.pick(values)
    } else {
        values[0]
    }
}

/// One small change somewhere in the tree.
fn mutate(rng: &mut Rng, node: &mut Node) {
    let Node::Element {
        name,
        attributes,
        children,
    } = node
    else {
        return;
    };
    let nested = children
        .iter()
        .filter(|child| matches!(child, Node::Element { .. }))
        .count();
    if nested > 0 && !rng.one_in(3) {
        let target = rng.below(nested);
        let child = children
            .iter_mut()
            .filter(|child| matches!(child, Node::Element { .. }))
            .nth(target)
            .expect("counted");
        return mutate(rng, child);
    }
    match rng.below(7) {
        0 if !children.is_empty() => {
            children.remove(rng.below(children.len()));
        }
        1 if !children.is_empty() => {
            let index = rng.below(children.len());
            children.insert(index, children[index].clone());
        }
        2 if children.len() > 1 => {
            let index = rng.below(children.len() - 1);
            children.swap(index, index + 1);
        }
        3 if !attributes.is_empty() => {
            let index = rng.below(attributes.len());
            let values = TYPES[rng.below(TYPES.len())].1;
            attributes[index].1 = rng.pick(values).to_owned();
        }
        4 if !attributes.is_empty() => {
            attributes.remove(rng.below(attributes.len()));
        }
        5 => {
            let at = rng.below(children.len() + 1);
            children.insert(at, Node::Text(rng.pick(&TEXTS).to_owned()));
        }
        _ => *name = rng.pick(&ELEMENTS),
    }
}

fn write_node(out: &mut String, node: &Node) {
    match node {
        Node::Text(text) => out.push_str(text),
        Node::Element {
            name,
            attributes,
            children,
        } => {
            write!(out, "<{name}").unwrap();
            for (attribute, value) in attributes {
                write!(out, " {attribute}=\"{value}\"").unwrap();
            }
            out.push('>');
            for child in children {
                write_node(out, child);
            }
            write!(out, "</{name}>").unwrap();
        }
    }
}

const DOCUMENTS: usize = 150;

fn documents(rng: &mut Rng, grammar: &[P]) -> Vec<String> {
    (0..DOCUMENTS)
        .map(|index| {
            let mut root = Vec::new();
            sample(
                rng,
                grammar,
                &grammar[0],
                &mut 40,
                &mut Vec::new(),
                &mut root,
            );
            let mut root = root.pop().expect("start is an element");
            for _ in 0..index % 3 {
                mutate(rng, &mut root);
            }
            let mut text = String::new();
            write_node(&mut text, &root);
            text
        })
        .collect()
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |value| value.parse().expect("a number"))
}

fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("relax-ng-jing-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&path).expect("temporary directory");
    path
}

#[test]
#[ignore = "needs Java and jing (xtask/fetch-jing.sh)"]
fn random_schemas_and_documents_get_the_verdict_of_jing() {
    let seed = setting("JING_SEED", 1);
    let schemas = setting("JING_SCHEMAS", 1000) as usize;
    let directory = scratch("random");
    let next = AtomicUsize::new(0);
    let [
        rejected,
        valid,
        invalid,
        wrong,
        removed,
        repeated,
        accepted,
        overlooked,
    ] = [const { AtomicUsize::new(0) }; 8];
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number >= schemas {
                        break;
                    }
                    let mut rng = Rng(seed.wrapping_mul(1 << 32).wrapping_add(number as u64));
                    let grammar = grammar(&mut rng);
                    let schema = schema_text(&grammar);
                    let texts = documents(&mut rng, &grammar);
                    let own = directory.join(number.to_string());
                    std::fs::create_dir_all(&own).expect("directory");
                    std::fs::write(own.join("s.rnc"), &schema).expect("schema");
                    let paths: Vec<PathBuf> = (0..texts.len())
                        .map(|index| own.join(format!("{index}.xml")))
                        .collect();
                    for (path, text) in paths.iter().zip(&texts) {
                        std::fs::write(path, text).expect("document");
                    }
                    let expected = jing(&own.join("s.rnc"), &paths);
                    let mut actual = relax_ng(&schema, &texts);
                    if let (Verdict::Invalid(_), Verdict::SchemaRejected(_)) = (&expected, &actual)
                    {
                        // Known: definitions out of reach are checked, see `tests/known_deviations.rs`.
                        actual = relax_ng(&schema_text(&simple_form(&grammar)), &texts);
                        if let Verdict::Invalid(_) = actual {
                            removed.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    match (&expected, &actual) {
                        (Verdict::SchemaRejected(_), Verdict::SchemaRejected(_)) => {
                            rejected.fetch_add(1, Ordering::Relaxed);
                        }
                        (Verdict::Invalid(theirs), Verdict::Invalid(ours)) => {
                            invalid.fetch_add(theirs.len(), Ordering::Relaxed);
                            valid.fetch_add(texts.len() - theirs.len(), Ordering::Relaxed);
                            for &index in theirs.symmetric_difference(ours) {
                                // Known: see `tests/known_deviations.rs`.
                                if theirs.contains(&index) && grammar.iter().any(offers_attributes)
                                {
                                    accepted.fetch_add(1, Ordering::Relaxed);
                                    continue;
                                }
                                wrong.fetch_add(1, Ordering::Relaxed);
                                let theirs = if theirs.contains(&index) {
                                    "invalid"
                                } else {
                                    "valid"
                                };
                                eprintln!(
                                    "schema {number}: jing says {theirs}: {}\n{schema}",
                                    texts[index]
                                );
                            }
                        }
                        // Known: 7.2 also forbids to repeat `data` and `value`.
                        (Verdict::SchemaRejected(errors), Verdict::Invalid(_))
                            if errors
                                .lines()
                                .all(|line| line.contains("repeat of \"string\" or \"data\"")) =>
                        {
                            repeated.fetch_add(1, Ordering::Relaxed);
                        }
                        // jing overlooks an element name in `(p | mixed { q }) & r`.
                        (Verdict::Invalid(_), Verdict::SchemaRejected(error))
                            if error.contains("overlapping element names")
                                && schema.contains("mixed {") =>
                        {
                            overlooked.fetch_add(1, Ordering::Relaxed);
                        }
                        _ => {
                            wrong.fetch_add(1, Ordering::Relaxed);
                            eprintln!(
                                "schema {number}: jing {expected:?}, relax-ng {actual:?}\n{schema}"
                            );
                        }
                    }
                    std::fs::remove_dir_all(&own).expect("own directory");
                }
            });
        }
    });
    std::fs::remove_dir_all(&directory).expect("own directory");
    let [
        rejected,
        valid,
        invalid,
        wrong,
        removed,
        repeated,
        accepted,
        overlooked,
    ] = [
        rejected, valid, invalid, wrong, removed, repeated, accepted, overlooked,
    ]
    .map(AtomicUsize::into_inner);
    eprintln!(
        "jing: {schemas} schemas, {rejected} rejected by both; {valid} valid and {invalid} \
         invalid documents; {wrong} unexplained disagreements\n\
         known: {removed} schemas rejected for a definition out of reach (4.19, 4.20), \
         {repeated} accepted with a repeated data or value (7.2); {accepted} documents accepted \
         without an attribute; {overlooked} schemas jing should have rejected (7.4)"
    );
    assert!(valid > 0 && invalid > 0 && rejected > 0, "one-sided run");
    assert_eq!(wrong, 0);
}

/// The defects of the long document one by one, since jing reports a document, not
/// where in it relax-ng should have looked.
#[test]
#[ignore = "needs Java and jing (xtask/fetch-jing.sh)"]
fn jing_agrees_on_the_long_documents() {
    let directory = scratch("long");
    let defects = manual::defects();
    // jing reads no year that large.
    let mut texts = vec![
        manual::document(600, &[])
            .0
            .replace(manual::FAR_YEAR, "2001"),
    ];
    texts.extend(defects.iter().map(|defect| {
        manual::document(60, std::slice::from_ref(defect))
            .0
            .replace(manual::FAR_YEAR, "2001")
    }));
    let paths: Vec<PathBuf> = (0..texts.len())
        .map(|index| directory.join(format!("{index}.xml")))
        .collect();
    for (path, text) in paths.iter().zip(&texts) {
        std::fs::write(path, text).expect("document");
    }
    let verdict = jing(&manual::directory().join("manual.rnc"), &paths);
    std::fs::remove_dir_all(&directory).expect("own directory");
    assert_eq!(verdict, Verdict::Invalid((1..texts.len()).collect()));
}
