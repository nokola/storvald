# Rinko

Hot reload for Rust. Save a file, and the program that is running goes on with the new code: same window, same values, no build.

```sh
cargo install rinko
rinko run my-app
```

It needs Rust 1.100 or newer, and nothing of your project: no macro, no line in its `Cargo.toml`. It is in development: whole projects have run live on Windows so far, on Linux and macOS small programs without a window.

The first start builds the crates your project uses, which takes minutes. From the second one on, your program shows at once.

## `rinko run [folder]`

Runs your project, and puts each save into it:

- **Functions and types**: at once.
- **A struct's fields**: each value keeps the fields whose names stay. New ones get `Default::default()`. Without that, or while a thread has such a value, the program starts again.
- **A `static`'s first value**: at once, in place of the value it has.
- **Code that runs once, such as `main` before its loop, a thread's loop or the closure of a `LazyLock`**: at the next start, and Rinko says so. A program without a window starts again by itself.
- **`Cargo.toml`, a `build.rs`**: cargo runs while the program goes on. A package of your own joins it. For another version of a dependency, or other features, the program starts again.
- **C code that your own `build.rs` compiles**: at once. Its `static` values start anew.
- **An `async` function that waits**: goes on with the new code, or with its old code to its end when the change is in what it keeps.
- **A `.gogo` page of a [TurboDot](https://crates.io/crates/turbodot) app**: what was typed, the scroll places and the rows stay in boxes that keep their names.

A save with a mistake waits, and the program runs on as it was. A `match` that leaves a case out runs until that case comes: Rinko names the case and the line. A program that panicked or crashed starts again with your next save. A TurboDot app outlives a panic and an endless loop: fix it, save, and it goes on.

What you changed while the program was off shows a few seconds after it starts. A program without a window starts when its new code is ready, and never runs the old one. The first mistake after a start can take a few seconds to show, too.

When your program ends, `rinko run` ends too, with the same exit code.

## What it can't do

- **It doesn't check borrows**: it runs code that rustc refuses for them, so `cargo check` it too.
- **Inline assembly, lists that a linker makes (`linkme`), and C code of your own package that calls a Rust function by its name**: it can't run them. `rinko run --no-reload` runs such a program as `cargo run` does.
- **Phones**: it runs nothing there.
- **Full speed**: your own packages, those of the workspace and of `path` dependencies, take about twice as long as in a release, and up to ten times in a tight loop. One you rarely change can run at full speed:

  ```toml
  [package.metadata.rinko]
  compiled = ["my-physics"]
  ```

  Your first save in such a crate starts your program again. From then on it is live like the others. Three minutes after your last save there, Rinko compiles it again in the background, for your next start.

  `default-features = false` there leaves your program's default features out while it runs live, and in its tests.
- **It takes 1 to 5 GB of memory** while your program runs.

The other crates are built once for all your projects, in one folder: `rinko --help` says where it is and how large. Rinko deletes what no project used for 30 days, and you can delete the folder at any time. `RINKO_BUILD` names another one; on Windows, give it a short path.

## `rinko build [folder]`

Builds the crates your project uses ahead of the next start: it lets other programs go first, and runs none of your own code.

## `rinko test [folder] [part of a name]`

Runs your tests, and after each save those that reach what changed. `-p my-crate` takes one package's. `--all-live` adds those of the workspace's packages that yours uses, but for the `compiled` ones. `--once` ends after the first round, with the exit code of `cargo test`. `--test-threads 1` runs one test at a time.

- A test that runs longer than a minute counts as failed. In its first round it has three minutes, and a slow one that passed has four times as long as it took.
- A test that reads a file doesn't run again when the file changes, but for `include_str!`.
- It runs no doc tests and no benchmarks: `cargo test --doc` does.

## `rinko ask <words>`

Asks the program that runs live in this folder:

```sh
rinko ask status
rinko ask "press save, wait 0.5, picture target/look.png"
```

`status` tells whether your last save is in, the mistakes and the last panic. A TurboDot app also shows its page as text, takes presses, words and keys, and draws itself into a picture. `rinko` alone lists all the words.

## In your own program

The library runs a project as `rinko run` does, and tells your program what happens:

```rust,no_run
use rinko::session::{self, News, Settings};

fn main() -> Result<(), String> {
    let mut settings = Settings::default();
    settings.options.folder = "my-app".into();
    session::run(settings, None, |news| match news {
        News::Changed { milliseconds, .. } => println!("your change runs after {milliseconds:.1} ms"),
        other => session::show(other),
    })?;
    Ok(())
}
```

A crash of Rinko ends your program too. `rinko run --talk` has a process of its own: read what it says with the crate [`rinko-talk`](https://crates.io/crates/rinko-talk).

## In Storvald

[Storvald](https://github.com/nokola/storvald), an environment to make apps and games with AI, has Rinko inside: open **Run live** and press **Run**. A `.gogo` page changes there as you type. Switch **Hot reload** off for `--no-reload`. In a terminal, `storvald rinko run` is `rinko run`.

## License

MIT or Apache-2.0. Rinko reads Rust with [rust-analyzer](https://github.com/rust-lang/rust-analyzer)'s crates and makes machine code with [Cranelift](https://cranelift.dev).
