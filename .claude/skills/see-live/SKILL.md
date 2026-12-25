---
name: see-live
description: Ask the app that runs live in this project - whether your last save is in it, its mistakes and panics, what is on its open page, press and type in it, a picture of its window. Use it after each change of a Rust project whose app runs live, in place of a build or a test, and when the person asks what the running app shows or does.
---

# See the app that runs live

While an app runs live ("Run live" in Storvald, or `rinko run`), each save is in
its window within milliseconds. Ask it, in the project's folder:

```sh
"$STORVALD" live status
```

In PowerShell: `& $env:STORVALD live status`. It says that nothing runs live:
check your work as usual, and leave this skill.

## After each change

`live status` tells whether the change is in, each mistake with its file and
line, and where the app panicked. It costs a few words: use it in place of
`cargo check`. Rinko runs some code that rustc refuses, so run `cargo check` once
when you are done.

The app keeps its values, also when a type changed. When it can't, it starts
again, and the next answer says why: what was typed or opened in it is gone.

## Try it

Commands in one pair of quotes, with commas between:

```sh
"$STORVALD" live "press playAgain, wait 0.5, page"
```

- `page`: every box of the open page with its name in the `.gogo` file, its words
  and its place. `page <name>`: one box, and its text in full.
- `press <name>`: by that name or by the words on it. `press 120,300`: a place.
- `at 120,300`: the `.gogo` file and line of the box there, then of those under
  it. `at 120,300 px`: a place in a picture.
- `at ui/menu.gogo:12`: where the boxes of that line are.
- `type <text>`, after a press on a field. Quotes hold a comma:
  `'type "Milk, eggs"'`. `key Enter`, `key Ctrl+S`.
- `wait <seconds>`, for what takes longer than half a second.
- `picture target/look.png`: then read that file. A picture costs 500 to 1,500
  tokens, `page` far fewer: take one for looks alone.
- `start again`: the app forgets all it holds. `stop`: ends a function that does
  not end.

It is the window the person has open. Press nothing that deletes, buys or sends,
and type over nothing of theirs, unless they asked for it.

## Run its tests

```sh
"$STORVALD" live test
```

They are those of the app and of the workspace's packages that it uses, but for the
`compiled` ones: for another package, call it in that one's folder.
`live test parse` runs those with `parse` in their name. The app need not run for
it. The first call builds what the project uses, the next ones build nothing. A
test with much to work out is slower than with `cargo test`; one that runs longer
than a minute counts as failed.
