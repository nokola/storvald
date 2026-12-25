# Contributing to Storvald

Work on Storvald from inside Storvald: ask Claude for a change, hot reload
UI changes, quick, in-place update for code changes.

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
  or removed too. The few changes that need a build are built.
- After a change to Rust source code, Storvald builds itself once Claude's
  turn ends (8-30 seconds), and displays an **Update: 3 changes built** button
  to update in place.
- **To see each Rust change as you save it**: open **Run live** under
  **Working on**, and press **Run**. A second Storvald runs in a pane, with
  **Auto-build** on or off.
  - Its own: settings, open projects, chats and terminals. It never updates
    itself.
  - Shared: the projects you open in it, and Claude's rules, memory and
    sessions in `~/.claude`.
- **To test as you go**: `python3 scripts/test-changed.py` runs the tests that
  your changes can break.
- **To keep the PC free**: turn **Auto-build** off in the title bar.
  **Build 3 changes** then builds when you press it.

## Before you send a change

- `cargo test` passes. It compiles the docs' examples too.
- **If you changed `crates/rinko`**: `cargo test -p rinko` passes too. It takes
  most of an hour.
- `cargo clippy --all-targets`: no new warning in files you touched.
- **If people will notice**: add a line to [CHANGELOG.md](CHANGELOG.md),
  under this version. Each release shows it.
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

---

## Update Details

### How does Storvald replace its own `storvald.exe`?

- A saved change under `crates/`, or to `Cargo.toml` or `Cargo.lock`,
  starts a build once the files are quiet for 2 seconds:
  `cargo build --profile release-incremental -p storvald`, into
  `target/release-incremental/`, at low priority. Not for tests, benches and
  examples, nor for a `.gogo` file the window shows already.
- A window older than the Rust code of its sources keeps its own pages until
  **Update**, but for those saved while it is open.
- While Claude is at work in the project the build waits for the end of its
  turn; while it is at work in another project, until the files are quiet for
  30 seconds.
- "9 changes" counts that build's source files saved after the running
  `storvald.exe` was written.
- The new program is copied beside the running one as `storvald.new.exe`,
  and must pass `storvald.new.exe self-check` (every page built, two frames
  drawn). A program that fails it is never offered.
- **Update** closes the window as its X does. Windows refuses to write over
  a running program but lets it be renamed: `storvald.exe` becomes
  `storvald.old.exe`, `storvald.new.exe` becomes `storvald.exe`, and
  Storvald starts again from the same path.
- Terminals and Claude sessions run in a process of their own
  (`storvald keeper`); the new window reconnects to them.
- `storvald.old.exe` stays until the next update: **Settings**, **Go back to
  the version before**.

### Can I run `storvald.exe` from `target/release`?

Yes: Storvald builds itself into `target/release-incremental`, so its builds
and **Update** work there. While it runs there, your own
`cargo build --release` and `cargo clean` fail. Copy it once to a folder of
its own that you can write to, such as `%LOCALAPPDATA%\Programs\Storvald`;
**Update** keeps that copy current.

### How does `storvald.exe` know which sources to build?

It looks at each project you open: one whose `crates/storvald/Cargo.toml`
names `storvald` is Storvald's sources. With **Local build** picked it
builds the first one you open and follows its `.gogo` files.

### Where do updates come from?

From the place you pick in **Settings**, **Updates**, and from there only:

- **Stable**: each release. A `storvald.exe` from GitHub starts with this.
- **Pre-release**: each push to `main` whose tests pass.
- **Local build**: Storvald's sources, while they are open as a project. A
  `storvald.exe` you build yourself starts with this.
- **Off**: nowhere.

With the sources open and another place picked, their project page links to
**Settings**.

### How is the `pre-release` release made?

By the `publish` job of `.github/workflows/test.yml`, not a workflow of its
own: after a push to `main` passes every test and builds the three programs,
it runs `scripts/publish-release.sh`, which makes the release again with:

- each program alone in a zip: `storvald.exe` in `storvald-windows-x64.zip`.
  The one for macOS is missing when GitHub has no Mac free. `stable` needs only
  the one for Windows, and takes the others along when they are there;
- `latest.jsonl`: each zip's SHA-256, Storvald's rules and skills, and a
  signature over all of it, made with the `STORVALD_UPDATE_KEY` secret (Settings,
  Secrets and variables, Actions, **Repository secrets**). With no such
  secret nothing is published;
- `latest.version.txt`: the newest numbers. Every six hours Storvald
  downloads this alone, and `latest.jsonl` only when a number is newer;
- `CHANGELOG.md`, whose section for this version is the release's text.

A push that changes only `crates/storvald/system/` updates its rules
and skills by itself (`.github/workflows/system.yml`). The **stable** workflow
copies `pre-release` to `stable` when you run it.

`bash scripts/test-publish.sh` tries all of this on your PC, and sends
nothing.

### How do the crates get onto crates.io?

Run `python3 scripts/raise-version.py 0.7.2`, write what is new into
`CHANGELOG.md`, and push to `main`. `.github/workflows/publish.yml` lists the
crates whose version is new and waits for the tests. Then the reviewer of the
environment `crates-io` presses **Review deployments** on the run's page. A
version can't be changed or deleted once it is there.

No key is kept: crates.io gives that one job a token for 30 minutes. For a new
crate:

- publish its first version yourself: `cargo publish -p <crate>`;
- on crates.io, open its **Settings**, **Trusted Publishing**, **Add**: this
  repository, `publish.yml`, environment `crates-io`.

### How do I check a new rust-analyzer or a new Rust in Rinko?

Rinko reads code with rust-analyzer. Where rust-analyzer finds a mistake in a
crate that rustc compiled, it reads that crate wrong, and Rinko refuses the
function. List them all, in Storvald's crates and in `core`, `alloc` and `std`:

`RINKO_SWEEP="crates/storvald;target/sweep" cargo test --release -p rinko --test build sweep -- --ignored --nocapture`

Each line that says "rust-analyzer reads this wrong" is one to fix in our fork.

Two more checks compare Rinko with rustc. GitHub runs them once a week:

- `python3 scripts/rustc-tests.py`: rustc's own small programs, about 2500
- `python3 scripts/crates-tests.py`: the tests of 71 crates from crates.io. For one
  of them: `python3 scripts/crates-tests.py regex`

What does not pass today is in `crates/rinko/tests/rustc_not_passing.txt` and
`crates_not_passing.txt`. A run is red when such a list is not true any more: fix
the fault, or change the list with `--write`.

A third one saves Storvald's last 20 commits, file by file, into a Storvald that runs
live. It takes an hour or more, so GitHub runs it once a week too:

`REPLAY_COMMITS=20 cargo test -p storvald --no-default-features --test live -- replay --include-ignored --nocapture`

### What may I change in `rinko-player`?

Everything but what a library calls, which `tests/for_libraries.rs` lists: add
to that, and never change it. An app keeps its TurboDot for years, and Rinko
builds it with the newest `rinko-player`.

A new Rinko goes to crates.io with exactly one version of it. So after any
change of its code, raise `version` in `crates/rinko-player/Cargo.toml` (`0.1.1`
to `0.1.2`) and where `crates/rinko/Cargo.toml` names it. Where
`crates/turbodot/Cargo.toml` names it, only when TurboDot needs what is new.
