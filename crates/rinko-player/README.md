# rinko-player

The part of [Rinko](https://github.com/nokola/storvald/tree/main/crates/rinko) inside a running Rust program: takes the new code of what you save, and puts it in the old one's place while the program runs.

**For your program**: nothing to do. Rinko builds it in when it runs your project live, and a program you ship has none of it.

**For a library with a window**: tell it when a change may go in, so that nothing changes in the middle of a frame. [The crate's docs](https://docs.rs/rinko-player) say what to call and what goes into your `Cargo.toml`. `turbodot` does it behind its feature `live`.
