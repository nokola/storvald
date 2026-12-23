# TurboDot + Gogo UI

You have a program that runs: a window, a page in `ui/`, its code in `src/`,
tests that press its buttons, and updates. Make the person's own out of it.

TurboDot draws in 2D only. The description asks for 3D: before you build, ask
whether a 2D game does, or whether to make it with Godot.

## Steps

1. **Rust**: `cargo --version`. Not there: ask the person to install it from
   https://rustup.rs, and wait. On Linux the build needs ALSA's headers too:
   `libasound2-dev` on Debian and Ubuntu.
2. **Names**: replace `my-project`, `my_project`, `MY_PROJECT` and `My Project`
   with the project's own in every file, and rename the two files in `icon/`.
   `git grep -i "my.project"` then finds nothing.
3. **Start `cargo test` in the background** and go on. The first build takes
   about 4 minutes, a later one seconds.
4. **Get the docs**, to look things up in rather than guess: gogo is not CSS,
   and TurboDot is new to you.

   ```sh
   git clone --depth 1 --filter=blob:none --sparse https://github.com/nokola/storvald target/storvald
   git -C target/storvald sparse-checkout set --no-cone /docs/COOKBOOK.md /docs/REFERENCE.md /docs/cards/ /docs/assets.md /docs/gogo-errors.md
   ```

   `COOKBOOK.md` answers "How do I…?": search its headings first. `cards/` has
   a page for each word of a `.gogo` file.
5. **`CLAUDE.md`** is there: fill in what it is and the goals.
6. **Make the first version.** What the program knows goes into a file with no
   window in it, with a test; a page shows it. Take out what the template only
   shows as an example: the button that counts, or the stars that fall.
7. **Look at each page once**: the see-pages skill, or `cargo test -- --ignored`,
   which draws `target/*_page.png`. Fix what a person would stumble over.
8. **An icon**: draw `icon/<name>.svg`, simple enough to read at 16 pixels.
   `cargo install cargo-turbodot`, then `cargo turbodot icons` makes the `.ico`.

## What is in it already

- **Hot reload**: while `cargo run` is open, a saved `.gogo` file shows at once.
  Tell the person.
- **Updates**: each copy finds the next version by itself, once there is a
  release. Until then it looks nowhere. When the person wants to give the program
  to others, follow "How do I make a release?" in `COOKBOOK.md`.
- **Android**: `cargo turbodot android apk` builds it once `Cargo.toml` has the
  facts. See cargo-turbodot's README.
