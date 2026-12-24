# Rinko

Save a Rust file, and the program that is running goes on with the new code: same window, same values, no build.

```
cargo build --release --manifest-path crates/rinko/Cargo.toml
crates/rinko/target/release/rinko run path/to/your/project
```

Storvald gets Rinko itself, at the first press on **Run live**. To run it without building it, download `rinko-<number>-<your system>.zip` from [Storvald's releases](https://github.com/nokola/storvald/releases). It needs Rust.

The first run builds the crates your project uses, once. After that, cargo runs again only when a `Cargo.toml` or `Cargo.lock` changes. Close the program and start it again with nothing changed, and it is there at once; a change you save shows a few seconds later, when Rinko has read the project behind it.

All your projects share the crates Rinko builds, so the second one starts much sooner. They are in `%LOCALAPPDATA%\rinko\build` on Windows, `~/.cache/rinko/build` on Linux, `~/Library/Caches/rinko/build` on macOS. Delete the folder whenever you want the space back: Rinko builds what it needs again. `RINKO_BUILD` names another place; on Windows, one with a short path.

## What changes while it runs

- **A function's body**: that function is made again, in a few milliseconds.
- **A signature, a new type, a new function**: everything it touches is made again, and goes in at once.
- **A struct's fields**: the values in memory become the new struct. Fields of the same name are kept, new ones get `Default::default()`. Where a value can't come along, such as a new field without a `Default`, the program starts again, and Rinko says which field was the reason.
- **A build script's output**: the script runs again when a file it watches is saved.
- **An `async` function**: one that waits goes on with the new code. When the edit changed what it keeps while it waits, it ends with its old code.
- **`main` before its loop, a `static`'s first value**: only at the next start.

A change with a mistake in it waits. The program runs on as it was, and Rinko names the file and line. A panic or an endless loop in your code doesn't end a TurboDot program: fix it, save, and it goes on.

## Your code and other people's

rustc builds the crates you depend on, at full speed. Rinko makes the code of your own packages: the workspace, and each `path` dependency. That code runs 1.2 to 2.7 times as long as a release's.

A package of yours that you rarely change can run at full speed too:

```toml
[package.metadata.rinko]
compiled = ["my-physics"]
```

## Ask the program

From another terminal, in your project's folder:

```
rinko ask status
rinko ask "press save, wait 0.5, picture target/look.png"
```

`status` says whether your last save is in, each mistake with its line, and the last panic. A TurboDot program also shows its open page as text (`page`), takes presses, letters and keys, and draws itself into a picture. `rinko` alone lists all of them.

It listens on this PC alone, to whoever knows the secret word in `target/rinko/sessions`.

## What it doesn't do

- Borrow errors: Rinko runs code that rustc refuses. `cargo check` stays the judge.
- Inline assembly.
- Phones.

It is in development: whole projects have run live on Windows so far, on Linux small programs without a window. On macOS only the tests of `rinko-player` have run.

## For a library with a window

The library's `Cargo.toml` names what Rinko calls (`turbodot` does this):

```toml
[package.metadata.rinko]
run = "live::run"          # the running program's `main`
features = ["live"]        # on in a program that runs live
convert = "live::convert"  # puts a changed struct's new values in place
```

Between two frames the library calls `rinko_player::connect()` and `Player::apply_waiting`.

It can also answer `rinko ask`: `Player::take_asked` gives the words Rinko doesn't know itself, and `Player::answer` sends the answer, in the same frame or a later one.

## For an editor

`rinko run --talk` prints one JSON line for everything that happens, and takes lines such as `{"set_text":{"file":"src/main.rs","text":"…"}}` for text nobody saved yet. `src/talk.rs` lists them.
