//! Tokenizer for XPath 1.0 expressions, implementing the lexical
//! disambiguation rules of [XPath 1.0 §3.7](https://www.w3.org/TR/1999/REC-xpath-19991116/#exprlex)
//! verbatim (the four numbered rules):
//!
//! 1. If there is a preceding token and it is not one of `@`, `::`, `(`,
//!    `[`, `,` or an `Operator`, then `*` must be recognized as
//!    `MultiplyOperator` and an `NCName` spelling `and`/`or`/`mod`/`div`
//!    must be recognized as `OperatorName` — not as `NameTest`/
//!    `FunctionName`.
//! 2. If an `NCName` is immediately followed by `(` (possibly after
//!    whitespace), it must be recognized as a `NodeType` or `FunctionName`.
//! 3. If an `NCName` is immediately followed by `::` (possibly after
//!    whitespace), it must be recognized as an `AxisName`.
//! 4. Otherwise the `NCName` is a plain `QName`/`NameTest`.
//!
//! Rule 1 needs the previously emitted token, so this lexer tracks it
//! (`last_token`) and resolves `*` and `and`/`or`/`mod`/`div` right here.
//! Rules 2 and 3 only need one token of lookahead (`(` or `::` following the
//! name) and are instead resolved by the parser once it has the full token
//! stream — the plan explicitly allows the parser to take over
//! context-sensitive disambiguation "beim Konsumieren".

use crate::ast::QName;
use crate::parser::ParseError;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    LParen,
    RParen,
    LBracket,
    RBracket,
    Dot,
    DotDot,
    At,
    Comma,
    ColonColon,
    Slash,
    SlashSlash,
    Pipe,
    Plus,
    Minus,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// `*` disambiguated as `MultiplyOperator` (rule 1).
    Star,
    /// `*` disambiguated as the `NameTest` wildcard (rule 1, default case).
    Wildcard,
    And,
    Or,
    Mod,
    Div,
    /// A plain `NCName` or `QName` (`prefix:local`) — interpreted by the
    /// parser as `NameTest`, `FunctionName`, `AxisName` or `NodeType` via
    /// one token of lookahead (rules 2/3).
    Name {
        prefix: Option<String>,
        local: String,
    },
    /// `prefix:*`, always unambiguously a `NameTest`.
    NsWildcard(String),
    Variable(QName),
    Literal(String),
    Number(f64),
}

pub(crate) struct Lexer<'a> {
    input: &'a str,
    pos: usize,
    /// Rule 1's trigger flag: true when there is no preceding token or the
    /// previous token was `@`, `::`, `(`, `[`, `,`, or an `Operator`.
    expects_operand: bool,
}

fn is_name_start_char(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '.'
}

fn token_forces_operand_after(tok: &Token) -> bool {
    matches!(
        tok,
        Token::At
            | Token::ColonColon
            | Token::LParen
            | Token::LBracket
            | Token::Comma
            | Token::Slash
            | Token::SlashSlash
            | Token::Pipe
            | Token::Plus
            | Token::Minus
            | Token::Eq
            | Token::Ne
            | Token::Lt
            | Token::Le
            | Token::Gt
            | Token::Ge
            | Token::Star
            | Token::And
            | Token::Or
            | Token::Mod
            | Token::Div
    )
}

impl<'a> Lexer<'a> {
    pub(crate) fn tokenize(input: &'a str) -> Result<Vec<(Token, usize)>, ParseError> {
        let mut lexer = Lexer {
            input,
            pos: 0,
            expects_operand: true,
        };
        let mut tokens = Vec::new();
        loop {
            lexer.skip_whitespace();
            let start = lexer.pos;
            match lexer.next_token()? {
                None => break,
                Some(tok) => {
                    lexer.expects_operand = token_forces_operand_after(&tok);
                    tokens.push((tok, start));
                }
            }
        }
        Ok(tokens)
    }

    #[inline]
    fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }

    #[inline]
    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    #[inline]
    fn peek_char_at_one(&self) -> Option<char> {
        let mut it = self.rest().chars();
        it.next()?;
        it.next()
    }

    fn skip_whitespace(&mut self) {
        let bytes = self.input.as_bytes();
        while self.pos < bytes.len() && matches!(bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r') {
            self.pos += 1;
        }
    }

    fn next_token(&mut self) -> Result<Option<Token>, ParseError> {
        let c = match self.peek_char() {
            None => return Ok(None),
            Some(c) => c,
        };
        let start = self.pos;
        let tok = match c {
            '(' => {
                self.pos += 1;
                Token::LParen
            }
            ')' => {
                self.pos += 1;
                Token::RParen
            }
            '[' => {
                self.pos += 1;
                Token::LBracket
            }
            ']' => {
                self.pos += 1;
                Token::RBracket
            }
            ',' => {
                self.pos += 1;
                Token::Comma
            }
            '@' => {
                self.pos += 1;
                Token::At
            }
            '|' => {
                self.pos += 1;
                Token::Pipe
            }
            '+' => {
                self.pos += 1;
                Token::Plus
            }
            '-' => {
                self.pos += 1;
                Token::Minus
            }
            '=' => {
                self.pos += 1;
                Token::Eq
            }
            '!' => {
                self.pos += 1;
                if self.input.as_bytes().get(self.pos) == Some(&b'=') {
                    self.pos += 1;
                    Token::Ne
                } else {
                    return Err(ParseError::new(start, "expected '=' after '!'"));
                }
            }
            '<' => {
                self.pos += 1;
                if self.input.as_bytes().get(self.pos) == Some(&b'=') {
                    self.pos += 1;
                    Token::Le
                } else {
                    Token::Lt
                }
            }
            '>' => {
                self.pos += 1;
                if self.input.as_bytes().get(self.pos) == Some(&b'=') {
                    self.pos += 1;
                    Token::Ge
                } else {
                    Token::Gt
                }
            }
            '/' => {
                self.pos += 1;
                if self.input.as_bytes().get(self.pos) == Some(&b'/') {
                    self.pos += 1;
                    Token::SlashSlash
                } else {
                    Token::Slash
                }
            }
            ':' => {
                self.pos += 1;
                if self.input.as_bytes().get(self.pos) == Some(&b':') {
                    self.pos += 1;
                    Token::ColonColon
                } else {
                    return Err(ParseError::new(start, "unexpected character ':'"));
                }
            }
            '*' => {
                self.pos += 1;
                if self.expects_operand {
                    Token::Wildcard
                } else {
                    Token::Star
                }
            }
            '\'' | '"' => self.read_literal(c)?,
            '$' => self.read_variable()?,
            '.' => {
                if matches!(self.input.as_bytes().get(self.pos + 1), Some(d) if d.is_ascii_digit())
                {
                    self.read_number()
                } else {
                    self.pos += 1;
                    if self.input.as_bytes().get(self.pos) == Some(&b'.') {
                        self.pos += 1;
                        Token::DotDot
                    } else {
                        Token::Dot
                    }
                }
            }
            d if d.is_ascii_digit() => self.read_number(),
            n if is_name_start_char(n) => self.read_name(),
            other => {
                return Err(ParseError::new(
                    start,
                    format!("unexpected character '{other}'"),
                ));
            }
        };
        Ok(Some(tok))
    }

    fn read_literal(&mut self, quote: char) -> Result<Token, ParseError> {
        let start = self.pos;
        self.pos += 1; // opening ASCII quote
        let content_start = self.pos;
        if let Some(rel_end) = self.input[content_start..].find(quote) {
            let s = self.input[content_start..content_start + rel_end].to_owned();
            self.pos = content_start + rel_end + 1;
            Ok(Token::Literal(s))
        } else {
            self.pos = self.input.len();
            Err(ParseError::new(start, "unterminated string literal"))
        }
    }

    fn read_variable(&mut self) -> Result<Token, ParseError> {
        let start = self.pos;
        self.pos += 1; // '$'
        if !matches!(self.peek_char(), Some(c) if is_name_start_char(c)) {
            return Err(ParseError::new(start, "expected a name after '$'"));
        }
        let (prefix, local) = self.read_qname_raw();
        Ok(Token::Variable(QName { prefix, local }))
    }

    /// Reads a plain `NCName` or `NCName ':' NCName` (`::` is never
    /// consumed here). Assumes the current char is a name-start char.
    fn read_qname_raw(&mut self) -> (Option<String>, String) {
        let first = self.read_ncname_slice();
        if self.input.as_bytes().get(self.pos) == Some(&b':')
            && let Some(c) = self.peek_char_at_one()
            && c != ':'
            && is_name_start_char(c)
        {
            self.pos += 1; // ':'
            let second = self.read_ncname_slice();
            return (Some(first.to_owned()), second.to_owned());
        }
        (None, first.to_owned())
    }

    fn read_ncname_slice(&mut self) -> &'a str {
        let start = self.pos;
        let mut chars = self.rest().chars();
        if let Some(first) = chars.next()
            && is_name_start_char(first)
        {
            self.pos += first.len_utf8();
            for c in chars {
                if !is_name_char(c) {
                    break;
                }
                self.pos += c.len_utf8();
            }
        }
        &self.input[start..self.pos]
    }

    /// Reads a `Name` token: `NCName`, `NCName ':' NCName`, or
    /// `NCName ':' '*'` (rule handling for `::` disambiguation), applying
    /// rule 1's forced `OperatorName` interpretation where applicable.
    fn read_name(&mut self) -> Token {
        let first = self.read_ncname_slice();
        if self.input.as_bytes().get(self.pos) == Some(&b':') {
            match self.peek_char_at_one() {
                Some(c) if c != ':' && is_name_start_char(c) => {
                    self.pos += 1; // ':'
                    let second = self.read_ncname_slice();
                    return Token::Name {
                        prefix: Some(first.to_owned()),
                        local: second.to_owned(),
                    };
                }
                Some('*') => {
                    self.pos += 2; // ':*'
                    return Token::NsWildcard(first.to_owned());
                }
                _ => {}
            }
        }
        self.name_or_operator(first)
    }

    fn name_or_operator(&self, text: &str) -> Token {
        if !self.expects_operand {
            match text {
                "and" => return Token::And,
                "or" => return Token::Or,
                "mod" => return Token::Mod,
                "div" => return Token::Div,
                _ => {}
            }
        }
        Token::Name {
            prefix: None,
            local: text.to_owned(),
        }
    }

    fn read_number(&mut self) -> Token {
        let start_byte = self.pos;
        let bytes = self.input.as_bytes();
        while self.pos < bytes.len() && bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            while self.pos < bytes.len() && bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        let text = &self.input[start_byte..self.pos];
        let value: f64 = text.parse().expect("lexer only emits valid Number text");
        Token::Number(value)
    }
}
