use std::fmt;

/// A place in the XML source text.
///
/// `line` and `column` count from 1 (columns in characters, as `roxmltree`
/// does); `offset` is the byte offset from 0 of the `<` of the start tag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    /// Line, from 1.
    pub line: u32,
    /// Column in characters, from 1.
    pub column: u32,
    /// Byte offset into the input, from 0.
    pub offset: usize,
}

#[cfg(any(feature = "relax-ng", test))]
impl Position {
    pub(crate) fn of(node: roxmltree::Node<'_, '_>) -> Self {
        let offset = node.range().start;
        let at = node.document().text_pos_at(offset);
        Position {
            line: at.row,
            column: at.col,
            offset,
        }
    }
}

/// Monotonic linear-time `Position` cursor over an XML document's input text,
/// replacing $O(N^2)$ repeated `roxmltree::Document::text_pos_at` scans when
/// walking elements in document order.
#[cfg(feature = "xpath")]
pub(crate) struct PosCursor<'a> {
    text: &'a str,
    byte_pos: usize,
    line: u32,
    col: u32,
}

#[cfg(feature = "xpath")]
impl<'a> PosCursor<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text,
            byte_pos: 0,
            line: 1,
            col: 1,
        }
    }

    pub(crate) fn advance_to(&mut self, offset: usize) -> Position {
        if offset < self.byte_pos {
            self.byte_pos = 0;
            self.line = 1;
            self.col = 1;
        }
        let slice = &self.text[self.byte_pos..offset];
        for c in slice.chars() {
            if c == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
        }
        self.byte_pos = offset;
        Position {
            line: self.line,
            column: self.col,
            offset,
        }
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

#[cfg(all(test, feature = "xpath"))]
mod tests {
    use super::*;

    #[test]
    fn pos_cursor_matches_roxmltree_text_pos_at() {
        let xml = "<root>\n  <a attr=\"äöü\">hello</a>\r\n  <b/>\n</root>";
        let doc = roxmltree::Document::parse(xml).unwrap();
        let mut cursor = PosCursor::new(doc.input_text());
        for node in doc.descendants().filter(|n| n.is_element()) {
            let expected = Position::of(node);
            let actual = cursor.advance_to(node.range().start);
            assert_eq!(actual, expected);
        }
    }
}
