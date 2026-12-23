# My Project

What it is, in the person's words.

## Goals

The person's, one a line, as they said them. Measure each decision against
them, and say so when a request goes against one.

## Build, run, test

- `cargo run`: the program. While it is open, a saved `.gogo` file shows at once.
- `cargo test`: with no window. Each page has a test that presses its buttons.
- `cargo test -- --ignored`: draws the pages into `target/`, to look at.

## How it is made

[TurboDot](https://github.com/nokola/storvald), with pages in gogo.

- A page is `ui/<name>_page.gogo`, how it looks, and `src/<name>_page.rs`, what
  it does. `ui/look.gogo` has the colors and buttons of them all.
- What the program knows is in files with no window in them, so a test can use
  them. What a restart must keep is in `src/kept.rs`.
- A page is drawn again only when something changes. `needs_frames` says that
  something moves: true for longer than that drains a battery.
- Look things up in the docs, don't guess: `target/storvald/docs/COOKBOOK.md`
  ("How do I…?") and `cards/`. Not there:

  ```sh
  git clone --depth 1 --filter=blob:none --sparse https://github.com/nokola/storvald target/storvald
  git -C target/storvald sparse-checkout set --no-cone /docs/COOKBOOK.md /docs/REFERENCE.md /docs/cards/ /docs/assets.md /docs/gogo-errors.md
  ```

## Releases

A person's copy updates itself: "How do I make a release?" in `COOKBOOK.md`,
`src/updates.rs`, `.github/workflows/release.yml`.

- **The key's folder**: `"$STORVALD" key-folder` says where the person keeps
  theirs (PowerShell: `& $env:STORVALD key-folder`). None yet: ask them for one
  that survives reinstalling the PC: another drive, a USB stick, a synced folder.
  Offer those you find. `"$STORVALD" key-folder "<folder>"` keeps the answer for
  their next program.
- **The key** never goes into the repository, and nobody reads it out: not into a
  chat, not into a log. Remind the person once to keep a copy.
