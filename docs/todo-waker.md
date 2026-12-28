# Waker and an app inside Storvald — what was fixed, what is proposed (2026-12-28)

Why this file exists: a design point goes into a tracker the turn it comes
up, with the numbers that were measured, so later work has them
(`.claude/rules/human/ergonomics.md`, "Raise a design question when you
find it").

How it was produced: from the hunt for one defect, 2026-12-27 and
2026-12-28. The user: "tapping any animation in live run and not moving
mouse stops it mid-run", then "glitches at midpoint - stops for a split
second then finishes". Measured on one Windows PC, debug builds: Storvald
run from source, the tour example run live inside it, presses posted to
that window, time stamps printed by temporary code that is deleted again.
Not run: a release build, Linux, macOS, a phone.

Sources of truth: `crates/turbodot/src/waker.rs`,
`crates/turbodot/src/program.rs` (`Program::new_with_waker`),
`crates/turbodot/src/inside/` (a program inside another),
`crates/storvald/src/lib.rs` (`program_on`).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

PROPOSED in an entry: Claude's suggestion, not agreed by the user.

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| WK1: An app that runs live stops half way through an animation | P1 | <span style='color:lightgreen'>DONE</span> | SUSPECT | Tap a switch in the app, keep the mouse still: its thumb stops half way until the mouse moves |
| WK2: A waker that wakes nothing can be written by accident | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | An app's own thread has news, and the window shows it only at the next move of the mouse |
| WK3: `Program` has six constructors | P3 | <span style='color:red'>TODO</span> landed 2026-12-28: three left; remaining: delete `following_page_files` | DESIGN | An author reads six entries to pick one; two of them repeat a call that exists |
| WK4: `Waker::new` is for tests and is public | P3 | <span style='color:lightgreen'>DONE</span> | DESIGN | `Waker::new(\|\| {})` in an app's code wakes nothing, as `Waker::default()` did |
| WK5: Nothing says that the pictures of an app inside are not taken | P2 | <span style='color:red'>TODO</span> not built: see entry | DESIGN | The app inside looks stuck or slow, and the log is empty |
| WK6: One picture in 90 presses comes a refresh late | P4 | <span style='color:red'>TODO</span> | SUSPECT | Rarely, one step of an animation of the app inside lasts 33 ms, not 17 |
| WK7: The app says "older text of its pages" for lines of the tour's transitions page | P4 | <span style='color:red'>TODO</span> | SUSPECT | Pointing at a line of that page's file may mark nothing in the running app |

## P1 — user-visible today

- P1 · <span style='color:lightgreen'>DONE</span> · **WK1: An app that runs live stops half way through an animation.**
  `storvald::program_on` wrote the program's waker into `AppState.waker`
  after `Program::new` returned. `Program::new` opens the first page, and
  with it the project of the last run and its live run, which hands the
  state's waker to the thread that hears the app (`Guest::start`). That
  waker was connected to no window.
  USER SEES: in a project Storvald opened at its start, tap "shuffle
  effects" on the tour's transitions page and keep the mouse still. The
  thumb moves for 50 ms (Storvald draws that long after input), then holds
  until the mouse moves or something else in Storvald asks for a frame.
  Measured before: 0 of about 200 wakes drew a frame; each glide ended with
  gaps of 102, 102, 101 ms between the app's pictures (the app's fallback of
  one picture each 100 ms, which nobody saw).
  Check: `state_made_with_the_waker_wakes_the_programs_loop`
  (`crates/turbodot/src/start.rs`).
  SUSPECT, confidence high.
  - SHIPPED (2026-12-28): `7c0382aa` (state's waker passes wakes on), then
    `2f652e0d` (the user: "Do 2"): `Program::new_with_waker(built, make_app,
    first)` hands the program's waker to the closure that makes the state;
    also `following_page_files_with_waker` and
    `following_page_files_in_with_waker`. Storvald's state is made in that
    closure. Measured after: 14 presses, a picture each 17 ms, none late.

## P2 — narrower reach

- P2 · <span style='color:lightgreen'>DONE</span> · **WK2: A waker that wakes nothing can be written by accident.**
  `Waker` derived `Default`: `Waker::default()` built, and woke no window.
  It is how WK1's state started.
  USER SEES: news of a thread that took such a waker shows at the next move
  of the mouse.
  Check: the doc test on `Waker` (`compile_fail,E0599`).
  DESIGN, confidence high.
  - DECIDED 2026-12-28 (the user): "remove it".
  - SHIPPED (2026-12-28): `acbe92d5`. Breaking: `Waker::default()` is gone.
    TurboDot makes its own with `Waker::with_no_loop()` (not public); eight
    tests outside TurboDot write `Waker::new(|| {})`. Not checked: FanRust.
  - FanRust (2026-12-28): no use of `Waker::default()`.

- P2 · <span style='color:red'>TODO</span> · **WK5: Nothing says that the pictures of an app inside are not taken.**
  PROPOSED. The thread that hears the app (`Link::picture_drawn`,
  `crates/turbodot/src/inside/guest_link.rs`) wakes the window for each
  picture, and `Guest::update` takes it in the window's next frame. When no
  frame follows, the app falls back to one picture each 100 ms
  (`UNSEEN_FRAME_GAP`, `crates/turbodot/src/inside/outer.rs`) and nothing is
  written anywhere. WK1 took a day to find for that reason.
  Proposal: the thread counts pictures that came and were replaced before
  the window took one; after a few in a row, with the box of the app on
  screen, one `TURBODOT_INSIDE` warning says so. To settle first: how the
  thread knows the box is on screen.
  USER SEES: an app inside that looks stuck or slow, with an empty log.
  Check: a `Guest` whose waker wakes nothing, three pictures: the warning is
  in the log once.
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "build all".
  - NOT BUILT (2026-12-28), Claude's finding: the thread cannot tell a
    window that sleeps from a box that is off screen (another tab, a
    minimized window). The outer program tells the app nothing of either
    (`ToGuest` has no such message), and in both the app falls back to one
    picture each 100 ms by design: the warning would be written at each
    change of tab. The cause it was for (a waker connected to no window)
    cannot be written by accident since WK2 and WK4. Claude recommends CUT,
    or first a message that tells the app nobody sees it, which also ends
    the ten pictures a second that nobody sees.

## P3 — design, no defect today

- P3 · <span style='color:red'>TODO</span> · **WK3: `Program` has six constructors.**
  PROPOSED. `new`, `following_page_files`, `following_page_files_in`, and
  each again `_with_waker` (`crates/turbodot/src/program.rs`). A made
  program already takes a folder to follow: `Program::follow_page_files_in`
  and `host.files.follow_page_files`.
  Proposal: two constructors, `new` and `new_with_waker`; a debug build's own
  folder by a new call `program.follow_page_files()`, another folder by the
  call that exists. Breaking: eight calls of `following_page_files` and
  `following_page_files_in` in this repository change; FanRust not checked.
  To measure first: whether a page then shows one frame of its built text
  before its file's.
  USER SEES: nothing on screen; an author picks between two entries.
  Check: the docs' examples and the examples' tests build with two.
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "build all".
  - LANDED (2026-12-28): `Program::follow_page_files()` is new; the examples,
    Storvald and FanRust write `Program::new`, then the call.
    `following_page_files_in` and both `following_…_with_waker` are deleted.
    `Files::follow_page_files(folder)` is now `follow_page_files_in`, as
    `Program`'s call with a folder is named. Measured: no frame of built
    text, the first frame after the call shows the file's
    (`a_program_follows_a_folder_it_is_handed_while_it_runs`, notes example).
    Check: `a_made_program_follows_its_page_files_once_told`
    (`crates/turbodot/src/start.rs`).
  - REMAINING: `Program::following_page_files` stays, `#[deprecated]`. The
    two templates call it and build with the crates on crates.io
    (`templates/README.md`): moved before a version with
    `follow_page_files` is published, "they build for nobody". After that
    publish: move both templates, delete the constructor.

- P3 · <span style='color:lightgreen'>DONE</span> · **WK4: `Waker::new` is for tests and is public.**
  PROPOSED. Its doc says "for a test"; all twelve uses outside
  `crates/turbodot/src/waker.rs` are in tests. With `Waker::default()` gone
  it is the one way left to write a waker that wakes nothing in an app's
  code.
  Proposal: move it to a place whose name says test (a `testing` module), so
  a use in an app's code reads as wrong.
  USER SEES: as WK2, should an app's code use it.
  Check: no `Waker::new` outside tests (a search in the gate script).
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "build all".
  - SHIPPED (2026-12-28): `Waker::new` is `Waker::for_test`; a call in an
    app's code reads as wrong. No module and no search in a script: the
    name says it at each call. Breaking; FanRust has no use of it.

## P4 — minor, recorded

- P4 · <span style='color:red'>TODO</span> · **WK6: One picture in 90 presses comes a refresh late.**
  After WK1: three runs of 30 presses, 0, 0 and 1 gap of 33 ms between the
  app's pictures; all others 16 to 17 ms. Tried and dropped: Storvald's
  frame waits up to 8 ms for the app's next picture (`Guest::update`); 30
  presses each way, 0 late with and without.
  Also measured, no proposal: the thread that hears the app waits 6 to 7 ms
  for the GPU to finish a picture (`wait_until_drawn`) before it wakes the
  window, and the window's frame then waits for the screen's next refresh:
  a picture of the app is on screen one to two refreshes after the app drew
  it.
  USER SEES: rarely, one step of an animation lasts twice as long.
  Check: none yet; the measuring code is deleted.
  SUSPECT, confidence low.

- P4 · <span style='color:red'>TODO</span> · **WK7: The app says "older text of its pages" for lines of the tour's transitions page.**
  Seen once, 2026-12-27, tour run live under Rinko inside
  `examples/inside`: the app answered `at <file>:<line>` for lines of
  `transitions_page.gogo` with "The app shows an older text of its pages: a
  file of theirs has a mistake now". The file had no mistake. Not looked
  into; the page takes its transitions from gogo since `0c48c5cd`.
  USER SEES: maybe no mark in the running app for the line the mouse is on.
  Check: none yet.
  SUSPECT, confidence low.

## Verified clean

- An app inside paces evenly by itself, a picture each 17 ms: the notes
  example inside a program with no window, the tour inside
  `examples/inside`, the tour live under Rinko, Storvald's page with no
  window.
- The app answers `at <file>:<line>` in 0.0 to 0.1 ms: Storvald's question
  for each new picture is not what holds a frame.
