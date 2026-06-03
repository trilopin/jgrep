// End-to-end tests: run the compiled `jgrep` binary as a subprocess and check
// its behaviour (stdout, stderr, exit code). System `grep` is the oracle.

use std::io::Write;
use std::process::Command;
use std::process::Stdio;

struct Case {
    name: &'static str,
    // jgrep argument tail: [flags...,] pattern, then the file path LAST.
    // grep runs the same args with `-F` prepended. The piped tests split the
    // trailing path off and feed the file via stdin instead.
    // (const can't hold `String`, so this is `&[&str]`, not `&[String]`.)
    args: &'static [&'static str],
    want_stdoutput: &'static str,
    want_stderr: &'static str,
    want_exitstatus: u8,
}

const ORACLE_CASES: &[Case] = &[
    Case {
        name: "empty file never matches",
        args: &["banana", "fixtures/empty.txt"],
        want_stdoutput: "",
        want_stderr: "",
        want_exitstatus: 1,
    },
    Case {
        name: "match on a line without a trailing newline",
        args: &["newline", "fixtures/no_trailing_newline.txt"],
        want_stdoutput: "third line no newline\n",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "two literal matches",
        args: &["banana", "fixtures/sample.txt"],
        want_stdoutput: "\
apple banana cherry
banana split
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "two literal matches insensitive",
        args: &["-i", "HElLo", "fixtures/sample.txt"],
        want_stdoutput: "\
hello world
HELLO WORLD
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "numbered lines",
        args: &["-n", "hello", "fixtures/sample.txt"],
        want_stdoutput: "\
6:hello world
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "inverse selection",
        args: &["-v", "hello", "fixtures/sample.txt"],
        want_stdoutput: "\
The quick brown fox
jumps over the lazy dog
The Quick Brown Fox
apple banana cherry
banana split
HELLO WORLD
foo bar baz
foobar
123 numbers 456
the end
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "count flag",
        args: &["-c", "hello", "fixtures/sample.txt"],
        want_stdoutput: "\
1
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "flags combined",
        args: &["-ivc", "hello", "fixtures/sample.txt"],
        want_stdoutput: "\
9
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "digits",
        args: &["123", "fixtures/sample.txt"],
        want_stdoutput: "123 numbers 456\n",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "case-sensitive capitalized The",
        args: &["The", "fixtures/sample.txt"],
        want_stdoutput: "\
The quick brown fox
The Quick Brown Fox
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "space matches every line that contains one",
        args: &[" ", "fixtures/sample.txt"],
        want_stdoutput: "\
The quick brown fox
jumps over the lazy dog
The Quick Brown Fox
apple banana cherry
banana split
hello world
HELLO WORLD
foo bar baz
123 numbers 456
the end
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "uppercase HELLO only",
        args: &["HELLO", "fixtures/sample.txt"],
        want_stdoutput: "HELLO WORLD\n",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "lowercase hello only",
        args: &["hello", "fixtures/sample.txt"],
        want_stdoutput: "hello world\n",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "no match on a populated file",
        args: &["cucumber", "fixtures/sample.txt"],
        want_stdoutput: "",
        want_stderr: "",
        want_exitstatus: 1,
    },
];

// Multi-file and recursive cases. These can't be fed via stdin (a path is part
// of the behaviour under test), so they run only through the file oracle
// `grep_against_jgrep`, not the piped tests. `fixtures/nested/` holds a single
// file, so recursive traversal order is deterministic and diffs cleanly.
const ORACLE_NOPIPE_CASES: &[Case] = &[
    Case {
        name: "two files, each match prefixed with its filename",
        args: &[
            "banana",
            "fixtures/sample.txt",
            "fixtures/nested/sample_copy.txt",
        ],
        want_stdoutput: "\
fixtures/sample.txt:apple banana cherry
fixtures/sample.txt:banana split
fixtures/nested/sample_copy.txt:apple banana cherry
fixtures/nested/sample_copy.txt:banana split
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "recursive descent into a directory",
        args: &["-r", "banana", "fixtures/nested"],
        want_stdoutput: "\
fixtures/nested/sample_copy.txt:apple banana cherry
fixtures/nested/sample_copy.txt:banana split
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "recursive with line numbers",
        args: &["-rn", "banana", "fixtures/nested"],
        want_stdoutput: "\
fixtures/nested/sample_copy.txt:4:apple banana cherry
fixtures/nested/sample_copy.txt:5:banana split
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "recursive count per file",
        args: &["-rc", "banana", "fixtures/nested"],
        want_stdoutput: "fixtures/nested/sample_copy.txt:2\n",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "case-sensitive The across multiple files",
        args: &[
            "The",
            "fixtures/sample.txt",
            "fixtures/nested/sample_copy.txt",
        ],
        want_stdoutput: "\
fixtures/sample.txt:The quick brown fox
fixtures/sample.txt:The Quick Brown Fox
fixtures/nested/sample_copy.txt:The quick brown fox
fixtures/nested/sample_copy.txt:The Quick Brown Fox
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "line numbers across multiple files",
        args: &[
            "-n",
            "The",
            "fixtures/sample.txt",
            "fixtures/nested/sample_copy.txt",
        ],
        want_stdoutput: "\
fixtures/sample.txt:1:The quick brown fox
fixtures/sample.txt:3:The Quick Brown Fox
fixtures/nested/sample_copy.txt:1:The quick brown fox
fixtures/nested/sample_copy.txt:3:The Quick Brown Fox
",
        want_stderr: "",
        want_exitstatus: 0,
    },
];

// Regex cases. jgrep treats the pattern as a regex by default, so the oracle is
// `grep -E` (extended regex), NOT `grep -F`. The Rust `regex` crate is ERE/PCRE-
// like, so it lines up with `-E` for anchors, classes, alternation, quantifiers.
const ORACLE_REGEX_CASES: &[Case] = &[
    Case {
        name: "anchor at start of line",
        args: &["^The", "fixtures/sample.txt"],
        want_stdoutput: "\
The quick brown fox
The Quick Brown Fox
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "alternation",
        args: &["fox|dog", "fixtures/sample.txt"],
        want_stdoutput: "\
The quick brown fox
jumps over the lazy dog
",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "character class with quantifier",
        args: &["[0-9]+", "fixtures/sample.txt"],
        want_stdoutput: "123 numbers 456\n",
        want_stderr: "",
        want_exitstatus: 0,
    },
    Case {
        name: "case-insensitive anchored regex",
        args: &["-i", "^he", "fixtures/sample.txt"],
        want_stdoutput: "\
hello world
HELLO WORLD
",
        want_stderr: "",
        want_exitstatus: 0,
    },
];

// Error scenarios. These can't use grep as an oracle — jgrep's diagnostics and
// usage text are its own, so we assert jgrep's behaviour directly. `args` is a
// slice so each case can pass a different number of arguments.
struct ErrorCase {
    name: &'static str,
    args: &'static [&'static str],
    want_stderr: &'static str,
    want_exitstatus: u8,
}

const ERROR_CASES: &[ErrorCase] = &[ErrorCase {
    name: "no arguments",
    args: &[],
    want_stderr: "Usage jgrep <pattern> [file]\n",
    want_exitstatus: 2,
}];

/// Absolute path to the compiled `jgrep` binary.
///
/// Cargo sets `CARGO_BIN_EXE_<name>` at compile time for integration tests and
/// guarantees the binary is built before the test runs — so we never have to
/// hard-code `target/debug/jgrep`. `env!` reads it at compile time.
fn jgrep() -> &'static str {
    env!("CARGO_BIN_EXE_jgrep")
}

#[test]
fn error_test() {
    for case in ERROR_CASES {
        let output = Command::new(jgrep())
            .args(case.args)
            .output()
            .expect("failed to spawn jgrep");

        assert_eq!(
            output.status.code(),
            Some(i32::from(case.want_exitstatus)),
            "case `{}`: exit code differs from expected",
            case.name
        );

        let stdout = String::from_utf8(output.stdout).expect("stdout was not UTF-8");
        assert_eq!(stdout, "", "case `{}`: stdout should be empty", case.name);

        let stderr = String::from_utf8(output.stderr).expect("stderr was not UTF-8");
        assert_eq!(
            stderr, case.want_stderr,
            "case `{}`: stderr differs from expected",
            case.name
        );
    }
}

#[test]
fn grep_against_jgrep() {
    for case in ORACLE_CASES.iter().chain(ORACLE_NOPIPE_CASES.iter()) {
        // jgrep
        let jgrep_output = Command::new(jgrep())
            .args(case.args)
            .output()
            .expect("failed to spawn jgrep");
        let jgrep_stdout = String::from_utf8(jgrep_output.stdout).expect("stdout was not UTF-8");
        let jgrep_stderr = String::from_utf8(jgrep_output.stderr).expect("stderr was not UTF-8");

        let grep_output = Command::new("grep")
            .arg("-F") // literal mode, matching jgrep's default
            .args(case.args)
            .output()
            .expect("failed to spawn grep");
        let grep_stdout = String::from_utf8(grep_output.stdout).expect("stdout was not UTF-8");
        let grep_stderr = String::from_utf8(grep_output.stderr).expect("stderr was not UTF-8");

        assert_eq!(
            jgrep_output.status.code(),
            grep_output.status.code(),
            "case `{}`: exit code differs from grep",
            case.name
        );
        assert_eq!(
            jgrep_stdout, grep_stdout,
            "case `{}`: stdout differs from grep",
            case.name
        );
        assert_eq!(
            jgrep_stderr, grep_stderr,
            "case `{}`: stderr differs from grep",
            case.name
        );

        assert_eq!(
            jgrep_output.status.code(),
            Some(i32::from(case.want_exitstatus)),
            "case `{}`: exit code differs from expected",
            case.name
        );
        assert_eq!(
            jgrep_stdout, case.want_stdoutput,
            "case `{}`: stdout differs from expected",
            case.name
        );
        assert_eq!(
            jgrep_stderr, case.want_stderr,
            "case `{}`: stderr differs from expected",
            case.name
        );
    }
}

#[test]
fn regex_against_grep_e() {
    for case in ORACLE_REGEX_CASES {
        let jgrep_output = Command::new(jgrep())
            .args(case.args)
            .output()
            .expect("failed to spawn jgrep");
        let jgrep_stdout = String::from_utf8(jgrep_output.stdout).expect("stdout was not UTF-8");

        // regex oracle is `grep -E` (extended regex), not `grep -F`
        let grep_output = Command::new("grep")
            .arg("-E")
            .args(case.args)
            .output()
            .expect("failed to spawn grep");
        let grep_stdout = String::from_utf8(grep_output.stdout).expect("stdout was not UTF-8");

        assert_eq!(
            jgrep_stdout, grep_stdout,
            "case `{}`: stdout differs from grep -E",
            case.name
        );
        assert_eq!(
            jgrep_output.status.code(),
            grep_output.status.code(),
            "case `{}`: exit code differs from grep -E",
            case.name
        );
        assert_eq!(
            jgrep_stdout, case.want_stdoutput,
            "case `{}`: stdout differs from expected",
            case.name
        );
    }
}

enum Tool {
    Grep,
    Jgrep,
}

// tool that is able to run both grep and jgrep handling the plumbing.
// `args` is the argument tail (flags + pattern, no real path) — grep gets `-F`
// prepended; the caller feeds the file content via `input` (stdin).
fn run_piped(args: &[&str], input: &[u8], tool: Tool) -> std::process::Output {
    let mut program = match tool {
        Tool::Grep => Command::new("grep"),
        Tool::Jgrep => Command::new(jgrep()),
    };
    if let Tool::Grep = tool {
        program.arg("-F"); // literal mode, matching jgrep's default
    }

    let mut child = program
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn jgrep");

    // Write the input, then DROP the stdin handle so the child sees EOF.
    child
        .stdin
        .take() // move the ChildStdin out of `child`
        .expect("child stdin missing")
        .write_all(input)
        .expect("failed to write stdin");
    // ^ the ChildStdin temporary is dropped at the end of this statement,
    //   closing the pipe — without this EOF the child blocks forever.

    child.wait_with_output().expect("failed to wait for jgrep")
}

#[test]
fn piped_oracle_without_file() {
    for case in ORACLE_CASES {
        // the path is the last arg; read it and feed it via stdin instead
        let (&path, args) = case.args.split_last().expect("a case needs a path arg");
        let input = std::fs::read(path).expect("read fixture");

        let jgrep_output = run_piped(args, &input, Tool::Jgrep);
        let jgrep_stdout = String::from_utf8(jgrep_output.stdout).expect("stdout not UTF-8");

        let grep_output = run_piped(args, &input, Tool::Grep);
        let grep_stdout = String::from_utf8(grep_output.stdout).expect("stdout not UTF-8");

        assert_eq!(
            jgrep_stdout, case.want_stdoutput,
            "case `{}`: stdout (piped)",
            case.name
        );
        assert_eq!(
            jgrep_output.status.code(),
            Some(i32::from(case.want_exitstatus)),
            "case `{}`: exit (piped)",
            case.name
        );
        assert_eq!(
            jgrep_stdout, grep_stdout,
            "case `{}`: stdout (piped)",
            case.name
        );
        assert_eq!(
            jgrep_output.status.code(),
            grep_output.status.code(),
            "case `{}`: exit (piped)",
            case.name
        );
    }
}

#[test]
fn piped_oracle_with_dash() {
    for case in ORACLE_CASES {
        let (&path, prefix) = case.args.split_last().expect("a case needs a path arg");
        let input = std::fs::read(path).expect("read fixture");

        // same args as stdin mode, but with an explicit "-" meaning stdin
        let mut args = prefix.to_vec();
        args.push("-");

        let jgrep_output = run_piped(&args, &input, Tool::Jgrep);
        let jgrep_stdout = String::from_utf8(jgrep_output.stdout).expect("stdout not UTF-8");

        let grep_output = run_piped(&args, &input, Tool::Grep);
        let grep_stdout = String::from_utf8(grep_output.stdout).expect("stdout not UTF-8");

        assert_eq!(
            jgrep_stdout, case.want_stdoutput,
            "case `{}`: stdout (piped)",
            case.name
        );
        assert_eq!(
            jgrep_output.status.code(),
            Some(i32::from(case.want_exitstatus)),
            "case `{}`: exit (piped)",
            case.name
        );
        assert_eq!(
            jgrep_stdout, grep_stdout,
            "case `{}`: stdout (piped)",
            case.name
        );
        assert_eq!(
            jgrep_output.status.code(),
            grep_output.status.code(),
            "case `{}`: exit (piped)",
            case.name
        );
    }
}
