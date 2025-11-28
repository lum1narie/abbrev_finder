mod finder;

use std::env;

const NOT_FOUND: &str = "_";

/// Main function to parse arguments and execute the truncation.
fn main() {
    // Collect words from CLI arguments (skip program name)
    let args: Vec<String> = env::args().skip(1).collect();

    // If no words provided, print an empty line and exit.
    if args.is_empty() {
        println!();
        return;
    }

    // Convert to Vec<&str> for AbbrevFinder::find
    let words_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

    // Compute abbreviations
    let abbrevs = finder::AbbrevFinder::find(&words_ref);

    // Map empty results to NOT_FOUND as requested, and join with spaces.
    let out: Vec<String> = abbrevs
        .into_iter()
        .map(|s| if s.is_empty() { NOT_FOUND.to_string() } else { s })
        .collect();

    println!("{}", out.join(" "));
}
