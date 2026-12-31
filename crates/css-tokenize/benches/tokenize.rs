//! Throughput benchmark for `css_tokenize::tokenize` and `tokenize_with_spans`.

use std::hint::black_box;
use std::time::Instant;

use css_tokenize::{tokenize, tokenize_with_spans};

const SAMPLE_SNIPPET: &str = r#"
/* Design system tokens & utilities */
:root, :host {
  --color-ink: oklch(24.5% 0.02 255);
  --color-paper: #ffffff;
  --spacing-sm: 0.5rem;
  --spacing-md: 1.25rem;
  --shadow-card: 0 4px 16px -2px rgba(15, 23, 42, 0.12);
}

@media screen and (min-width: 768px) {
  .card:not([hidden]):is(.featured, .highlighted) > .card__header {
    padding: calc(var(--spacing-md) * 1.5);
    background: linear-gradient(135deg, #f8fafc 0%, #e2e8f0 100%);
    color: var(--color-ink);
    font: 600 1.125rem/1.4 "Inter", system-ui, sans-serif;
    border-radius: 12px;
    box-shadow: var(--shadow-card);
  }
  .btn.md\:flex:focus-visible {
    outline: 2px solid #2563eb;
    outline-offset: 2px;
    background-image: url(icons/arrow-right.svg);
  }
}
"#;

fn main() {
    // Build a ~1 MB realistic CSS payload.
    let repeats = (1024 * 1024) / SAMPLE_SNIPPET.len() + 1;
    let payload = SAMPLE_SNIPPET.repeat(repeats);
    let bytes = payload.len();

    // Warmup
    for _ in 0..3 {
        black_box(tokenize(black_box(&payload)));
    }

    let iters = 25u32;
    let start = Instant::now();
    let mut total_tokens = 0usize;
    for _ in 0..iters {
        let toks = tokenize(black_box(&payload));
        total_tokens += toks.len();
        black_box(toks);
    }
    let elapsed = start.elapsed().as_secs_f64();
    let total_mb = (bytes as f64 * f64::from(iters)) / (1024.0 * 1024.0);
    println!(
        "tokenize:            {:>7.1} MB/s ({:.2} ms / {:.2} MB, {} tokens/iter)",
        total_mb / elapsed,
        (elapsed * 1000.0) / f64::from(iters),
        bytes as f64 / (1024.0 * 1024.0),
        total_tokens / iters as usize,
    );

    let start = Instant::now();
    let mut span_tokens = 0usize;
    for _ in 0..iters {
        for item in tokenize_with_spans(black_box(&payload)) {
            span_tokens += 1;
            black_box(item);
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "tokenize_with_spans: {:>7.1} MB/s ({:.2} ms / {:.2} MB, {} tokens/iter)",
        total_mb / elapsed,
        (elapsed * 1000.0) / f64::from(iters),
        bytes as f64 / (1024.0 * 1024.0),
        span_tokens / iters as usize,
    );
}
