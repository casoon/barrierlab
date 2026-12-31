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
use style_cascade::{Cascade, Environment};

let cascade = Cascade::new(&sheets, Environment::default());
let style = cascade.computed_style(node);
// style.color, style.background_color: `None` where they cannot be determined
```

Limits and structure: [package page](https://casoon.github.io/barrierlab/docs/packages/style-cascade/).
Licensed under MIT.
