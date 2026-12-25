# Rinko

Save a Rust file, and the program that is running goes on with the new code: same window, same values, no build.

In Storvald, open **Run live** and press **Run**. In a terminal, `storvald rinko run` does the same as `rinko run` below. For Rinko alone:

```
cargo build --release -p rinko
```

It needs Rust 1.100 or newer. It is in development: whole projects have run live on Windows so far, on Linux and macOS small programs without a window.

## `rinko run [folder]`

Runs your project, and puts each save into it:

- **Functions and types**: at once.
- **A struct's fields**: each value keeps the fields whose names stay. New ones get `Default::default()`. Without that, or while a thread has such a value, the program starts again.
- **A `.gogo` page of a TurboDot program**: what was typed, the scroll places and the rows stay in boxes that keep their names. In Storvald the page changes as you type.
- **A `static`'s first value**: at once, in place of the value it has.
- **Code that runs once, such as `main` before its loop, a thread's loop or the closure of a `LazyLock`**: at the next start, and Rinko says so. A program without a window starts again by itself.
- **`Cargo.toml`, a `build.rs`**: cargo runs while the program goes on. A package of your own joins it. For another version of a dependency, or other features, the program starts again.
- **C code that your own `build.rs` compiles**: at once. Its `static` values start anew.
- **An `async` function that waits**: goes on with the new code, or with its old code to its end when the change is in what it keeps.

From its second start on, a program shows at once as it was, and what you changed since a few seconds later. One without a window that you changed starts when its new code is ready, and never runs the old one. The first mistake after that can take a few seconds to show, too.

A save with a mistake waits, and the program runs on as it was. A `match` that leaves a case out runs until that case comes: Rinko names the case and the line. A TurboDot program also outlives a panic and an endless loop: fix it, save, and it goes on. Another program that panicked or crashed starts again with your next save.

When your program ends, `rinko run` ends too, with the same exit code.

Rinko runs code that rustc refuses for its borrows, so `cargo check` it. It can't run inline assembly, or C code of your own package that calls a Rust function by its name: run such a program with `rinko run --no-reload`, or switch **Hot reload** off in Storvald. It runs nothing on a phone.

Your own packages, those of the workspace and of `path` dependencies, take about twice as long as in a release, and up to ten times in a tight loop. One you rarely change can run at full speed:

```toml
[package.metadata.rinko]
compiled = ["my-physics"]
```

`default-features = false` there leaves your program's default features out while it runs live.

The other crates are built once for all your projects, in one folder: `rinko --help` says where it is and how large. Rinko deletes what no project used for 30 days, and you can delete the folder at any time. `RINKO_BUILD` names another one; on Windows, give it a short path.

## `rinko build [folder]`

The first start builds the crates your project uses, which takes minutes. `rinko build` does that ahead: it lets other programs go first, and runs none of your own code.

## `rinko ask <words>`

Asks the program that `rinko run` or Storvald runs in this folder:

```
rinko ask status
rinko ask "press save, wait 0.5, picture target/look.png"
```

`status` tells whether your last save is in, the mistakes and the last panic. A TurboDot program also shows its page as text, takes presses, words and keys, and draws itself into a picture. `rinko` alone lists all the words.

## `rinko test [folder] [part of a name]`

Runs your tests, and after each save those that reach what changed. `-p my-crate` takes one package's. `--once` ends after the first round, with the exit code of `cargo test`. `--test-threads 1` runs one test at a time.

- A test that runs longer than a minute counts as failed. In its first round it has three minutes, and a slow one that passed has four times as long as it took.
- A test that reads a file doesn't run again when the file changes, but for `include_str!`.
- It runs no doc tests and no benchmarks: `cargo test --doc` does.
