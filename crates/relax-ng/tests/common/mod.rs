//! Test glue shared by the integration tests: `roxmltree` documents as
//! [`Element`] trees and as push events. Not part of the public API; a real
//! caller writes the same over its own tree type (or takes `xml-adapters`).

#![allow(dead_code)]

pub mod manual;

use relax_ng::{Content, Element, ExpandedName, StreamValidator};
use roxmltree::Node;

/// A `roxmltree` element. Its location is the byte offset of its start tag.
pub struct RoxmlElement<'a, 'input>(pub Node<'a, 'input>);

impl<'a, 'input> Element for RoxmlElement<'a, 'input> {
    type Location = usize;

    fn name(&self) -> ExpandedName {
        let tag = self.0.tag_name();
        ExpandedName::new(tag.namespace(), tag.name())
    }

    fn attributes(&self) -> impl Iterator<Item = (ExpandedName, String)> {
        self.0.attributes().map(|attribute| {
            (
                ExpandedName::new(attribute.namespace(), attribute.name()),
                attribute.value().to_owned(),
            )
        })
    }

    fn children(&self) -> impl Iterator<Item = Content<Self>> {
        let mut result = Vec::new();
        let mut pending_text = String::new();
        for child in self.0.children() {
            if child.is_element() {
                if !pending_text.is_empty() {
                    result.push(Content::Text(std::mem::take(&mut pending_text)));
                }
                result.push(Content::Element(RoxmlElement(child)));
            } else if child.is_text() {
                pending_text.push_str(child.text().unwrap_or_default());
            }
            // Comments/processing instructions aren't part of the
            // `Element` model (see its docs) and are skipped here.
        }
        if !pending_text.is_empty() {
            result.push(Content::Text(pending_text));
        }
        result.into_iter()
    }

    fn namespace_bindings(&self) -> impl Iterator<Item = (String, String)> {
        self.0.namespaces().map(|namespace| {
            (
                namespace.name().unwrap_or("").to_owned(),
                namespace.uri().to_owned(),
            )
        })
    }

    fn location(&self) -> Option<usize> {
        Some(self.0.range().start)
    }
}

/// Feeds `element` and its subtree to `validator` as push events — what a
/// streaming caller (an XML pull parser) does, here driven by walking the
/// tree. Text runs arrive split in two halves to exercise the merging.
pub fn push_events(validator: &mut StreamValidator<'_, usize>, element: &RoxmlElement<'_, '_>) {
    validator
        .start_element(
            element.name(),
            element.attributes(),
            element.namespace_bindings(),
            element.location(),
        )
        .expect("well-formed events");
    for child in element.children() {
        match child {
            Content::Text(text) => {
                let mut middle = text.len() / 2;
                while !text.is_char_boundary(middle) {
                    middle += 1;
                }
                validator.text(&text[..middle]).expect("text");
                validator.text(&text[middle..]).expect("text");
            }
            Content::Element(child) => push_events(validator, &child),
        }
    }
    validator.end_element().expect("well-formed events");
}
