// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Jörn Seidel

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use a11y_dom::{Arena, elements};
use style_cascade::{Cascade, Environment, RuleSet};
use stylesheet_parse::parse_stylesheet;

fn build_fixture() -> (String, Arena) {
    let mut css = String::with_capacity(64 * 1024);
    css.push_str(
        "@layer theme, base, components, utilities;\n\
         @layer theme { :root, :host { --ink: #1f2937; --surface: #ffffff; --accent: #2563eb; --muted: #4b5563; } }\n\
         @layer base { html { font-size: 16px; color: var(--ink); background: var(--surface); } body { line-height: 1.5; } }\n",
    );
    for i in 0..200 {
        css.push_str(&format!(
            "@layer components {{ .card-{i} {{ background-color: #f9fafb; border: 1px solid #e5e7eb; }} \
             .card-{i}:has(> .title) .cta {{ color: var(--accent); font-weight: 600; }} \
             .list-{i} > li:nth-child(2n + 1 of .item) {{ color: var(--muted); }} \
             .btn-{i}:focus-visible {{ outline: 2px solid var(--accent); }} }}\n"
        ));
    }

    let mut b = Arena::builder().open("html").open("body").open("main");
    for section in 0..40 {
        b = b
            .open("section")
            .attr("class", &format!("card-{}", section % 200))
            .attr("data-track", "Teaser-Card")
            .open("h2")
            .attr("class", "title")
            .text("Heading")
            .close()
            .open("ul")
            .attr("class", &format!("list-{}", section % 200));
        for item in 0..10 {
            b = b
                .open("li")
                .attr("class", if item % 2 == 0 { "item active" } else { "item" })
                .open("a")
                .attr("href", "/item")
                .attr("class", &format!("cta btn-{}", item))
                .text("Read more")
                .close()
                .close();
        }
        b = b.close().close();
    }
    let arena = b.close().close().close().build();
    (css, arena)
}

fn main() {
    let (css, arena) = build_fixture();
    let sheet = parse_stylesheet(&css);
    let node_count = elements(&arena).count();

    let iters_ruleset = 100;
    let start = Instant::now();
    for _ in 0..iters_ruleset {
        black_box(RuleSet::new(&[&sheet], Environment::default()));
    }
    let ruleset_elapsed = start.elapsed();

    let rules = Arc::new(RuleSet::new(&[&sheet], Environment::default()));
    let iters_cascade = 50;
    let start = Instant::now();
    for _ in 0..iters_cascade {
        let cascade = Cascade::with_rules(Arc::clone(&rules));
        for node in elements(&arena) {
            black_box(cascade.computed_style(node));
        }
    }
    let cascade_elapsed = start.elapsed();

    println!(
        "RuleSet::new ({} bytes CSS): {:?}/iter",
        css.len(),
        ruleset_elapsed / iters_ruleset
    );
    println!(
        "Cascade::computed_style ({} elements): {:?}/doc ({:.2} us/element)",
        node_count,
        cascade_elapsed / iters_cascade,
        cascade_elapsed.as_secs_f64() * 1e6 / (f64::from(iters_cascade) * node_count as f64)
    );
}
