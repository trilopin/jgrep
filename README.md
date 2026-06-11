# jgrep

> **Disclaimer:** this project is a learning exercise — a way to pick up Rust by
> building something non-trivial from scratch. It is **not** production software
> and is not meant to replace `grep` (or `ripgrep`): it implements a deliberately
> small subset of features with no performance or robustness guarantees. Treat it
> as a study of the language, not as a tool to rely on.

A grep-like line search tool, built incrementally as a Rust learning exercise.
See [`jgrep-takehome.md`](./jgrep-takehome.md) for the full milestone plan.

## Build, test, run

```sh
cargo build              # compile
cargo run -- <pattern> <path>   # run (args after `--`)
cargo test               # unit tests (beside code) + e2e tests (tests/)
```

## Lint bar

Treat clippy as a strict reviewer — warnings are not allowed. The exact commands
run before every commit:

```sh
cargo fmt --check                # formatting must be clean
cargo clippy -- -D warnings      # zero warnings, denied as errors
```

To auto-apply formatting: `cargo fmt`.

## Test layout

- **Unit tests** live beside the code they cover (`#[cfg(test)] mod tests` in `src/`).
- **End-to-end tests** live in [`tests/`](./tests/) and run the compiled binary as a
  subprocess, comparing output against system `grep` (the oracle).

## Fixtures

[`fixtures/`](./fixtures/) holds the search corpus used during development and testing:

| File                       | Purpose                                  |
| -------------------------- | ---------------------------------------- |
| `sample.txt`               | Normal file with known, mixed content    |
| `empty.txt`                | Empty file                               |
| `no_trailing_newline.txt`  | File whose final line has no `\n`         |
| `unicode.txt`              | UTF-8 / multibyte content                |
| `nested/sample_copy.txt`   | Copy of `sample.txt` for recursion tests |

## Decisions

- **Argument parsing:** hand-rolled on top of `std::env::args` (no CLI crate), to
  keep the learning focused on Rust ownership and avoid leaning on a framework.
  `clap` remains an option to revisit at the flags milestone (Phase 5) if desired.

## Supported grep features

Milestones completed so far (Phases 1–7):

- **Regular expressions by default** (via the `regex` crate): the pattern is an
  extended regex, matching `grep -E` for anchors, character classes, alternation,
  and quantifiers. An invalid pattern reports a parse error and exits 2.
- **`-F` literal mode**: treats the pattern as a fixed string (like `grep -F`),
  bypassing the regex engine.
- **Reads stdin** when no file is given (`cat f | jgrep <pattern>`) or when the
  path is `-`.
- **Flags** `-i` (case-insensitive), `-v` (invert), `-n` (line numbers), `-c`
  (count only), `-F` (literal), `-r` (recursive), including bundled short flags
  (e.g. `-in`, `-ivc`).
- **Multiple files and recursion (`-r`):** searches N paths; matching lines are
  prefixed with the filename when more than one file is searched (or under `-r`),
  and `-r` descends directories. A bad path (missing / not readable / a directory
  without `-r`) reports to stderr and searching continues with the rest.
- **Unix exit codes:** `0` = at least one line matched, `1` = no match, `2` = error
  (error takes precedence — a missing file among matches still exits 2).
- **Error handling** with messages on stderr for: wrong argument count (usage),
  unknown flag, invalid regex, missing file, and a path that is a directory.
  (Permission-denied is handled the same way — verified manually — but not
  covered by an automated test, since it requires runtime `chmod` git can't version.)

Notes / known differences: the regex dialect is the Rust `regex` crate (ERE/PCRE-
like), so a few constructs differ from POSIX grep (no backreferences, etc.). `--`
(end-of-options) is not recognized, so patterns starting with `-` aren't reachable.
