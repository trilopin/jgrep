// jgrep — a grep-like line search tool, built as a Rust learning exercise.
//
// Phase 0 scaffolding only. Phase 1 starts here: read `<pattern> <path>` from
// args and stream the file to stdout line by line.

use std::env;
use std::process;

mod search;

fn main() {
    // let config = build_config_from_args();
    let args: Vec<String> = env::args().collect();
    let config = match search::Config::new(&args) {
        Ok(config) => config,
        Err(_) => {
            eprintln!("Usage jgrep <pattern> [file]");
            process::exit(2);
        }
    };

    match search::run_all(&config) {
        Ok(sr) => {
            if sr.errored {
                process::exit(2);
            } else if sr.total_matches == 0 {
                process::exit(1);
            }
            process::exit(0);
        }
        Err(e) => {
            eprintln!("jgrep failed: {e}");
            process::exit(2);
        }
    }
}
