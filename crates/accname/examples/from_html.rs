//! Role, accessible name and description of the interactive elements of a form,
//! starting from an HTML string.
//!
//! ```sh
//! cargo run -p accname --example from_html
//! ```

use a11y_dom::{Node, elements};
use accname::{IdIndex, description, name, role};

const HTML: &str = r#"<!DOCTYPE html>
<form>
  <h2 id="billing">Billing</h2>
  <span id="street">Street</span>
  <input aria-labelledby="billing street" aria-describedby="hint">
  <p id="hint">Including the house number</p>

  <label><img src="mail.svg" alt="Email address"> <input type="email"></label>

  <button type="button" aria-label="Clear form"><svg></svg></button>

  <button type="button"><svg></svg></button>
</form>"#;

fn main() {
    let doc = html5_parser::parse(HTML).document;
    // `html5_parser::Document` has a `root` method of its own (the document
    // node); the index starts at the root element of the trait.
    let ids = IdIndex::build(a11y_dom::Document::root(&doc));

    for element in elements(&doc)
        .filter(|e| matches!(e.local_name(), "input" | "select" | "textarea" | "button"))
    {
        println!(
            "<{}> role={} name={:?} description={:?}",
            element.local_name(),
            role(element).unwrap_or("-"),
            name(element, &ids),
            description(element, &ids),
        );
    }
}
