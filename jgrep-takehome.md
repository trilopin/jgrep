# Building `jgrep` — A Rust Learning Take-Home

## Context

You are an experienced Go engineer learning Rust by doing. This assignment walks you from an empty directory to a fast, multi-file, regex-capable line search tool. It gives you the **what** to build and the **how to validate** at each step. It deliberately does **not** tell you how to write it in Rust — that is the part you are here to learn.

Pick a binary name. This doc assumes `jgrep`.

## Ground rules

- Don't copy the Rust Book's `minigrep` chapter wholesale. Glance at it if you're truly stuck, but type your own design.
- **One commit (or branch) per milestone.** The diff per milestone should be small and reviewable.
- Each milestone has a **Definition of Done**. Don't advance until yours is green.
- Keep `cargo clippy` warning-free and `cargo fmt` applied at *every* commit. Treat clippy as a strict senior reviewer, not a nag.
- Your **oracle is the system `grep`**. Most milestones reduce to "my output matches grep's output for this input." Lean on this constantly.
- Resist Go reflexes. When the compiler fights you over ownership, sit with the error and understand it — don't reach for clone-everything or shared-mutable escape hatches just to make it compile.

---

## Phase 0 — Scaffolding & tooling

**Goal:** a runnable, testable, lint-clean empty project.

**Tasks**
- Create a new **binary** crate with cargo.
- Add a formatter config (a default `rustfmt.toml` is fine) and decide your lint bar (e.g. deny warnings in clippy). Write down the exact `clippy` and `fmt` commands you'll run.
- Establish your test layout: unit tests live beside the code; end-to-end tests live in a top-level `tests/` directory. Create `tests/` now with a single placeholder test asserting something trivial.
- Create a `fixtures/` directory with one small, known text file you'll search during development.
- Decide *now* whether you'll hand-roll argument parsing or pull in a CLI crate. Either is a valid learning path. Don't integrate it yet — just decide.

**Definition of Done**
- `cargo run` executes and exits 0.
- `cargo test` runs your placeholder test and passes.
- `cargo clippy` reports **zero** warnings.
- `cargo fmt --check` is clean.
- `fixtures/` and `tests/` exist and are committed.

---

## Phase 1 — Walking skeleton (echo the input)

**Goal:** accept a pattern and a file path as arguments and print every line of the file. Ignore the pattern for now.

**Requirements**
- Read exactly two positional args: `<pattern> <path>`.
- On the wrong number of args, print a usage message to **stderr** and exit non-zero.
- Stream the file to stdout, line by line.

**Validation**
- Run on your fixture; output should be byte-identical to `cat fixtures/sample.txt`. Pipe both through `diff` and confirm no difference.
- Run with zero, one, and three args; confirm a usage message and a non-zero exit (`echo $?`).

**What you'll wrestle with:** reading files, and the distinction between owned and borrowed text. Let the compiler teach you.

---

## Phase 2 — Literal substring matching (the core)

**Goal:** print only the lines that contain the pattern as a literal substring.

**Validation (this is the important one)**
- Put known content in your fixture.
- For several patterns, assert your output equals `grep -F <pattern> fixtures/sample.txt`. Use `-F` so grep treats the pattern literally, matching what you're doing here.
- Write your **first end-to-end test** in `tests/`: compile and run your binary as a subprocess, feed it args, and compare its stdout to expected output. This harness is the backbone of every later milestone — invest in it now.

**Definition of Done:** a `tests/` suite that shells out to your binary and passes for at least three pattern/file combinations.

---

## Phase 3 — Error handling & exit codes like a real Unix tool

**Goal:** behave correctly on bad input.

**Requirements**
- A missing file, a permission error, and "path is a directory" each produce a clear message on stderr.
- Mirror grep's exit-code convention: **0** = at least one line matched, **1** = no lines matched, **2** = an error occurred.

**Validation**
- Point it at a nonexistent path → clear message, exit code 2.
- Search a pattern that isn't present → exit code 1, empty stdout.
- Search a pattern that is present → exit code 0.
- Add tests that assert these exit codes.

**What you'll wrestle with:** Rust's error-propagation model and how a program signals failure to the OS. Worth a short detour to compare it against Go's return-value approach.

---

## Phase 4 — Be a good pipe citizen (stdin)

**Goal:** read from stdin when no file is given, or when the path is `-`.

**Validation**
- `cat fixtures/sample.txt | jgrep pattern` matches `cat fixtures/sample.txt | grep -F pattern`.
- Add a test that pipes bytes into your subprocess's stdin and checks the output.

---

## Phase 5 — Flags

**Goal:** implement the common switches. Add them **one at a time**, each as its own commit with its own grep-comparison test.

- `-i` — case-insensitive
- `-v` — invert match (print non-matching lines)
- `-n` — prefix each line with its 1-based line number
- `-c` — print only the count of matching lines

**Validation:** for each flag, diff your output against the equivalent `grep` flag on the same fixture. Test combinations too (e.g. `-in`).

**What you'll wrestle with:** modeling configuration cleanly. A struct of flags is a fine first pass; this is also a natural moment to discover how Rust prefers to represent a fixed set of choices.

---

## Phase 6 — Multiple files & recursion

**Goal:** accept N paths. When more than one input is searched, prefix each matching line with its filename, the way grep does. Add `-r` to descend into directories.

**Validation**
- Two files → compare against `grep -F pattern a.txt b.txt`.
- A directory tree of fixtures → compare against `grep -rF pattern dir/`.

**What you'll wrestle with:** walking a directory tree and iterating collections. Decide whether to pull in a directory-walking crate or stay on the standard library.

---

## Phase 7 — Real regular expressions

**Goal:** interpret the pattern as a regex instead of a literal. Optionally keep a flag to force literal mode.

**Validation:** compare against plain `grep` (no `-F`) for anchors, character classes, and alternation. Note that your regex engine's dialect may differ from POSIX grep — document any differences you hit.

**What you'll wrestle with:** adding and depending on an external crate, and reading unfamiliar crate docs to learn its API.

---

## Stretch milestones (optional — where it gets fun)

- **Performance.** Run on a multi-hundred-MB file. Measure with `time` against both `grep` and `ripgrep`. Then optimize: buffered reads, fewer allocations, avoid copying lines you won't print. Re-measure and record before/after numbers.
- **Parallelism across files.** Search many files concurrently. This is your bridge into the concurrency tier — expect the compiler to have strong opinions about sharing data across threads.
- **Context lines** (`-A` / `-B` / `-C`).
- **Color** matches when stdout is a terminal, disabled when piped.
- **`--json`** output mode.

---

## Testing strategy (read once, apply throughout)

- **System grep is your oracle.** Automate "my output == grep's output for this input" wherever you claim parity.
- **Layer your tests.** Small unit tests for the matching logic; end-to-end tests that run the real binary as a subprocess for everything user-facing (args, exit codes, stdin, multiple files).
- **Maintain a fixtures corpus:** a normal file, an empty file, a file with no trailing newline, a file with unicode, and a large generated file (git-ignored).
- Run the whole suite before every commit. A milestone regression should fail loudly the first time it happens.

---

## Self-review checklist (your "submission")

- [ ] Every milestone is a separate, small commit with a green Definition of Done.
- [ ] `cargo clippy` and `cargo fmt --check` are clean across the repo.
- [ ] Behavior matches system grep everywhere you claimed parity.
- [ ] Exit codes follow the 0 / 1 / 2 convention.
- [ ] You did **not** silence the borrow checker with clone-everything or shared-mutable hacks — and you can explain the ownership of the data as it flows from file → match → stdout.
- [ ] A short `README` explains how to build, test, and run, and lists which grep features you support.
