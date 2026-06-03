use regex::RegexBuilder;
use std::error::Error;
use std::fs;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

#[derive(Default, PartialEq, Eq, Debug)]
pub struct Flags {
    pub match_literal: bool,
    pub case_insensitive: bool,
    pub invert_match: bool,
    pub count_matches: bool,
    pub print_lines: bool,
    pub recursive: bool,
}

impl Flags {
    pub fn update(&mut self, flag_str: &str) -> Result<(), Box<dyn Error>> {
        for token in flag_str.chars().skip(1) {
            match token {
                'F' => self.match_literal = true,
                'i' => self.case_insensitive = true,
                'c' => self.count_matches = true,
                'v' => self.invert_match = true,
                'n' => self.print_lines = true,
                'r' => self.recursive = true,
                _ => return Err(format!("invalid option -- {token}").into()),
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Config {
    // pattern to be matched
    pub pattern: String,
    // Target to be scanned, could be:
    // 0 size - stdin
    // 1+ size - files or dirs (can be recursive if dir + -r)
    pub target: Vec<String>,
    pub flags: Flags,
}

impl Config {
    pub fn new(args: &[String]) -> Result<Self, Box<dyn Error>> {
        let mut flags = Flags::default();
        let mut positionals: Vec<String> = Vec::new();
        for arg in args.iter().skip(1) {
            match arg.as_str() {
                unknown if unknown.starts_with('-') && unknown != "-" => flags.update(unknown)?,
                "-" => (),
                other => positionals.push(other.to_string()),
            }
        }

        if flags.recursive && positionals.len() == 1 {
            return Err("can not use recursive with stdin".into());
        }

        match positionals.len() {
            0 => Err("invalid usage".into()),
            // read from stdin
            _ => Ok(Config {
                pattern: positionals[0].to_string(),
                // target: vec![],
                target: positionals[1..].to_vec(),
                flags,
            }),
        }
    }
}

pub struct SearchResult {
    pub total_matches: usize,
    pub errored: bool,
}

impl SearchResult {
    pub fn new() -> Self {
        SearchResult {
            total_matches: 0,
            errored: false,
        }
    }
}
/// run_all takes a parsed config and orchestrates as many run_one (one handler at a time)
/// as needed. Finally returns total matches to caller
pub fn run_all(config: &Config) -> Result<SearchResult, Box<dyn Error>> {
    let mut global_res = SearchResult::new();

    // if stdin - handle early
    if config.target.is_empty() {
        return run_one(config, None, false);
    }

    // Rest of targets: assume no recursive and all file for now
    for target in &config.target {
        let meta = match fs::metadata(target) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("{target}: {e}");
                global_res.errored = true;
                continue;
            }
        };
        let ft = meta.file_type();

        let result = if ft.is_file() {
            run_one(config, Some(target), config.target.len() > 1)
        } else if ft.is_dir() {
            if config.flags.recursive {
                run_dir(config, Path::new(target))
            } else {
                Err("Is a directory".into())
            }
        } else {
            Err("unsupported symbol".into())
        };

        match result {
            Ok(s) => {
                global_res.total_matches += s.total_matches;
                global_res.errored |= s.errored;
            }
            Err(e) => {
                global_res.errored = true;
                eprintln!("{target}: {e}");
            }
        }
    }
    Ok(global_res)
}

pub fn run_dir(config: &Config, dir: &Path) -> Result<SearchResult, Box<dyn Error>> {
    let mut dir_res = SearchResult::new();

    for entry in fs::read_dir(dir)? {
        // unwrap-or-continue: a bad entry skips, doesn't abort the whole dir
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                eprintln!("{e}");
                dir_res.errored = true;
                continue;
            }
        };

        let ft = match entry.file_type() {
            Ok(ft) => ft,
            Err(e) => {
                eprintln!("{e}");
                dir_res.errored = true;
                continue;
            }
        };

        let path = entry.path();
        if ft.is_dir() && config.flags.recursive {
            match run_dir(config, &path) {
                Ok(s) => {
                    dir_res.total_matches += s.total_matches;
                    dir_res.errored |= s.errored;
                }
                Err(e) => {
                    dir_res.errored = true;
                    eprintln!("{e}")
                }
            }
        } else if ft.is_file() {
            let pstr = match path.to_str() {
                Some(p) => p,
                None => {
                    dir_res.errored = true;
                    eprintln!("non utf path");
                    continue;
                }
            };

            match run_one(config, Some(pstr), true) {
                Ok(s) => {
                    dir_res.total_matches += s.total_matches;
                    dir_res.errored |= s.errored;
                }
                Err(e) => {
                    dir_res.errored = true;
                    eprintln!("{e}")
                }
            }
        }
    }
    Ok(dir_res)
}

/// run_one looks for a pattern in a file or stdin, printing the results of the matches
/// behavior can be modified by flags
pub fn run_one(
    config: &Config,
    path: Option<&str>,
    show_filename: bool,
) -> Result<SearchResult, Box<dyn Error>> {
    let mut jres = SearchResult::new();

    let reader: Box<dyn BufRead> = match path {
        Some(path) => Box::new(BufReader::new(File::open(path)?)),
        None => Box::new(io::stdin().lock()),
    };

    let matcher = Matcher::new(&config.pattern, &config.flags)?;

    let mut line_number: usize = 1;
    for line in reader.lines() {
        match line {
            Ok(l) => {
                if matcher.matches(&l) {
                    jres.total_matches += 1;
                    if !config.flags.count_matches {
                        println!(
                            "{}",
                            render_match(&l, config, line_number, path, show_filename)
                        )
                    }
                }
                line_number += 1;
            }
            Err(e) => return Err(e.into()),
        }
    }
    if config.flags.count_matches {
        // if we are multitarget or recursive, we must add filename
        if show_filename {
            let spath = path.unwrap_or("");
            println!("{}:{}", spath, jres.total_matches)
        } else {
            println!("{}", jres.total_matches)
        }
    }
    Ok(jres)
}

fn render_match(
    line: &str,
    config: &Config,
    line_number: usize,
    path: Option<&str>,
    show_filename: bool,
) -> String {
    let mut output: Vec<String> = vec![];
    if show_filename {
        let p = path.expect("path must be present when multi-target or recursive");
        output.push(p.to_string());
    }
    if config.flags.print_lines {
        output.push(line_number.to_string());
    }
    output.push(line.to_string());
    output.join(":")
}

enum NeedleType {
    Literal(String),
    Regex(regex::Regex),
}

struct Matcher {
    needle: NeedleType,
    case_insensitive: bool,
    invert_match: bool,
}

impl Matcher {
    fn new(needle: &str, flags: &Flags) -> Result<Self, Box<dyn Error>> {
        let n = if flags.match_literal {
            if flags.case_insensitive {
                NeedleType::Literal(needle.to_lowercase())
            } else {
                NeedleType::Literal(needle.to_string())
            }
        } else {
            let re = RegexBuilder::new(needle)
                .case_insensitive(flags.case_insensitive)
                .build();
            match re {
                Ok(r) => NeedleType::Regex(r),
                Err(e) => return Err(e.into()),
            }
        };

        Ok(Matcher {
            needle: n,
            case_insensitive: flags.case_insensitive,
            invert_match: flags.invert_match,
        })
    }

    fn matches(&self, line: &str) -> bool {
        let l = if self.case_insensitive {
            &line.to_lowercase()
        } else {
            line
        };

        let matched = match &self.needle {
            NeedleType::Literal(n) => l.contains(n),
            NeedleType::Regex(r) => r.is_match(l),
        };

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
        ];

        for (file_name, pattern, want) in cases {
            let config = Config {
                pattern: pattern.to_string(),
                target: vec![file_name.to_string()],
                flags: Flags::default(),
            };
            let result = run_one(&config, Some(file_name), false)
                .expect("run should succeed on a readable fixture");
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
            let matcher = Matcher::new(needle, &flags).expect("can not create matcher");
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
                match_literal: false,
                case_insensitive: false,
                invert_match: false,
                count_matches: false,
                print_lines: false,
                recursive: false,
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
                "-F",
                Flags {
                    match_literal: true,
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
                    match_literal: false,
                    case_insensitive: true,
                    count_matches: true,
                    invert_match: true,
                    print_lines: true,
                    recursive: false,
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
            (vec!["jgrep", "banana"], "banana", vec![], Flags::default()),
            (
                vec!["jgrep", "banana", "file.txt"],
                "banana",
                vec!["file.txt"],
                Flags::default(),
            ),
            // '-' as the path means stdin
            (
                vec!["jgrep", "banana", "-"],
                "banana",
                vec![],
                Flags::default(),
            ),
            (
                vec!["jgrep", "-i", "banana"],
                "banana",
                vec![],
                Flags {
                    case_insensitive: true,
                    ..Default::default()
                },
            ),
            (
                vec!["jgrep", "-in", "banana", "f.txt"],
                "banana",
                vec!["f.txt"],
                Flags {
                    case_insensitive: true,
                    print_lines: true,
                    ..Default::default()
                },
            ),
        ];

        for (argv, pattern, target, flags) in cases {
            let owned: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
            let config = Config::new(&owned).expect("should build a Config");

            assert_eq!(config.pattern, pattern, "argv={argv:?}");
            assert_eq!(config.target, target, "argv={argv:?}");
            assert_eq!(config.flags, flags, "argv={argv:?}");
        }
    }

    #[test]
    fn config_new_rejects_bad_usage() {
        let cases = [
            vec!["jgrep"],                 // no positionals
            vec!["jgrep", "-x", "banana"], // unknown flag
        ];
        for argv in cases {
            let owned: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
            assert!(Config::new(&owned).is_err(), "argv={argv:?} should be Err");
        }
    }

    #[test]
    fn render_match_works() {
        // line, line_number, print_lines, show_filename, path, want
        let cases = [
            (
                "Hello world",
                5,
                false,
                false,
                Some("file1.txt"),
                "Hello world",
            ),
            (
                "Hello world",
                5,
                true,
                false,
                Some("file1.txt"),
                "5:Hello world",
            ),
            (
                "Hello world",
                5,
                false,
                true,
                Some("file1.txt"),
                "file1.txt:Hello world",
            ),
            (
                "Hello world",
                5,
                true,
                true,
                Some("file1.txt"),
                "file1.txt:5:Hello world",
            ),
        ];
        for (line, line_number, print_lines, show_filename, path, want) in cases {
            let config = Config {
                pattern: String::new(),
                target: vec![],
                flags: Flags {
                    print_lines,
                    ..Flags::default()
                },
            };
            let got = render_match(line, &config, line_number, path, show_filename);
            assert_eq!(got, want, "got={got} want={want}");
        }
    }
}
