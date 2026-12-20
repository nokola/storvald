# Contributing to Storvald

You can work on Storvald from inside Storvald: ask Claude for a change, see
the pages change as soon as they are saved, and take Claude's builds with
one press, without losing your session.

> Being built ([docs/todo-updates.md](docs/todo-updates.md)): the
> **Update** button, **Open beside**, and sessions that outlive a restart.
> Until then, run `cargo run -p storvald` (a debug build, which follows the
> page files) and start it again after a change to Rust code.

## Set up

- Install Rust with [rustup](https://rustup.rs). `rust-toolchain.toml` picks
  the stable toolchain.
- On Linux, install ALSA's headers for TurboDot's sound:
  `sudo apt-get install libasound2-dev`.
- Install [Claude Code](https://code.claude.com/docs/en/setup) and sign in
  once in a terminal. Storvald runs your own `claude`, from your `PATH` or
  `~/.local/bin`.
- Clone the repository: `git clone https://github.com/nokola/storvald`.

## Run Storvald

- In the clone, run `cargo run --release -p storvald`. The first build takes
  a while; you build this way only once.
- On Home, press **Open Existing** and pick the clone's folder. Storvald
  knows its own sources: from now on it follows its page files, and builds
  itself.

## Ask Claude for a change

- Under **Working on**, press **+ New session** and type your prompt.
- Claude works in the repository and follows its rules in `.claude/`. The
  first time, Storvald asks where Claude keeps its memory for the project:
  either answer works.

## See the change

- A `.gogo` file saved in `crates/storvald/ui/`, by you or by Claude, shows
  at once in the running Storvald, a box added or removed too. A file with
  an error is refused, and the window keeps the page it has.
- After a change to Rust code, Claude builds Storvald (8 to 26 seconds). An
  **Update** button lights up in the title bar: "3 changes built". Press it
  when it suits you. Storvald restarts in a blink and opens as you left it,
  your Claude session and your terminals still running.
- If the build fails, you and Claude see its errors, with a link to each
  line. Nothing restarts.
- To try a risky change, press **Open beside**: the new build opens in a
  second window, on a copy of your data, and the Storvald you work in stays
  as it is.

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
