# css-tokenize

A pure-Rust, dependency-free tokenizer for [CSS Syntax Module Level 3](https://www.w3.org/TR/css-syntax-3/)
(§3 preprocessing and §4 tokenization). It turns a `&str` into CSS tokens and nothing else:
grammars on top of the tokens (media queries, selectors, stylesheets) live in other crates.

```rust
use css_tokenize::{Token, tokenize};

let tokens = tokenize("a:hover");
assert!(matches!(tokens[0], Token::Ident(_)));
```

Extracted from [`media-query-parse`](https://crates.io/crates/media-query-parse), which still
re-exports it as `media_query_parse::tokenizer`. Used by `media-query-parse` and `stylesheet-parse`.

`tokenize_with_spans` yields each token with its byte range in the input as given:

```rust
use css_tokenize::{Token, tokenize_with_spans};

let css = "a\r\nb";
let (token, range) = tokenize_with_spans(css).nth(2).unwrap();
assert_eq!(token, Token::Ident("b".into()));
assert_eq!(&css[range], "b");
```

## License

MIT
