# Contributing to Storvald

Work on Storvald from inside Storvald: ask Claude for a change, hot reload
UI changes, quick, in-place update for code changes.

> Being built ([docs/todo-updates.md](docs/todo-updates.md)): the
> **Update** button, **Open beside**, sessions that outlive a restart. Until
> then, run `cargo run -p storvald` (a debug build follows the page files)
> and start it again after a change to Rust code.

## Set up

- Rust, with [rustup](https://rustup.rs).
- On Linux: `sudo apt-get install libasound2-dev`.
- [Claude Code](https://code.claude.com/docs/en/setup), signed in, with
  `claude` on your `PATH` or in `~/.local/bin`.
- `git clone https://github.com/nokola/storvald`

## Run

- `cargo run --release -p storvald`, once.
- On Home, press **Open Existing** and pick the clone. Storvald then follows
  its own page files, and builds itself.

## Make a change

- Under **Working on**, press **+ New session** and type your prompt. Claude
  follows the rules in `.claude/`.
- A `.gogo` file saved in `crates/storvald/ui/` shows at once, a box added
  or removed too.
- After a change to Rust source code, Claude builds Storvald (8-30 seconds).
  Storvald displays an **Update: 3 changes built** button to update in
  place.
- **If risky change**: Press **Open beside** to test in separate window.

## Before you send a change

- `cargo test --workspace` passes. It compiles the docs' examples too.
- `cargo clippy --workspace --all-targets`: no new warning in files you
  touched.
- `cargo run -p storvald-perf -- write-expected`: if
  `perf/expected_counts.txt` changes on purpose, commit it with your change
  ([perf/README.md](perf/README.md)).
- Open a pull request against `main`. GitHub tests it on Windows, Linux and
  macOS, and counts its instructions.

## References

- gogo: [docs/gogo-spec.md](docs/gogo-spec.md),
  [docs/REFERENCE.md](docs/REFERENCE.md),
  [docs/COOKBOOK.md](docs/COOKBOOK.md).
- How code, names and words are written here:
  [.claude/rules/human/](.claude/rules/human/).
