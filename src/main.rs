//! CLI for computing minimal unique abbreviations for a list of words.
//!
//! Accepts positional words and prints either:
//! - one line per word "word: abbrev" (default), or
//! - a single raw space-separated line when `--raw` is used.
//!
//! Empty abbreviations are displayed as `_`.

mod finder;

use clap::Parser;

const NOT_FOUND: &str = "_";

/// Simple CLI to compute minimal unique abbreviations for provided words.
#[derive(Parser)]
#[command(version)]
struct Opt {
    /// Legacy/raw output: single line of space-separated abbreviations.
    #[arg(short = 'r', long = "raw")]
    raw: bool,

    /// Words to abbreviate. Provide one or more words.
    #[arg(required = false)]
    words: Vec<String>,
}

fn main() {
    let opt = Opt::parse();

    // If no words provided, print an empty line and exit.
    if opt.words.is_empty() {
        println!();
        return;
    }

    // Convert to Vec<&str> for AbbrevFinder::find
    let words_ref: Vec<&str> = opt.words.iter().map(String::as_str).collect();

    // Compute abbreviations
    let abbrevs = finder::AbbrevFinder::find(&words_ref);

    if opt.raw {
        // Legacy behavior: single line, space-separated, map empty to NOT_FOUND.
        let out: Vec<String> = abbrevs
            .into_iter()
            .map(|s| {
                if s.is_empty() {
                    NOT_FOUND.to_string()
                } else {
                    s
                }
            })
            .collect();
        println!("{}", out.join(" "));
    } else {
        // Default behavior: one line per word "word: abbrev"
        for (word, abbrev) in words_ref.iter().zip(abbrevs.into_iter()) {
            let display = if abbrev.is_empty() {
                NOT_FOUND
            } else {
                &abbrev
            };
            println!("{word}: {display}");
        }
    }
}
