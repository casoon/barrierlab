# style-cascade

Browser-free CSS cascade and selector matching in safe Rust: `@layer` ordering,
selector specificity, inheritance, `var()` custom properties, `@media` queries
and modern colour spaces (`oklch()`, `color-mix()`) over a static document
([`a11y-dom`](../a11y-dom)) and its parsed stylesheets
([`stylesheet-parse`](../stylesheet-parse)).

Useful for static HTML/CSS analysis, SSR style inspection and WCAG colour
contrast checks without booting a headless browser. Properties that depend on
live layout or scripts are reported as unknown (`None`) rather than guessed.

```rust
use a11y_dom::{Arena, Node, elements};
use style_cascade::{Cascade, Environment};
use stylesheet_parse::parse_stylesheet;

fn main() {
    let doc = Arena::builder()
        .open("main")
        .open("p")
        .attr("class", "note")
        .text("Hello")
        .close()
        .close()
        .build();
    let sheet = parse_stylesheet(
        ":root { --ink: #222 } main { background: #fff } .note { color: var(--ink) }",
    );

    let cascade = Cascade::new(&[sheet], Environment::default());
    let p = elements(&doc).find(|n| n.local_name() == "p").unwrap();
    let style = cascade.computed_style(p);
    println!("{:?} on {:?}", style.color, style.background_color);
    assert!(style.color.is_some() && style.background_color.is_some());
}
```

Limits and structure: [package page](https://casoon.github.io/barrierlab/docs/packages/style-cascade/).
Licensed under MIT.
