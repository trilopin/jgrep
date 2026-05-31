use std::error::Error;
use std::fs::File;
use std::io::{self, BufRead, BufReader};

#[derive(Default, PartialEq, Eq, Debug)]
pub struct Flags {
    pub case_insensitive: bool,
    pub invert_match: bool,
    pub count_matches: bool,
    pub print_lines: bool,
}

impl Flags {
    pub fn update(&mut self, flag_str: &str) -> Result<(), Box<dyn Error>> {
        for token in flag_str.chars().skip(1) {
            match token {
                'i' => self.case_insensitive = true,
                'c' => self.count_matches = true,
                'v' => self.invert_match = true,
                'n' => self.print_lines = true,
                _ => return Err(format!("invalid option -- {token}").into()),
            }
        }
        Ok(())
    }
}

pub struct Config {
    // pattern to be matched
    pub pattern: String,
    // path to the file to be checked
    // if none, stdin will be taken (redirect must be active too)
    pub path: Option<String>,
    pub flags: Flags,
}

impl Config {
    pub fn new(args: &[String]) -> Result<Self, Box<dyn Error>> {
        let mut flags = Flags::default();
        let mut positionals: Vec<&str> = Vec::new();
        for arg in args.iter().skip(1) {
            match arg.as_str() {
                unknown if unknown.starts_with('-') && unknown != "-" => flags.update(unknown)?,
                other => positionals.push(other),
            }
        }
        match positionals.len() {
            // read from stdin
            1 => Ok(Config {
                pattern: positionals[0].to_string(),
                path: None,
                flags,
            }),
            // file passed
            2 => Ok(Config {
                pattern: positionals[0].to_string(),
                path: positionals
                    .get(1)
                    .copied()
                    .filter(|&p| p != "-")
                    .map(String::from),
                flags,
            }),
            // otherwise error
            _ => Err("invalid usage".into()),
        }
    }
}

pub struct SearchResult {
    pub total_matches: i32,
}

impl SearchResult {
    pub fn new() -> Self {
        SearchResult { total_matches: 0 }
    }
}

/// run_one looks for a pattern in a file or stdin, printing the results of the matches
/// behavior can be modified by flags
pub fn run_one(config: Config) -> Result<SearchResult, Box<dyn std::error::Error>> {
    let mut jres = SearchResult::new();

    let reader: Box<dyn BufRead> = match config.path {
        Some(path) => Box::new(BufReader::new(File::open(path)?)),
        None => Box::new(io::stdin().lock()),
    };

    let matcher = Matcher::new(&config.pattern, &config.flags);

    let mut line_number: usize = 1;
    for line in reader.lines() {
        match line {
            Ok(l) => {
                if matcher.matches(&l) {
                    jres.total_matches += 1;
                    if !config.flags.count_matches {
                        println!("{}", render_match(&l, &config.flags, line_number))
                    }
                }
                line_number += 1;
            }
            Err(e) => return Err(e.into()),
        }
    }
    if config.flags.count_matches {
        println!("{}", jres.total_matches)
    }
    Ok(jres)
}

fn render_match(line: &str, flags: &Flags, line_number: usize) -> String {
    if flags.print_lines {
        format!("{line_number}:{line}")
    } else {
        line.to_string()
    }
}

struct Matcher {
    needle: String,
    case_insensitive: bool,
    invert_match: bool,
}

impl Matcher {
    fn new(needle: &str, flags: &Flags) -> Self {
        let n = if flags.case_insensitive {
            needle.to_lowercase()
        } else {
            needle.to_string()
        };

        Matcher {
            needle: n,
            case_insensitive: flags.case_insensitive,
            invert_match: flags.invert_match,
        }
    }

    fn matches(&self, line: &str) -> bool {
        let l = if self.case_insensitive {
            &line.to_lowercase()
        } else {
            line
        };

        let matched = l.contains(&self.needle);

        if self.invert_match { !matched } else { matched }
    }
}

#[cfg(test)]
mod tests {
    use crate::search::render_match;

    use super::*;

    #[test]
    fn run_one_matches_several_patterns() {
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
                pattern: pattern.to_string(),
                path: Some(file_name.to_string()),
                flags: Flags::default(),
            };
            let result = run_one(config).expect("run should succeed on a readable fixture");
            assert_eq!(
                result.total_matches, want,
                "failed (pattern={pattern:?}, file_name={file_name:?})"
            );
        }
    }

    #[test]
    fn matcher_matches_correctly() {
        // needle, haystack, flag_str, want
        // NOTE: `update` skips the first char of flag_str (the `-`), so flags
        // are written with a leading dash, e.g. "-i", "-iv".
        let cases = [
            // --- default: case-sensitive, no invert ---
            ("hello", "hello world", "", true),
            ("hello", "HELLO world", "", false),  // case matters
            ("ell", "hello", "", true),           // substring inside a word
            ("xyz", "hello world", "", false),    // absent
            ("", "anything", "", true),           // empty needle matches any line
            ("hello world!", "hello", "", false), // needle longer than haystack
            // --- case-insensitive (-i) ---
            ("hello", "HELLO WORLD", "-i", true),
            ("HELLO", "hello world", "-i", true), // needle upper, line lower
            ("HeLLo", "hElLo there", "-i", true), // mixed on both sides
            ("hello", "goodbye", "-i", false),    // still absent
            ("café", "CAFÉ AU LAIT", "-i", true), // unicode-aware folding
            // --- invert (-v) ---
            ("hello", "hello world", "-v", false), // matches -> inverted to false
            ("xyz", "hello world", "-v", true),    // absent -> inverted to true
            ("hello", "HELLO world", "-v", true),  // case-sensitive miss -> true
            ("", "anything", "-v", false),         // empty matches all -> inverted false
            // --- combined (-i -v) ---
            ("hello", "HELLO WORLD", "-iv", false), // -i makes it match, -v inverts
            ("xyz", "HELLO WORLD", "-iv", true),    // absent even with -i -> inverted true
            // --- whitespace / control-char edges ---
            ("  ", "a    b", "", true), // needle of spaces found in a spacey line
            ("  ", "ab", "", false),    // no run of spaces in haystack
            ("hello", "", "", false),   // empty line never matches a non-empty needle
            ("", "", "", true),         // empty needle matches the empty line
            ("\t", "col1\tcol2", "", true), // tab character
            ("\0", "a\0b", "", true),   // NUL byte — valid in a Rust &str ("binary-ish")
        ];

        for (needle, haystack, flags_str, want) in cases {
            let mut flags = Flags::default();
            flags.update(flags_str).expect("could not parse flags");
            let matcher = Matcher::new(needle, &flags);
            assert_eq!(
                matcher.matches(haystack),
                want,
                "needle={needle:?}, haystack={haystack:?}, flags={flags_str:?} -> expected {want}"
            );
        }
    }

    #[test]
    fn flags_default_is_all_false() {
        assert_eq!(
            Flags::default(),
            Flags {
                case_insensitive: false,
                invert_match: false,
                count_matches: false,
                print_lines: false,
            }
        );
    }

    #[test]
    fn flags_update_sets_expected_bits() {
        // input (leading dash, since update skips char 0), expected flags
        let cases = [
            (
                "-i",
                Flags {
                    case_insensitive: true,
                    ..Default::default()
                },
            ),
            (
                "-c",
                Flags {
                    count_matches: true,
                    ..Default::default()
                },
            ),
            (
                "-v",
                Flags {
                    invert_match: true,
                    ..Default::default()
                },
            ),
            (
                "-n",
                Flags {
                    print_lines: true,
                    ..Default::default()
                },
            ),
            (
                "-iv",
                Flags {
                    case_insensitive: true,
                    invert_match: true,
                    ..Default::default()
                },
            ),
            (
                "-icvn",
                Flags {
                    case_insensitive: true,
                    count_matches: true,
                    invert_match: true,
                    print_lines: true,
                },
            ),
            ("", Flags::default()),  // empty -> nothing set
            ("-", Flags::default()), // just the dash -> nothing after it
        ];

        for (input, want) in cases {
            let mut flags = Flags::default();
            flags.update(input).expect("valid flags should parse");
            assert_eq!(flags, want, "input={input:?}");
        }
    }

    #[test]
    fn flags_update_accumulates_across_calls() {
        let mut flags = Flags::default();
        flags.update("-i").unwrap();
        flags.update("-v").unwrap();
        assert_eq!(
            flags,
            Flags {
                case_insensitive: true,
                invert_match: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn flags_update_rejects_unknown() {
        let mut flags = Flags::default();
        let err = flags.update("-x").unwrap_err();
        assert!(err.to_string().contains("invalid option"), "got: {err}");
    }

    #[test]
    fn config_new_parses_positionals_and_flags() {
        // argv (incl. program name at [0]), expected pattern, expected path, expected flags
        let cases = [
            (vec!["jgrep", "banana"], "banana", None, Flags::default()),
            (
                vec!["jgrep", "banana", "file.txt"],
                "banana",
                Some("file.txt"),
                Flags::default(),
            ),
            // '-' as the path means stdin
            (
                vec!["jgrep", "banana", "-"],
                "banana",
                None,
                Flags::default(),
            ),
            (
                vec!["jgrep", "-i", "banana"],
                "banana",
                None,
                Flags {
                    case_insensitive: true,
                    ..Default::default()
                },
            ),
            (
                vec!["jgrep", "-in", "banana", "f.txt"],
                "banana",
                Some("f.txt"),
                Flags {
                    case_insensitive: true,
                    print_lines: true,
                    ..Default::default()
                },
            ),
        ];

        for (argv, pattern, path, flags) in cases {
            let owned: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
            let config = Config::new(&owned).expect("should build a Config");

            assert_eq!(config.pattern, pattern, "argv={argv:?}");
            assert_eq!(config.path.as_deref(), path, "argv={argv:?}");
            assert_eq!(config.flags, flags, "argv={argv:?}");
        }
    }

    #[test]
    fn config_new_rejects_bad_usage() {
        let cases = [
            vec!["jgrep"],                 // no positionals
            vec!["jgrep", "a", "b", "c"],  // too many positionals
            vec!["jgrep", "-x", "banana"], // unknown flag
        ];
        for argv in cases {
            let owned: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
            assert!(Config::new(&owned).is_err(), "argv={argv:?} should be Err");
        }
    }

    #[test]
    fn render_match_works() {
        let cases = [
            ("Hello world", 5, true, "5:Hello world"),
            ("Hello world", 5, false, "Hello world"),
        ];
        for (line, line_number, print_lines, want) in cases {
            let got = render_match(
                line,
                &Flags {
                    print_lines,
                    ..Flags::default()
                },
                line_number,
            );
            assert_eq!(got, want, "got{got} want={want}");
        }
    }
}
