//! What a robots.txt asks of each known bot.
//!
//! ```sh
//! cargo run -p web-checks --example ai_crawlers -- robots.txt
//! curl -s https://example.com/robots.txt | cargo run -p web-checks --example ai_crawlers
//! ```

use std::io::{Read, Result};

use web_checks::robots::{self, BlockScope};

fn main() -> Result<()> {
    let text = match std::env::args().nth(1) {
        Some(path) => std::fs::read_to_string(path)?,
        None => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            text
        }
    };
    let robots = robots::parse(&text);

    println!("{:<30}{:<14}{:<9}rules of", "bot", "class", "blocked");
    for (bot, class) in robots::known_bots() {
        let group = robots.effective_group(bot);
        let (blocked, paths) = match group.as_ref().map(|g| g.block_scope()) {
            None | Some(BlockScope::None) => ("no", String::new()),
            Some(BlockScope::Partial(paths)) => ("partial", format!(" ({})", paths.join(" "))),
            Some(BlockScope::Full) => ("full", String::new()),
        };
        let rules_of = group.map_or("-".to_string(), |g| g.user_agent);
        let class = format!("{class:?}");
        println!("{bot:<30}{class:<14}{blocked:<9}{rules_of}{paths}");
    }

    if robots.content_signals.is_empty() {
        println!("\nContent signals: none");
    } else {
        println!("\nContent signals:");
        for signal in &robots.content_signals {
            println!("  {signal}");
        }
    }
    Ok(())
}
