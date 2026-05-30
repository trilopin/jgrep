use std::fs::File;
use std::io::{self, BufRead, BufReader};

pub struct Config<'a> {
    // pattern to be matched
    pub pattern: &'a str,
    // path to the file to be checked
    // if none, stdin will be taken (redirect must be active too)
    pub path: Option<&'a str>,
}

pub struct SearchResult {
    pub total_matches: i32,
}

impl SearchResult {
    pub fn new() -> Self {
        SearchResult { total_matches: 0 }
    }
}

pub fn run(config: Config) -> Result<SearchResult, Box<dyn std::error::Error>> {
    let mut jres = SearchResult::new();
    let path = config.path.filter(|&p| p != "-");

    let reader: Box<dyn BufRead> = match path {
        Some(path) => Box::new(BufReader::new(File::open(path)?)),
        None => Box::new(io::stdin().lock()),
    };

    // let mut line_number: usize = 0;
    for line in reader.lines() {
        match line {
            Ok(l) => {
                // line_number += 1;
                if l.contains(config.pattern) {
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
            let config = Config {
                pattern: &String::from(pattern),
                path: Some(&String::from(file_name)),
            };
            let result = run(config).expect("run should succeed on a readable fixture");
            assert_eq!(
                result.total_matches, want,
                "failed (pattern={pattern:?}, file_name={file_name:?})"
            );
        }
    }
}
