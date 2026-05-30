// jgrep — a grep-like line search tool, built as a Rust learning exercise.
//
// Phase 0 scaffolding only. Phase 1 starts here: read `<pattern> <path>` from
// args and stream the file to stdout line by line.

use std::env;
use std::process;

mod search;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("Usage jgrep <pattern> <file>");
        process::exit(2)
    }

    // step 1 does not reutnr anything, just cat the file
    match search::run(&args[1], &args[2]) {
        Ok(sr) => {
            if sr.total_matches == 0 {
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
