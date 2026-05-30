use std::fs::File;
use std::io::{BufRead, BufReader};

pub struct SearchResult {
    pub total_matches: i32,
}

impl SearchResult {
    pub fn new() -> Self {
        SearchResult { total_matches: 0 }
    }
}

pub fn run(pattern: &str, path: &str) -> Result<SearchResult, Box<dyn std::error::Error>> {
    let mut jres = SearchResult::new();

    let file = File::open(path)?;
    let reader = BufReader::new(file);

    // let mut line_number: usize = 0;
    for line in reader.lines() {
        match line {
            Ok(l) => {
                // line_number += 1;
                if l.contains(pattern) {
                    // later we'll include lines and file names
                    // println!("{}:{}\t{}", path, line_number, l);
                    println!("{}", l);
                    jres.total_matches += 1
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(jres)
}

// Unit tests live beside the code. `#[cfg(test)]` means this module is compiled
// only under `cargo test`, so it adds nothing to the release binary. As part of
// the crate, it can reach private items via `use super::*`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_matches_several_patterns() {
        let cases = [
            ("fixtures/empty.txt", "banana", 0),
            ("fixtures/no_trailing_newline.txt", "newline", 1),
            ("fixtures/sample.txt", "banana", 2),
            ("fixtures/sample.txt", "123", 1),
            ("fixtures/sample.txt", "The", 2),
            ("fixtures/sample.txt", " ", 10),
            ("fixtures/sample.txt", "HELLO", 1),
            ("fixtures/sample.txt", "hello", 1),
            ("fixtures/large.txt", "network", 7306),
        ];

        for (file_name, pattern, want) in cases {
            let pattern = String::from(pattern);
            let path = String::from(file_name);

            let result = run(&pattern, &path).expect("run should succeed on a readable fixture");
            assert_eq!(
                result.total_matches, want,
                "failed (pattern={pattern:?}, file_name={file_name:?})"
            );
        }
    }
}
