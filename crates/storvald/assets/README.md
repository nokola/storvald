# Assets

`Roboto Regular.ttf` is Google's Roboto, unchanged. Copyright 2011 Google
Inc. Licensed under the Apache License, Version 2.0: see `LICENSE-APACHE`
beside this crate's `Cargo.toml`.

`Roboto Mono Regular.ttf` is Google's Roboto Mono 3.001, unchanged.
Copyright 2015 The Roboto Mono Project Authors. Licensed under the SIL
Open Font License, Version 1.1: see `OFL.txt` beside it. Its letters are
all one width: a skill's code shows in it, so text lined up in columns
stays lined up.

They are the same files as `assets/Fonts/Roboto Regular.ttf` and
`assets/Fonts/Roboto Mono Regular.ttf` at the top of the repository.
The copies are here because `storvald` carries its fonts inside the
program.

`music/Storvald - System Active GOOD.mp3` is Storvald's music, which
plays while the music switch on Home is on. It is kept here only,
not at the top of the repository: nothing outside this crate plays
it. The music is
Nokola's own (the holder of this repository's copyright, as
`LICENSE-MIT` names). Not written down yet: what others may do with
the file, since the crate's license line names the code's licenses
and the fonts' only.

`icons/claude.svg` is Claude's logo, which marks a chat with Claude: its
outline moved onto the icons' grid of 16 units, its shape unchanged. The
logo is Anthropic's, and this repository's licenses do not cover it. The
other icons are Storvald's own.

`claude_anim/` holds the small animations that play under a chat while
Claude works, and `needs-you.svg`, which plays beside what Claude asks.
`manifest.json` beside them lists the words and the length of each;
`src/claude_anims.rs` has them written out, and the program reads no
manifest.

`gogo-errors.md` is gogo's error catalog, the same file as
`docs/gogo-errors.md` at the top of the repository: the preview shows
the entry of an error's code under the error. Here for the same reason
as the fonts; `tests/error_catalog_copy.rs` keeps the two the same.
