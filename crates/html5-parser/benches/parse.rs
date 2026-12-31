// SPDX-License-Identifier: MIT
//! Wall-clock throughput benchmark for `html5_parser::parse`.

use std::hint::black_box;
use std::time::Instant;

fn synthetic_page(sections: usize) -> String {
    let mut html = String::with_capacity(sections * 512);
    html.push_str("<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Benchmark Page</title></head><body><main>");
    for i in 0..sections {
        html.push_str("<article class=\"card featured\" data-index=\"");
        html.push_str(&i.to_string());
        html.push_str("\"><h2>Section Heading &amp; Details ");
        html.push_str(&i.to_string());
        html.push_str("</h2><p>Fast zero-allocation streaming HTML5 tokenization and tree construction in pure safe Rust, handling entities like &copy;, &#x2713;, and nested formatting <b><i>cleanly</i></b>.</p>");
        html.push_str("<table><thead><tr><th>Key</th><th>Value</th></tr></thead><tbody><tr><td>Alpha</td><td>100</td></tr><tr><td>Beta</td><td>200</td></tr></tbody></table></article>");
    }
    html.push_str("</main></body></html>");
    html
}

fn bench(label: &str, html: &str, iters: usize) {
    // Warmup
    for _ in 0..3 {
        black_box(html5_parser::parse(black_box(html)));
    }
    let start = Instant::now();
    for _ in 0..iters {
        let out = html5_parser::parse(black_box(html));
        black_box(out.document.root());
    }
    let elapsed = start.elapsed();
    let per_iter = elapsed / iters as u32;
    let mb_per_sec = (html.len() as f64 * iters as f64) / (1024.0 * 1024.0) / elapsed.as_secs_f64();
    println!(
        "{label:<28} {:>7.1} KiB | {:>8.2?} / iter | {:>7.1} MiB/s",
        html.len() as f64 / 1024.0,
        per_iter,
        mb_per_sec
    );
}

fn main() {
    let small = synthetic_page(10);
    let medium = synthetic_page(200);
    let large = synthetic_page(2_000);
    bench("synthetic-small (10 cards)", &small, 500);
    bench("synthetic-medium (200 cards)", &medium, 50);
    bench("synthetic-large (2000 cards)", &large, 10);
}
