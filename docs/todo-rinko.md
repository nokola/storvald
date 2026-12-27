# Rinko — Rust that runs as you save it, in the open app (2026-12-23)

**Why this file exists.** The user, 2026-12-23: "a rust interpreter for the
sake of hot reload speed. It does not have to be exact re: borrow/ownership
etc and do rule checks etc etc, but it has to be fast - instant hot reload,
and relatively quick execution. Goal is to test app in embedded window or
its own windows similar or better experience than html and Javascript", and:
"design for ideal end goal, not intermediate". So this file describes the
finished thing. The order to build it in is one table at the end. Every
point is PROPOSED by Claude until a line says the user decided it.

**How it was produced.** On 2026-12-23, by timing today's loop on the app
template and on Storvald, and by three trial programs: rust-analyzer's
crates loading both projects, a comparison of memory layouts, and one
function run as bytecode, through Cranelift and compiled by rustc. By
reading the docs of `run-rs`, `rusterpret` and `subsecond`. NOT tried: the
bridge (RK5), a swap in a running app (RK6), an app's picture inside
Storvald's window (RK9), any phone. The trials were made outside the
repository and are not kept.

**Sources of truth.** [todo-storvald-masterplan.md](todo-storvald-masterplan.md)
MP14 (a project runs live) and MP15 ("Gogo by example" in a browser);
[todo-updates.md](todo-updates.md) UP10 (the ways to change Rust with no
restart).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:orange'>PENDING</span> (built, waits for what is named) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## Words

- **Live code**: the project's own Rust, run by Rinko.
- **Compiled crates**: everything else the app uses (TurboDot, gogo, `std`,
  `serde_json`), built by rustc once.
- **Player**: the program the app runs in. It holds the compiled crates and
  the window, and takes live code from Rinko.
- **Bridge**: the small functions in the player through which live code and
  compiled code call each other.
- **MIR**: a function as Rust's compilers see it after the types are known:
  plain steps and jumps. rustc and rust-analyzer both make it.
- **Cranelift**: a library that turns such steps into machine code, much
  faster than LLVM does.

## What you get

1. You open a project and press **Run**. The app opens inside Storvald or
   in a window of its own. A button moves it from one to the other.
2. You save a Rust file, or Claude does. The open app changes within two
   frames: same page, same scroll place, same game in progress.
3. You add a button in a `.gogo` file and its code in Rust. Both work at
   once. Today a new handler name needs a build.
4. You add a field to a struct. The values in the running app get it too.
5. You make a mistake. The app goes on with the last good version of that
   function, and the editor marks the line. Everything else you change
   still arrives.
6. Your tests run after each save, with no build. A red one shows beside
   its name.
7. You stop at a line, and see each value beside it.
8. You press **Play again**: the last seconds you played run again, with the
   new code.
9. A release is built by rustc, as today. Rinko is never in it.

Storvald is such a project too: you change Storvald's own Rust in the
Storvald you are working in.

## Where the work is (2026-12-23, the user said "go")

Read this first after a break. `crates/rinko` (reads, makes machine code,
has the command) and `crates/rinko-player` (the half inside the running
program) are in the repository, with their tests: `cargo test` in
`crates/rinko`, with `CARGO_TARGET_DIR` set to `target/rinko`.

Both templates run live in Storvald's pane, end to end, with no hand on the
mouse and no new start (2026-12-23, `crates/storvald/tests/live/templates.rs`,
seven other builds running):

| Edit | App template | Game template |
|---|---|---|
| a function's body | 49 to 277 ms | 10 to 21 ms |
| a line of a `.gogo` page, a new button in it | 214 to 331 ms (its build script runs) | - |
| a new field, with the values kept | 390 ms | 13 to 191 ms |
| a mistake, then its fix | the app runs on | - |
| a panic, then its fix | the picture stays, with a box over it | - |

Storvald runs live in Storvald (2026-12-24, `storvald_itself_…` in the same
file): a chat goes on while the code that sends its messages changes. On a full
PC the picture follows a function's body after 375 to 694 ms, a saved page
after 425 to 584, a page as you type after 90 to 104. All else, a new function
or field, takes 11 to 25 s there: w1's part makes that fast.

A second start shows the program after 0.1 to 0.3 s, with the code of last
time, also when files changed since: Rinko reads the source behind it, then
takes in what changed as it does an edit (2026-12-24, `project/last.rs`).

How busy the PC is decides these. The same edit of a function's body, five
times in a row (evening of 2026-12-23): 18 and 20 ms between other people's
builds, 250 and 590 ms during them, always for one function made anew. So
the numbers above are worth little until they are taken on a quiet PC.

**How fast live code runs** (`crates/rinko/tests/speed/main.rs`). RK18 wants at
most 3 times a release. Since 2026-12-24 Rinko copies small functions into
their callers and keeps fields in registers (`src/shorten`):

| Work | release | live | debug | live to release | before that |
|---|---|---|---|---|---|
| the game's rules, 1,000 stars | 78 µs | 99 µs | 490 µs | 1.3 | 51 |
| 200 bodies that pull each other, by index | 129 µs | 276 µs | 4,945 µs | 2.1 | 246 |
| one step of Life, 128 by 128 | 26 µs | 67 µs | 3,536 µs | 2.6 | 995 |
| a chain of iterators | 79 µs | 17 µs | 822 µs | 0.2 | 34 |
| words into a `HashMap` | 17 µs | 31 µs | 200 µs | 1.9 | 60 |
| sorting 1,000 pairs | 113 µs | 201 µs | 719 µs | 1.8 | 21 |
| `write!` of numbers | 60 µs | 69 µs | 180 µs | 1.2 | 12 |
| `Box<dyn Shape>` | 55 µs | 74 µs | 94 µs | 1.3 | 9 |

Life came from 4.1 to 2.6 on 2026-12-24: the body of a small loop is written
out four times behind one question, "four turns left and all indexes inside?",
so the checks inside go; the turns that are left keep theirs. The optimizer
also works out a sum once and leaves out a check that can't fail. It costs little: a first round of `gogo-ui`'s
tests takes 1.15 times the processor time it takes without it, 37 s in place
of 80 on a quiet moment.

1,000 random edits of one running program (`tests/live/many.rs`, seed 2): no
new start, no wrong answer. Its memory grew from 23 to 26 MiB over the last
500, Rinko's from 509 to 516.

A start of the app template with its crates built (release Rinko, PC at
100 %): 20 s, of which cargo 2 s, build scripts 3 s, reading 1.5 s, all
names and trait implementations of 287 crates 12 s, machine code of 1,869
functions 0.4 s. So machine code kept on disk (RK4) would save nothing; the
names would. Since a panic drops what it passes (`143a1fd0`) a start makes
12,923 pieces in place of 1,869. 11,135 of them hang on one line of TurboDot,
which holds the whole `Program` while live code can panic: being fixed. Before all cores did the names it took 40 to 62 s. A new
function in a file makes 607 functions anew in 50 to 100 ms.

Rinko runs a project live on Linux and on a Mac too, and is in the
pre-release for all three (GitHub's `rinko.yml`, 2026-12-24: a save, new code,
the value kept, a second start at once). Its own tests pass on GitHub's
Windows and Linux; no Mac was free for them yet.

rustc's own programs: 2,494 of the 2,537 that build here pass (2026-12-23,
evening). 29 are refused (most need `asm!`), 11 print something else, 2 crash
(an array larger than its thread's stack; what is left of an array in an
`async` block), 1 never ends (28 enums in one another).

`tests/same_as_rustc/programs/everyday.rs`, 100 lines of the `std` that apps use:
all as with rustc.

Live looks the same as built, pixel by pixel: the app template, the game
template (two whole games), each page of the tour (116 pictures) and the
notes (37).

Written side by side, each in a copy of the repository under
`target/w<n>/repo`, and joined here by hand when its checks pass:

| Copy | Part | State |
|---|---|---|
| w1 | `crates/rinko/src/build`: a function's steps | joined, with `async`, the values a panic drops, a moved value that is used again, and rust-analyzer's `ra_ap_hir_ty` with two fixes (`crates/rinko/vendor/README.md`); an edit makes again only what it reaches; next: the same for a page's text, a parameter, a `use` |
| w2 | `crates/rinko/src/code`: machine code; `rinko-check` runs rustc's own programs | joined, with the optimizer (`src/shorten`), held against rustc by random programs too (`tests/random`); a step takes 128 bytes in place of 256 and each body is built once; next: functions that call each other in a circle get the same code each time, then the last of the eight speed tests |
| w3 | the player and its build | joined, with the check of memory layouts at each start, the start with the code of last time and one build folder for all projects; the folder clears itself of what nobody used for 30 days; a second start reads only the crates that matter; next: where the time of a first and a second start goes |
| w4 | TurboDot's feature `live` | joined, with pages as you type, a page that keeps its texts and scroll places, new pictures and fonts, and the event loop's `Hooks` live (Storvald has its own); Storvald itself live in Storvald, with its chats and terminals; next: its first chat without a wait, **Start again** that keeps its programs |
| w5 | `turbodot::inside`: a program's picture in another's window; RK21 | joined, Rinko is in the releases for Windows, Linux and macOS; `rinko-player` has its own version, 0.1; statics inside generic functions (`tracing`) run; next: Rinko's own tests on a Mac, once one is free |
| w6 | `project/convert`: values stay when a struct changes (RK6) | joined, and `rinko test` (RK10): Storvald's own tests run in it; next: all of them once more with the optimizer, and the time from a save to a test's answer |
| w7 | Storvald's **Run live** (RK9), Claude's commands (RK11) | joined, and a person's day with it (`storvald/tests/live/day.rs`): new, renamed and deleted files, another branch, a changed `Cargo.toml` or `build.rs` while the program goes on, a broken page with its file and line; Claude gets the skill `see-live` only in a project that can run live |

After them: the templates live end to end (RK18), a program's pages as you
type, values beside the line, **Play again** (RK10).

More numbers, measured before the start: rust-analyzer types about 40,000
functions of `std`, TurboDot, gogo and serde in 3.1 s and fails in 65.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| RK1: The numbers behind this design | P1 | <span style='color:lightgreen'>DONE</span> | MEASURED | - |
| RK2: Which way to build it | P1 | <span style='color:deepskyblue'>DECIDED</span> way A | DESIGN | One changed line takes 4.8 s to reach the app template's window, and 8 s or more in Storvald |
| RK3: rust-analyzer reads the code | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | As RK2 |
| RK4: Cranelift runs it, on real memory | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | A game too slow to judge while it runs live |
| RK29: A press on **Run live** opens the tab, and **Run** starts the app | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | A look at the tab starts a program nobody asked for |
| RK28: Start without hot reload | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | An app Rinko can't run doesn't run in Storvald at all |
| RK27: `rinko` is on crates.io, for others to use | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | Nobody else can use it |
| RK26: The live run has its line in the tree, and builds from the opening on | P1 | <span style='color:orange'>PENDING</span> - a try of the build at the opening with a real project | DESIGN | Minutes of waiting after the press, and a tab the tree doesn't know |
| RK25: Rinko is a part of storvald.exe | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | A download at the first **Run live**, and two programs that have to fit each other |
| RK5: The player and the bridge | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | Live code that can't call TurboDot shows nothing |
| RK6: The swap keeps the app's state | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | Each change sends you back to the first page |
| RK7: Mistakes | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | One typo stops the whole loop, as it does with cargo |
| RK8: Pages and Rust change together | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | A new button does nothing until a build |
| RK9: Inside Storvald, or in its own window | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | You switch windows for each look |
| RK10: Tests, values beside the line, Play again | P2 | <span style='color:red'>TODO</span>, values and Play again | DESIGN | You write `log::info!`, build, and play back to the same place |
| RK11: What Claude gets | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | Claude waits for cargo too |
| RK16: A change runs at the save, or as you type | P2 | <span style='color:deepskyblue'>DECIDED</span> Rust at the save | DESIGN | Half a line of Rust runs before you finish it |
| RK12: Phones and the browser | P3 | <span style='color:orange'>LATER</span> | DESIGN | A phone needs a build and an install for each change |
| RK13: What it does not do | P2 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | - |
| RK14: What could still sink it | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | We learn it late |
| RK15: The order to build it in | P1 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | - |
| RK17: Rinko is a crate for any Rust project | P1 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | Rinko works for TurboDot apps alone |
| RK18: Built and tested with nobody there | P1 | <span style='color:orange'>PENDING</span> - one timing on a quiet PC | DESIGN | It stops at the first question |
| RK19: Decisions made while the user was away | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | A choice nobody looked at |
| RK20: What gpui does, and what Rinko takes from it | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | A loop that never ends freezes the app until you start it again |
| RK24: The first start of a project takes minutes | P2 | <span style='color:orange'>LATER</span> | DESIGN | "Starting…" for 10 minutes and more on a PC that has built nothing yet |
| RK32: Storvald good enough to work in all day | P1 | <span style='color:orange'>PENDING</span> - the user's day in it | DESIGN | The user works in VS Code |
| RK33: The long checks run on GitHub once a week | P2 | <span style='color:orange'>PENDING</span> - the first run by its schedule | DESIGN | A new Rust or a change of ours breaks other people's crates, and nobody looks |
| RK34: On a Mac, a crate that went live was not compiled again | P2 | <span style='color:red'>TODO</span> | SUSPECT | The next **Run** starts with that crate live: changes are taken later, and it runs slower |
| RK31: More of other people's tests in Rinko, and quicker runs of ours | P2 | <span style='color:red'>TODO</span>, item 3: other people's tests | DESIGN | Code that Rinko runs wrong or not at all shows first in a person's app |
| RK30: A first start that compiles nothing | P2 | <span style='color:orange'>LATER</span> | DESIGN | The first start on a PC takes 10 minutes and more, and needs a full Rust with its linker |
| RK23: What a person's day with **Run live** still shows | P2 | <span style='color:red'>TODO</span>, items 7, 8 and 12 | DESIGN | A new picture stays an empty box, the **Live** tab is gone after Storvald opens again |
| RK21: Rinko on other people's PCs | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | **Run live** is there only for who built Rinko from its sources |
| RK22: Easy to read for who comes new | P2 | <span style='color:lightgreen'>DONE</span> | CODE | - (each fix takes longer: the same step is written in several places) |

## P1 — the design

- P1 · <span style='color:lightgreen'>DONE</span> · **RK1: The numbers behind this design.**
  A PC with 16 threads, Windows, rustc 1.100.1, 2026-12-23.

  Today, after one changed line:

  | | App template (about 200 lines) | Storvald (27,000 lines) |
  |---|---|---|
  | `cargo build`, debug | 4.8 s | not timed today; 8 s in UP5 |
  | `cargo check` | 1.5 s | 2.6 s |
  | cargo alone, nothing changed | 0.9 s | 1.1 s |
  | rustc understanding the code | 0.28 s | about 1.5 s |

  So most of the wait is cargo, LLVM and the linker, not Rust.

  rust-analyzer's crates (0.0.373), after a changed line:

  | | App template | Storvald |
  |---|---|---|
  | The changed function's MIR | 1.2 to 2.8 ms | 10 ms |
  | Every function's MIR brought up to date | 1.7 to 3.8 ms | 47 to 58 ms |
  | Functions it could make MIR of | 33 of 33 | 1,486 of 1,486 |
  | First load of the project | 10 s | 12 s, and 2 s for every function's MIR |
  | Memory after it | 1.3 to 1.8 GB, 2.8 GB for a moment | not measured |

  The first load on one thread: 25 s. Most of it is crates the app never
  names itself, such as `windows`.

  The same function run three ways (a loop over 1,000 falling stars; and
  Fibonacci, which is nothing but calls):

  | | A star | A call | To prepare a function |
  |---|---|---|---|
  | Compiled by rustc, release | 1.06 ns | 1.12 ns | seconds |
  | Cranelift, best code | 1.25 ns | 1.24 ns | 0.17 ms |
  | Cranelift, fastest to make | 2.7 ns | 1.6 ns | 0.07 ms |
  | JavaScript in Node 26 | 1.47 ns | 2.17 ns | - |
  | Bytecode in a loop, the usual interpreter | 20.7 ns | 8.4 ns | about 0 |
  | JavaScript with machine code off | 79 ns | 25 ns | - |

  Memory: 356 types are in both rustc's list and rust-analyzer's (TurboDot,
  `std`, winit, the text engine). Size, alignment and the place of each
  field were equal in all 356.

  rust-analyzer's own way of running code is no use here: 1 of 13 small
  tests ran to its end (missing `Rc`, sorting, `HashMap`, derived traits),
  and that one took 1.3 s for 30 seconds of the star game.

- P1 · <span style='color:deepskyblue'>DECIDED</span> · **RK2: Which way to build it.**

  | | A. rust-analyzer reads, Cranelift runs | B. rustc reads, Cranelift runs | C. All our own | D. Faster rustc builds |
  |---|---|---|---|---|
  | How | Its crates give types and MIR; we make machine code | rustc as a library gives MIR; the rest as in A | Our parser, our types, our own values | Cranelift inside rustc, and `subsecond` to patch the running program |
  | Save to screen (added up from RK1, no whole loop was run) | 10 to 30 ms, most of it waiting for the next frame | 0.3 s in a small app, 1.5 s in Storvald | about as A | about 1 s (UP10) |
  | A run takes, against release | 1.1 to 2.6 times as long | same | 7 to 20 times as long, or more | from the same to debug's |
  | How much of Rust | MIR for all of Storvald today; gaps: RK13 | all | what we write; each new thing is a gap | all |
  | With a mistake in one function | the rest runs on | nothing runs | the rest runs on | nothing runs |
  | A changed struct | kept (RK6) | kept (RK6) | kept | not supported by `subsecond` |
  | Also gives Storvald | names, types, errors and "Go to definition" while you type Rust | - | - | - |
  | What it costs | 1 to 2 GB of memory; its crates change every week, so we pin a version | a nightly compiler with its `rustc-dev` part on each user's PC | the longest to build, and never finished | Cranelift inside rustc needs nightly; `subsecond` patches one crate, through Dioxus' own tool |
  | Who did it | nobody that I found | `rusterpret`: a web server's pages, no Windows, no threads | `run-rs`: scripts, not apps | Dioxus |

  Proposed: **A**. It is the only one that is both instant and close to
  Rust, and the two things that could have ruled it out were measured
  today: it makes MIR of every function in Storvald, and its memory layouts
  are rustc's. Whether that MIR is always right is RK14's first point.

  B stays the way out. Everything after the MIR is the same in both, so the
  part that reads the code sits behind one interface. If rust-analyzer is
  wrong too often, rustc takes its place and we lose speed, not the work.
  DESIGN, confidence high on A over C and D, medium on A over B until RK14's
  first two points are tried.
  - DECIDED 2026-12-23 (the user): "start with your proposal". Way A.
  - Confirmed 2026-12-24 (the user: "sounds good"), after Rust 1.101 broke most
    programs: rust-analyzer stays, and a new Rust now and then takes a small
    fix. rustc's own code would always match its `std`, and is far slower to
    redo one function.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK3: rust-analyzer reads the code.**
  - It stays loaded while the project is open, so the 10 s are paid once,
    behind. The app does not wait for them: it opens with the machine code
    kept from last time. A change you make in those seconds shows when
    they are over.
  - It loads only what live code can name: the public side of the crates in
    `Cargo.toml`, not `windows` or the inside of wgpu. Aim: 2 s and under
    500 MB. Not tried.
  - It runs in a program of its own, `rinko`. A crash or its memory never
    touches Storvald, and `storvald.exe` stays small and quick to start:
    the trial with these crates is 18 MB. Storvald fetches it when a
    project first runs live, and updates it with itself.
  - Storvald's editor asks the same program for names to complete, types,
    errors while you type and "Go to definition".
    - LATER: running live needs none of it.
  - Measured 2026-12-23 with the PC at 100 %: the second start of an empty
    project takes 17 to 22 s, before anything shows. To do (w3): keep the
    last code with what it was made of, start with it when nothing differs,
    and read the source behind it.
  - SHIPPED (2026-12-24): a second start reads only the crates the program
    goes by (`project/needed.rs`), the first edit has the others read beside
    it, and they join in a quiet moment or when an edit needs them. A program
    that differs in any byte from the last one has all of them read. App
    template: 95 of 287 crates, 13.8 s of processor time in place of 37, 1.0
    GB in place of 2.5. Storvald: 25 s in place of 45, 3.2 GB in place of
    4.0. The price: the first mistake of a session takes up to 11 s on a full
    PC, while the pane says what it waits for; every later one ms.
  - It expands macros itself, and runs derives such as `serde`'s as rustc
    would. For `#[derive(Clone, Debug, PartialEq)]` and the like it knows
    the types but gives no MIR: Rinko writes those functions.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK4: Cranelift runs it, on real memory.**
  - Rinko turns MIR into its own plain steps, with one copy of a generic
    function for each type it is used with, as rustc does. Cranelift makes
    machine code of them.
  - A struct lies in memory exactly as rustc lays it out. So
    `&mut Host<AppState>` or a `Vec<String>` goes from compiled code to live
    code and back as it is, with nothing to convert.
  - Each live function is called through a slot. A swap writes one address.
  - Twice for each function: first the fastest code to make (0.07 ms), so a
    save shows at once. Then, behind, the best code (0.17 ms), with small
    functions copied into their callers. Without that second step long
    `iter().map().filter()` chains would be as slow as in a debug build.
  - Machine code is kept on disk by what it was made from. The second start
    of a project makes almost none.
  - A panic does not end the app: the call returns up to TurboDot, which
    keeps the last picture and shows where it happened (RK7).
  - Every loop can be stopped. A page that hangs is ended with **Stop**, and
    says which line it was in.
  - Array bounds and number overflow are checked as in a debug build.
  - To do, for the 30 ms of RK18: an edit outside a function's body (a new
    function, a field) makes all live functions again, 607 in the app
    template: 50 to 100 ms on a busy PC. More than half of it is their steps.
    Made as a query of rust-analyzer's own database, as the layouts are, only
    the steps whose types or names changed are made again. Measure on a quiet
    PC first.
  - SHIPPED (2026-12-24): each piece knows the functions, types and values it
    is made of (`project/{reach,redo,round,bodies}.rs`). In Storvald, 14,664
    pieces, on a full PC, before and now: a new function 15.9 s and 0.14 s, a
    constant 11.5 and 0.15, a doc comment 13.1 and 0.18, two fields that
    change places 18.1 and 1.0. Check: random edits, each held against a
    fresh start (`project/reach/tests.rs`).
  - To do (w1): a page's text, an edit in a function with a `const` in it, a
    new parameter and a new `use` still make everything again, 15 to 19 s in
    Storvald.
    - Tried in w1's copy (2026-12-24): a page's text 0.6 s, a new box in a page
      2.5 s, a parameter 0.35 s, a `use` 0.13 s. Two of its random edits still
      end other than a fresh start; not joined before that is understood.
    - With it each page gets a file of its own in `OUT_DIR/turbodot_pages/`,
      which `turbodot_pages.rs` includes: rust-analyzer reads one page again,
      not 1.25 MB.
  - To do (w7): the build script at a page's save, 0.7 to 2.5 s in Storvald,
    0.12 to 0.6 s in the app template. Is it built with optimization, and does
    it make all pages again for one?
  - SHIPPED: the points marked "To do" above. In Storvald a new parameter shows after
    0.3 s, a saved page after 0.3 s, a new handler in it after 0.6 to 1.0 s (RK32).
    The time on a quiet PC is RK18's, code kept for a second start is RK24's point 4.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK5: The player and the bridge.**
  The hard part of the whole design: rustc promises nothing about how one
  Rust function calls another, so machine code of ours can't call compiled
  Rust directly.

  | A call from | to | goes |
  |---|---|---|
  | live code | live code | through its slot |
  | live code | generic code of a compiled crate (`Vec<Star>::push`, `with_page`) | Rinko makes it from that crate's source, for your type |
  | live code | any other function of a compiled crate (`host.ui.set_text`) | through the bridge |
  | live code | the operating system (`extern "C"`) | directly |
  | TurboDot | live code (`Page::handle`, `App::frame`) | through one page and one app type of TurboDot's own, that pass each call on |
  | a compiled crate | a live closure or trait object | through the bridge |

  - The player is built by cargo once for each `Cargo.toml`: the compiled
    crates, and a crate Rinko writes: one small `extern "C"` function for
    each public function of the crates the project names. When only your
    code changes, cargo never runs.
  - That crate also lists the size and field places of each type that
    crosses. Rinko compares them with its own at the start. Where they
    differ, rustc's count.
  - A compiled crate's own statics (a cache, a counter) must exist once.
    Rinko finds the player's copy by name in its symbols.
  - TurboDot's `Host<'_, AppState>` needs no second engine: `AppState` is
    behind a reference there, so its size does not matter to TurboDot.
  - A crate of yours that you change often is live too: every crate of the
    workspace, and each `path` dependency. One you want at full speed is
    compiled, with a line in `Cargo.toml`.
  - SHIPPED (2026-12-23), without a bridge (decision 3): live code calls
    compiled code the way rustc does. `rinko-player` runs the program, on
    Windows, Linux and macOS.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK6: The swap keeps the app's state.**
  - It happens between two frames, when no live code runs on the window's
    thread. TurboDot has the control then, always.
  - Rinko knows the type of each value in the app's state and in each open
    page. When a struct changed, it makes each value anew, field by field,
    by name. A new field gets its `Default`. A field that is gone is
    dropped.
  - Where there is no `Default` to take, that page alone is made again.
  - When code that `Page::show` uses changed, TurboDot calls `show` again,
    so what it writes into the page is new too.
  - What only runs at the start (`main`, the window's options) can't change
    live. Storvald then shows **Restart**, which takes 0.1 s.
  - A thread goes on with the code it began with. When a type it shares
    changed, the app restarts with its state kept.

  How a changed struct keeps its values (decided 2026-12-23):
  - Rinko writes Rust source for it, and makes it like any other live code:
    a copy of the old struct in a hidden module beside the new one, and
    ```rust
    fn convert(old: old::Game) -> Game {
        Game { score: old.score, enemies: old.enemies.into_iter().map(convert_enemy).collect(), lives: Default::default() }
    }
    ```
    So moves, drops and types are right by the same rules as everywhere, and
    there is no second way to read memory.
  - It covers fields that are structs, enums, tuples, arrays, `Option`, `Box`,
    `Vec`, `VecDeque`, maps, sets, `Cell`, `RefCell`, `Mutex`, `Rc`, `Arc` of
    a changed type. Anything else with a changed type in it (`Box<dyn …>`, a
    struct with type parameters): the program starts again, and Rinko says
    which field was the reason.
  - The program puts the new values in place. TurboDot has one function for
    it, `turbodot::live::convert(name, convert)`: any other library with a
    window can have the same, named in its `Cargo.toml`
    (`[package.metadata.rinko]`).
  - A closure's name holds what it captures. So a boxed closure from before
    the edit keeps its old code, when an edit changed what it captures.
  - A future that waits and keeps a changed value can't be converted: nobody
    can reach what is inside of it. The program starts again.
  - Built 2026-12-23: in the game template a field in `Game` took 88 to 100
    ms, one in `Kept` 172 to 251 ms, with no new start (PC under load).
  - Other than above: where there is no `Default` to take, or a thread holds
    a value of the changed type, the program starts again, and says why.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK7: Mistakes.**
  - *Does not compile*: that function keeps its last good version. A new one
    that never compiled panics when it is called, and says why.
  - *Moved and used again*: Rinko checks this itself. It is the one slip
    that would crash, and the check is one walk through the function.
  - *Borrow errors*: Rinko runs the code anyway. rustc checks each save
    behind (1.5 to 2.6 s today) and Storvald then marks the line. So you
    see the change first and the objection after.
    - DECIDED 2026-12-23: no check by rustc. The user: "do we even need
      this? since whoever is writing the code will run the checks etc
      anyway". We don't: rust-analyzer already marks what does not
      compile, a save stays free of cargo's work, and Claude, the tests on
      GitHub and a release all run rustc. The check for a value that was
      moved and used again stays: that one crashes.
    - 2026-12-23: that check is not built yet. `take(name)` and then
      `println!("{name}")` runs, and reads freed memory. w1's next.
    - SHIPPED (2026-12-23, `build/uses.rs`): "`name` was moved on line 7, and
      is used again", for the project's own functions, at 0.01 ms each. Also a
      value moved out from behind a reference, a `let` that not every way
      sets, and a move in a loop. No false one in 49,800 functions of `std`,
      TurboDot and gogo and in rustc's 2,537 programs. Checks:
      `tests/build/uses.rs`, `tests/live/edits.rs`.
    - Still there: a borrow that outlives its value (`let r = &name;
      drop(name); r.len()`) reads freed memory. To find it takes rustc's whole
      borrow analysis.
  - *Panic*: the page shows the message, the line and the calls that led
    there. Save a fix and it goes on.
    - Works 2026-12-23. The box names every call with its whole path and
      type: too much to read. w4 makes it short.
  - *Crash*: only the player ends. It starts again on the same page.
  - *Rinko itself can't run something*: it names the line and offers
    **Build instead**, today's way. It never runs it wrong in silence.
    - Built without **Build instead**: **Run** stands beside **Run live**.
  - *A `match` that leaves a case out* runs, and panics when that case comes.
    rust-analyzer has the check (`MissingMatchArms` in its crate `hir-ide`):
    to do, it marks the line. The change runs all the same: a new button in
    a page would wait for its Rust otherwise (RK8). So a mistake gets one more
    kind, "runs, but": "no code for `Handler::Saved` yet".
    - SHIPPED (2026-12-24, `build/gaps.rs`): RK23, item 4.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK8: Pages and Rust change together.**
  Rinko calls gogo's compiler itself, on the text in the editor, and hands
  its result (`NAMES`, `Handler`, the page) to rust-analyzer in place of
  the build script's file. A new `on:press=` is a new `Handler` a moment
  later. A `match` that lacks it still compiles: that one press says "no
  code for `Handler::Saved` yet", with a button that writes the arm.
  - Built 2026-12-23 in a simpler way: at a save the project's own build
    script runs (120 ms) and Rinko takes in what it wrote. A new button, its
    `Handler` and its code come live in both templates.
  - While you type (w4, Claude's design 2026-12-23): Storvald sends the
    page's unsaved text through Rinko straight to TurboDot, which swaps the
    page as hot reload does, in about 1 ms. No build script and no Rust. Text
    that does not compile leaves the last good page. A new handler works from
    the save on.
  - SHIPPED (2026-12-24): as you type, and after a save the page keeps what was
    typed in it, its scroll places, the field with the keyboard, the picked tab
    and its rows, by the names of its nodes. New pictures and fonts come with
    it. Checks: `turbodot/src/live/tests/`, `gogo-ui/tests/kept_numbers.rs`,
    `rinko/tests/live/texts.rs`, `storvald/tests/live/templates.rs`.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK9: Inside Storvald, or in its own window.**
  Always a program of its own, the player. So a hang or crash of the app
  never takes Storvald along, and moving it between the two places keeps
  the app running.

  | Inside Storvald by | You get | It can't |
  |---|---|---|
  | a picture the two programs share on the graphics card (proposed) | the app as one of Storvald's boxes: phone and tablet sizes, zoom, a menu over it, the Pick tool on it | needs a piece of code for each system: Windows, Mac, Linux |
  | the player's window placed into Storvald's | less to build | nothing of Storvald's can be drawn over it; no zoom; not on every Linux |
  | the app run by Storvald's own TurboDot | nothing to share | a crash takes Storvald along; other crate versions than the app's |

  Storvald sends it the mouse, the keys and the size. The preview's sizes
  (Fill, Phone, Tablet) and Pick work on the running app: a click on a box
  opens its line, in the page or in the Rust that filled it.

  How it looks in Storvald (Claude's design, 2026-12-23, the user looks at it
  after):
  - **Run live** stands beside **Run** in a project that is a Rust program.
    It opens a pane with the tab "Live", one for each project.
  - The pane's tools: Fill, Phone, Tablet, Portrait, Landscape, as over a
    page's preview; "Own window" (then "Bring back"); "Start again"; "Stop";
    "Output" for what the program prints. At their right, what happens now:
    "Building the crates your app uses…", "App is running", "App updated in
    12 ms".
  - Under the tools, each mistake with its file and line, a link that opens
    it there. "App keeps running with the old code until you fix this." when a
    change waits.
  - The app is in the rest of the pane. It has the keyboard after a press on
    it. A program with no window shows its output there.
  - Storvald runs `rinko run --talk <folder>` for it and reads its lines
    (`crates/rinko-talk/src/run.rs`, and `test.rs` for tests).
  - SHIPPED (2026-12-23), but **Pick**: a click on a box of the running app
    does not open its line yet.
  - **Pick** on the running app (Claude's design, 2026-12-24):
    - `rinko ask` gets one more word, `at <x>,<y>`. TurboDot answers with the
      box there: `ui/home_page.gogo:12 Button newGame 48,253 264x52`, and
      the line that places it when it is part of a widget. Claude can use it
      too: "what is this?" about a place in a picture.
    - The **Live** pane gets the tool **Pick**, which looks and works as in a
      page's preview: also on while Ctrl is held; the box under the mouse is
      outlined, a click opens its line beside the app, a second click there
      picks the box under it. While it is on, the app gets no mouse.
    - One question at a time: the newest place waits, those between are
      dropped. A press costs the app nothing while Pick is off.
    - A program that can't answer (no TurboDot) has no such tool.
    - The outlines are drawn by Storvald over the picture, with the preview's
      own code for them (`preview_page.rs`, `MarkLook`).

- P1 · <span style='color:lightgreen'>DONE</span> · **RK14: What could still sink it.**
  Each gets its own short trial before anything is built on it.

  | Not known | Trial | If it fails |
  |---|---|---|
  | Whether rust-analyzer's MIR is right, not only there | the run-and-compare tests of rustc's own suite, a few thousand small programs, in Rinko and in rustc | way B |
  | Whether types lie in memory as THIS rustc lays them. Rinko carries the rules of rustc 1.100.1; an older copy had the bits of an empty `Option` wrong (a crash, found 2026-12-23) | the player's build writes size, places and bits of about 100 types, as rustc made them; Rinko works out the same and compares at each start | says "Rinko doesn't know this Rust yet", with the versions, and runs nothing |
  | What `std`'s generic code costs the first time | the 13 tests of RK1 prepared cold: rust-analyzer needed 4 to 140 ms each | make the common ones when Rinko is built |
  | Whether statics can be found by name in a Windows program | one static of `std`, one of TurboDot | the bridge gives their addresses, for the crates we own |
  | Whether rust-analyzer's answers stay right after an edit. FOUND 2026-12-23: not all. Its trait solver keeps answers for a whole thread, and a query that takes one of them does not know what it was made from. After `type Out = u8` became `[u64; 4]`, one function still gave one byte to another that writes 32 | `tests/live/edits.rs`, `every_function_knows_of_another_associated_type` | A copy of `ra_ap_hir_ty` in the repository with that fixed (w1, being joined); until then Rinko empties that memory before each of its own questions |
  | Each new Rust, every six weeks: `std` and rustc change what only they know of each other. 1.101 (2026-12-24) renamed `abort`, gave `#[derive(Debug)]` other helpers, moved `Rc` and `Arc`, and works out the number of a `&` type in another way: most programs did not run. All fixed the same day | Rinko's tests with beta on GitHub. 1.102 lays out a type in another way: the check at the start says so (w3 looks which) | says that it doesn't know this Rust yet; **Run** goes on working |
  | How small the load gets (RK3) | leave out the crates no public signature names | keep it loaded between projects |
  | Sharing a picture between two programs through wgpu | two empty windows, on Windows first | the player's window placed into Storvald's |
  - DONE: each trial was made, and none sank it. A new Rust can still break something
    every six weeks. `rinko.yml` runs Rinko's tests with the beta for that, green
    2026-12-26 with 1.102.

- P1 · <span style='color:deepskyblue'>DECIDED</span> · **RK15: The order to build it in.**
  Each part is a piece of the finished design; none is thrown away later.

  | Part | Done when | Can run beside | State |
  |---|---|---|---|
  | 1. Read and run: MIR to machine code (RK3, RK4), with RK14's first two trials | rustc's run-and-compare tests give the same output in both | - | done: 2,498 of 2,537 |
  | 2. The player and the bridge (RK5) | the app and the game template open live | 3, 4 | done |
  | 3. The swap (RK6, RK8) | a field, a button and its code added in the running game, with the score kept | 2, 4 | done |
  | 4. In Storvald (RK7, RK9) | the game plays inside Storvald | 2, 3 | done |
  | 5. Storvald runs live | its own tests pass in Rinko; a change to Storvald shows in Storvald | - | done, 2026-12-24 |
  | 6. Tests, values, Play again, Claude (RK10, RK11) | each as described | 5 | tests and Claude done; values and Play again to do |
  | 7. Phones and the browser (RK12) | | | later |

  Part 1 comes alone because it fixes what the others build on: the plain
  steps, and how a function is called. After it, 2, 3 and 4 fit three
  sessions at once.

  Two new crates: `crates/rinko` (reads and runs), and `crates/rinko-player`
  (the bridge's writer, the swap). TurboDot gets a feature `live`: the page
  and app that pass calls on.
  - Parts 1 to 5 are done. What is left of 6 is RK10, and 7 is RK12.

- P1 · <span style='color:deepskyblue'>DECIDED</span> · **RK17: Rinko is a crate for any Rust project.**
  The user: "implement Rinko as separate crate, reusable", with the goals
  "easy to write/read/understand/maintain, high performance".
  - `crates/rinko` names nothing of TurboDot, gogo or Storvald. It takes a
    project's folder, and texts that stand in for files: what an editor
    has unsaved, what a build script would write. gogo's pages (RK8) reach
    it that way.
    ```rust
    let mut project = rinko::Project::open(folder)?;
    project.set_text(file, text);     // the editor's, or a generated one
    let change = project.update();    // new code, and what did not compile
    player.apply(change);
    ```
  - `crates/rinko-player` is the small half inside the running program: it
    takes the new code and swaps it. What TurboDot adds is in TurboDot,
    behind its feature `live`.
  - It has a command too: `rinko run`, `rinko test`. A plain console program
    runs live with it, which is also the test that it needs no TurboDot.
  - The heavy half is a workspace of its own with its own `Cargo.lock`, so
    the rest of this repository builds and tests as fast as today, and a
    new rust-analyzer changes one file.

- P1 · <span style='color:orange'>PENDING</span> - one timing on a quiet PC · **RK18: Built and tested with nobody there.**
  The user: "I'd like this done and tested end-to-end without my
  intervention ideally. keep decisions in tracker for when I return to
  review them".

  It counts as working when all of this passes, with no hand on the mouse.
  The player takes input as calls and draws into a picture, as TurboDot's
  tests do.

  | Check | Passes when | State, 2026-12-24 |
  |---|---|---|
  | rustc's own run-and-compare programs | each prints in Rinko what it prints when rustc builds it, or is on a list of what Rinko refuses, with the reason | 2,499 of 2,537, the same with Rust 1.101 |
  | The app template, the game template and the examples, live | each picture equals the compiled one, pixel by pixel | passes |
  | A row of edits in the running game: a text, a rule, a new field, a new button with its code, a mistake and its fix, a panic, an endless loop | the score is kept, and the picture is what a build of the same source shows | passes |
  | Save to new picture, timed | 30 ms in the templates, 50 ms in Storvald | 20 ms for a body between two builds, 90 to 700 ms on a full PC; to take on a quiet one |
  | The game's rules, timed | at most 3 times a release | passes: 1.3; all eight under 3, Life 2.6 |
  | 1,000 edits in a row, picked at random | no crash, and memory stops growing | passes |
  | Storvald's own tests, in Rinko | same results as with `cargo test` | 496 of 500, the others fail by chance on a full PC |

  What to do with no one to ask:
  - A trial of RK14 fails: take its "If it fails" column.
  - Any other choice: take what is easier to read and maintain, unless it
    is slower where a person feels it. Write it into RK19 at once.
  - A part goes in when its checks pass. Storvald keeps today's **Run** as
    it is; **Run live** comes beside it once the game template passes.
  - Nothing is published on crates.io.

  Left for the user: how it feels by hand, and how **Run live** looks.

  - Proposed 2026-12-25, after the user's "are we good enough with the current
    hot reload speed? what is the tradeoff for 50ms, if any?": yes, stop here.
    The app templates take 39 to 68 ms on a full PC, Storvald 54 to 142 ms in
    Rinko. To always stay under 50 ms in a program as large as Storvald, Rinko
    must remember more between two changes and make less again: more memory, and
    more rules about what a change reaches. A rule that misses something leaves
    old code running without a word. One last measurement on a quiet PC stays to
    do.
  - The user, 2026-12-25: "are there some things we could simplify for minor
    regression in speed potentially?" Claude's guess from the code, nothing timed:
    three parts are there for speed alone, 5,700 of 51,600 lines. Loops written
    out and known ranges of numbers (`shorten/loops`, `shorten/ranges`, 1,650):
    without them code that goes by index takes about 4 times a release in place
    of 2.6. Crates left out (`left_out`, `needed`, `behind`, `imports`, 840):
    without them 2.5 GB in place of 1.0 for an app that only runs. What a rare
    edit reaches (`change`, `reach`, 3,240): without the rare rules such an edit
    makes everything again, 0.1 s in a small app and many seconds in Storvald.
    Proposed: take nothing out, and add no more of the first and the third.
    DECIDED (the user, the same day): "sounds good".
  - 2026-12-26: Storvald's own tests all pass in Rinko (523 of 523, RK32), and Life
    takes 2.6 times a release. Left: from a save to the new picture, on a quiet PC.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK19: Decisions made while the user was away.**

  Shown to the user 2026-12-25 before the night, 23 of them that a person
  notices, to change by number; the rest count as fine if nothing comes back.
  Named first, as the closest calls: another first value of a `static` replaces
  the one it has (RK23.45), an edit of `main` offers **Run again** (RK23.30), a
  test of more than a minute has failed (row 37). Out of date in the table: row
  11 and 22 (Rinko is in `storvald.exe`, RK25), row 21 (the crates are published
  from the fork, RK27).
  The user, 2026-12-25: 1 to 6 and 8 to 23 "ok". Of 7, "when an app hangs, the
  first **Stop** ends only the function that hangs": "hmm. maybe have Stop always
  stop? and if app hangs, acn we detect and show a window to "Stop not responding
  function?" or just let it hang and stop all - simpler. thoughts?".
  - DECIDED with that: **Stop** always stops the app (row 17). TODO.
    SHIPPED 2026-12-25.
  - Proposed: no window, because an app also stands still for a moment while it
    loads. The line that is there already, "App is not responding", gets a button
    that ends the function that hangs, with its name, so that a fix goes in and
    the values stay.
  - DECIDED (the user, the same night): "stop alone is enough". So no button, and
    **Stop** no longer asks for the function first. Nothing is lost by it: a saved
    fix ends a loop of the main thread by itself after 2 s (`stop::Why::
    ChangeWaits`) and goes in with all values kept.
  - The shared build folder (row 20) is "good"; it takes 5.2 GB with Storvald, the
    templates and a test app, and what nobody used for 30 days is deleted.

  | # | Decision | Why | Undo by |
  |---|---|---|---|
  | 1 | The heavy half of Rinko is a workspace of its own (RK17) | rust-analyzer's crates take minutes to build | one line in the root `Cargo.toml` |
  | 2 | Rinko writes its own steps from rust-analyzer's types. It does not use rust-analyzer's MIR | That MIR never says when a value is moved, and drops temporaries at the end of the block: `if a.borrow().is_empty() { a.borrow_mut() }` would panic | not advised |
  | 3 | No bridge crate (RK5). Live code calls rustc's functions by their symbols, with rustc's own calling convention, and makes generic ones from their source | A bridge would be thousands of small functions to build and keep in step; rustc already exports every function that generic code needs | a wrapper crate, as RK5 describes |
  | 4 | `Program` keeps the app's state behind a `Box` | The compiled TurboDot then runs any project's state without knowing its size | one field |
  | 5 | A panic in live code drops only what matters in the functions it passes: guards, `Rc`, files, the app's own `Drop`. Plain memory (`String`, `Vec<u8>`) is leaked. Built 2026-12-23 | It is a table beside each function that the unwind reads, no machine code. Without it a `RefCell` borrowed at the panic stays borrowed for good | - |
  | 6 | Rinko and the program talk over a loopback connection with a secret word | The same way works for a phone on a cable | another pipe, one file |
  | 7 | Each piece of machine code knows what of the source it is made of. An edit makes those again, and what follows from them by name (`project/reach.rs`). Where that isn't known, or needs more than 50 names, all code of the project is made again. Until 2026-12-24 every edit outside a function's body did that | In Storvald all of it takes 11 to 18 s, a new function on its own 0.14 s | `Redo::everything()` in `Reach::of` |
  | 8 | A change that reaches further than one function goes in whole or waits: with a mistake anywhere in it the program runs on as it was | A new parameter without its new argument would crash | one `if` in `Project::update` |
  | 9 | The crates a project uses run with debug checks on, at full optimization, as `cargo run` has them in the templates | Same behavior as today's Run | `PROFILE` in `player_build.rs` |
  | 10 | A changed struct keeps its values through Rust source that Rinko writes (RK6) | One way to read memory, not two | - |
  | 11 | Rinko reaches other people as a part of its own in Storvald's releases, as the rules and skills do: Storvald fetches it at the first **Run live** | It is a large program that many never need, and it changes on other days than Storvald | put it into Storvald's zip |
  | 12 | The app inside Storvald is its own process that draws into textures both programs hold (Windows) or into memory both see (everywhere else); it takes mouse and keys as messages. Any TurboDot program can do this for another one: `turbodot::inside` | A crash or hang stays in the app, zoom and menus work over it | the player's window placed into Storvald's (RK9) |
  | 13 | A program inside another uses the system's clipboard itself, and draws 10 times a second when nobody looks at it | Nothing to pass on; a hidden game costs little | `inside/guest.rs` |
  | 14 | A panic while the values of a changed struct are made anew loses what the program kept: it starts again | Half of the old value is moved out by then; going on with it would crash later | - |
  | 15 | In a program that runs live, a panic in the project's code stops that code, not the program: the picture stays, with a box over it that says what happened. The next save goes on. A project's own tests fail as always | You see where it was, and lose nothing | `live/code_state.rs` |
  | 16 | `turbodot` names `rinko-player` as a dependency (only its feature `live` uses it), so the next release on crates.io publishes `rinko-player` before `turbodot` | crates.io takes no crate that names one it does not have | - |
  | 17 | **Run live** on a run that is over starts it again. **Stop** ends the app and Rinko; when the app hangs, the first press ends only the function that hangs | - | `live_run.rs` |
  | 18 | The line about **Run live** in `CHANGELOG.md` waited until Storvald comes with Rinko, which it does since 2026-12-23 | People would have looked for a button they don't have | - |
  | 19 | A future that waits goes on with its old code to its end when an edit changed what it keeps; one that keeps a value of a changed struct starts the program again | Nobody can reach into it to convert the value | - |
  | 20 | One build folder for the crates of all projects on a PC, in the user's cache folder. Built 2026-12-24 | The first build takes 4 minutes; the second New App should not | `RINKO_BUILD` |
  | 21 | `crates/rinko/vendor/ra_ap_hir_ty`: rust-analyzer's crate for types with two fixes of ours, 2.6 MB of source (MIT or Apache-2.0) | Without the first an edit could leave a function with an old type, which overwrites memory. Without the second `iter().flatten().any(…)` did not run. Neither can be done from outside | drop the folder once rust-analyzer has both |
  | 22 | Each push that changes Rinko publishes it into the pre-release, for each system where it passed its trial (`rinko.yml`) | As Storvald itself; people with **Pre-release** picked try it first | the job `publish` in `rinko.yml` |
  | 23 | One way to make machine code, the best one, in place of a quick first one and a better one behind it | A round takes 0.1 ms a function longer, which nobody feels, and there is one thing to maintain | - |
  | 24 | Rinko puts its own `rinko-player` in the place of the project's. `rinko-player` has a version line of its own, `0.1`, that only ever adds functions (`tests/for_libraries.rs`). Built 2026-12-23 | Else each new TurboDot would lock older apps out of **Run live** | - |
  | 25 | `storvald live` presses and types in the window you have open, and the skill tells Claude to press nothing that deletes, buys or sends, and to type over nothing of yours | One app, one state: you see what Claude does. A second, hidden one would show Claude another state than yours | a run of its own for Claude |
  | 26 | Tab goes to the first button of a page before anything was pressed, in every TurboDot app | Without a mouse there was no way in. Found while Rinko's examples were tried by keys | `Loop::key_raw` in `turbodot/src/start.rs` |
  | 27 | Tests that run live are a tool of the **Run live** pane, off until pressed, run by a second Rinko (RK10) | Tests are built with other crates and features than the program. The price is memory | - |
  | 28 | A Storvald that runs live inside Storvald has a data folder of its own, `target/rinko/player/storvald/data`, empty at first, and takes no part in updates | Two Storvalds that write the same tabs, sessions and settings would lose some of them | `settings::data_folder` |
  | 29 | Pages change in the running app as you type, Rust at the save (RK16) | As decided | - |
  | 30 | A changed `Cargo.toml` or `build.rs` runs cargo beside the running app. A package of your own joins it. For another version of a dependency, or other features, the app starts again and the pane says why | The dependencies run as rustc compiled them; another version is another program | - |
  | 31 | Rinko's own tests run with the next Rust (beta) too, on GitHub | On 2026-12-24 Rust 1.101 came out and most programs did not run in Rinko that day: `std` had a new name for one intrinsic and for the functions `#[derive(Debug)]` calls. With beta we know it up to six weeks before | the line `rust: beta` in `rinko.yml` |
  | 32 | After a round of `rinko test` up to 4 players wait with its code in them, and the next round starts in those | To start one takes longer than most tests. The answer comes in about half the time. Each takes about the memory of the program | `AT_MOST` in `testing/spare.rs` |
  | 33 | A chat or a terminal shows at once, and Claude Code starts behind it. What you say meanwhile stands as **Queued** | The window stood still for the start, up to 5 s in a Storvald that runs live | - |
  | 34 | A second start leaves out the crates the program does not go by, and reads them beside the first edit | A window that only runs takes 1.0 GB in place of 2.5. The first mistake of a session waits for them, up to 11 s on a full PC | `Project::open_as_it_was` |
  | 35 | All tests of a program run in one player, each on a thread of its own, as many at once as the PC has cores but one. What each prints is told apart | As `cargo test` has it: tests that take turns by a `Mutex` or share a file by a fixed name work | `testing/running.rs` |
  | 36 | When a program ends while several tests run, each of them runs again alone. If none ends it then, all of them fail | Nobody knows which one it was, and with cargo none of them passes | `testing/running/crash.rs` |
  | 37 | A test that runs too long counts as failed and goes on beside the others. The limit is a minute, three for a test that never ran, and four times the last time for a slow one that passed | One thread can't be ended. On a full PC right tests took up to 144 s, with cargo too | `run_of` in `testing/mod.rs` |
  | 38 | What tests print is told apart by two functions of `std` that are not stable. If a new Rust drops them, tests pass and fail as before, and their prints are mixed | There is no other way without changing the tests | `project/all_tests.rs` |
  | 39 | One waiting player each for the 4 programs with the longest tests, in place of row 32's up to 4 players for one | A program needs only one now | `AT_MOST` in `testing/spare.rs` |
  | 40 | A Mac's code is made and checked on Linux too, for each push | GitHub often has no Mac free for hours | `FEATURES` in `rinko.yml` |

  - DONE: the user answered all 23, and nothing came back on the rest. What Claude
    decided since then stands where it belongs, most of it in RK32 and RK33.

- P2 · <span style='color:lightgreen'>DONE</span> · **RK20: What gpui does, and what Rinko takes from it.**
  The user, 2026-12-23: "How does gpui do hot reload? Analyze and if
  anything useful use it."
  - **How gpui does it** (since October 2026, its feature `hot-reload`):
    each view's `render` is called through a table of functions, Dioxus's
    `subsecond`. `dx serve --hot-patch` watches the files, lets rustc build
    the changed crate, links a small library, and points the table at it.
  - **Where it stops**: only `render` and what it calls; a changed struct or
    signature needs a restart; statics start from their first value. People
    who use it report 3.3 to 3.6 s from save to screen on a phone, and 38.7
    s in a large Mac app. (Their numbers, read on their pages.)
  - **Not taken**: the table and the library. Each live function is
    reached by a fixed address already (RK6), and no rustc or linker runs.
  - **Taken**:
    1. *A loop that never ends doesn't freeze the app.* A loop in live code
       looks at one byte each time round. When a change waits for 2 s and
       live code still runs, the player sets that byte: the function ends as
       a panic does, the change goes in, the app goes on. `Stop` uses the
       same byte.
    2. *Changes have numbers*, and the answer names its number, so a late
       answer is never taken for a newer one. In `message.rs` from the start.
    3. *A change clears what was remembered.* TurboDot draws every open page
       again after a change, also a part that it keeps because its values
       are the same as before.
    4. *A phone gets only the changed pieces* (RK12). A piece is a few KB,
       so nothing has to be compared or packed.
  - Check: the app template with `loop {}` typed into a button's code: press
    it, delete the line, save. The page answers again and has its values.
  - SHIPPED: 1 to 3. The check is `a_loop_that_never_ends_stops_for_the_change_that_fixes_it`
    in `rinko/tests/live/edits.rs`. 4 is RK12's.

- P2 · <span style='color:red'>TODO</span>, items 7, 8 and 12 · **RK23: What a person's day with Run live still shows.**
  Found 2026-12-24 by `storvald/tests/live/day.rs`, which works a day with
  each template: new files, a mistake, another branch, a changed
  `Cargo.toml`.
  1. A new `assets/star.svg` and the `Image` that shows it: the page makes
     room for it, and the box stays empty. No mistake is shown. Check:
     `day::a_new_font_and_a_new_picture_show`.
     Cause, found 2026-12-24: a `static` made with the value of another one
     got the value from before the change (`rinko-player/src/loader.rs`).
  2. After Storvald is closed and opened, the **Live** tab is not there.
  3. A changed `Cargo.toml` starts cargo and rustc more often than needed:
     1 s on a calm PC, 12 s on a full one.
  4. A `match` that leaves a case out runs, and panics when that case comes.
     rust-analyzer has a check for it, which Rinko doesn't ask yet.
     SHIPPED (2026-12-24, `build/gaps.rs`): the change goes in, and the pane
     names the lines to fill in. "Your last change is in the program. The
     program panics at a value that has no code yet."
  5. `include_bytes!` of a file that isn't there shows no mistake.
  6. A save while `rinko test` opens the project is missed.
  7. A Claude session that is older than the project's first program gets the
     skill `see-live` only when it starts again.
  8. Not tried: the PC asleep and awake while a change waits.
  9. A replaced picture stays as it was: a `folder.svg` with another color
     in Storvald. What a build script wrote is taken in when it is text, and
     a picture is not.
  10. The first chat or terminal in a Storvald that runs live holds its
      window for 5 s (on a full PC).
  11. **Start again** of a Storvald that runs live ends the programs of its
      chats and terminals.
  12. A PNG whose pixels are damaged passes the build; the app only logs it.

  1, 2, 5, 9: SHIPPED (2026-12-24). 10, 11: SHIPPED (2026-12-24), and two
  faults that Storvald itself had: a message right after a restart started a
  second `claude`, which ended both; a program started by a live one kept
  the connection open, so **Run live** never heard of its end.

  3, 6: SHIPPED (2026-12-24): three starts of cargo in place of five, and a
  save while the project opens counts.

  Seen by the user as they tried it (2026-12-24):
  13. "Run live needs a newer TurboDot: this project has 0.7.0" does not stand
      out: "make this red". SHIPPED: why an app can't run live is red, by
      itself, over the mistakes.
  14. The first start said only "The first start takes a minute or more".
      SHIPPED: "Starting…" and "First start can take a minute or more.
      Afterwards, hot reload is instant." in a box in the center, a bar with
      "120 of 287", and what cargo writes dim behind it.
  15. Files behind other tabs were empty after a save of a `.gogo` file. Not
      Rinko's: gogo left behind the texts that code wrote on a `Document`, in
      every app that follows its page files. SHIPPED: they move to the new
      page, with the carets, the undo, the selection and the place that shows.
  16. "Asks cargo" at the top right: "who is asking?" SHIPPED (2026-12-24):
      Claude put 41 texts of the pane, its tests and what can't run live into a
      table, before and after, and the user approved them all. The rule: say who
      acts, and no "it" whose noun is not in the same sentence. Rinko's steps say
      "checking which crates your app uses", so Storvald, a terminal and Claude
      read the same words.
      The same for all of Storvald ("Cannot save file `path\to\file.txt`. Disk is
      full", the user, 2026-12-24): SHIPPED, 24 older messages, all approved.
      `cannot.rs` writes them: what Storvald cannot do, with the thing's name,
      then the reason as a sentence of its own.
  17. "Clicking Tests in the live run seems to hang the UI for a bit". SHIPPED:
      the start and the end of the tests' Rinko are off the window's thread. Not
      seen by Claude, so the user looks again.
  18. "Can we bundle rinko with storvald as one exe?" ASKED, answered: yes,
      `rinko.exe` is 33 MB beside Storvald's 41. DECIDED 2026-12-24 (the user):
      "bundle rinko in storvald.exe by default. Keep rinko usable as standalone
      too, in case someone else needs to use it for other purpose. This
      eliminates storvald and rinko compatible issues and keeps single exe".
      How: RK25.
  19. "1 2 3 4 5 6 7 8 10 11 15 16 could go in the pane. They are important
      messages and good to know vs the "loaded in 27ms" which is secondary".
      SHIPPED (2026-12-24, `live_words.rs`): how far a start is, what it waits for, and that the
      app stopped, ended or crashed stand in the box in the center; what a
      change waits for over the lower edge of the running app. At the top right
      only the short ones stay: "App is running", "App updated in 27 ms".
  20. Wrong code, found 2026-12-24 by Storvald's own tests in Rinko: in a loop,
      `let old = over; over = Some(new); if old != …` (also `Option::replace`
      and `mem::replace`) compares the new value. In main since the optimizer
      of 2026-12-24.
      SHIPPED (2026-12-24): `shorten/merge.rs` put two names in one place though
      the older one was still read after the loop's next round. Checks:
      `same_as_rustc/programs/turn_before.rs`, and the random programs now carry
      values from one round to the next.
      1,000 of those programs do as rustc's do; without the fix 212 of 500 did
      not. No speed lost, and rustc's own programs pass as before.
      The older random programs never met it: they printed each value at the end,
      a second reader, and `merge` takes values with one. So all kinds of them
      now come in a second form that reads each value once. In work (w2).
  21. Each new thread waits 8 to 11 ms in the system on the user's PC, 20 to 56
      with 15 at once: something looks at new threads, Defender by guess. It
      slows every test run. The user can see it in Defender's recording.
  22. A new `mod`, a new file, a new `#[test]` or `#[cfg]` item makes all code
      again: 26 s in Storvald. SHIPPED (2026-12-24): 0.2 to 0.8 s. Checks:
      `project/reach/tests/edits.rs`, and random edits against a fresh start.
      The same day another `#[derive]`, one more `//!` line, `pub use a::B`, a
      new `type A = B` and a trait's functions: of 854 Rust files changed in the
      120 commits before, 823 are told apart.
      Still all again: a macro call or `use a::*` outside of functions, the head
      of a type or an `impl`, `type A = u8` to `u16` (in work, w1), an edit in
      `macro_rules!`.
  23. A file named by `include_bytes!` is deleted, and the code changed to match,
      while Rinko does not run: at the next start the program of last time
      panics with "there is no file …" before the new code comes. SHIPPED
      (2026-12-24), for a module, a listed picture and a crate too.
  24. **Pick** on the running app (SHIPPED 2026-12-24, `live_pick.rs`): with Ctrl held over the app its boxes are
      outlined, so an app that uses Ctrl+click itself never gets it. SHIPPED
      (2026-12-24): Ctrl picks unless the person clicked in the app last; then it
      is the app's own key, and the button **Pick** still works. The way back is
      in too: the boxes of the caret's line are outlined in the running app, but
      not while the person uses the app, and not with **Reveal** off.
  25. Code that names a system library the program had not loaded
      (`#[link(name = "user32")]`) ends with "there is no function in the
      system's libraries". SHIPPED (2026-12-24): a library that `#[link]` or a
      build script names is loaded with the function that needs it. `printf`
      and its like take floats on Windows and Linux too.
  26. `main` changed while no Rinko ran: the next start shows the program of last
      time, and the new `main` never comes in. SHIPPED (2026-12-24): the app
      starts again with it. The same for any Rust that changed meanwhile
      (SHIPPED 2026-12-24), because `Game::new()` has run by then with its old
      values. The pane says "App restarted because your code changed since the
      last run."
  27. LATER (found by w1, not tested): a link inside of a project, `src/shared`
      that leads to a folder elsewhere. A save there is told of under the other
      folder's name, which nobody watches on Windows and a Mac. A project that is
      itself opened through a link works, and is tested.
  28. A function gets another parameter while a loop that calls it runs, in `main`
      or in a thread: the program ended with an access violation. SHIPPED
      (2026-12-24): the loop goes on with the old function, everything called
      anew has the new one. Left (w4): a loop that calls through a `dyn` whose
      trait changed.
  29. A thread of the program holds a value of a type that changed: a crash, or a
      wrong value in silence. SHIPPED on Windows (2026-12-24): the app starts
      again and says why. Linux and macOS can't look at other threads yet; it is
      only about apps with a window there.
  30. DECIDED by Claude 2026-12-24, for review: an edit inside `main` while it
      runs, or of a `static`'s first value. A program without a window starts
      again by itself ("App restarted because `main` changed while it ran."). One
      with a window goes on, because it would lose what it holds, and the pane
      says "Your change in `main` shows once you press Start again." In work (w4).
  31. A save in the first seconds after a second start started the app again, and
      its values were lost. Found by GitHub's try of the program. FIXED
      2026-12-24: only what had changed before the start does that.
  32. A crate of one's own that comes while Rinko is off (`units = { path =
      "units" }`): each call of it is a mistake at the next start, "a call of
      something that is no function", until its file is saved. FIXED 2026-12-24
      (`gone::a_crate_of_ones_own_comes_and_goes_between_two_starts`).
  33. `let all = Vec::new();`, whose type nobody wrote, gave "Rinko itself
      panics" in place of "type annotations needed" with its line. FIXED
      2026-12-24 (`a_type_that_is_not_known_is_a_mistake`).
  34. A wrong value, in every Rinko so far: `let count = big.count; let sum =
      change(big); println!("{count}")` prints what `change` wrote, when `big` is
      moved, has more than 16 bytes, and `change` writes over its parameter. Two
      rarer ones with a raw pointer: an `if` on a `bool` that was written by its
      address, and a loop whose end is. FIXED 2026-12-24 (w2;
      `given_to_a_call.rs`, `answers_by_address.rs`), as fast as before.
  35. A trait that gets a function more while another thread's loop calls
      through a `&dyn` of it: the loop called the wrong function, and the app
      ended some seconds later. FIXED 2026-12-24 (w4): the app starts again and
      says why. With no such thread the values stay.
  36. A project whose own `build.rs` compiles C code (`cc`): the app panicked at
      the first call of a C function. FIXED 2026-12-24 (w4): Rinko has
      the system's linker make a library of it, which the app loads. That a saved
      `.c` file shows in the running app comes with it, about 25 lines of 280. The
      user, 2026-12-24: "why C hot reload? was this a target?" Answered: no, the
      target is that such a project runs.
  37. A build folder with `..` in its path, on Linux and macOS: a page or picture
      that came or went showed one save late. FIXED 2026-12-24 (w7).
  38. Delete a `const` that other code still names: beside the right mistake the
      pane says "Rinko itself panics: Can't find ast id". TODO (w1), for every kind
      of item.
      SHIPPED 2026-12-25 (`reach/tests/gone.rs`).
  39. A picture saved while cargo runs the build scripts shows at the next save
      only. Read in the code, not tried. TODO (w3).
      SHIPPED 2026-12-25: the script runs again (`ran_for` in `project/scripts.rs`).
  40. Two crates of a project give one dependency two names (`rand8 = { package =
      "rand" }`): cargo refuses the player, "depends on crate … multiple times with
      different names", and nothing runs live. FIXED 2026-12-25 (w1).
      Storvald itself is not hit: it runs live without its own Rinko.
  41. A program that ends quickly, such as a command-line tool, and that was
      changed while Rinko was off, runs its old code at each `rinko run`: it ends
      before the project is read, and Rinko with it. FIXED 2026-12-25 (w5): a
      program without a window waits for its new code, 5 to 10 s on a full PC; one
      that did not change starts in 0.1 s as before.
  42. One function that Rinko can't make (inline assembly) ends the whole program,
      even when nothing calls it: "App couldn't load your change: there is no live
      function …". FIXED 2026-12-25 (w5): only calling it fails, with the reason.
  43. A project with a table of its own for one of its packages, such as
      `[profile.dev.package.sqlx-macros] opt-level = 3`: "multiple package
      overrides in profile `dev`", and nothing runs live. Storvald itself was hit
      since `f902effd` (`[profile.dev.package.rinko]`). FIXED 2026-12-24 (w1,
      `project/own_tables.rs`): Rinko's settings go into the person's own table.
  44. An app with a window: a change in a loop of a thread (music, network), or in
      what a `LazyLock` or `thread_local!` made its value from, doesn't show, and
      nothing says so. The button **Run again to see your change in …** fits
      (item 30). In work (w4).
      FIXED 2026-12-25 (w4; `project/once.rs`, `rinko-player/src/too_late.rs`):
      the button comes and goes with the old code. LATER, nothing is said yet: a
      thread's function called in a loop (`loop { serve(connect()) }`), thread
      pools (rayon, tokio), a `OnceLock` in a field, `once_cell`, `lazy_static`.
  45. DECIDED by Claude 2026-12-24, for review: another first value of a `static`
      shows at once, in place of the value it has. A changed C file gives the C
      code's own `static` values their first values again. LATER: a DLL that is
      built again is loaded only at the next start; `-L` and `-l` from `RUSTFLAGS`
      are not read.
  46. Edits in a person's own app that still make every function again: 13 of 45
      kinds tried (w1, 2026-12-24). In work, the frequent ones: `#![allow(…)]` at
      the top of a file, one more in a list `static NAMES: [&str; 2]`, a constant
      that is a length in a type, a `#[serde(…)]` or a derive taken away. Left as
      they are: a second `impl` before the first one, a new `macro_rules!` or
      `thread_local!`, a trait that asks for another one, `pub use shapes::*` in a
      prelude. In a small app all of it takes 70 to 110 ms of the processor.
  47. After a second start, a new `use …::*` of a crate that was left out: the
      pane said it reads more crates, and the change never came. Found by w3 before
      it was pushed, and fixed.
  48. One of GitHub's 200 random edits gives two functions other code than a new
      start does (`edits_of_random_programs_give_the_code_of_a_new_start`, on
      `a251d7ad`, all four systems). Found by w1 2026-12-25, the same with Rust
      1.100.1 and 1.101.0: `PartialEq` is taken out of an enum's `#[derive]`, which
      is a mistake while somebody compares two of them, and put back. After that
      the two functions call the enum's `eq` where a new start copies it in:
      slower, never wrong, until that function changes or the app starts again.
      Cause: Rinko kept the short form of an `eq` that could not be made.
      Worse, found at the same edit: while the source does not compile, the change
      goes in, and the `==` of a type around it only panics, so the open app stops
      for a mistake in the source. For a mistake in a body Rinko waits; for a
      function of a `#[derive]` that was copied in it did not. Both FIXED
      2026-12-25 (w1). From then on 50 random edits of each program here, 100 on
      GitHub (`RINKO_EDITS: 100` in `rinko.yml`, laid in with it).
      Claude first took an `impl Drop` and Rust 1.101 for the cause: the note on
      the run's page ended after 12 lines. It now says what the test stopped with.
      Here the tests make 30 edits, so nobody saw it before.
  49. Storvald live in Storvald, one time of three on a full PC: after "start
      again" its terminal session stood under "Earlier", as if it had ended; the
      chat went on. TODO (w7): `templates::storvald_itself_runs_a_chat_and_a_terminal`.
      That test and the one beside it take all crates beside Storvald's own as
      folders now (2026-12-25): a function of Storvald's shows after 54 to 142 ms, a
      typed page after 80 ms.
      Read from the code 2026-12-25 (w7), not seen again: Storvald writes its list
      of open terminals only when its window loses the keyboard or closes, and
      Rinko ended the old program after 1 s, before that. **Restart** after an
      update waits for it, so it does not happen there; after a crash of Storvald
      it can. Fix: Rinko waits 3.5 s, and Storvald writes the list as soon as a
      terminal opens or ends. FIXED 2026-12-25 (w7).
      With the release of 03:52 and three helpers at work, twelve runs of templates and
      Storvald: Rinko takes 6 to 19 ms for most changes of the app template, 10 to
      33 of the game's, 32 to 190 of Storvald's; 1 failed, because no star fell
      during four changes (fixed).
      Six runs of six pass with the release of 2026-12-25 02:55. There a change of
      Rust shows after 93 to 191 ms, a typed page after 51 to 62, an icon after 4 to
      6 s. The first change after a start waits 34 to 72 s, until all of Storvald's
      source is read (RK24.4).
  50. A program that ends by `std::process::exit(0)`, such as a tool's `--help`:
      `rinko run` stays there in silence. Found by w5 by hand. P1. FIXED 2026-12-25
      (w5): `rinko run` ends with the program's own code. After a panic or `abort`
      it stays, and a save starts the program again.
  51. A question a number asks about itself (`if c < c { x / c }`, out of a macro):
      Rinko refused the whole function, "attempt to divide by zero". Never a wrong
      answer. Found by w2's made-up programs, fixed in the group after `a251d7ad`.
  53. On Linux and macOS a window's program whose `main` holds a value of a type
      that changed goes on with a wrong value (item 29). GitHub is red for it since
      `4db0f44f`, whose tests have such a program. Fix (w4, 2026-12-25): Linux and
      macOS look at what other threads hold too (`threads/linux.rs`, `mac.rs`). It
      type-checks here; GitHub is the first to run it.
      On Linux `main` is found since `3ba4099b`, other threads were not: there is a
      page between two stacks that nobody can read, and the look gave up there
      (`linux_stacks`, w4). What can't be read now counts as held, and the app starts
      again. GitHub is green on Linux since `2a130820`, and
      on the Mac but for a test that edited too soon (fixed): the look at threads
      works on arm64 too.
  54. An app that prints while it saves at its end could lose what it saves: Rinko
      had closed its output, and `println!` panicked. FIXED 2026-12-25 (w5).
  55. An app stopped in the first seconds after its start took 14.6 s to come back:
      Rinko was killed before it had kept what it built. FIXED 2026-12-25 (w7):
      0.4 s. LATER: a program that shows no picture inside Storvald (a console
      program, another engine) is still ended at **Stop** with no time to save.
  56. `panic!("{foo}")` with one text and nothing else must print the braces before
      edition 2021; Rinko puts the value in. Found with rustc's own programs.
      FIXED 2026-12-25 (w2): 2,500 of them pass. LATER: `unreachable!("{foo}")`
      there; a `todo!("text")` whose panic holds a `String`, a `&str` with rustc.
  57. LATER, not laid in: the pointer of a `Vec` made once in front of a loop (w2,
      `loops30.patch`, 15 lines). 200 bodies by index take 0.68 to 0.91 of the
      time, nothing else changes. 1,660 made-up programs do as rustc's do. Left out
      because the user said "sounds good" to adding no more there (RK18).
  58. A function with a loop in a loop and a question at its end could not be made:
      "Rinko itself panics: called `Option::unwrap()` on a `None` value". One of
      1,020 made-up programs (w2, 2026-12-25), never a wrong answer. Fixed
      (`twoways`), in the push after `2a130820`.
  52. FOR THE USER, 2026-12-25: nothing says which Rust hot reload needs. The user:
      "does that set min rust version automatically if we want hot reload?" No:
      no `Cargo.toml` has a `rust-version`. Rinko is tested with 1.100 to 1.102;
      at a start it compares how about 190 types lie in memory, and stops when one
      differs, but a `TypeId` of an older Rust can differ without that. Proposed:
      Rinko says "Hot reload needs Rust 1.100 or newer. Run `rustup update`", and
      **Run without hot reload** stays there. No `rust-version` in the project,
      because the app itself builds with an older Rust.
      The user: "add message for 1.100 rust". Built 2026-12-25: `tools::check_rust`,
      asked before cargo is. Where a `rust-toolchain.toml` asks for the old version
      by its number, `rustup update` would not help, so it says "Ask for one in
      `…\rust-toolchain.toml`". GitHub runs Rinko's tests with 1.100.0 too.
  8: a program that stands still, and a connection that is cut, are tested
  (2026-12-24, `rinko/tests/live/stands_still.rs`): the pane says "App
  is not responding. Changes will show once app responds". A PC that really
  sleeps is not tried.
  Left 2026-12-26: 7, 8 (a PC that sleeps) and 12, and what is LATER in 27, 44, 45, 55
  and 56.

- P1 · <span style='color:orange'>PENDING</span> - the user's day in it · **RK32: Storvald good enough to work in all day.**
  The user, 2026-12-25: "let's finish rinko to a stage where it's useful in
  storvald.exe so I can start developing with storvald full time (I'm in VS code
  now)". What has to be in before that:
  1. The group of 2026-12-25: old code never runs, one function Rinko can't make
     does not stop an app, a deleted item is named, Rust older than 1.100 is told.
     SHIPPED 2026-12-25: 3,849 tests pass, one failed that stopped its app before a
     full PC had let it write (fixed).
  2. The next one: a mistake in a `#[derive]` does not stop the open app (RK23.48),
     **Stop** then **Run** in half a second with all saved, a program that ends
     by `exit` (RK23.50), a list of terminals that outlives a crash (RK23.49).
     SHIPPED 2026-12-25, with a **Stop** that always stops, Remote Control that stays
     on (CL75), and "Run again to see your change in …" for a thread's own loop.
     Not in it: new projects that start sooner (RK24.8). One with a window starts
     by a guess and can run wrong code for some seconds. HELD by Claude
     2026-12-25: only right code runs, a longer first start is fine.
  3. A release build tried on the two templates and on Storvald itself: a change of
     Rust, a page, a mistake and its fix, stop and run, tests, start again.
     DONE 2026-12-25 with the release of 04:27: Storvald live in Storvald, with a
     chat and a terminal, and both templates with and without hot reload.
     - The first `stable` release with Rinko in it. The user, 2026-12-25: "let's do
       stable storvald now, with the random bug. It's only 2 users so far and folks
       can benefit", and "don't need mac, windows only", "if mac builds, fine, but
       not a target". SHIPPED 2026-12-25: 0.7.1, build 574, for Windows and Linux.
       The three live tests ran with the `storvald.exe` that people download. Known
       in it: wrong random numbers from `rand` 0.8 (in the changelog), until the
       fork's 0.373.1.
  4. The user works in it for a day; what gets in the way comes here, before
     anything else.
     To try by hand first:
     - Open Storvald's own project, **Run live**, **Run**. The first change waits
       about a minute, until all is read; the pane says so. Then a line in
       `home_page.rs`, a page as you type, a mistake (an argument too many) and its
       fix, **Stop** and **Run** right after it.
     - A chat beside it: a small fix by Claude, seen in the running app.
     - An app that hangs: **Stop** ends it. Or save the fix: the loop ends after two
       seconds and the app goes on.
     - A thread's own loop changed: **Run again to see your change in …**.
     - Remote Control: the five steps of CL75 in `todo-claude.md`.
  5. Storvald's own last 40 commits are saved file by file into a Storvald that
     runs live (w1, 2026-12-25). All 375 saves: the app never crashed, no old code, no
     mistake left after a commit, the chat answers each time. A save of Rust went in
     after 0.16 s in the middle on a full PC, 3.9 at most. Rinko took 5.7 GB of
     memory at most, the live Storvald 165 MB. In the way:
     - Once "Rinko itself panics: ModuleId not found in ModulesMap", in a save that did
       not compile: it read the project again and started the app again, values lost.
       In work (w1), and the words for it.
       FIXED 2026-12-25: code that runs on and names what is gone no longer trips
       it. A fault of Rinko's own is told in a person's words, and the inside words
       go to the log and to `rinko ask status`. The first one over a save says
       nothing: Rinko reads again by itself.
     - Found with it: after a changed `default-features`, another Rust or a second
       fault of Rinko's the app started even while the source had a mistake, and the
       function with the mistake was missing. FIXED 2026-12-25 (w1): the app runs on
       until the source compiles, then starts again and says why.
     - `3_000_000_000_000` for a `u32` goes in with a wrong number. In work (w1).
       FIXED 2026-12-25: "3000000000000 doesn't fit into `u32`", the change waits.
       Not in a pattern (`match small { 300 => … }`), LATER.
     - A mistake told as Rinko's fault: one argument too many or too few says "Rinko
       can't run a call with 4 arguments of a function with 3"; so do a missing
       `#[derive(Debug)]` and a `?` in a function without `Result`. FIXED
       2026-12-25 (w1, `build/mistaken.rs`): "this function takes 3 arguments, but 4
       were given", "`Moon` doesn't implement `Debug`". A new piece of code with a
       mistake now holds the whole change back; some went in before and panicked.
       The risk is a mistake that is none: 10,050 functions of Storvald and its
       crates have no such one. Found by the tests and fixed: `panic!("{}")` before
       edition 2021.
     - Wrong code, found on the way and fixed the same night (w1): an `impl` whose
       function returns another type than its trait says went in, and the caller read
       a `u64` as a `u32`; `#[derive(Copy)]` on a type with a `String` went in, and
       its text could be freed twice. A line `prinln!("a");` alone was told by nobody.
       Now all of them hold the change back. Storvald's 14,626 pieces of code give no
       mistake that is none.
     - `default-features` in `[package.metadata.rinko]` is read only as **Run** starts.
       FIXED 2026-12-25 (w1): a change of it starts the app again and says so.
     - A missing `;` in a file nobody had edited was no mistake: at the start Rinko ran
       what rust-analyzer made of the line. Found 2026-12-25 with FanRust, FIXED the
       same day: all of the project's files are looked at as it is read, 33 ms for 265.
     - **Tests** for Storvald's own project does not build since Rinko is a part of
       Storvald: cargo refuses a player that names `rinko-player` twice. In work (w6),
       with the question which tests of a workspace the pane should run.
       FIXED 2026-12-25 (w6). It was so only for `rinko test -p storvald` from the
       workspace's root; in the pane they did run, 520 of 523, and all 523 pass now:
       - DECIDED by Claude: what runs live is tested. So the pane and
         `storvald ask test` take the tests of the app and of the workspace's packages
         that it uses (`--all-live`), but not of the `compiled` ones, whose code runs
         as cargo builds it. For another package, call it in that one's folder.
       - After a save the first results come in 0.4 to 0.7 s, all 270 that reach a
         change in 10 to 15 s. DECIDED by Claude: what failed last time comes first,
         then the tests in the saved file, then the short ones. A long test that
         breaks elsewhere is told later for that: after 6 to 9 s, not 1.
       - Red on GitHub's Windows after that, `sources.rs:469`, "being used by another
         process": two tests that run at once wrote into one folder. FIXED 2026-12-25:
         a folder for each.
       - LATER: three tests of `sessions::` and `terminal::` take 4 s each, most likely
         for the 2 s of `LOOK_EVERY` in `session_watch.rs`; the tests inside
         `own_build.rs` wait the real 2 s.
     - `rinko ask` says "Nothing runs live here" while a `Cargo.toml` is broken,
       where the build folder is not the project's `target`. FIXED (w1).
     - A save in `turbodot` or `gogo-*` builds them with cargo and starts the app
       again, 70 to 185 s on a full PC. They are compiled on purpose, so that they
       run at full speed; 12 of the 40 commits touch them. Known, for the user.
     - While the source does not compile, a save takes 2 to 9 s there. LATER.
       The user, 2026-12-25: "my goal is fast iteration too". So it is next.
       In work (w1). To check: `in_code` in `project/mistakes.rs` has rust-analyzer look
       through a whole file for one wrong function.
       2026-12-25 (w1): that was it. With `ide_diagnostics::body_diagnostics`, new in the
       fork's 0.373.3, 46 mistakes in many files are told after 0.4 to 0.55 s in place of 2,
       a wrong type in a large file after 0.23 to 0.36 s in place of 0.35 to 1.0. A renamed
       field with 18 mistakes: 1.4 to 2.0 s in place of 2.4 to 3.3, the rest is code made for
       nothing. Left: the first mistake after a start takes 6 s, 4.6 of it to read crates
       that were left out.
     - PROPOSED to the user 2026-12-25, for the 70 to 185 s above: at the first save in
       `turbodot` or a `gogo-*` crate, Rinko starts the app once with that crate live, and
       the next saves there go in as fast as in Storvald's own code. In return that crate
       runs slower until the next Run.
       DECIDED 2026-12-25 (the user): "yes, make turbodot and gogo saves go live too".
       In work (w3), first as a trial with numbers. The hard part: a crate that is live
       makes all live that use it, and `turbodot` has the link to the pane, so today it is
       always compiled, with all it uses (`project/graph.rs`).
       TRIED 2026-12-25 (w3), Storvald on a busy PC with all of them live: it runs, in the
       pane too, and needs no new crate, because live `turbodot` calls `rinko-player`. A
       saved line of gogo or turbodot shows after 0.2 to 0.8 s. A picture takes the app 6.2
       to 8.1 ms of the processor, 4.8 to 7.8 today. Until changes are taken 64 to 73 s, 29
       to 36 today; memory at rest 4.1 GB, 2.3 today. One thing stopped it: the fork's
       `recursion_limit` of 50, with which `wgpu`'s `Queue` is not known to be `Sync`; with
       128 all is right and as fast (0.373.3). rustc puts small functions into their callers
       across crates, so the changed crate goes live with all that use it, not less.
       ASKED the user 2026-12-25, what the next **Run** does with these crates: compile them
       again (changes wait 70 to 185 s); keep them live (changes wait 30 s longer, 2 GB
       more); or, Claude's recommendation, keep them live and compile them quietly
       meanwhile, for the Run after that.
       DECIDED 2026-12-25 (the user): "keep it live and compile quietly in the background".
       BUILT 2026-12-26 (w3), `project/compiled.rs` and `session/quiet_compile.rs`. Storvald
       in Storvald on a busy PC: the first save in `gogo-ui` shows after 44 to 50 s, with one
       restart (130 to 170 before), each later one after 0.4 s without. The next **Run**
       takes changes after 79 s while they are live, after 33 s once compiled again. 4.3 to
       4.8 GB of memory, 5.6 at most (2.6 to 3.5 today). SHIPPED 2026-12-26: 3,937 tests pass.
       - DECIDED by Claude: the quiet compile starts 3 minutes after the last save there,
         and makes way for every other build. When it fails nobody is told: the crates stay
         live, and their mistakes show in the pane anyway.
       - A crate with `asm!` or `linkme` in its source is compiled as before.
       - For the user to read, the pane's new texts: "App will restart once, so that changes
         in `gogo-ui` show at once"; "What `build.rs` makes of your change will show in a
         moment"; "App restarted because you changed `gogo-ui`, and your next changes there
         will show at once."
       - Found by Claude before it went in: after that restart the live Storvald looked for
         its data in another folder, so its projects and settings were gone. FIXED:
         `turbodot::live_data_dir` is one folder for both. Red without it:
         `templates::storvald_itself_shows_saves_in_gogo`.
       - The first save in half the time. SHIPPED 2026-12-26 (w2): 14.3 s in Storvald itself, 57.0
         before, on a PC with other work on it. For 28 of the app's 35 s one thread had worked
         alone: `main` comes first, and its short steps need those of nearly the whole program.
         - Now all threads make short steps before the pieces that need them, and none waits for
           another (`project/shorts.rs`). A start gains by it too: the code of Storvald with all
           crates compiled takes 4.8 to 6.4 s, 13.4 before.
         - Cargo is not asked again when a crate goes live. The code is made while the second
           player is built, by the first one's list of names without what the live crates made;
           Rinko compares the lists afterwards.
         - The code is the same to the byte as before. 0.1 GB more memory for a moment.
         - DECIDED by Claude: crates that somebody edits day after day don't start live. It would
           need 1.5 GB more, and live code is slower.
         - LATER: 31 % of the code step makes again what the round before had made, about 4 s.
         - FOR THE USER, a change of design: every crate of this PC counts as live from the
           start, function by function. A first save would then mostly need no restart, and
           values would stay. Open: private functions and statics have no symbol in the compiled
           program; function pointers and tables in compiled code lead to the old function;
           rustc does not say which functions it copied into others. Claude's recommendation:
           not now. 14 s once in a while is good enough for what it would cost.
       - Found 2026-12-26 by the live tries: while TurboDot is live, a new handler in a page or
         a new field of a struct started the app again, and its values were lost: "`turbodot`
         does not use `my_project` itself". SHIPPED 2026-12-26 (w3): the values stay, as long
         as the edit leaves the types and traits of TurboDot's own source as they were.
       - Six commits replayed into a live Storvald, 2026-12-26: 54 saves, one start for each
         of `turbodot`, `gogo-ui` and `rinko-talk`, two for a value held in a closure; 0.7 s
         in the middle, 5.1 GB at most. The older commits still lost the data folder, as
         TurboDot 0.7.2 on crates.io would. SHIPPED 2026-12-26 (w3): the programs of both
         players lie in one folder (`<name>.exe`, `<name>.live.exe`), so what an app keeps
         beside itself is found with every TurboDot. TurboDot's own fix is out again.
       - GitHub's replay from 20 commits back, 2026-12-26: a TurboDot whose `rinko-player`
         was older than Rinko's (0.1.1) went live, and the app ended at its start. SHIPPED
         2026-12-26 (w3): a crate with another `rinko-player` than Rinko's stays compiled.
         LATER: Rinko reads its own `rinko-player` in place of the project's, and the rule
         goes.
       - Found 2026-12-26: with TurboDot or gogo live, a change of a type that a macro reads
         made all code again: 16 to 19 s in the app template, 26 to 40 s in Storvald itself.
         FIXED 2026-12-26 (w3): each piece of code knows which of the project's crates it has
         to do with (`world/live_crates.rs`, `CrateSet`), and an edit reaches only the crate it
         is in and those that use it. In Storvald with `gogo-ui` live, before and after:

         | Save | Before | After |
         |---|---|---|
         | A new handler in a `.gogo` page | 26 to 38 s, 23,002 pieces | 0.6 to 1.0 s, 33 |
         | A new `Label` there | 26 to 36 s | 0.3 to 0.4 s, 9 |
         | A field in a `Serialize` struct | 25 to 37 s | 0.25 s, 102 |
         | A field in a private struct of `gogo-ui` | 26 to 40 s | 0.4 to 0.6 s, 72 |
         | A new `impl Display` | not timed | 1.5 to 2 s, 1,231 |

         An edit of a file of tests made all code again too, and so did a new type with a name
         that another file has. FIXED 2026-12-26 (w3): 0 pieces for the first; 1 piece and 0.4 to
         0.8 s for the second, about 30 s before.
         LATER: a changed `macro_rules!`, or a macro call outside of functions, makes all code
         of its crate again and of those that use it: 25 to 28 s in `gogo-ui`, 4 to 8 s in
         `storvald`, and less since all threads make short steps. DECIDED by Claude: not now.
         13 of the 610 files that the last 150 commits changed had such an edit. Start with the
         calls: compare what a call expands to before and after.
       - Out with 0.7.3, 2026-12-26: on crates.io and in `stable` (build 610). Windows Defender
         found nothing in it.
       - The last 20 commits replayed into a live Storvald, 2026-12-26, with all of the above:
         321 saves in 25 minutes, no wrong picture and no crash, 0.2 s in the middle until a
         change shows, 5.2 GB at most. 12 new starts for crates and `Cargo.toml`, 7 for a value
         held in a closure, 3 more.
       - Found 2026-12-26 (Claude): in the live tries Storvald "took changes" 93 to 145 s after
         a start, and nothing on the PC computed for most of that. `status` tried the port of
         each earlier session that had been killed, one after the other, 2 s each on Windows, and
         nobody deleted their files: 59 in the test's folder, 10 in Storvald's own. FIXED the
         same day: all are tried at once, and the files of those that ended are deleted at each
         start and each ask (`ask::living`). The real time: 24 to 34 s. So the numbers "takes
         changes after" of the live tries before this are too long.
       - Found 2026-12-26: a dev-dependency that a test named at the last start, and that no
         file names any more, still counted at the next one: "type annotations needed" in
         right code. FIXED the same day (Claude, `Crates::name_the_same`). LATER: while the
         app runs, taking away the last `use` of one changes nothing until the next start.
  6. The user, 2026-12-25: "when I run FanRust, why don't I get a Run Live option?"
     Storvald looks for a `Cargo.toml` only in the folder that is open, and FanRust's
     is one folder down. FanRust has three programs too (`fanrust-desktop`, `parity`,
     `bench`) and names none, and then Storvald shows no **Run live** and does not
     say why (`live_program.rs`). DECIDED 2026-12-25 (the user), in work:
     - Storvald finds a Rust project one folder down, so that the person keeps
       opening the folder above it.
     - With several programs it shows **Run live** all the same, and the person picks
       one.
     - Nothing is added to `FanRust/Cargo.toml`: "Don't add teh two lines for FanRust.
       I want to experience as end-user". Nobody has run FanRust live yet: its own
       window loop, its GPU brushes, its speed.
     - Built 2026-12-25 (`LivePrograms`), in the full test run. The pane asks "Which
       program do you want to run?" with a button each. The pick is kept for the
       project, and a list beside **Run** changes it while nothing runs. A project
       that names its program, by `default-run` or `[workspace.metadata.rinko]`, is
       not asked about; the list is there too.
     - Found: FanRust makes its event loop itself and calls `Loop::new(…).run(…)`.
       Only `turbodot::start` and `start_with_hooks` took changes in, so a save
       would have changed nothing. `turbodot::Loop` with the feature `live` hands
       all to the compiled loop now (`live/own_loop.rs`), in work.
     - 2026-12-25: a copy of FanRust runs live in the pane, with its painting and its
       tools; a changed line of its frame was in after 76 ms, with a dev build of
       Rinko. In the way of the real one, and in work (w2):
       - `vec![…]` with an element that a `#[cfg(…)]` leaves out counted it, "something
         is missing here". The fault is in rust-analyzer's `hir-def`, 5 lines: it
         becomes the eighth crate of the fork. With two more fixes for code from
         `itertools` that makes 0.373.1, which the user pushes and approves.
         2026-12-25: its commits are tried in a clone of Claude's; a fifth fix is
         coming (`pin!`), then they are made anew. For the user, once:
         publish `rinko-rust-analyzer-hir-def` once by hand, give it its trusted
         publisher, push, approve the other seven. Then `target/w2/fork_0.373.1.patch`
         goes in here.
         Later that day: four new crates, `mbe`, `hir-expand`, `test-fixture` and
         `hir-def`, so eleven in all. One command publishes them in the right order,
         `python3 rinko/publish.py` in the fork; then four trusted publishers.
         HANDED OVER 2026-12-25 13:07: the commits are in `target/w6/ra` (HEAD
         `d4c0bf9068`), tried with `--dry-run`. The user pushes and publishes. Then by
         Claude: lay `target/w2/fork_0.373.1.patch`, `cargo build` for `Cargo.lock`, all
         tests, push, the clean-up below, a release for the user, 0.7.2.
         Until then a crate's code that rust-analyzer reads wrong is refused, not run
         with a wrong value (`Refusal::fault`). SHIPPED 2026-12-25.
         SHIPPED 2026-12-25: all eleven are on crates.io in 0.373.1, the four new ones
         have their trusted publisher, and Storvald builds with them: 3,903 tests pass.
         From the next version on a push to the fork and an approval are enough. Left:
         0.7.2.
       - Five AVX2 instructions of `zune-jpeg` that Rinko does not know, for a JPEG
         with half the lines of color. FIXED 2026-12-25.
       - A release with that `hir-def` in it runs the copy: 54 s to the first picture
         on a busy PC with its crates built, 1.1 s at the second start. Changes are
         taken after 32 s then, once all code is read; a changed line is in after
         53 ms. It painted 66 to 96 pictures a second beside two helpers' tests: to be
         measured on a quiet PC. The user has this release since 2026-12-25 08:35.
     - Tried with folders of its own (`RINKO_BUILD`, `CARGO_TARGET_DIR`), so that the
       user's first start stays a first start. FanRust keeps the person's pictures in
       `%LOCALAPPDATA%\FanRust`: a try by a helper sets that variable elsewhere.
  7. The user, 2026-12-25: "Storvald live run says "this project needs a newer Rinko:
     one with rinko-player =0.1.3, and this one has 0.1.2"". Rinko's own crate wants
     0.1.3, and it is in the workspace, not in the Storvald that runs live. In work:
     only what is in the program counts. And the message says what to do: in Storvald
     to update Storvald, with `rinko` alone `cargo install rinko` (the user ran that
     from a first wording, and it is not on crates.io yet).
  The user, 2026-12-25, on what they use in VS Code every day: "the AI window,
  mostly. and the live reload will be super helpful. I'm not starting some VS code
  projects waiting for running app and fast dev cycle. I'd like to iterate on
  storvald with fixes and updates in its own UI quickly". So Storvald live in
  Storvald and its chat count most; CL75 (Remote Control) is the first thing found
  in the way.
  - 2026-12-26: the points in work under 6 and 7 are in 0.7.3. Left is 4, the user's
    day. With it Remote Control (CL75) and FanRust with **Run live**, both by hand.

- P2 · <span style='color:orange'>PENDING</span> - the first run by its schedule · **RK33: The long checks run on GitHub once a week.**
  The user, 2026-12-25: "have GitHub run those once a week". Until now a person runs
  them by hand: rustc's 2,537 programs, the crates' own tests, and Storvald's last 40
  commits saved into a Storvald that runs live.
  - One command each in the repository (w2 the first two, w1 the third), then one
    workflow with a job each: once a week and by a button.
  - The commits: 20, not 40. Only 22 change Storvald's own source since it runs live
    in itself, and before that a copy can't. An ignored test, for Windows, some 72
    minutes for 22 on this PC with the crates built:
    `REPLAY_COMMITS=20 cargo test -p storvald --no-default-features --test live -- replay --include-ignored --nocapture`.
    Found with it 2026-12-25: in three commits Rinko panics while the commit is half
    saved ("Can't find ast id", "ModuleId not found in ModulesMap"); the app runs on
    and the commit goes in at its end. Rinko's own to fix. In work (w1).
    It was a false alarm: old code whose type the save deleted. FIXED 2026-12-25.
  - The user, 2026-12-25: "can we run it on github instead, and skip running here, so
    we get the benefit of faster iteration?" DECIDED: the whole runs are GitHub's, here
    only small parts.
  - `weekly.yml`: rustc's programs (`scripts/rustc-tests.py`) and the tests of 71 crates
    in three parts (`scripts/crates-tests.py`). BUILT 2026-12-25. The lists were made on
    Windows and 51 of the crates never ran, so the first runs on Linux are red until
    the lists have GitHub's lines.
    - rustc's programs, first run 2026-12-25 with Rust 1.101: 2,505 of 2,547, and the
      list has its 42 now. Three of the new ones are a rule that is new in 1.101: an
      `extern "C" fn` is an `Fn` too. See the next point.
    - The crates, first run 2026-12-25: most pass as with cargo. FIXED the same day (w1):
      no test ran of a crate that uses another version of itself (`serde_json`); on
      Linux 128-bit numbers from and to floats were wrong (`az`) and `rand`'s
      `thread_rng()` did not start (`pthread_atfork`); AVX2 instructions of `base64`.
      `dashmap` and `time` were the script's. In work:
      - False mistakes in `ron`, `tiff` and `itertools`, "type annotations needed". One
        cause: rustc loads only crates that code names, rust-analyzer all of
        `Cargo.toml`. `criterion` brings `serde_json`, with `i32: PartialEq<Value>`.
        DECIDED by Claude: Rinko leaves such a dev-dependency out of what it reads,
        with no change of the fork. The player still has it.
        SHIPPED 2026-12-25 (`project/unnamed.rs`): what is left out is asked again when
        a file is saved that names it.
      - `regex`, `image`, `tracing` and `tokio` don't build from their package.
  - The user, 2026-12-25, after `rustup update`: "Fix up the rink too for 101". The
    news of 1.101, tried one by one in small programs. Right already: the new
    functions of `String`, `Vec`, slices, pointers and numbers, the `NonZero`
    conversions, `field_with` and `entry_with`, `SyncView`, and `U = S::Unit` in a
    default. Refused, in work (w2), as the fork's 0.373.2, with no new crate:
    1. A safe function of any ABI is an `Fn` (rust#160186).
    2. The type of `x` in `-x` and `!x` can be known later (rust#159744).
    3. Found with the crates' tests, a WRONG VALUE: a negative number that a procedural
       macro makes as one literal was read as 0 (`offset!(-1)` of `time`).
    4. With 1.101 the free functions of `std::os` were missing (`symlink`, `chown`,
       `symlink_dir`): a new built-in attribute, `#[rustdoc_skip_body]`.
    HANDED OVER 2026-12-25 16:40: six commits in `target/w6/ra` (HEAD `5a176e9455`). The
    first run on GitHub was red for rust-analyzer's own slow tests, off there now. The
    user, away until later, pushes, presses **Run workflow** and approves. Then by Claude:
    w2's patch for Rinko, all tests, push. 0.7.2 waits for it, and for w1's fixes.
    SHIPPED 2026-12-25: all eleven crates are on crates.io in 0.373.2, and Rinko has them.
    LATER, 0.373.3: the solver's `recursion_limit` (an iterator of 25 `.chain(…)` is
    refused); 128 fills the stack in one of rust-analyzer's tests.
  - The replay has a workflow of its own, `replay.yml`. It hung twice at the start,
    because `ask_in` in `crates/rinko/src/ask/mod.rs` deleted a session's file when the
    answer took more than 2 s, and nobody could ask that session any more. The same
    happened to Claude with a person's running app. FIXED 2026-12-25: the file stays
    while somebody listens on the port, and an ask waits 10 s. GitHub's first run,
    2026-12-25, is green, in 81 minutes: 20 commits, no crash, no old code, no false
    mistake.
  - Left: all library bodies (`RINKO_SWEEP`) with a list and parts (w2,
    `target/w2/STATE.md`).
    BUILT 2026-12-25: `scripts/library-bodies.py`, on Windows, 6 minutes on this PC. Its
    list has 736 lines: 490 functions refused, 243 where a panic leaves a value behind, 3
    wrong. Next: the refused ones by cause, those that rust-analyzer reads wrong first.
  - A MISTAKE THAT RINKO NEVER ENDS WITH, found 2026-12-25 (w2): `x = (y, y); y = (x, x);`
    with `x` and `y` of unknown types, a type that holds itself twice. In work (w2),
    before the library bodies, because someone who is typing can meet it.
    FIXED in part 2026-12-25 (`world/endless.rs`): a function, struct or constant with a
    larger type each time, and a macro that doubles what it is given, are told at once.
    The example itself needs the fork's 0.373.3, where a goal of the trait solver with over
    1000 unknown types is refused. rustc 1.101 does not end with it either. Of 33 such
    programs 9 have no end with 0.373.2, 2 with 0.373.3, where the app itself loops.
    DECIDED by Claude: 0.7.2 goes out with 0.373.2. 0.373.3 comes after it and takes in
    what else waits for a version: `recursion_limit` as a number that Rinko sets, and
    implementations in a constant with a name. In work (w2).
  - The crates on Linux, whole run of 2026-12-25 with 0.373.2: of some 14,000 tests eight
    more than the list had don't pass. Seven have a line with its reason now. The eighth
    was new that day: `serde_json` makes modules of a folder's files with a macro
    (`automod::dir!`), and Rinko did not see that they name `serde_derive`. FIXED the same
    day: each file in a folder beside a program counts as the program's.
    `tiff` took 481 s in Rinko there and takes 21 on this PC; the script says from now on
    where a slow run's time goes.
  - STATICS THAT RUN BEFORE `main` don't run in live code, and nothing says so: a program
    with `inventory`, the newer `typetag` or `ctor` finds its registry empty. Found
    2026-12-25 (w1). DECIDED by Claude: Rinko runs them at each start if that stays small,
    and names whatever it can't run. In work (w1).
    BUILT 2026-12-25 (`world/sections.rs`, `What::BeforeMain`): they run once a start, on
    the main thread before `main`; with tests on the first test's thread. After a save that
    adds, changes or removes one, an app with a window goes on and the pane says "Run again
    to see your change in `submit!`", another program starts again. `linkme`, functions
    with parameters and those at a program's end are named as what Rinko can't run.
    Left as it is: a registration of a crate that `Cargo.toml` lists and no code names runs
    in Rinko, and cargo leaves it out; to guess wrong there would lose one silently. On
    macOS `ctor` 1's own section is told, not run.
  - For 0.373.3 (w1): `InherentImpls` and `TraitImpls::collect_def_map` of hir-ty should go
    through constants with a name too, for `typetag` before 0.2.23.
  - READY for 0.373.3 (w1, 2026-12-26), `target/w1/rinko_mistakes_0.373.3.patch`, over the
    main folder: only the functions that failed are looked at, not whole files
    (`body_diagnostics`). From the save in Storvald until the pane tells it: a wrong type
    0.1 to 0.2 s, a function renamed that 14 files use 0.23 to 0.35 s (1.3 to 1.8 before), a
    field renamed 0.77 to 1.05 s (1.75 to 2.9). Left: a mistake in the first 20 s after a
    start takes 5.4 to 5.9 s when crates were left out.
  - PUBLISHED 2026-12-26 00:41 (the user pushed and approved): all eleven crates in 0.373.3.
    SHIPPED 2026-12-26: both patches are in, 3,924 tests pass. On GitHub all is green
    with it, on the Mac too: tests, the weekly checks (rustc's programs, 71 crates, all
    library bodies) with the published crates.
    All 8 live tries pass with its release.
  - Start times, measured 2026-12-26 (w2), old and new in turns. Not slower with 0.373.3:
    -1 to +2 % of processor time. On a quiet PC until changes are taken: the app template 10 s
    at its first start with the crates built, 8 s at the second; Storvald 20 s at both. The
    same second start of Storvald took 145 s beside a full test run: compare processor time,
    not the clock. LATER, with the fork's next version: the solver's limit is read at each
    question, which costs 1 %.
  - Found 2026-12-26: mistakes that are none in Rinko's own source, when Storvald runs live
    with its feature `rinko` (off there by itself). The same code can be in an app. SHIPPED
    2026-12-26 (w2): 42 false mistakes before, 0 now, all causes in Rinko and none in the fork.
    - A macro that writes a derive's function (`synstructure`); closures numbered in another
      order than rustc's; `include_str!` of a file whose name a macro puts together (an empty
      text, and nothing said); two types with `impl<T: Shape> Cache<T, T::Key>` shared their
      functions' statics; what runs before `main` came in another order at each start, so
      an app with `#[ctor]` in several modules read all crates again at each second start.
    - Rinko can run a Rinko now: it runs rustc's 2,543 programs with the same list. Its own
      check each week: `rustc-tests.py --live`. `library-bodies.py` reads Storvald's own
      crates too, and makes all code of a Storvald with Rinko in it.
    - Not slower: 12.1 s of processor time for the app's second start, 12.7 before.
    - `cargo test --release -p gogo-ui` compiles and passes again.
    - LATER: 110 functions in other people's crates are refused. By how many apps use each
      crate, fix those that people can meet. And with the fork's next version, `include_str!`
      of such a file where its length is part of a type.
  - In work (w1, 2026-12-26): a save that changes what others call searches for its callers,
    40 to 170 ms each time, up to twice a save, on one core. Only a simple change counts.
    FOUND: the search takes 4 to 10 ms by now. What it found was made a second time, often
    for nothing. FIXED 2026-12-26, in Storvald: another type for a field 900 ms, not 1,300; a
    parameter more for a function used in 15 files 305 ms, not 450; nothing gets slower.
    2,400 random edits give the code of a new start. LATER: the second round of a save makes
    all again, not only the new callers; reading a save of 15 files takes 100 ms.
  - HANDED OVER 2026-12-26 00:30: 0.373.3 of the fork (w2), sixteen commits in
    `target/w6/ra` (HEAD `426a49b3d1`), its 2,599 tests green. The user pushes, presses
    **Run workflow** and approves. Then by Claude: w1's patch, then
    `target/w2/rinko_0.373.3.patch` (tried: both fit, but for a line of CHANGELOG),
    `cargo update` for the eleven crates, all tests, the library list once more, push.
    What it brings: Rust's `recursion_limit` of 128 or the crate's own; an `impl` in
    `const _FOO`; no false mistakes about `include_bytes!`; the list of library functions
    that don't pass has 356 lines, not 611. 110 of them are refused, 87 for inline assembly.
    LATER: an `impl` for another crate's type inside of a function (`cpal`); types with
    associated types work to 63 deep, in rustc to about 125.
  - LATER: the state of a future is a `u32` in Rinko (`build/states.rs`), and rustc takes the
    smallest number that fits. Seen only by code that asks for a future's size (two tests
    of `tokio`).
  - A saved `icon/storvald.svg` shows in a live Storvald after 4.7 s, measured 2026-12-25;
    a `.rs` file takes 0.1 s, a page 0.3 s. In work (w1): where the time goes, and how long
    an icon takes that a page alone shows.
    Found: Storvald's build script writes `made-of.txt`, and Rinko makes all code again when
    a text changes whose ending the source names (`"log.txt"`). Fixed in w1's copy: 0.2 s in
    place of 4.8. An icon that a page alone shows took under 0.15 s before too.
    SHIPPED 2026-12-25: the list is `made-of.numbers` now.
  - LATER: four `live` tests can fail when they run twice with one build, because the
    program of last time prints its line before the test listens. GitHub runs each once.
    FIXED 2026-12-25: a project's first start in a test process forgets the program that an
    earlier run kept.
  - IDEA for 0.373.3, by Claude 2026-12-25: `recursion_limit` as a number that Rinko sets
    and rust-analyzer's own tests don't, 50 there and rustc's 128 here. It settles two
    tests of `image`, two of `tokio` and long chains of iterators.
  - PROPOSED 2026-12-25: the long checks at each push that changes Rinko; they take under 30
    minutes on GitHub. DECIDED (the user): "not yet, my goal is fast iteration too". They
    stay weekly, and by button.
  - What does not pass today is a list with reasons in the repository. A run is red
    when something else fails, and when something of the list passes.
  - The user's blog post on how Rinko is tested says that GitHub does this. Tell the
    user when it is true.
    TOLD 2026-12-25: the weekly run is green, rustc's programs and the crates' tests, at
    `55e624c5`. The post's words are the user's to change.
  - The post (`website/blog/rinko`) went live 2026-12-25 with two sentences ahead of
    the code: "Every push runs all this" (true once this item is done, as "once a
    week"), and `rand` under "bugs, now fixed" (true with the fork's 0.373.1).
  - 2026-12-26: a push or a person started each run so far. The first by the schedule is
    2026-12-27, 08:00 UTC. LATER: the 110 refused functions, and the points above.

- P2 · <span style='color:red'>TODO</span> · **RK34: On a Mac, a crate that went live was not compiled again.**
  A save in a compiled crate, such as `gogo-ui`, makes it live, and Rinko compiles it
  quietly afterwards for the next **Run** (RK32, `session/quiet_compile.rs`). On GitHub's
  Mac that did not happen within 5 minutes: "nobody compiled it",
  `rinko/tests/live/crates.rs:265`, with 0.7.3 (`a99a4ad8`, 2026-12-26).
  USER SEES: no mistake. The next **Run** on a Mac may still have that crate live.
  - The same test passes on Windows and Linux with that commit, and passed on the Mac with
    `c926b319`. Since then it also waits for a second quiet compile (`82e770a0`), and the
    first save got quicker (`c63a82a1`). No Mac was free for the commits in between.
  - Not known: which of the two compiles it waited for, and whether it was slow or never
    began. First: have the test say both, then run `rinko.yml` again.
  Check: `a_crate_that_went_live_is_compiled_quietly_for_the_next_start`.
  SUSPECT, confidence low: one run.

- P2 · <span style='color:red'>TODO</span>, item 3: other people's tests · **RK31: More of other people's tests in Rinko, and quicker runs of ours.**
  The user, 2026-12-25: "can we speed up the tests, so that we can iterate on
  rinko/storvald faster? e.g. by running subsets or running less often" and "does
  Rust lang have tests for the language we can use to test Rinko?". Proposed, for
  the user:
  1. A full run on a PC with six helpers: 10 minutes to build, 2 for Storvald's
     tests, 4 to 5 for Rinko's. So most of it is building beside others: two or
     three helpers at once from now on, not six.
  2. A script that runs the tests of what changed (`shorten` and `code`: the
     programs held against rustc; `project` and `session`: the live ones), all of
     them once before a push of a group. GitHub runs all of them after each push.
  3. rustc's own programs run already: 2,499 of 2,537. Not yet: the tests of
     Rust's own library (numbers, text, `Vec`, `HashMap`, iterators) and those of
     crates that many apps use (`serde`, `regex`, `itertools`). A test that passes
     with `cargo test` and not with `rinko test` is a fault of Rinko's. The
     crates first: they are nearest to people's apps.
  - DECIDED 2026-12-25 (the user): "add both to tracker, let's finish rinko to a
    stage where it's useful in storvald.exe so I can start developing with
    storvald full time (I'm in VS code now), and then continue". So RK32 first,
    and 1 at once, because it makes RK32 quicker; 2 and 3 after RK32.
  - Measured 2026-12-25 on a nearly resting PC, after one touched line of Storvald:
    its tests take 38 s to build, 35 without Rinko, those in `src` alone 8. So it is
    the 26 programs of `tests/*.rs` that are linked each time. In work (w5): one
    program for most of them, as gogo-ui has; `scripts/test-changed.py` for 2; and
    Rinko's random edits, 9 of the 10 minutes of its `--lib`, 10 there and 100 on
    GitHub.
  - Item 3, first 21 crates, 2026-12-25 (w2): of 1,393 tests that pass with
    `cargo test`, 1,392 pass with `rinko test`; none refused, none crashed. Among
    them `roxmltree` (315), `num-integer` (262), `regex-syntax` (149), `heck`,
    `strsim`, `crossbeam-utils`, `-epoch` and `-deque`, `bytemuck`. The one:
    `f64::NAN` has a minus sign in Rinko, so `total_cmp` sorts it to the wrong end.
    FIXED the same day.
    The next 19, without those of their test files that need a crate this PC lacks:
    `serde_json`, `indexmap`, `memchr`, `hashbrown`, `uuid`, `smallvec`, `bitflags`
    and nine more pass all (1,143 with `bytes`' 1,076). Found: a static of 16 MB
    overflowed the stack (`bytes`), FIXED; `#[path = "a::b::c"]` in a comment of
    `syn` ended `rinko test` without a word (`anyhow`), FIXED; `flatten_ok` and
    `intersperse` of `itertools`, both in the fork's 0.373.1.
    Rust's own tests, 2026-12-25 (w2, module by module): `HashMap` and `HashSet` 77 of
    77, `alloc` 1,084 passed and 19 failed, 16 of them `ThinBox`. `core` is running.
    They found four false "does not compile", each of which holds a person's change
    back, so they come first:
    - `Vec<char> == vec![]`: every crate was given `proc_macro`, which has a second
      `PartialEq` for `char`. FIXED 2026-12-25.
    - `let it: Pin<&mut dyn Future<…>> = pin!(…)`: a fifth fix for the fork.
    - `#[path = "../shared/mod.rs"]` to a file outside of the crate that has a `mod`
      itself. FIXED 2026-12-25.
    - In a function's body, `impl Iterator for &mut Local`: a sixth fix for the fork.
      `impl From<Local> for String` there is only refused: the function can't run, and
      the change goes in.
    FOUND 2026-12-25 with rand 0.8: `rng.gen::<f32>()` gave 4,194,304. rust-analyzer
    read `1 as $t << n` in a macro as a type with arguments, and the shift was lost.
    In a library Rinko passed over such a mistake, so it was a wrong answer. The fix
    is in `mbe`, so `mbe` and `hir-expand` join the fork: ten crates, three new ones
    that the user publishes once by hand.
    DECIDED 2026-12-25 (Claude): rustc has built every library, so a mistake that
    Rinko sees in one is a fault of Rinko's. The function is refused and says why.
    Checked first: all bodies that Storvald (5,620), FanRust (5,304) and the examples
    (11,565) reach in their libraries have none, and with the fork's fixes 62,700
    bodies of 55 crates. Of `std` two causes are let through, both without effect.
    Known: a constant that Rinko can't work out (`f16::NAN`, unstable) refuses the whole
    change, "has no value", so no test starts and no program. To be refused is only what
    reads the constant, 60 to 80 lines. LATER, or at the first stable crate with one.
  - Items 1 and 2 SHIPPED 2026-12-25: most of Storvald's tests are one program, and
    `scripts/test-changed.py` runs those that a change can break. Of 3, 71 crates run
    each week (RK33). Left: the rest of Rust's own library, and more crates.

- P2 · <span style='color:orange'>LATER</span> · **RK30: A first start that compiles nothing.**
  The user, 2026-12-25, in a talk about interpreters: "what if we don't write
  machine code at all but have a state machine of sorts? slower but we can
  potentially run an app without compiling at all?"
  - Steps run one by one in place of machine code: possible, and 7 to 20 times
    slower (RK1). It would not shorten a first start: of the 2,424 s of the
    processor for the app template about 2 are Rinko's own code, the rest is
    rustc building TurboDot, wgpu, `std`'s users and C libraries. Those would be
    too slow run that way (text, layout, drawing), and C and assembly can't be.
    Worth it where new machine code is not allowed: iPhone, browser (RK12).
  - Proposed instead: a player that is built already, made by GitHub for each
    TurboDot version and system, with the crates most apps use. Storvald gets it
    as it gets its own updates. The app's code and small crates of its own run
    from their source, as today. Not tried. To find out first: how the features
    of the crates and the version of Rust have to fit, how large the download is,
    whether macros (`serde`) can be in it, and what an app with other large
    crates does (builds as today).
  - DECIDED 2026-12-25 (the user): "leave it for later".

- P2 · <span style='color:orange'>LATER</span> · **RK24: The first start of a project takes minutes.**
  Measured 2026-12-24 on a full PC, up to the first picture. In brackets the
  seconds of the processor:

  | | Nothing built on the PC | New project, crates built | Second start |
  |---|---|---|---|
  | App template | 765 s (2,424) | 74 s (51) | 0.5 s (0.2) |
  | Storvald | 676 s (2,142) | 151 s (115) | 1 s (0.8) |

  After a second start the first change waits until the project is read and
  its code is made: 37 s for the template, 22 s of the processor.
  1. Build scripts take 580 to 650 s of the processor, and need about 100:
     cargo is asked with `turbodot/live` there too, so a `build.rs` builds
     windows and graphics. SHIPPED (2026-12-24): 53 crates in place of 213.
  2. Threads wait for each other in rust-analyzer's `intern`, 27 % of the code
     part. CUT (2026-12-24): a sample said so; built and timed, a lock for
     readers saves 0.3 of 57 s, so it is not worth a second crate in `vendor/`.
  3. Syntax trees are dropped after the names are found and made again for the
     code, 39 % of the template's code part. SHIPPED (2026-12-24): kept until the first code
     is made, the template's code takes 2.2 s of the processor in place of 4.9.
     A project with more than 100 source files of its own drops them as before:
     Storvald would hold 1 GB more all day for 3 s at a start.
  4. A second start makes all code again, though the program has it: 60 s for
     Storvald. The kept program would have to say what each function was made
     of. LATER.
  5. FOR THE USER: `aws-lc-sys`, a C library for encrypted connections, is 340 s
     of the 1,716 s that the crates take. TurboDot has it for updates and
     pictures from the web, so each first `cargo run` pays for it too. `ring`
     does the same in about a tenth. Claude's recommendation: take `ring`.
     The user, 2026-12-24: "ring - ok". HELD by Claude the same day, for the user
     to decide again, because Claude's question left out two things:
     - `aws-lc-rs` was the user's own pick (docs/todo-richtext.md, RT7, 2026-12-13):
       they had asked for a post-quantum key exchange, which `ring` has not.
     - rustls marks its `ring` provider old and took it out on its main branch
       on 2026-12-05, so TurboDot would have to move again.
     Claude's recommendation now: keep `aws-lc-rs`. With RK26 the crates are
     built before anyone waits for them.
     CUT 2026-12-24 (the user): "OK let's not use ring, keep the existing one".
  6. FOR THE USER: Storvald could build the crates quietly as soon as **New
     App** or **New Game** has made a project, with a low priority, so **Run
     live** finds them built. Claude's recommendation: yes, for projects made
     there, not for each folder that is opened.
     DECIDED 2026-12-24 (the user): "Start building on open", new and existing
     apps. How: RK26.
  7. No gain: a lower `opt-level` for the crates, fewer codegen units.
  8. A new project learns from another one on the same PC which crates its
     program does without, by crate and version. Today each project finds that
     out itself: 33 of the 51 s of a new project go into the names of 287
     crates. About 74 -> 40 s to the first picture on a full PC. A wrong guess
     costs time and makes no mistake: Rinko finds what a crate left out is
     needed for. Ready (w3), in the group after the next: 22 to 24 s of the
     processor in place of 40 for the template, 1.5 GB in place of 3.1. Claude's
     decision, for review: in return an edit in the first seconds of a new
     project waits once while the crates left out are read, 5.7 s for the
     template; the pane says so, and later edits take 9 to 11 ms.
  9. For 6, Rinko's half: a command that builds the crates and the player, with
     a low priority, and stops there. SHIPPED (2026-12-24): `rinko build`. All
     built already: 0.3 s of the processor, and no word. It ends with who
     started it, and a `Cargo.lock` that doesn't fit stays as it is. Known: the
     first one after a new Rinko has cargo look at all crates again, 10 s of the
     processor, which took 4 minutes on a full PC.
  - 2026-12-26: `rinko build` at a project's opening (RK26) does most of the waiting
    before anyone presses **Run**. Left: 4, and 8, which Claude holds back because an
    app could run wrong code for some seconds (RK32, point 2).

- P1 · <span style='color:orange'>PENDING</span> - a try of the build at the opening with a real project · **RK26: The live run has its line in the tree, and builds from the opening on.**
  The user, 2026-12-24: "show the run live as a tool under new Working On. Start
  building on open. On new apps, display the Run Live tab automatically so it's
  clear it's building. The tool line will show "building..." or something like
  that so new and existing apps have indication. As general rule - every tab on
  the right has a line item in the tree on the left. aside: I'll make some
  further changes in the tree design later".
  - A line **Run live** in "Working on", under the two "+ New session" lines, in
    each project with a program Rinko runs. At its right what it does: `building
    12 of 287`, `starting`, `running`, `stopped`, `not responding`, `ended`,
    `crashed`, a count of mistakes. Nothing while it is ready to start. A press
    starts the program, or shows its tab.
  - Opening a project builds its crates with a low priority (`rinko build`, RK24,
    item 9): no program starts, and no tab opens. **Run live** pressed meanwhile
    goes on from the crates that are done, with the normal priority.
  - After **New App** and **New Game** the **Live** tab opens beside Claude's
    chat and does all of it: it builds, then starts the app, so the person sees
    it change as Claude works.
  - Claude's decisions while the user was out, for review:
    1. The button **Run live** beside the project's name goes: the line does the
       same, and one thing has one place. The tab is called **Run live** too, no
       more "Live".
    2. A project that Storvald did not make, opened for the first time on this
       PC, builds from its first **Run live** on, and at each opening after
       that. Needed because a build runs programs that the project names (its
       crates' `build.rs`, a `rustc-wrapper` in its `.cargo/config.toml`): a
       downloaded folder could run anything just by being opened. VS Code asks
       "Do you trust the authors?" for the same reason.
       DECIDED 2026-12-24 (the user): "Build on open rule - sounds good."
    3. Only one project builds at a time, the one that shows first.
    4. **Run live** ends a quiet build that goes on, its own or another
       project's, and goes on from the crates that are done: one cargo waits for
       the other, and at a low priority that can take minutes. Lost are the
       crates in the making, as many as the PC has threads.
    5. A quiet build that fails says nothing: nobody asked for it, and a press
       on **Run live** says why.
    6. A project builds once each time it is opened, not at each change of its
       `Cargo.toml`: Claude adds crates in several steps, and its own builds
       come first.
  - Of the tabs, only **Live** had no line, and a file outside the project (a
    crate's source, opened from a panic). Such a file gets one in "Files", under
    "Outside this project", while its tab is open.
  - Checks: the line in each state; a new project's tab with nobody pressing; a
    project opened for the first time runs nothing; every kind of tab has a row
    that is picked with it.
  - SHIPPED (2026-12-24): the line (`live_line.rs`), the tab of a new project,
    "Other open files", and a jump to a file picks its row. SHIPPED
    (2026-12-24): the build at the opening (`quiet_build.rs`). Left: try it with
    a real project after the next release.
  - A new app has TurboDot 0.7.0 from crates.io, and **Run live** needs 0.7.1:
    its tab says so until 0.7.1 is published, which is the user's to do.
    DONE 2026-12-24: 0.7.1 is out, and new projects take it.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK25: Rinko is a part of storvald.exe.**
  The user, 2026-12-24, in place of RK19's decision 11 and most of RK21.
  - Storvald starts itself a second time as Rinko: `storvald.exe rinko run …`.
    So Rinko stays a process of its own, and a crash of it takes nothing down.
  - `crates/rinko` stays a crate and a program that anyone can build and use
    alone: what its `main` does moves into the library, and both call it.
  - Without the feature: a quick build, for tests, for Linux on ARM and Macs
    with Intel, and for a Storvald that runs live. The one command in
    CONTRIBUTING.md and Storvald's own Local build give the program with Rinko.
  - One workspace and one lock file: what is tested is what ships.
  - The user, 2026-12-24: "by bundle rink in storvald, i didn't mean "copy the
    exe" I meant make rinko usable as library then storvald can use it
    directly. If needed "storvald.exe rinko <params>" can be used but if not
    needed np", "That way exe size will likely end up smaller too". So: linked
    in as a library. Claude keeps the second process of the same program: 1 to
    4 GB go back at once when a run ends, a crash of the interpreter takes no
    chat and no terminal with it, **Stop** works at once, and cargo needs a
    program to start for each `rustc` anyway.
  - DECIDED 2026-12-24 (the user): "second process is better", "no storvald
    crate on crates.io". So `storvald` depends on `rinko` itself, as a feature
    that is on by default, and needs no second package.
  - The user: "curious how start time would get affected. if affected
    negatively, I'd like to discuss separate .exe". Measured 2026-12-24 on a
    quiet PC, release builds in turn, 25 starts each, shortest / median:

    | | Without Rinko | With Rinko |
    |---|---|---|
    | First picture in the window | 45.9 / 50.8 ms | 46.6 / 51.5 ms |
    | First start of a new file, Defender reads it | 569 / 591 ms | 582 / 598 ms |
    | First start of a new file, Defender doesn't | 94 / 102 ms | 103 / 113 ms |
    | Working set | 113.4 MB | 114.0 MB |
    | `storvald.exe`, its zip | 40.4, 19.3 MB | 72.9, 30.3 MB |

    So no separate program ("single storvald.exe looks good for now", the
    user). Each update downloads 11 MB more.
  - Found on the way: each call of `storvald.exe` takes 56 ms to end, and cargo
    calls it for each crate. Cause: Windows needs them to end a program that has
    `opengl32.dll` loaded, which wgpu names. Loaded late, `storvald --version`
    takes 38 ms in place of 96, and so does each TurboDot program on Windows.
    SHIPPED (2026-12-24, `turbodot::build`).
  - DECIDED 2026-12-24 (Claude), by numbers: a program started as `storvald
    rinko …` uses the allocator mimalloc, Storvald's own process the system's.
    Rinko's processor time on the app template, system's against mimalloc: first
    start 49.8 against 39.1 s, second start with a save 21.4 against 16.5 s. The
    window gains no time from it and holds 5 MB more.
  - DECIDED 2026-12-24 (Claude): it comes in three parts. Rinko linked in as a
    feature, and the download goes. Then `crates/rinko` joins the main workspace
    and its lock file goes. Then Storvald and Rinko share one definition of the
    news they send each other.
    First part SHIPPED (2026-12-24): `storvald rinko …`, one file of 74 MB,
    30 MB as a zip. The window opens as fast as before, `storvald --version`
    takes 38 ms in place of 96. GitHub's tests build Storvald without Rinko, its
    job `build` with it and tries it, and `rinko.yml` runs Rinko's own tests.
    Second part SHIPPED (2026-12-24): `crates/rinko` is in the workspace, with
    one `Cargo.lock`. `cargo test` without `-p` leaves its tests out. Run them in
    `crates/rinko`: its `.cargo/config.toml` keeps what they build out of the
    person's own folder.
  - An idea of the user, 2026-12-24: extra packages for Storvald as Godot has
    its export templates, "with rinko potentially becoming one option". Claude's
    recommendation: Rinko stays inside unless the start time speaks against it,
    because **Run live** is for every project; packages for what is large and
    few need (Android, iOS). If Rinko becomes one: made in the same run as each
    Storvald, and Storvald takes only the one with its own build number, so the
    two always fit. DECIDED 2026-12-24 (the user): "single storvald.exe looks
    good for now".
  - Rinko is also the wrapper cargo starts for each `rustc`: `main` has to ask
    for that before anything else.
  - DECIDED 2026-12-24 (the user): the name `rinko-player` stays.
  - ASKED 2026-12-24 (the user): "For the modified rust-analyzer - do we need a
    separate e.g. turbodot-rust-analyzer crate like the wgpu copies and maintain
    it over time?" Claude's answer: no. `rinko` ships in Storvald and is built
    from this repository, so the changed copy in `vendor/` is enough. wgpu had to
    be published because each app downloads it. On crates.io it would be seven
    crates for each update: `ra_ap_hir_ty` and the six that name it. No other
    crate of ours has it in its tree. Recommended for the long run: offer the
    three changes to rust-analyzer, then the copy goes. Needs the user, because
    it goes out under their name.
    DECIDED 2026-12-24 (the user), the other way: "Lets have rinko crate
    published, option 2. And use our own rinko-rust-analyzer etc crates similar
    to how we did for wgpu. Goal is reusable by others, if useful". How: RK27.
  - Goes: the download (`kept_rinko.rs`), the part `rinko` of the releases'
    list, `publish-rinko.sh`, and the texts about it.
  - Measure before and after: Storvald's first picture, the size of the program
    and of an update, the first build and a build after a one line change, a
    first **Run live**, and what Rinko loses without its own allocator
    (mimalloc).
  - Told to the user as concerns: about 70 MB in place of 41, longer first
    builds, a new Rust needs a new Storvald.
  - Third part SHIPPED: the news that Storvald and Rinko send each other is the crate
    `rinko-talk`.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK29: A press on Run live opens the tab, and Run starts the app.**
  The user, 2026-12-24: "Clicking "Run Live" tool should't startg the app
  immediately. Show a message in center " > Run" and have a "> Run" button instead
  of "Start Again". When running, the > Run button changes to "[] Stop"".
  - A press on the line **Run live** in the tree opens the tab and starts nothing.
  - In the middle of the pane: a button **Run** with a triangle, in accent color,
    and under it "Each save updates your app." It has the keyboard, so Enter
    starts. While crates are built ahead: "Building in the background: 12 of 287".
  - In the tools: one button in place of **Start again** and **Stop**. **Run** with
    a triangle while nothing runs, **Stop** with a square from the press on **Run**
    until the app has ended.
  - After an end the box in the middle has the same **Run** under its title: "App
    ended with code 3", "App crashed", "App stopped", "App couldn't start". The
    first two add "Saving a change runs your app too."
  - Claude's decisions, for review:
    1. The button is the first of the tools: a narrow pane moves the last ones into
       a menu, and this one has to stay in sight.
    2. A double click on **Run** doesn't stop the app at once: **Stop** hears
       nothing in the first half second.
    3. To start again while it runs: **Stop**, then **Run**. Where the pane asks for
       it (a change in `main`, RK28 after a save), the message is a button itself:
       **Run again to see your changes**.
    4. RK28's button is called **Run without hot reload**, as there is no "Start"
       left.
    5. A new app or game still runs by itself beside Claude's chat (RK26): there the
       person asked for the app.
    6. Claude's `rinko ask "start again"` stays.
  - Checks: a press on the line starts no Rinko; Enter in the opened tab does; the
    button in each state; a double click; a tab that comes back when Storvald opens
    again looks the same as one that was just opened.
  - The user, 2026-12-24, after trying it: "Run/stop feel right and tests feel ok.
    Change the run icon to be green, like the Run live and stop to be red hollow
    square (no need for big red rect.  App stopped > Run -> instead of having the
    button, say Select >Run to start, so that users learn to use the top-left
    button".
    - So the middle has no **Run** any more, in none of its states: "Select ▶ Run
      to start", with the green sign in the text. After an end it stands under the
      title: "App stopped", "App ended with code 3". Enter still starts: the
      keyboard is on the tools' button.
    - Claude's decision, for review: two buttons outside the tools stay, because
      the tools have none that does the same: **Run without hot reload** after a
      start that failed, and **Run again to see your changes** while the app runs.
    - Built 2026-12-24 (w7), with RK28.
  - SHIPPED 2026-12-24, all but decision 3's button **Run again to see your
    changes**: that comes with RK28 and with the change of `main` (RK23, item 30),
    which are what shows it.
  - SHIPPED with RK28: **Run again to see your changes**.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK28: Start without hot reload.**
  The user, 2026-12-24: ""App couldn't start" -> technically "App couldn't start
  with Hot Reload enabled" [Start without hot reload] would be a nice option.
  Also have an option for that in the Live Run toolbar."
  - The pane says "App couldn't start with hot reload", why, and has a button
    **Run without hot reload** (RK29). Not where the reason is a mistake in the
    project's Rust: cargo stops at it too.
  - The tools get a switch **Hot reload**, on at first, kept for each project. A
    press on it starts the app again that way at once.
  - Without it the app runs in the same pane, built by cargo as `cargo run` does,
    in the project's own `target`: the count of the build, mistakes with their
    lines, **Output**, **Stop** and **Start again** work as before. After a save
    the pane says "Press Start again to see your changes". What needs hot reload
    is greyed out.
  - Claude's decisions, for review: Rinko does it (`rinko run --no-reload`),
    because it speaks with the pane already; it reads no source and makes no code
    then, so whatever stopped the hot reload can't stop this. **Run** beside the
    project's name stays what it is: the person's own command in a terminal.
  - Checks: a project with TurboDot 0.7.0, code Rinko can't run, and a project
    with a mistake; the switch after Storvald was opened again.
  - Built 2026-12-24 (w7), in the group after the one under test. Tried with the
    app template and with an app of TurboDot 0.7.0: it runs, and "Run again" keeps
    what the app itself saves.
  - More decisions, for review:
    1. The switch starts nothing where nothing runs: it counts at the next **Run**.
       While an app runs it starts the app again at once.
    2. Beside the tools stands "Hot reload is off".
    3. The keyboard goes from the app to **Run** as the app ends, and back as it
       starts. It stays where it is when the person writes elsewhere. So an Enter
       held down as the app ends can start it again.
    4. With a mistake in the Rust and hot reload off: "App couldn't start", "Fix the
       mistakes first."
  - Known: an app without a window, or of a TurboDot before 0.7.1, ends without
    time to save. **Stop**, a change, and **Run** within the 3 s that an app may
    take to save: Windows can refuse cargo the program's file; **Run** once more
    helps. Read in the code, not seen.
  - SHIPPED 2026-12-24, in `stable` since 0.7.1.

- P2 · <span style='color:lightgreen'>DONE</span> · **RK27: `rinko` is on crates.io, for others to use.**
  The user, 2026-12-24: "Lets have rinko crate published, option 2. And use our
  own rinko-rust-analyzer etc crates similar to how we did for wgpu. Goal is
  reusable by others, if useful".
  - `cargo install rinko` gives the program, and `rinko = "0.7"` the library.
  - Claude's decisions, for review:
    1. The copies are seven: `ra_ap_hir_ty`, which we changed, and the six that
       name it, because a crate on crates.io can't say "use that one in its
       place". Names: `rinko-rust-analyzer-hir-ty`, and `-hir`, `-hir-analysis`,
       `-hir-ide`, `-ide-db`, `-ide-diagnostics`, `-load-cargo`. The other 23
       `ra_ap_*` crates stay rust-analyzer's own.
    2. Versions say what they are made of: `0.373.0` is `ra_ap_* 0.0.373`, and
       the last number counts our own changes on it.
    3. A fork of rust-analyzer, github.com/nokola/rust-analyzer, as there is one
       of wgpu. Claude's pick was a script that copies the seven into this
       repository. DECIDED 2026-12-24 (the user): "I'd rather have the fork -
       easier to contribute and for open source community shows better
       housekeeping. Otherwise reputation as "vibe coded" and "copying vendor"
       might unnecessarily cause trouble wjth trust or adoption".
       - It stands on the tag 2026-12-21 (`93f48034d`), from which `ra_ap_*
         0.0.373` was made. Each of our three changes is one commit with a test
         in rust-analyzer's style. The names for publishing sit on top.
       - The fork publishes the seven with a workflow of its own, and a person
         approves, as rust-analyzer does it.
       - `crates/rinko/vendor` and `[patch.crates-io]` go once they are
         published.
       - The user forks, pushes and merges; Claude prepares the commits.
       - To offer a change to rust-analyzer, by its AI policy: a team member has to
         agree to review it before the pull request is opened, its text is the
         person's own words, it says that AI wrote code, and it cites the code
         of rustc that it follows. No agent opens a pull request or an issue.
       - DECIDED 2026-12-24 (the user): "keep names as you suggest for
         rust-analyzer repo and crates. no contribution back yet. just having the
         option ready is good". So the repository is `rust-analyzer`, its branch
         `rinko-0.373`.
    4. `rinko-player` hands out its own source, because a package has no folder
       beside it.
  - Known: crates.io takes a new crate from a person alone, and after the first
    five only one each ten minutes. With `rinko-talk` they are ten: about an
    hour, once.
    - Decision, 2026-12-24 (Claude): in two parts. First the seven copies, which
      need nothing of this repository: five at once and two more in twenty
      minutes. Then `rinko-talk` and `rinko`, once both are on `main`. One command
      each, which waits out the limit by itself and goes on where it stopped.
  - Checks: `rinko` built from its package with nothing of this repository in
    reach runs a small project live; a program that uses the library; the script
    run twice changes nothing.
  - 2026-12-24: the fork's commits, its page and the publish command are ready
    (three fixes with a test each; `hir-ide` 1065 passed). Each package gets both
    licence files first. Then the user pushes the branch and publishes the seven.
    DONE the same day: all seven are on crates.io in 0.373.0, made from
    `149d28090`, the top of the fork's branch `rinko-0.373`.
    The fork is set up the same day by the user: `rinko-0.373` is its default
    branch, the environment `crates-io` has a reviewer, and each of the seven has
    its trusted publisher. Rinko's whole tests pass with the seven from crates.io.
  - 2026-12-24 (w6): the package of `rinko` is ready
    (`target/w6/send/rk27_package*.patch`), not laid in. `cargo install` of it runs
    a project live with nothing of this repository in reach; `rinko-player` 0.1.3
    hands out its own source. Then, with the next version: the user publishes
    `rinko-player`, `rinko-talk` and `rinko` once by hand from a fresh clone, adds
    the two trusted publishers, and starts the workflow `publish` for the rest.
  - 2026-12-25: the package is laid in. With an older Rust than 1.100 `cargo
    install` says so and builds nothing. `new-crates.py` stops when `rinko-player`
    changed and kept a version that is out. Of `rinko`, `test-packages.sh` runs a
    project live instead of its tests, which take an hour. Left: version 0.7.2 for
    all, with what is being fixed now in it. Then the user, once `test` and `rinko`
    are green, from a fresh clone: `cargo publish --locked -p rinko-player -p
    rinko-talk -p rinko`; the trusted publisher of `rinko` and `rinko-talk`; the
    workflow `publish` for the other six.
    SHIPPED 2026-12-25 (the user): `rinko` 0.7.2, `rinko-talk` 0.7.2 and `rinko-player`
    0.1.3 are on crates.io with their trusted publishers, the other six in 0.7.2, and
    `stable` is 0.7.2, build 592, from 967731cc.
  - 2026-12-26: `rinko` and `rinko-talk` are out in 0.7.3, the fork's eleven crates in
    0.373.3. `rinko-player` stays 0.1.3.

- P1 · <span style='color:lightgreen'>DONE</span> · **RK21: Rinko on other people's PCs.**
  Claude's design, 2026-12-23, on decision 11 of RK19.
  - **Run live** shows for every Rust program, Rinko there or not. The first
    press gets it: the pane says "Downloading Rinko, 13 MB (one time)…", then goes on. With
    no Rust on the PC it asks for Rust first, as **New App** does.
  - A release has one more part, as the rules and skills are one:
    `latest.jsonl` gets a line `rinko` with a version (the count of commits
    that touched `crates/rinko` or `crates/rinko-player`) and one zip a
    system with its size and SHA-256. The one signature covers it.
  - `rinko.yml` builds and publishes it when those folders change, not with
    each Storvald: it takes 10 to 20 minutes to build and changes on other
    days.
  - Storvald keeps it in its data folder, `rinko/<version>/`. A newer one is
    downloaded while nothing runs live, and used at the next start of a run.
    The one before is deleted then.
  - A Rinko built from Storvald's own sources comes first, then the one
    beside `storvald.exe`, then this one (`find_rinko`).
  - Rinko carries the source of `rinko-player`, and needs nothing of this
    repository on the PC.
  - SHIPPED (2026-12-23 for Windows and Linux, 2026-12-24 for macOS).
    Rinko's own tests run on GitHub on all three systems (job `tests` of
    `rinko.yml`), when it has a machine free.
  - Red on GitHub's Mac, 2026-12-24, the first run there with Rust 1.101: each
    `HashMap` stops at a call whose constant stands among its arguments
    (`rustc_legacy_const_generics`, NEON), and `llvm.aarch64.isb` is not
    known. Red with Rust 1.102, the beta: no type for `libc::pthread_t` of Linux.
    FIXED 2026-12-24, both. 2,509 of rustc's 2,534 programs get all of their code
    for a Mac; none of it ran on one yet. Linux on ARM: Rinko has no thread-locals
    there.
  - Checks: the list with the part, signed with another key, with a changed
    byte; the first press with a web server of the test's own; `rinko run` on
    the app template from an empty folder with no repository beside it.
  - RK25 took the place of the download: Rinko is a part of `storvald.exe`. Storvald for
    Linux on ARM and for Macs with Intel comes without it.

## P2 — what makes it better than HTML and JavaScript

- P2 · <span style='color:red'>TODO</span> · **RK10: Tests, values beside the line, Play again.**
  - **Tests**: after a save, the tests that reach the changed function run.
    No linking, so the wait is the test itself.
  - **Values beside the line**: turn it on for a function, and the editor
    shows what each `let` held the last time, and each branch taken. A
    breakpoint is the same thing that stops.
  - **Play again**: TurboDot already takes input and time as calls, as its
    tests do. Storvald keeps the last 30 seconds of them and the state
    they began with, and plays them into the new code. A jump that is a
    little too short is fixed without playing up to it again.

  How tests run (Claude's design, 2026-12-23):
  - `rinko test [folder] [part of a name]` runs them once and then after each
    save; in Storvald they are a list beside the output of **Run live**.
  - A package has several programs with tests: its library with `cfg(test)`,
    each program of it, each file in `tests/`. `Project` holds them side by
    side over one database, each with its own `Made` and its own player.
  - `Made` knows what each test needs. After an edit it follows that the other
    way, from what changed to the tests that reach it: those run, no others.
  - The players run one test after the other each, as many players as there
    are cores to spare. A test that crashes its player counts as failed, and
    another player goes on. One that runs longer than a minute is stopped.
  - SHIPPED (2026-12-24): **tests**. `rinko test`, `rinko test --once`, and
    `storvald live test` for Claude. Test by test the same as `cargo test`:
    `gogo-text` 108 of 108, `turbodot` 225 of 225, `gogo-ui` 2,326 of 2,326,
    Storvald 496 of 500 (the others fail by chance on a busy PC, most of them
    with cargo too). In all, with a build of the player, `gogo-ui` takes 3 min
    29 s (cargo 3 min 42 s), `turbodot` 2 min 58 s (cargo 8 min 58 s), Storvald
    8 min 21 s (cargo 8 min 5 s), measured on a busy PC with 4 builds at once.
    Its memory: 0.5 GB for a tiny project, 5 to 6 GB for these: too much, being
    made smaller. A
    program that starts itself runs its live code there too.
  - From a save to the last answer, one edit in one function, on a full PC
    (2026-12-24; the size holds, not the exact factor):

    | crate | Rinko | tests it ran | cargo | tests it ran |
    |---|---|---|---|---|
    | gogo-text | 1.1 to 1.6 s | 13 | 46 and 60 s | 97 |
    | turbodot | 3.9 to 5.5 s | 77 | 105 and 123 s | 221 |
    | gogo-ui | 46 to 62 s | 2,143 | 274 and 302 s | 2,292 |
    | Storvald | 51 to 76 s | 248 | 742 s | 475 |

    In gogo-ui the edit made all code again, for the sake of one much used
    `const fn` that was copied into it: being fixed (w1).
  - SHIPPED (2026-12-24): each name once in what a player gets, code and
    constants not twice. Storvald's code is in its place after 193 ms in place
    of 471, and takes 67 MB in place of 138.
  - Other than with cargo: the tests of one program run in several processes at
    once, so two that share a file by a fixed name, or take turns by a `Mutex`,
    can clash.
    SHIPPED (2026-12-24, `testing/running.rs`): all tests of a program run in one
    player, on threads, as with cargo (RK19, 35 to 39). A round after one edit,
    shortest / middle / longest, on a full PC: turbodot 1.7 / 2.8 / 4.5 s before,
    1.1 / 1.7 / 2.8 s after; gogo-ui 15 / 20 / 23 s before, 6 / 14 / 22 s after.
    To measure on a quiet PC: gogo-ui's first round, and the memory.
  - SHIPPED (2026-12-24): the list in Storvald (`live_tests_page.gogo`): a tool
    **Tests** beside **Output** in the **Run live** pane, off until you press
    it. Its first line says "3 of 225 tests done", then "225 passed" or "2
    failed, 223 passed". Under it only what needs you: each test that fails, with a link to
    its place and what its panic said, and the last round's others, dim. **All**
    lists every test, **Run** runs one again. A second Rinko runs them, because
    tests have other crates and features than the program; it costs memory, so
    it is off at first. Its players get a lower priority than the app.

- P2 · <span style='color:lightgreen'>DONE</span> · **RK11: What Claude gets.**
  - `storvald live test`, `storvald live picture` and `storvald live press
    <name>` answer in ms on the running app, in place of `cargo test` and a
    build.
  - Claude's save shows in your window at once. You see the work happen.

  How it is made (Claude's design, 2026-12-23):
  - `rinko ask <words>` in a project's folder goes to the session that runs
    there: `rinko run` writes its port and a secret word into
    `target/rinko/session.json`. Rinko answers what it knows itself
    (`status`: runs or not, the mistakes, the last panic; `start again`;
    `stop`). Everything else goes on to the program.
  - The program's library answers it, by one more line in its `Cargo.toml`:
    `ask = "live::ask"`. TurboDot knows `page` (the open page, its named
    boxes with their texts and places), `press <name>`, `type <text>`, `key
    <key>`, `wait <seconds>`, `picture <file.png>`. Several in one line, with
    commas between: `press playAgain, wait 0.5, picture target/look.png`.
  - The same works in the program's own window and inside Storvald, and for a
    person in a terminal.
  - `storvald live <words>` finds Rinko and hands the words on. A skill tells
    Claude about it, only in a project that runs live.
  - SHIPPED (2026-12-23): `rinko ask`, `storvald live`, the skill `see-live`.
    Other than above: each session has a file of its own,
    `target/rinko/sessions/<port>.json`, so a project can run twice. No line
    `ask` in `Cargo.toml`: a program that takes the words out
    (`Player::take_asked`) answers them, any other says that it can't. In
    Storvald a mistake's file opens beside the app, not over it, and the pane
    says why the app had to start again. Checks:
    `crates/rinko/tests/ask/main.rs`, `turbodot/src/live/tests/asks.rs`,
    `storvald/tests/live.rs`.
    A session has the skill only in a project with a program that can run live.

- P2 · <span style='color:lightgreen'>DONE</span> · **RK22: Easy to read for who comes new.**
  Claude read all of `crates/rinko` and `crates/rinko-player` on 2026-12-24 as
  someone who sees them for the first time. Nearly every file says what it
  does and why. What makes it hard: code that is there twice, and names that
  mean two things.

  | # | What | State |
  |---|---|---|
  | 1 | `src/lib.rs`: a map, the way of an edit from the file to the running program | <span style='color:lightgreen'>DONE</span> |
  | 2 | One walker over steps, `steps/visit.rs`, in place of four (`build/visit.rs`, `moves.rs`, `tidy.rs`, `shorten/visit.rs`), with a form that only reads. After the work on `grid`, which changes `shorten/visit.rs` | <span style='color:lightgreen'>DONE</span> |
  | 3 | `build/tidy.rs` and `shorten/jumps.rs`: skipping, joining and ordering blocks once. After 2 | <span style='color:lightgreen'>DONE</span> |
  | 4 | `session.rs` and `testing/mod.rs`: gathering events and `watch` once, in `watch.rs`; `session/{mod,talk,show}.rs` beside `testing/{mod,talk,show}.rs`. `rinko test` now also waits for another branch to be there whole, as `rinko run` does | <span style='color:lightgreen'>DONE</span> |
  | 5 | One `tools::cargo(name, folder)` for each cargo that Rinko starts, always through `tools::run`, which tries again where the PC had no memory left | <span style='color:lightgreen'>DONE</span> |
  | 6 | `rinko-check` makes each program with the project's own round (`project/whole_program.rs`), so it tests what a project runs | <span style='color:lightgreen'>DONE</span> |
  | 7 | Working out a number: `BinaryOp::is_comparison()`, and one `low_bytes`. Left: `low_bytes` is in `code/fold.rs` and in `shorten/types.rs`; `ranges.rs` lists the comparisons itself, twice. Other work has `shorten` open | <span style='color:lightgreen'>DONE</span> |
  | 8 | `build/bits.rs`: one set of bits for `moves.rs` and `uses.rs` | <span style='color:lightgreen'>DONE</span> |
  | 9 | `written::number_of(&impl Hash)` in place of the same three lines twelve times | <span style='color:lightgreen'>DONE</span> |
  | 10 | `project/made.rs` (754 lines): the store, the round and the digests in three files | <span style='color:lightgreen'>DONE</span>: `made.rs`, `round.rs`, `bodies.rs`, `redo.rs`, `reach.rs` |
  | 11 | `ask.rs` (705 lines): `ask/{mod,door,status,words}.rs` | <span style='color:lightgreen'>DONE</span> |
  | 12 | `project/metadata.rs` (652 lines): the text of the player's `Cargo.toml` in `project/manifest.rs` | <span style='color:lightgreen'>DONE</span> |
  | 13 | One name for one idea: `plain::Local` -> `Bytes`; the second `Filler` -> `TypeFiller`, `Spot` of `build` -> `OpenPlace`, `Asked` of `project` -> `Answers`, `Kept` of `scripts.rs` -> `LivePart`. Left: `Scope` of a copied function -> `Copied`, and `Asked` of `shorten/separate.rs`, which other work has open | <span style='color:lightgreen'>DONE</span> |
  | 14 | One idea, one name: `started` (not `begun`), `why` (not `error`), `build_folder` (not `cargos`), `rinko_folder` for `target/rinko` (not `own_dir`), `live` for the crates Rinko makes everything of and `local` for those on this computer (not `own`) | <span style='color:lightgreen'>DONE</span> |
  | 15 | `is_no_mangle`, which nobody calls, is deleted | <span style='color:lightgreen'>DONE</span> |
  | 16 | `layouts/types.rs` says why its fields are never read | <span style='color:lightgreen'>DONE</span> |
  | 17 | `helpers::STAND_INS` -> `REPLACED`: `missing::STAND_INS` is another idea | <span style='color:lightgreen'>DONE</span> |
  | 18 | The texts with "2 seconds" and "1 GB" are made of their constants | <span style='color:lightgreen'>DONE</span> |
  | 19 | `calls/unix.rs`: `GO_ON` -> `TO_NEXT_FRAME`, as `unwind/unix.rs` has a `GO_ON` with another number | <span style='color:lightgreen'>DONE</span> |
  | 20 | `tests/live/start.rs`: a comment says what the test guards, not what once happened | <span style='color:lightgreen'>DONE</span> |
  | 21 | `tests/project` writes the small project that each test needs, and runs it live for `ask` and `live` | <span style='color:lightgreen'>DONE</span> |
  | 22 | `tests/live.rs`: its eight tests move to `live/edits.rs`; each test program is `tests/<name>/main.rs`; what `same_as_rustc` runs lies in its folder `programs` | <span style='color:lightgreen'>DONE</span> |
  | 23 | `build/patterns.rs`: a function for each kind of pattern, in place of one with 117 lines | <span style='color:lightgreen'>DONE</span> |
  | 24 | The crates that a second start leaves out had three names, `part`, `rest` and left out: now `left_out` (`project/left_out.rs`, `session/left_out.rs`, `LeftOut`, `LeftOutWork`) | <span style='color:lightgreen'>DONE</span> |
  | 25 | `Mistake::place()`: when two mistakes are the same, said once in place of twice | <span style='color:lightgreen'>DONE</span> |
  | 26 | `world/used.rs` (393 lines): what code goes by, and `used/find.rs`, which finds it | <span style='color:lightgreen'>DONE</span> |
  | 27 | `session/mod.rs` (760 lines): starting and hearing the program, and reading the project and its crates, in two files beside it. After the work that has it open | <span style='color:lightgreen'>DONE</span> |

  - Each step first moves code word for word, and changes it after. Nothing
    that Rinko does changes.
  - Left as they are: `Made`, `Known`, `Names`, `State`, `Shared`, `Kind` are
    each in several files, but private or named with their module. The two
    longest functions after 23 are one plain `match` each.
  - Check: all tests of `crates/rinko`, and `rinko-check` over rustc's own
    programs: each program ends as it did before.
  - 2026-12-24 (w5), in the group after the next: items 2, 3 and 7, and the
    `Scope` half of 13 (a copied function is `Copied`). The machine code of 95
    programs is the same before and after. Item 27 is a script that moves
    functions out of `session/mod.rs`, run once w4, w6 and w7 are in.
    SHIPPED 2026-12-25: `steps/visit.rs`, `steps/jumps.rs`, one `low_bytes`, `Copied`, and
    `session/{program,reading}.rs`.
  - Found on the way (w5): the same live code runs 1.2 to 1.7 times faster when
    the other half of its core sleeps. Where code lies makes no difference (16
    alignments, near and far). Compare speed tables only from the same moment, or
    on a resting PC. Live to release there: `game` 1.0, `bodies` 1.6, `words` and
    `sorting` 1.9; best of many for the others: `text` 1.2, `shapes` 1.3, `grid`
    2.6, `chain` 0.2. TODO: `tests/speed` times both in turn and says how busy the
    PC was.
  - A gain that is left (w2): a check of an index that has passed already on the
    same way is made again: of the 67 instructions in the inner loop of `bodies`
    about 20 do nothing new.
  - 2026-12-26: `tests/speed` times the three builds in turn and says how busy the PC
    was. The gain in `bodies` stays out: the user agreed to add no more of that kind
    (RK18).

- P2 · <span style='color:deepskyblue'>DECIDED</span> · **RK16: A change runs at the save, or as you type.**
  Proposed: pages (`.gogo`) as you type, as their preview does today; Rust
  at the save. A half-typed page only looks odd. Half-typed Rust *runs*:
  `volume = 1` on the way to `10`, or a delete with half its path. Claude's
  edits are saves, so they show at once either way. A setting can turn
  typing on for a project.
  DESIGN, the user's call.
  - DECIDED 2026-12-23 (the user): "yes run on save".

- P2 · <span style='color:deepskyblue'>DECIDED</span> · **RK13: What it does not do.**
  - It is no judge of Rust. rustc is: when you, Claude or GitHub check, and
    at a release.
  - `async` functions and inline assembly don't run live. Storvald, the
    examples and the templates have neither today.
    - 2026-12-23: `async` is being built after all, for other people's apps.
  - A changed `Cargo.toml` or build script needs cargo, once.
  - It is not for timing: a release is faster than it by 1.1 to 2.6 times,
    and by more where rustc combines many small functions.
  - `async` runs by now. Inline assembly does not: calling such a function fails, with
    the reason (RK23, item 42).

## P3 — later

- P3 · <span style='color:orange'>LATER</span> · **RK12: Phones and the browser.**
  - *Android*: the player is an app on the phone. Rinko makes the machine
    code on the PC and sends it over the cable. Save, and the phone in your
    hand changes. To check: that an app may run code it was sent.
  - *iPhone*: Apple lets no app make machine code. The same plain steps run
    as bytecode there: 7 to 20 times slower than release, enough for pages
    and most 2D games.
  - *Browser*: "Gogo by example" (MP15) with real Rust in it, as bytecode in
    WebAssembly.

## Verified clean

- rust-analyzer's crates build with stable Rust. Its loading crate says in
  its source that outside tools use it as a library.
- All of `cranelift-jit` needed for RK1 works on Windows.
- Rinko, Cranelift and rust-analyzer are all MIT or Apache-2.0, or Apache-2.0
  with an exception that only loosens it.
