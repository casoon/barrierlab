# a11y-static

Browser-free accessibility audit of static HTML. You hand over the HTML text and
the stylesheet texts you fetched; you get an [`a11y-report`](https://docs.rs/a11y-report)
`Report` back. Fetching and printing stay in your tool.

```rust
use a11y_static::{Environment, Sheet, audit};

fn main() {
    let html = r#"<!doctype html>
        <html lang="en"><head><title>Shop</title><link rel="stylesheet" href="site.css"></head>
        <body><main><h1>Shop</h1><img src="logo.png"><p>Grey text</p></main></body></html>"#;
    let css = "p { color: #999; background: #fff }";

    let report = audit(html, &[Sheet::new("site.css", css)], Environment::default());

    for finding in &report.findings {
        println!("{:?} {}: {}", finding.outcome, finding.rule_id, finding.message);
    }
    assert!(report.findings.iter().any(|f| f.rule_id == "images/alt-missing"));
    assert!(report.findings.iter().any(|f| f.rule_id.starts_with("contrast/")));
}
```

Or discover referenced stylesheets first, fetch them yourself, and pass the results (including failures) to `Page::audit`:

```rust
use a11y_static::{Environment, Locale, Page, Sheet, StylesheetRef};

fn audit_file(path: &str) -> std::io::Result<a11y_report::Report> {
    let page = Page::parse(&std::fs::read_to_string(path)?);
    let mut sheets = Vec::new();
    for r in page.stylesheet_refs() {
        if let StylesheetRef::Link { href, .. } = r {
            // Your code: resolve `href` against the page URL and fetch it.
            sheets.push(match std::fs::read_to_string(&href) {
                Ok(css) => Sheet::new(href, css),
                Err(e) => Sheet::failed(href, e.to_string()),
            });
        }
    }
    Ok(page.audit(&sheets, Environment::default(), Locale::En))
}
```

## What it does

`html5-parser` tree (read in place through `a11y-dom`, no copy) -> roles and
names from `accname` (`aria-hidden` and `inert` respected) -> computed styles
from `style-cascade` (`display: none`, the `hidden` attribute and
`visibility` respected) -> every rule tier of `a11y-rules` plus its
stylesheet rules.

Stylesheet discovery follows the HTML rules: `<link rel~=stylesheet>` without
`alternate`, without `disabled`, with a non-empty `href`; every `<style>`. A
`media` attribute on either is evaluated by the cascade against the
`Environment`.

Incomplete input is reported, not hidden: a `<link>` without a usable `Sheet`
(missing, or `Sheet::failed` with your reason) or without `href` gives an
`InputKind::StylesheetUnavailable` note, an unresolved `@import` an
`InputKind::StylesheetUnresolved` note. A host that loads imported sheets hands
them over with `Sheet::with_imports`; this crate never fetches or resolves URLs. With either note the host claims no
colours, so the contrast rules report `untested` or are recorded as not run
instead of passing or failing on an unstyled page; `display` and `visibility` still apply.

## Features

- `de`: German finding texts (`Locale::De`), passed through to `a11y-rules`.

## Status

On [crates.io](https://crates.io/crates/a11y-static). Used by
[`barrierlab-cli`](https://github.com/casoon/barrierlab-cli).

MIT licensed.
