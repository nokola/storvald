# Contributing to Storvald

You can work on Storvald from inside Storvald: run it from its sources, ask
Claude for a change in it, and see its pages change as soon as you or Claude
save them.

## Set up

- Install Rust with [rustup](https://rustup.rs). `rust-toolchain.toml` picks
  the stable toolchain.
- On Linux, install ALSA's headers for TurboDot's sound:
  `sudo apt-get install libasound2-dev`.
- Install [Claude Code](https://code.claude.com/docs/en/setup) and sign in
  once in a terminal. Storvald runs your own `claude`, from your `PATH` or
  `~/.local/bin`.
- Clone the repository: `git clone https://github.com/nokola/storvald`.

## Run Storvald from its sources

- In the clone, run `cargo run -p storvald`. It builds and starts
  `target/debug/storvald`. The first build takes a while: the crates
  Storvald uses are built optimized. After a small change a build takes
  about ten seconds. Use this debug build: a release build does not follow
  the page files.
- On Home, press **Open Existing** and pick the clone's folder. The
  repository opens in a tab of its own.
- Under **Working on**, press **+ New session** and type your prompt.
  Claude works in the repository and follows its rules in `.claude/`. The
  first time, Storvald asks where Claude keeps its memory for the project:
  either answer works.

## See your changes

- Save a `.gogo` file in `crates/storvald/ui/`, yourself or through Claude.
  The running Storvald shows a changed color, size, style or place at once.
  A file with an error is refused, and the window keeps the page it has.
- For a box added or removed, or a change to Rust code, close Storvald and
  run `cargo run -p storvald` again. Storvald opens as you left it.
- Closing Storvald ends the Claude session inside it; Storvald asks first
  while Claude is at work. To go on with it, press the session under
  **Working on** > **Earlier**.
- Coming next ([docs/todo-updates.md](docs/todo-updates.md), UP5 and UP6):
  a **Build and restart** button in the title bar, and Claude sessions that
  keep running across the restart.

## Before you send a change

- `cargo test --workspace` passes. It also compiles every code example in
  the docs.
- `cargo clippy --workspace --all-targets` warns of nothing in the files you
  touched.
- `cargo run -p storvald-perf -- write-expected` leaves
  `perf/expected_counts.txt` as it was. If your change moves a count on
  purpose, commit the file with it ([perf/README.md](perf/README.md)).
- Open a pull request against `main`. GitHub runs the tests on Windows,
  Linux and macOS, and counts the instructions of the perf scenarios.

## Where to read

- gogo, the language of the `.gogo` files:
  [docs/gogo-spec.md](docs/gogo-spec.md),
  [docs/REFERENCE.md](docs/REFERENCE.md),
  [docs/COOKBOOK.md](docs/COOKBOOK.md).
- How code, names and words are written here:
  [.claude/rules/human/](.claude/rules/human/).
